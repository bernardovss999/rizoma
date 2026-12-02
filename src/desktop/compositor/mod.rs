//! A faixa de anexos do compositor e os atalhos do campo.
//!
//! Ponto de encaixe do ditado (Opus): o botão de microfone continua em `Desktop::botao_microfone`
//! (`src/desktop/ditado.rs`), chamado em `t3_composer` ao lado do enviar. Este módulo não desenha o microfone.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT
//! (`ComposerAttachmentStrip.tsx`, `ComposerImageThumbnail.tsx`, `useComposerAttachmentIntake.ts`).

use super::{c_card, c_ink, c_line, c_muted, font, icon, margem, mix, raio, tipo, espaco, Desktop, Icon};
use crate::anexos::{self, Anexo, Classe, DecisaoColar, Rascunho};
use crate::t3::editor_rico::{self, Direcao, Gatilho};
use eframe::egui::{self, Color32, FontId, Id, Key, Modifiers, Rect, RichText, Sense, Stroke, TextureHandle, Ui, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::path::PathBuf;

/// v0.2.2: tamanho do texto do compositor (30 px de vídeo seriam 20; 16 mantém prompts longos legíveis).
const TEXTO_DO_CAMPO: f32 = 16.0;

mod sugestao_pedido; // ENCAIXE paridade-b: sugestão do próximo pedido (T3 #28047, #39488, #40654, #40841)

#[derive(Default)]
pub(super) struct Estado {
    pub arquivos: Vec<Anexo>,
    pub avisos: Vec<String>,
    chave: String,
    rascunhos: Vec<(String, Rascunho)>,
    carregado: bool,
    ultimo_prompt: String,
    ultimas_imagens: Vec<String>,
    ultimos_arquivos: Vec<Anexo>,
    texto_antes: String,
    pub(super) consumiu: bool,
    /// A faixa em repouso mostra três cartões; o resto abre ao clicar em “+N”.
    faixa_aberta: bool,
    miniaturas: HashMap<String, TextureHandle>,
    habilidades: Vec<String>,
    habilidades_pasta: String,
    fila: anexos::FilaSoltura,
    /// O rascunho mudou e ainda não foi para o disco (a gravação espera a digitação assentar e roda numa thread).
    sujo_desde: Option<std::time::Instant>,
    gravando: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Quantas vezes o arquivo de rascunhos foi gravado (os testes provam que não é uma por tecla).
    pub(super) gravacoes: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    pub(super) destino_de_teste: Option<PathBuf>,
}

/// O quanto o Ctrl+V espera pela área de transferência e pelos caminhos colados antes de seguir como texto comum.
/// Uma captura de tela grande leva mais de 150 ms para virar PNG, e sumia.
const PRAZO_DO_COLAR: std::time::Duration = std::time::Duration::from_millis(1500);

/// Se a pessoa pediu para colar neste quadro. O egui-winit engole o apertar do Ctrl+V: com texto na área de
/// transferência manda só `Event::Paste`; sem texto (imagem, arquivo copiado) não manda nada, e o único sinal é o
/// soltar de um V que nunca foi apertado. A resposta vale para todos os campos do mesmo quadro.
fn pediu_colar(ctx: &egui::Context) -> bool {
    #[derive(Clone, Default)]
    struct Tecla {
        quadro: Option<u64>,
        apertada: bool,
        colou: bool,
        pediu: bool,
    }
    let id = Id::new("pediu-colar");
    let quadro = Some(ctx.cumulative_pass_nr());
    let mut t: Tecla = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if t.quadro != quadro {
        t.quadro = quadro;
        t.pediu = false;
        ctx.input(|i| {
            for evento in &i.events {
                match evento {
                    egui::Event::Paste(_) if i.modifiers.command => {
                        t.pediu = true;
                        t.colou = true;
                    }
                    egui::Event::Key { key: Key::V, pressed: true, modifiers, .. } => {
                        t.apertada = true;
                        t.pediu |= modifiers.command;
                    }
                    egui::Event::Key { key: Key::V, pressed: false, .. } => {
                        t.pediu |= !t.apertada && !t.colou;
                        t.apertada = false;
                        t.colou = false;
                    }
                    egui::Event::WindowFocused(false) => {
                        t.apertada = false;
                        t.colou = false;
                    }
                    _ => {}
                }
            }
        });
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    }
    t.pediu
}

/// Ctrl+C com o ponteiro sobre uma imagem, ou "Copiar imagem" no botão direito, põe a imagem na área de transferência.
pub(in crate::desktop) fn copiar_imagem(ui: &Ui, resposta: &egui::Response, caminho: &std::path::Path) {
    let ctrl_c = resposta.contains_pointer()
        && ui.input_mut(|i| {
            let antes = i.events.len();
            // O Copy é da imagem: não pode copiar também o texto selecionado no campo.
            i.events.retain(|e| !matches!(e, egui::Event::Copy));
            i.events.len() != antes
        });
    let mut menu = false;
    resposta.interact(Sense::click()).context_menu(|ui| {
        if ui.button("Copiar imagem").clicked() {
            menu = true;
            ui.close();
        }
    });
    if (ctrl_c || menu)
        && let Ok(imagem) = image::open(caminho)
    {
        let rgba = imagem.to_rgba8();
        // Os bytes seguem como estão (sem pré-multiplicar): é o que a área de transferência espera.
        let tamanho = [rgba.width() as usize, rgba.height() as usize];
        ui.ctx().copy_image(egui::ColorImage::from_rgba_premultiplied(tamanho, rgba.as_raw()));
    }
}

/// Quanto tempo a digitação precisa ficar parada para o rascunho ir para o disco.
const ESPERA_DO_RASCUNHO: std::time::Duration = std::time::Duration::from_millis(500);

impl Desktop {
    pub(in crate::desktop) fn compositor_tem_anexo(&self) -> bool {
        !self.ag.images.is_empty() || !self.comp.arquivos.is_empty()
    }

    /// Documentos entram no contexto do turno. Imagens continuam em `ag.images`, que o envio já leva.
    pub(in crate::desktop) fn compositor_fundir(&mut self) {
        let arquivos = std::mem::take(&mut self.comp.arquivos);
        for anexo in arquivos {
            if self.contexts.iter().any(|c| c.source == anexo.caminho) {
                continue;
            }
            let text = anexos::texto_de_contexto(&anexo);
            self.contexts.push(crate::threads::Context { title: anexo.nome, source: anexo.caminho, text });
        }
    }

    /// Apaga o texto do rascunho guardado de uma conversa (a edição de pedido que ficou para trás).
    pub(in crate::desktop) fn compositor_esquecer_rascunho(&mut self, chave: &str) {
        // A troca de conversa ainda vai guardar o "último texto" da conversa antiga: ele também é o do pedido editado.
        if self.comp.chave == chave {
            self.comp.ultimo_prompt.clear();
        }
        if let Some((_, r)) = self.comp.rascunhos.iter_mut().find(|(k, _)| k == chave) {
            r.prompt.clear();
            self.comp.sujo_desde = Some(std::time::Instant::now());
        }
    }

    /// O texto do rascunho guardado de uma conversa (testes).
    #[cfg(test)]
    pub(in crate::desktop) fn compositor_rascunho_de(&self, chave: &str) -> Option<String> {
        self.comp.rascunhos.iter().find(|(k, _)| k == chave).map(|(_, r)| r.prompt.clone())
    }

    fn pasta_anexos(&self) -> PathBuf {
        self.local.as_ref().map(|l| l.data_path("anexos")).unwrap_or_else(|| std::env::temp_dir().join("rizoma-anexos"))
    }

    /// Guarda o rascunho na lista da memória. Quem chama por quadro passa referências: só quando algo mudou de fato o
    /// texto é copiado, e o disco só é tocado por `soltar_gravacao` (com espera, numa thread).
    fn guardar_rascunho(&mut self, chave: &str, prompt: &str, imagens: &[String], arquivos: &[Anexo]) {
        let guardado = self.comp.rascunhos.iter().find(|(k, _)| k == chave).map(|(_, r)| r);
        if let Some(r) = guardado
            && r.prompt == prompt
            && r.imagens == imagens
            && r.arquivos.len() == arquivos.len()
            && r.arquivos.iter().zip(arquivos).all(|(a, b)| a.id == b.id)
        {
            return;
        }
        let novo = Rascunho { prompt: prompt.to_owned(), imagens: imagens.to_vec(), arquivos: arquivos.to_vec() };
        if let Some(slot) = self.comp.rascunhos.iter_mut().find(|(k, _)| k == chave) {
            slot.1 = novo;
        } else {
            self.comp.rascunhos.insert(0, (chave.to_owned(), novo));
        }
        self.comp.rascunhos.truncate(40);
        self.comp.sujo_desde = Some(std::time::Instant::now());
    }

    fn caminho_dos_rascunhos(&self) -> Option<PathBuf> {
        #[cfg(test)]
        if let Some(destino) = &self.comp.destino_de_teste {
            return Some(destino.clone());
        }
        self.local.as_ref().map(|l| l.data_path("rascunho-compositor.json"))
    }

    /// Ao sair do app: grava já o que ainda esperava a pausa (e deixa terminar a gravação em andamento).
    pub(in crate::desktop) fn compositor_gravar_agora(&mut self) {
        let fim = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while self.comp.gravando.load(std::sync::atomic::Ordering::SeqCst) && std::time::Instant::now() < fim {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if self.comp.sujo_desde.take().is_some()
            && let Some(caminho) = self.caminho_dos_rascunhos()
        {
            let _ = anexos::gravar_rascunhos(&caminho, &self.comp.rascunhos);
            self.comp.gravacoes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Grava os rascunhos quando a digitação assentou: uma gravação por pausa, numa thread, nunca por tecla.
    pub(in crate::desktop) fn soltar_gravacao(&mut self, ctx: &egui::Context) {
        let Some(desde) = self.comp.sujo_desde else { return };
        if self.comp.gravando.load(std::sync::atomic::Ordering::SeqCst) {
            ctx.request_repaint_after(ESPERA_DO_RASCUNHO);
            return;
        }
        let parado = desde.elapsed();
        if parado < ESPERA_DO_RASCUNHO {
            ctx.request_repaint_after(ESPERA_DO_RASCUNHO - parado);
            return;
        }
        self.comp.sujo_desde = None;
        let Some(caminho) = self.caminho_dos_rascunhos() else { return };
        let lista = self.comp.rascunhos.clone();
        let (gravando, gravacoes) = (self.comp.gravando.clone(), self.comp.gravacoes.clone());
        gravando.store(true, std::sync::atomic::Ordering::SeqCst);
        std::thread::spawn(move || {
            let _ = anexos::gravar_rascunhos(&caminho, &lista);
            gravacoes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            gravando.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }

    fn sincronizar_rascunho(&mut self) {
        let chave = self.current.clone().unwrap_or_else(|| "nova".into());
        if !self.comp.carregado {
            self.comp.carregado = true;
            if let Some(local) = &self.local {
                self.comp.rascunhos = anexos::carregar_rascunhos(&local.data_path("rascunho-compositor.json"));
            }
            self.comp.chave = chave.clone();
            if self.composer.trim().is_empty() && self.ag.images.is_empty() && self.comp.arquivos.is_empty()
                && let Some((_, rascunho)) = self.comp.rascunhos.iter().find(|(k, _)| k == &chave).cloned()
            {
                self.composer = rascunho.prompt;
                self.ag.images = rascunho.imagens;
                self.comp.arquivos = rascunho.arquivos;
            }
            self.comp.ultimo_prompt = self.composer.clone();
            self.comp.ultimas_imagens = self.ag.images.clone();
            self.comp.ultimos_arquivos = self.comp.arquivos.clone();
            self.comp.texto_antes = self.composer.clone();
        }
        if chave != self.comp.chave {
            let antiga = self.comp.chave.clone();
            let (prompt, imagens, arquivos) = (self.comp.ultimo_prompt.clone(), self.comp.ultimas_imagens.clone(), self.comp.ultimos_arquivos.clone());
            self.guardar_rascunho(&antiga, &prompt, &imagens, &arquivos);
            if let Some(caminhos) = self.comp.fila.consumir(&chave) {
                self.ag.images.clear();
                self.comp.arquivos.clear();
                self.composer.clear();
                self.incorporar_caminhos(caminhos.into_iter().map(PathBuf::from).collect());
            } else if let Some((_, rascunho)) = self.comp.rascunhos.iter().find(|(k, _)| k == &chave).cloned() {
                self.composer = rascunho.prompt;
                self.ag.images = rascunho.imagens;
                self.comp.arquivos = rascunho.arquivos;
            } else {
                self.composer.clear();
                self.ag.images.clear();
                self.comp.arquivos.clear();
            }
            self.comp.chave = chave;
            self.comp.faixa_aberta = false;
            self.comp.texto_antes = self.composer.clone();
            self.t3.focus_composer = true;
        } else if let Some(caminhos) = self.comp.fila.consumir(&chave) {
            self.incorporar_caminhos(caminhos.into_iter().map(PathBuf::from).collect());
        }
    }

    fn incorporar_caminhos(&mut self, caminhos: Vec<PathBuf>) {
        let mut itens = Vec::new();
        for caminho in caminhos {
            match anexos::candidato_de_caminho(&caminho) {
                Ok(item) => itens.push(item),
                Err(_) => self.comp.avisos.push(format!("“{}” não entrou. Pastas ficam de fora.", caminho.display())),
            }
        }
        if itens.is_empty() {
            return;
        }
        let mut existentes: Vec<String> = self.ag.images.clone();
        existentes.extend(self.comp.arquivos.iter().map(|a| a.caminho.clone()));
        let bytes: u64 = self.ag.images.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum::<u64>()
            + self.comp.arquivos.iter().filter(|a| a.classe == Classe::Imagem).map(|a| a.bytes).sum::<u64>();
        let ja = self.ag.images.len() + self.comp.arquivos.len();
        let resultado = anexos::aceitar(ja, bytes, &existentes, &itens);
        for anexo in resultado.aceitos {
            if anexo.classe == Classe::Imagem {
                if !self.ag.images.contains(&anexo.caminho) {
                    self.ag.images.push(anexo.caminho);
                }
            } else if !self.comp.arquivos.iter().any(|a| a.caminho == anexo.caminho) {
                self.comp.arquivos.push(anexo);
            }
        }
        if !resultado.avisos.is_empty() {
            self.comp.avisos = resultado.avisos;
        }
    }

    /// Arrastar em qualquer lugar da janela, ou Ctrl+V com o campo focado.
    fn recolher_anexos(&mut self, ui: &mut Ui, focado: bool) {
        if self.comp.consumiu {
            return;
        }
        // Com outra janela aberta, a soltura fica para o campo de lá.
        let cede = !focado && matches!(self.ag.overlay, Some(o) if o != super::agentico::Overlay::Anexo);
        let soltos = if cede {
            Vec::new()
        } else {
            ui.input_mut(|i| std::mem::take(&mut i.raw.dropped_files))
        };
        let mut caminhos: Vec<PathBuf> = soltos.into_iter().filter_map(|f| f.path).collect();
        let mut png = None;
        let quer_colar = pediu_colar(ui.ctx()) && focado;
        if quer_colar {
            // A área de transferência e o `is_file` dos caminhos colados rodam numa thread, com prazo curto: em caminho
            // de rede ou no Drive o pior caso é um colar de texto comum, não a janela congelada.
            let decidido = super::carga_bg::com_prazo(PRAZO_DO_COLAR, || {
                let area = anexos::ler_area();
                let lista: Vec<String> = area.caminhos.iter().map(|p| p.display().to_string()).collect();
                let html = (!area.html.is_empty()).then(|| anexos::conteudo_html_imagem(&area.html));
                let decisao = anexos::decidir_colar_com_html(&area.texto, &lista, area.imagem_png.is_some(), html, |p| std::path::Path::new(p).is_file());
                (decisao, area.imagem_png)
            });
            let (decisao, imagem_png) = decidido.unwrap_or((DecisaoColar::Texto, None));
            match decisao {
                DecisaoColar::Texto => {}
                // O texto segue para o campo (o colar do egui) e a imagem entra como anexo.
                DecisaoColar::TextoEImagem => png = imagem_png,
                DecisaoColar::Caminhos(itens) => {
                    ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Paste(_))));
                    caminhos.extend(itens.into_iter().map(PathBuf::from));
                }
                DecisaoColar::Imagem => {
                    ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Paste(_))));
                    png = imagem_png;
                }
            }
        }
        if let Some(bytes) = png {
            match anexos::gravar_png(&self.pasta_anexos(), &bytes) {
                Ok(path) => caminhos.push(path),
                Err(erro) => self.comp.avisos.push(format!("Não consegui guardar a imagem colada: {erro}")),
            }
        }
        if caminhos.is_empty() {
            return;
        }
        self.comp.consumiu = true;
        self.comp.avisos.clear();
        self.incorporar_caminhos(caminhos);
    }

    pub(in crate::desktop) fn compositor_faixa(&mut self, ui: &mut Ui) {
        let arrastando = ui.input(|i| !i.raw.hovered_files.is_empty());
        if arrastando {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
            ui.painter().rect_filled(rect, raio::LINHA, c_ink().gamma_multiply(0.06));
            ui.painter().rect_stroke(rect, raio::LINHA, Stroke::new(1.0_f32, c_ink().gamma_multiply(0.45)), egui::StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Solte para anexar", FontId::proportional(tipo::SECUNDARIO), c_ink());
            ui.add_space(4.0);
        }
        let mencoes = crate::t3::composer::mentions(&self.composer);
        if self.ag.images.is_empty() && self.comp.arquivos.is_empty() && self.comp.avisos.is_empty() && mencoes.is_empty() {
            return;
        }
        let mut ordem: Vec<(bool, usize)> = Vec::new();
        for i in 0..self.ag.images.len() {
            ordem.push((true, i));
        }
        for i in 0..self.comp.arquivos.len() {
            ordem.push((false, i));
        }
        let (visiveis, resto) = if self.comp.faixa_aberta {
            (ordem.len(), 0)
        } else {
            anexos::contagem_de_miniaturas(ordem.len())
        };
        let mut tira_img = None;
        let mut tira_arq = None;
        let mut tira_mencao = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(espaco::LINHA, espaco::LINHA);
            for (imagem, indice) in ordem.into_iter().take(visiveis) {
                if imagem {
                    let caminho = self.ag.images[indice].clone();
                    if self.ficha_imagem(ui, &caminho) {
                        tira_img = Some(indice);
                    }
                } else {
                    let anexo = self.comp.arquivos[indice].clone();
                    if self.ficha_arquivo(ui, &anexo) {
                        tira_arq = Some(indice);
                    }
                }
            }
            if resto > 0 {
                let (rect, resposta) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
                ui.painter().rect_filled(rect, raio::LINHA, c_ink().gamma_multiply(0.06));
                ui.painter().rect_stroke(rect, raio::LINHA, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, format!("+{resto}"), FontId::proportional(tipo::SECUNDARIO), c_ink());
                if super::labeled(resposta, &format!("+{resto}")).clicked() {
                    self.comp.faixa_aberta = true;
                }
            }
            for caminho in &mencoes {
                if self.ficha_mencao(ui, caminho) {
                    tira_mencao = Some(caminho.clone());
                }
            }
        });
        if let Some(i) = tira_img {
            let caminho = self.ag.images.remove(i);
            self.comp.miniaturas.remove(&caminho);
        }
        if let Some(i) = tira_arq {
            self.comp.arquivos.remove(i);
        }
        if self.ag.images.len() + self.comp.arquivos.len() <= anexos::MINIATURAS_VISIVEIS {
            self.comp.faixa_aberta = false;
        }
        if let Some(caminho) = tira_mencao {
            self.composer = crate::t3::composer::tirar_mencao(&self.composer, &caminho);
        }
        for aviso in &self.comp.avisos {
            ui.label(RichText::new(aviso).size(tipo::META).color(c_ink()));
        }
        if !self.ag.images.is_empty() || !self.comp.arquivos.is_empty() {
            ui.add_space(4.0);
        }
    }

    fn ficha_imagem(&mut self, ui: &mut Ui, caminho: &str) -> bool {
        let nome = std::path::Path::new(caminho).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "imagem".into());
        let (rect, resposta) = ui.allocate_exact_size(vec2(168.0, 56.0), Sense::click());
        let h = crate::motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), 0.12);
        ui.painter().rect_filled(rect, raio::LINHA, mix(mix(c_card(), c_ink(), 0.05), mix(c_card(), c_ink(), 0.09), h));
        ui.painter().rect_stroke(rect, raio::LINHA, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
        let foto = rect.shrink2(vec2(4.0, 4.0));
        let foto = Rect::from_min_size(foto.min, vec2(48.0, 48.0));
        if let Some(tex) = self.miniatura(ui, caminho) {
            ui.painter().image(tex.id(), foto, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            ui.painter().rect_filled(foto, raio::SELO, c_ink().gamma_multiply(0.06));
            icon(ui.painter(), Rect::from_center_size(foto.center(), Vec2::splat(16.0)), Icon::Eye, c_ink());
        }
        let galeria = ui.painter().layout(nome.clone(), font(tipo::SECUNDARIO, "dm-bold"), c_ink(), 78.0);
        ui.painter().galley(pos2(rect.left() + 58.0, rect.top() + 10.0), galeria, c_ink());
        ui.painter().text(pos2(rect.left() + 58.0, rect.bottom() - 18.0), egui::Align2::LEFT_TOP, "Imagem", FontId::proportional(tipo::META), c_muted());
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(12.0)), Icon::Close, c_muted());
        let clicou = resposta.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x > rect.right() - 28.0);
        copiar_imagem(ui, &resposta, std::path::Path::new(caminho));
        let resposta = super::labeled(resposta, &format!("Imagem anexada {nome}"));
        crate::desktop::dica_de_caminho(resposta, caminho);
        clicou
    }

    fn ficha_mencao(&self, ui: &mut Ui, caminho: &str) -> bool {
        let nome = &crate::contratos::navegacao_pastas::nfc(caminho.rsplit(['/', '\\']).next().unwrap_or(caminho)); // T3 #39610
        let (rect, resposta) = ui.allocate_exact_size(vec2(148.0, 28.0), Sense::click());
        ui.painter().rect_filled(rect, raio::SELO, c_ink().gamma_multiply(0.06));
        ui.painter().rect_stroke(rect, raio::SELO, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
        let galeria = ui.painter().layout(nome.to_owned(), font(tipo::META, "dm-bold"), c_ink(), 96.0);
        ui.painter().galley(pos2(rect.left() + 8.0, rect.center().y - galeria.size().y / 2.0), galeria, c_ink());
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 12.0, rect.center().y), Vec2::splat(10.0)), Icon::Close, c_muted());
        let clicou = resposta.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x > rect.right() - 24.0);
        let resposta = super::labeled(resposta, &format!("Menção {nome}"));
        crate::desktop::dica_de_caminho(resposta, caminho);
        clicou
    }

    /// Soltar arquivos numa conversa da barra: a fila espera essa conversa abrir.
    pub(in crate::desktop) fn compositor_enfileirar_soltura(&mut self, ui: &mut Ui, thread_id: &str) {
        if self.comp.consumiu {
            return;
        }
        let caminhos: Vec<String> = ui.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.as_ref().map(|p| p.display().to_string())).collect());
        if caminhos.is_empty() {
            return;
        }
        self.comp.fila.enfileirar(thread_id, caminhos);
        ui.input_mut(|i| i.raw.dropped_files.clear());
        self.comp.consumiu = true;
    }

    pub(in crate::desktop) fn compositor_limpar_fila(&mut self, thread_id: &str) {
        self.comp.fila.limpar_thread(thread_id);
    }

    fn ficha_arquivo(&self, ui: &mut Ui, anexo: &Anexo) -> bool {
        let (rect, resposta) = ui.allocate_exact_size(vec2(220.0, 44.0), Sense::click());
        let h = crate::motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), 0.12);
        ui.painter().rect_filled(rect, raio::LINHA, mix(mix(c_card(), c_ink(), 0.05), mix(c_card(), c_ink(), 0.09), h));
        ui.painter().rect_stroke(rect, raio::LINHA, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(14.0)), Icon::File, c_ink());
        let galeria = ui.painter().layout(anexo.nome.clone(), font(tipo::SECUNDARIO, "dm-bold"), c_ink(), 150.0);
        ui.painter().galley(pos2(rect.left() + 30.0, rect.top() + 6.0), galeria, c_ink());
        let tipo = format!("{} · {}", anexos::rotulo(&anexo.nome, &anexo.mime), anexos::formatar_tamanho(anexo.bytes));
        ui.painter().text(pos2(rect.left() + 30.0, rect.bottom() - 16.0), egui::Align2::LEFT_TOP, tipo, FontId::proportional(tipo::META), c_muted());
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(12.0)), Icon::Close, c_muted());
        let clicou = resposta.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x > rect.right() - 28.0);
        resposta.on_hover_text(&anexo.caminho);
        clicou
    }

    fn miniatura(&mut self, ui: &Ui, caminho: &str) -> Option<TextureHandle> {
        if let Some(tex) = self.comp.miniaturas.get(caminho) {
            return Some(tex.clone());
        }
        let bytes = std::fs::read(caminho).ok()?;
        let img = image::load_from_memory(&bytes).ok()?.thumbnail(96, 96).to_rgba8();
        let cor = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        let tex = ui.ctx().load_texture(format!("anexo-{caminho}"), cor, egui::TextureOptions::LINEAR);
        self.comp.miniaturas.insert(caminho.to_owned(), tex.clone());
        Some(tex)
    }

    /// O campo do compositor: colar, arrastar, listas, marcação e direção.
    pub(in crate::desktop) fn compositor_campo(&mut self, ui: &mut Ui, dica: &str) -> egui::Response {
        self.sincronizar_rascunho();
        let id = Id::new(super::agentico::COMPOSER_ID);
        let focado = ui.memory(|m| m.has_focus(id));
        self.recolher_anexos(ui, focado);
        // ENCAIXE paridade-b (T3 #40253): com o campo congelado pelo ditado, Tab/Shift+Tab não mexem no texto.
        let focado_editavel = focado && !self.ditado_congela_editor();
        // ENCAIXE paridade-b (T3 #28047/#39488): a sugestão do próximo pedido vira a dica; Tab a usa, Esc a dispensa.
        let sugestao = self.sugestao_oferecida();
        let dica = sugestao.as_deref().unwrap_or(dica);
        if focado_editavel { self.sugestao_teclas(ui, sugestao.as_deref()); }
        if focado_editavel && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
            let cursor = self.cursor_do_campo(ui.ctx(), id);
            if let Some(edicao) = editor_rico::recuar_lista(&self.composer, editor_rico::bytes_no_caractere(&self.composer, cursor), !ui.input(|i| i.modifiers.shift)) {
                self.composer = editor_rico::aplicar(&self.composer, &edicao);
            }
        }
        if focado_editavel && ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab)) {
            let cursor = self.cursor_do_campo(ui.ctx(), id);
            if let Some(edicao) = editor_rico::recuar_lista(&self.composer, editor_rico::bytes_no_caractere(&self.composer, cursor), false) {
                self.composer = editor_rico::aplicar(&self.composer, &edicao);
            }
        }
        let rtl = editor_rico::direcao_do_texto(&self.composer) == Some(Direcao::Rtl);
        let linhas = self.linhas_do_campo(ui, dica, sugestao.is_some()); // ENCAIXE paridade-b (T3 #40654)
        let congelado = self.ditado_congela_editor(); // ENCAIXE o-voz-ui: o ditado congela o campo (T3 freezesEditor).
        let mut campo = egui::TextEdit::multiline(&mut self.composer)
            .interactive(!congelado)
            .id(id)
            .frame(false)
            // v0.2.2: o campo do vídeo: texto um pouco maior e placeholder mais apagado (`#6e6e6e`).
            .hint_text(RichText::new(dica).color(super::t3::c_placeholder()))
            .desired_rows(linhas)
            .desired_width(f32::INFINITY)
            .font(FontId::proportional(TEXTO_DO_CAMPO))
            .return_key(egui::KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
        if rtl {
            campo = campo.horizontal_align(egui::Align::Max);
        }
        let resposta = ui.add(campo);
        if let Some(s) = &sugestao { self.sugestao_botao(ui, &resposta, dica, s); } // ENCAIXE paridade-b (T3 #39488/#40841)
        self.atalhos_de_marcacao(ui, id, &resposta);
        if self.comp.texto_antes != self.composer {
            let antes = std::mem::take(&mut self.comp.texto_antes);
            if let Some(trecho) = crate::t3::rascunho::insertion(&antes, &self.composer)
                && &self.composer[trecho.start..trecho.end] == "\n"
                && let Some(edicao) = editor_rico::continuar_lista(&antes, trecho.start)
            {
                self.composer = editor_rico::aplicar(&antes, &edicao);
            }
            self.comp.texto_antes.clone_from(&self.composer);
        }
        if let Some(lingua) = editor_rico::linguagem_do_bloco(&self.composer) {
            ui.label(RichText::new(format!("Bloco de código · {lingua}")).size(tipo::META).color(c_muted()));
        }
        // O que mudou é copiado; o que ficou igual não é (sem alocar o texto inteiro a cada quadro).
        if self.comp.ultimo_prompt != self.composer {
            self.comp.ultimo_prompt.clone_from(&self.composer);
        }
        if self.comp.ultimas_imagens != self.ag.images {
            self.comp.ultimas_imagens.clone_from(&self.ag.images);
        }
        if self.comp.ultimos_arquivos != self.comp.arquivos {
            self.comp.ultimos_arquivos.clone_from(&self.comp.arquivos);
        }
        let chave = self.comp.chave.clone();
        let (prompt, imagens, arquivos) = (std::mem::take(&mut self.comp.ultimo_prompt), std::mem::take(&mut self.comp.ultimas_imagens), std::mem::take(&mut self.comp.ultimos_arquivos));
        self.guardar_rascunho(&chave, &prompt, &imagens, &arquivos);
        (self.comp.ultimo_prompt, self.comp.ultimas_imagens, self.comp.ultimos_arquivos) = (prompt, imagens, arquivos);
        self.soltar_gravacao(ui.ctx());
        resposta
    }

    fn cursor_do_campo(&self, ctx: &egui::Context, id: Id) -> usize {
        egui::TextEdit::load_state(ctx, id).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index).unwrap_or_else(|| self.composer.chars().count())
    }

    fn atalhos_de_marcacao(&mut self, ui: &mut Ui, id: Id, resposta: &egui::Response) {
        if !resposta.has_focus() {
            return;
        }
        let (negrito, italico, codigo, bloco) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::B),
                i.consume_key(Modifiers::COMMAND, Key::I),
                i.consume_key(Modifiers::COMMAND, Key::E),
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::C),
            )
        });
        if !(negrito || italico || codigo || bloco) {
            return;
        }
        let cursor = egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range());
        let (inicio, fim) = cursor.map(|r| (r.primary.index.min(r.secondary.index), r.primary.index.max(r.secondary.index))).unwrap_or((0, 0));
        if bloco {
            let (texto, _) = editor_rico::bloco_de_codigo(&self.composer, inicio, fim, "");
            self.composer = texto;
        } else {
            let marca = if negrito { "**" } else if italico { "*" } else { "`" };
            let (texto, _, _) = editor_rico::envolver(&self.composer, inicio, fim, marca);
            self.composer = texto;
        }
        resposta.request_focus();
    }

    pub(in crate::desktop) fn compositor_menu_habilidade(&mut self, ui: &mut Ui, resposta: &egui::Response) {
        if !resposta.has_focus() {
            return;
        }
        let cursor = self.cursor_do_campo(ui.ctx(), resposta.id);
        let Some(gatilho) = editor_rico::gatilho_no_cursor(&self.composer, cursor) else { return };
        if gatilho.tipo != Gatilho::Habilidade && gatilho.tipo != Gatilho::PullRequest {
            return;
        }
        let itens = if gatilho.tipo == Gatilho::Habilidade {
            self.listar_habilidades(ui.ctx())
                .into_iter()
                .filter(|nome| gatilho.consulta.is_empty() || nome.to_lowercase().contains(&gatilho.consulta.to_lowercase()))
                .take(8)
                .map(|nome| (nome.clone(), format!("${nome} ")))
                .collect::<Vec<_>>()
        } else if gatilho.consulta.is_empty() {
            vec![("#".into(), "#".into())]
        } else {
            vec![(format!("#{}", gatilho.consulta), format!("#{} ", gatilho.consulta))]
        };
        if itens.is_empty() {
            return;
        }
        let mut escolhido = None;
        egui::Area::new(Id::new("t3-menu-habilidade")).order(egui::Order::Foreground).fixed_pos(resposta.rect.left_top()).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(8.0, 6.0)).show(ui, |ui| {
                ui.set_width(280.0_f32);
                ui.label(RichText::new(if gatilho.tipo == Gatilho::Habilidade { "Habilidades" } else { "Pull request" }).size(tipo::META).color(c_muted()));
                for (rotulo, inserir) in &itens {
                    if ui.button(RichText::new(rotulo).size(tipo::SECUNDARIO).color(c_ink())).clicked() {
                        escolhido = Some(inserir.clone());
                    }
                }
            });
        });
        if let Some(inserir) = escolhido {
            let chars: Vec<char> = self.composer.chars().collect();
            let antes: String = chars[..gatilho.inicio.min(chars.len())].iter().collect();
            let depois: String = chars[gatilho.fim.min(chars.len())..].iter().collect();
            self.composer = format!("{antes}{inserir}{depois}");
            self.t3.focus_composer = true;
        }
    }

    /// As habilidades da pasta de trabalho. A leitura (a pasta pode estar no Drive) roda fora da janela: a lista
    /// fica vazia até ela chegar.
    pub(in crate::desktop) fn listar_habilidades(&mut self, ctx: &egui::Context) -> Vec<String> {
        let pasta = self.work_cwd();
        if self.comp.habilidades_pasta != pasta {
            self.comp.habilidades_pasta = pasta.clone();
            self.comp.habilidades.clear();
            self.background(ctx, move || (ler_habilidades(&pasta), pasta), |d, (nomes, pasta)| {
                if d.comp.habilidades_pasta == pasta {
                    d.comp.habilidades = nomes;
                }
            });
        }
        self.comp.habilidades.clone()
    }

    /// Arrastar e Ctrl+V num campo que não é o compositor do chat (automação, esteira).
    pub(in crate::desktop) fn compositor_no_texto(&mut self, ui: &mut Ui, texto: &mut String, id: Id) {
        let focado = ui.memory(|m| m.has_focus(id));
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            ui.label(RichText::new("Solte para anexar ao texto").size(tipo::META).color(c_muted()));
        }
        for aviso in &self.comp.avisos {
            ui.label(RichText::new(aviso).size(tipo::META).color(c_ink()));
        }
        if self.comp.consumiu {
            return;
        }
        let soltos = ui.input(|i| i.raw.dropped_files.clone());
        let mut caminhos: Vec<PathBuf> = Vec::new();
        caminhos.extend(soltos.into_iter().filter_map(|f| f.path));
        if pediu_colar(ui.ctx()) && focado {
            let decidido = super::carga_bg::com_prazo(PRAZO_DO_COLAR, || {
                let area = anexos::ler_area();
                let lista: Vec<String> = area.caminhos.iter().map(|p| p.display().to_string()).collect();
                let decisao = anexos::decidir_colar(&area.texto, &lista, area.imagem_png.is_some(), |p| std::path::Path::new(p).is_file());
                (decisao, area.imagem_png)
            });
            let (decisao, imagem_png) = decidido.unwrap_or((DecisaoColar::Texto, None));
            match decisao {
                DecisaoColar::Texto | DecisaoColar::TextoEImagem => {}
                DecisaoColar::Caminhos(itens) => {
                    ui.input_mut(|i| {
                        i.events.retain(|e| !matches!(e, egui::Event::Paste(_)));
                        i.raw.dropped_files.clear();
                    });
                    caminhos.extend(itens.into_iter().map(PathBuf::from));
                }
                DecisaoColar::Imagem => {
                    ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Paste(_))));
                    if let Some(bytes) = imagem_png
                        && let Ok(path) = anexos::gravar_png(&self.pasta_anexos(), &bytes)
                    {
                        caminhos.push(path);
                    }
                }
            }
        }
        if caminhos.is_empty() {
            return;
        }
        ui.input_mut(|i| i.raw.dropped_files.clear());
        self.comp.consumiu = true;
        let mut itens = Vec::new();
        for caminho in &caminhos {
            if let Ok(item) = anexos::candidato_de_caminho(caminho) {
                itens.push(item);
            }
        }
        let resultado = anexos::aceitar(0, 0, &[], &itens);
        for anexo in resultado.aceitos {
            let linha = anexos::linha_no_campo(&anexo);
            if !texto.contains(&linha) {
                if !texto.is_empty() && !texto.ends_with('\n') {
                    texto.push('\n');
                }
                texto.push_str(&linha);
                texto.push('\n');
            }
        }
        if !resultado.avisos.is_empty() {
            self.comp.avisos = resultado.avisos;
        }
    }
}

/// Nomes das pastas com `SKILL.md` nas raízes de habilidades da pasta de trabalho e do usuário.
fn ler_habilidades(pasta: &str) -> Vec<String> {
    let mut nomes = Vec::new();
    let mut raizes = vec![
        PathBuf::from(pasta).join(".agents").join("skills"),
        PathBuf::from(pasta).join(".claude").join("skills"),
        PathBuf::from(pasta).join("skills"),
    ];
    if let Some(home) = std::env::var_os("USERPROFILE") {
        raizes.push(PathBuf::from(home).join(".agents").join("skills"));
    }
    for raiz in raizes {
        let Ok(lidos) = std::fs::read_dir(&raiz) else { continue };
        for entrada in lidos.flatten() {
            let caminho = entrada.path();
            if caminho.is_dir()
                && (caminho.join("SKILL.md").is_file() || caminho.join("skill.md").is_file())
                && let Some(nome) = caminho.file_name().map(|n| n.to_string_lossy().into_owned())
                && !nomes.contains(&nome)
            {
                nomes.push(nome);
            }
        }
    }
    nomes.sort();
    nomes
}
