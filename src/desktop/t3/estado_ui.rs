//! Banners e o fim da timeline: Stop sem resposta, branch, limite de uso, pergunta, minimapa, visita, anúncio e rewind.
//!
//! A lógica fica em `t3::estado_conversa`. Aqui só o desenho e o que a janela precisa guardar.

use super::*;
use crate::t3::estado_conversa as logica;
use crate::t3::timeline::{self, StatusInput};
use crate::threads::Role;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(in crate::desktop) struct Estado {
    parada_em: HashMap<String, Instant>,
    forcando: HashMap<String, Instant>,
    ramo: HashMap<String, String>,
    ramo_dispensado: HashSet<String>,
    restaurando: HashSet<String>,
    recuperacao: HashMap<String, logica::Recuperacao>,
    /// Conversa cuja marca de visita já foi fixada nesta abertura.
    visita_de: Option<String>,
    marcas: HashMap<String, u64>,
    anuncios: HashMap<String, logica::MemoriaAnuncio>,
    anuncio: HashMap<String, String>,
    dobras_abertas: HashSet<String>,
    pub(super) voltar: Option<(String, usize)>,
    pub(super) pular: Option<usize>,
    /// O pedido em foco (conversa, mensagem): `pular` é consumido pela rolagem no mesmo quadro, então "Turno anterior",
    /// "Próximo turno" e Alt+↑/↓ partem deste.
    turno_em_foco: Option<(String, usize)>,
    pub(super) ir_ao_fim: bool,
    /// Quadro atual da timeline, para a dobra e a marca não serem recalculadas a cada mensagem.
    quadro: Option<Quadro>,
}

struct Quadro {
    id: String,
    dobra: Option<logica::DobraTurnos>,
    aberta: bool,
    nova: Option<usize>,
}

impl Estado {
    /// Vai para o pedido `mensagem` da conversa `id`: a rolagem pula até ele e a navegação por turnos parte dele.
    pub(in crate::desktop) fn ir_ao_turno(&mut self, id: &str, mensagem: usize) {
        self.pular = Some(mensagem);
        self.turno_em_foco = Some((id.to_owned(), mensagem));
    }

    /// O pedido em foco desta conversa (o último escolhido; um salto pendente vale mais).
    pub(in crate::desktop) fn turno_atual(&self, id: &str) -> Option<usize> {
        self.pular.or_else(|| self.turno_em_foco.as_ref().filter(|(c, _)| c == id).map(|(_, m)| *m))
    }

    pub(in crate::desktop) fn anotar_parada(&mut self, id: &str) {
        self.parada_em.entry(id.to_owned()).or_insert_with(Instant::now);
    }

    /// A pessoa pediu para parar esta conversa (ENCAIXE paridade-b: T3 #40585, anúncio de fundo em silêncio).
    pub(in crate::desktop) fn parada_pedida(&self, id: &str) -> bool {
        self.parada_em.contains_key(id)
    }

    pub(in crate::desktop) fn gravar_ramo_do_turno(&mut self, id: &str, branch: String) {
        self.ramo.insert(id.to_owned(), branch);
        let prefixo = format!("{id}|");
        self.ramo_dispensado.retain(|chave| !chave.starts_with(&prefixo));
    }

    /// Na hora em que a conversa abre, guarda a visita anterior (o `seen` de antes de atualizar).
    pub(in crate::desktop) fn fixar_marca(&mut self, id: Option<&str>, visto_ms: Option<u64>) {
        let Some(id) = id else { return };
        if self.visita_de.as_deref() == Some(id) {
            return;
        }
        if let Some(ms) = visto_ms {
            self.marcas.insert(id.to_owned(), ms);
        }
        self.visita_de = Some(id.to_owned());
    }
}

impl Desktop {
    /// Grava a branch em que este turno saiu, para o banner "Branch mudou" comparar com a pasta.
    pub(in crate::desktop) fn gravar_ramo_se_houver(&mut self, index: usize) {
        let cwd = self.threads[index].cwd.clone();
        let id = self.threads[index].id.clone();
        if let Some(branch) = self.t3.git.get(&cwd).and_then(|g| g.as_ref()).and_then(|g| g.branch.clone()) {
            self.t3.estado.gravar_ramo_do_turno(&id, branch);
        }
    }

    pub(in crate::desktop) fn estado_banners(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let ctx = ui.ctx().clone();
        self.retomar_limite_se_venceu(&ctx, index);
        if let Some(linha) = self.linha_de_parada(&id, self.runs.contains_key(&id)) {
            let mut forcar = false;
            faixa(ui, |ui| {
                ui.label(bold(linha.titulo, tipo::CORPO, c_ink()));
                if let Some(detalhe) = linha.detalhe {
                    ui.label(RichText::new(detalhe).size(tipo::SECUNDARIO).color(c_muted()));
                }
                if let Some(acao) = linha.acao && small_btn(ui, acao).clicked() && !linha.ocupada {
                    forcar = true;
                }
            });
            if forcar {
                self.forcar_parada(index);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(400));
        }
        self.banner_de_branch(ui, index);
        self.banner_de_limite(ui, index);
        if let Some(linha) = self.linha_de_pergunta(index) {
            let mut abrir = false;
            faixa(ui, |ui| {
                ui.label(bold(linha.titulo, tipo::CORPO, c_ink()));
                if small_btn(ui, linha.acao).clicked() {
                    abrir = true;
                }
            });
            if abrir {
                self.t3.estado.ir_ao_fim = true;
            }
        }
        self.dialogo_de_voltar(&ctx);
    }

    /// Prepara dobra, marca de visita e atalhos de turno. Uma chamada por quadro, antes das mensagens.
    pub(in crate::desktop) fn estado_preparar_timeline(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        // Papéis e carimbos de cada mensagem só mudam quando entra ou sai mensagem: ficam guardados por (conversa,
        // quantidade) em vez de realocar listas e reanalisar datas de todas as mensagens a cada quadro.
        let chave_papeis = Id::new(("t3-papeis-e-carimbos", &id));
        let quantas = self.threads[index].messages.len();
        let dados = match ui.ctx().data(|d| d.get_temp::<(usize, Arc<(Vec<Role>, Vec<u64>)>)>(chave_papeis)) {
            Some((n, dados)) if n == quantas => dados,
            _ => {
                let dados = Arc::new((self.threads[index].messages.iter().map(|m| m.role).collect::<Vec<Role>>(), self.threads[index].messages.iter().map(|m| stamp_ms(&m.at)).collect::<Vec<u64>>()));
                ui.ctx().data_mut(|d| d.insert_temp(chave_papeis, (quantas, dados.clone())));
                dados
            }
        };
        let (papeis, carimbos) = (&dados.0, &dados.1);
        let dobra = logica::dobra_de_turnos(papeis, logica::TURNOS_ABERTOS);
        let aberta = self.t3.estado.dobras_abertas.contains(&id);
        let nova = logica::primeira_nova(&carimbos, self.t3.estado.marcas.get(&id).copied());
        if let Some(pular) = self.t3.estado.pular
            && dobra.as_ref().is_some_and(|d| !aberta && pular < d.ate)
        {
            self.t3.estado.dobras_abertas.insert(id.clone());
        }
        let aberta = self.t3.estado.dobras_abertas.contains(&id);
        self.t3.estado.quadro = Some(Quadro { id: id.clone(), dobra, aberta, nova });
        self.estado_atalhos_de_turno(ui, index);
        self.atualizar_anuncio(index);
    }

    /// `true` quando a mensagem fica atrás da dobra. Desenha a linha da dobra e a marca de visita.
    pub(in crate::desktop) fn estado_antes_da_mensagem(&mut self, ui: &mut Ui, at: usize) -> bool {
        let Some(quadro) = self.t3.estado.quadro.as_ref() else { return false };
        let escondida = quadro.dobra.as_ref().is_some_and(|d| !quadro.aberta && at < d.ate);
        let desenhar_dobra = quadro.dobra.is_some() && at == 0;
        let nova = quadro.nova;
        let aberta = quadro.aberta;
        let ate = quadro.dobra.as_ref().map(|d| d.ate);
        let rotulo = quadro.dobra.as_ref().map(|d| d.rotulo.clone());
        let id = quadro.id.clone();
        if desenhar_dobra {
            if nova.is_some_and(|n| ate.is_some_and(|ate| n < ate) && !aberta) {
                marca_visita(ui);
            }
            let mut alternar = false;
            ui.horizontal(|ui| {
                let nome = if aberta { "Recolher turnos antigos" } else { rotulo.as_deref().unwrap_or("Turnos antigos") };
                if ghost_button(ui, if aberta { Icon::ChevronDown } else { Icon::ChevronRight }, nome).clicked() {
                    alternar = true;
                }
            });
            if alternar {
                if aberta { self.t3.estado.dobras_abertas.remove(&id); } else { self.t3.estado.dobras_abertas.insert(id); }
                if let Some(quadro) = self.t3.estado.quadro.as_mut() {
                    quadro.aberta = !aberta;
                }
            }
        }
        if !escondida && nova == Some(at) {
            marca_visita(ui);
        }
        escondida && self.t3.estado.quadro.as_ref().is_some_and(|q| !q.aberta)
    }

    pub(in crate::desktop) fn estado_fim_da_timeline(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        ui.add_space(espaco::XS);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            let rotulo = logica::rotulo_na_timeline(self.estado_da_thread(index));
            ui.label(RichText::new(rotulo).size(tipo::META).color(c_muted()));
        });
        if let Some(linha) = self.linha_de_parada(&id, self.runs.contains_key(&id)) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(linha.titulo).size(tipo::SECUNDARIO).color(c_ink()));
                if let Some(acao) = linha.acao && !linha.ocupada && small_btn(ui, acao).clicked() {
                    self.forcar_parada(index);
                }
            });
        }
        if let Some(linha) = self.linha_de_pergunta(index) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(linha.titulo).size(tipo::SECUNDARIO).color(c_ink()));
                if small_btn(ui, linha.acao).clicked() {
                    self.t3.estado.ir_ao_fim = true;
                }
            });
        }
        if let Some(texto) = self.t3.estado.anuncio.get(&id) {
            ui.label(RichText::new(format!("Anúncio: {texto}")).size(tipo::META).color(c_muted()));
        }
        self.t3.estado.quadro = None;
    }

    pub(in crate::desktop) fn estado_minimapa(&mut self, ui: &mut Ui, index: usize, rect: Rect) {
        let msgs: Vec<(Role, String)> = self.threads[index].messages.iter().map(|m| (m.role, m.text.clone())).collect();
        let refs: Vec<(Role, &str)> = msgs.iter().map(|(r, t)| (*r, t.as_str())).collect();
        let pontos = logica::minimapa(&refs);
        if !logica::minimapa_visivel(pontos.len()) {
            return;
        }
        let id = self.threads[index].id.clone();
        let atual = self.t3.estado.turno_atual(&id).and_then(|msg| pontos.iter().position(|p| p.mensagem == msg));
        let mut escolher: Option<usize> = None;
        egui::Area::new(Id::new(("minimapa", &id))).order(egui::Order::Foreground).fixed_pos(pos2(rect.right() - 20.0, rect.top() + 12.0)).show(ui.ctx(), |ui| {
            ui.set_width(16.0);
            let (trilho, resposta) = ui.allocate_exact_size(vec2(16.0, (rect.height() - 48.0).clamp(80.0, 280.0)), Sense::click_and_drag());
            let n = pontos.len();
            for (i, _) in pontos.iter().enumerate() {
                let t = if n <= 1 { 0.5 } else { i as f32 / (n as f32 - 1.0) };
                let y = trilho.top() + t * trilho.height();
                let cor = if atual == Some(i) { c_ink() } else { c_muted().gamma_multiply(0.7) };
                ui.painter().circle_filled(pos2(trilho.center().x, y), if atual == Some(i) { 3.5 } else { 2.5 }, cor);
            }
            if let Some(pos) = resposta.hover_pos().or(resposta.interact_pointer_pos())
                && let Some(i) = logica::indice_pelo_ponteiro(n, trilho.top(), trilho.height(), pos.y)
            {
                resposta.clone().on_hover_text(if pontos[i].pedido.is_empty() { "Pedido".into() } else { pontos[i].pedido.clone() });
                if resposta.clicked() || resposta.dragged() {
                    escolher = Some(pontos[i].mensagem);
                }
            }
        });
        egui::Area::new(Id::new(("minimapa-turnos", &id))).order(egui::Order::Foreground).fixed_pos(pos2(rect.left() + 8.0, rect.bottom() - 8.0)).pivot(Align2::LEFT_BOTTOM).show(ui.ctx(), |ui| {
            Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::XS, espaco::XXS)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ghost_button(ui, Icon::ArrowUp, "Turno anterior").clicked()
                        && let Some(i) = logica::turno_adjacente(atual, pontos.len(), false)
                    {
                        escolher = Some(pontos[i].mensagem);
                    }
                    if ghost_button(ui, Icon::ChevronDown, "Próximo turno").clicked() {
                        let i = if atual.is_none() { (!pontos.is_empty()).then_some(0) } else { logica::turno_adjacente(atual, pontos.len(), true) };
                        if let Some(i) = i {
                            escolher = Some(pontos[i].mensagem);
                        }
                    }
                });
            });
        });
        if let Some(mensagem) = escolher {
            self.t3.estado.ir_ao_turno(&id, mensagem);
            ui.ctx().request_repaint();
        }
    }

    fn estado_atalhos_de_turno(&mut self, ui: &mut Ui, index: usize) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        let (cima, baixo) = ui.input(|i| {
            let alt = i.modifiers.alt && !i.modifiers.command && !i.modifiers.ctrl;
            (alt && i.key_pressed(egui::Key::ArrowUp), alt && i.key_pressed(egui::Key::ArrowDown))
        });
        if !cima && !baixo {
            return;
        }
        let pedidos: Vec<usize> = self.threads[index].messages.iter().enumerate().filter(|(_, m)| m.role == Role::User).map(|(i, _)| i).collect();
        let atual = self.t3.estado.turno_atual(&self.threads[index].id).and_then(|msg| pedidos.iter().position(|p| *p == msg));
        if let Some(i) = logica::turno_adjacente(atual, pedidos.len(), baixo && !cima) {
            let id = self.threads[index].id.clone();
            self.t3.estado.ir_ao_turno(&id, pedidos[i]);
        }
    }

    fn linha_de_parada(&mut self, id: &str, tem_run: bool) -> Option<logica::LinhaParada> {
        let forcando = self.t3.estado.forcando.get(id).is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        if !forcando {
            self.t3.estado.forcando.remove(id);
        }
        if !tem_run && !forcando {
            self.t3.estado.parada_em.remove(id);
            return None;
        }
        let decorrido = self.t3.estado.parada_em.get(id).map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
        Some(logica::linha_parada(decorrido, forcando, true))
    }

    fn forcar_parada(&mut self, index: usize) {
        let id = self.threads[index].id.clone();
        self.t3.estado.forcando.insert(id.clone(), Instant::now());
        if let Some(session) = self.runs.get(&id).and_then(|run| run.session.as_ref()) {
            session.cancel();
        }
        self.runs.remove(&id);
        if let Some(message) = self.threads[index].messages.last_mut().filter(|m| m.ok.is_none()) {
            message.ok = Some(false);
            if !message.text.is_empty() {
                message.text.push_str("\n\n");
            }
            message.text.push_str("Parada forçada.");
        }
        self.t3.estado.parada_em.remove(&id);
        self.save_threads();
    }

    fn banner_de_branch(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let cwd = self.threads[index].cwd.clone();
        let atual = self.t3.git.get(&cwd).and_then(|g| g.as_ref()).and_then(|g| g.branch.clone());
        if self.t3.estado.ramo.get(&id).is_none()
            && let Some(branch) = atual.clone()
        {
            self.t3.estado.ramo.insert(id.clone(), branch);
        }
        let gravada = self.t3.estado.ramo.get(&id).cloned();
        let chave = gravada.as_ref().zip(atual.as_ref()).map(|(g, a)| logica::chave_branch(&id, g, a));
        let dispensada = chave.as_ref().is_some_and(|c| self.t3.estado.ramo_dispensado.contains(c));
        let restaurando = self.t3.estado.restaurando.contains(&id);
        let Some(banner) = logica::banner_branch(gravada.as_deref(), atual.as_deref(), dispensada, restaurando) else { return };
        let mut restaurar = false;
        let mut dispensar = false;
        faixa(ui, |ui| {
            ui.label(bold(banner.titulo.as_str(), tipo::CORPO, c_ink()));
            ui.label(RichText::new(&banner.dica).size(tipo::SECUNDARIO).color(c_muted()));
            if small_btn(ui, banner.acao).clicked() && !restaurando {
                restaurar = true;
            }
            if ghost_button(ui, Icon::Close, "Dispensar").clicked() {
                dispensar = true;
            }
        });
        if dispensar && let Some(chave) = chave {
            self.t3.estado.ramo_dispensado.insert(chave);
        }
        if restaurar && let Some(branch) = gravada {
            self.restaurar_branch(ui.ctx(), index, branch);
        }
    }

    fn restaurar_branch(&mut self, ctx: &egui::Context, index: usize, branch: String) {
        let id = self.threads[index].id.clone();
        let cwd = self.threads[index].cwd.clone();
        if cwd.is_empty() {
            self.notice("Esta conversa não tem pasta para restaurar a branch.", true);
            return;
        }
        if self.t3.git.get(&cwd).and_then(|g| g.as_ref()).is_some_and(|g| g.dirty_files > 0) {
            self.notice("A pasta tem alterações. Guarde ou descarte antes de restaurar a branch.", true);
            return;
        }
        self.t3.estado.restaurando.insert(id.clone());
        let aviso = id.clone();
        let pedido = branch.clone();
        self.background(ctx, move || {
            let mut comando = std::process::Command::new("git");
            comando.args(["checkout", &pedido]).current_dir(&cwd).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
            crate::local::hidden(&mut comando).output()
        }, move |d, result| {
            d.t3.estado.restaurando.remove(&aviso);
            match result {
                Ok(saida) if saida.status.success() => {
                    d.t3.estado.gravar_ramo_do_turno(&aviso, branch);
                    d.notice("Branch restaurada.", false);
                }
                Ok(saida) => {
                    let erro = String::from_utf8_lossy(&saida.stderr);
                    d.notice(format!("Não restaurei a branch: {}", erro.trim()), true);
                }
                Err(erro) => d.notice(format!("Não restaurei a branch: {erro}"), true),
            }
        });
    }

    fn banner_de_limite(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let Some(erro) = erro_de_limite(&self.threads[index]) else {
            self.t3.estado.recuperacao.remove(&id);
            return;
        };
        let agora = stamp_ms(&crate::local::now_stamp());
        let parado = self.threads[index].messages.last().map(|m| stamp_ms(&m.at)).unwrap_or(0);
        let reset = self.reset_do_limite(index, &erro, agora);
        let pendente = self.linha_de_pergunta(index).is_some();
        let rec = self.t3.estado.recuperacao.get(&id).cloned();
        let Some(banner) = logica::banner_limite(true, reset, parado, agora, pendente, rec.as_ref(), false) else { return };
        super::super::relogio::no_prazo(ui.ctx(), reset.map(|r| r as i64), agora as i64); // ENCAIXE paridade-c: useDeadline (o texto vira na hora do reinício)
        let mut acao = None;
        faixa(ui, |ui| {
            ui.label(bold(banner.titulo, tipo::CORPO, c_ink()));
            ui.label(RichText::new(&banner.descricao).size(tipo::SECUNDARIO).color(c_muted()));
            if let Some(rotulo) = banner.retomar && small_btn(ui, rotulo).clicked() {
                acao = Some(logica::AcaoLimite::AlternarRetomada);
            }
            if let Some(rotulo) = banner.soneca && small_btn(ui, rotulo).clicked() {
                acao = Some(logica::AcaoLimite::AlternarSoneca);
            }
        });
        if let Some(acao) = acao && let Some(reset_ms) = reset {
            let rec = self.t3.estado.recuperacao.entry(id).or_insert(logica::Recuperacao { turno: "limite".into(), reset_ms, auto: false, soneca: false });
            rec.reset_ms = reset_ms;
            if let Err(erro) = logica::aplicar_limite(rec, acao, agora) {
                self.notice(erro, true);
            }
        }
    }

    fn retomar_limite_se_venceu(&mut self, ctx: &egui::Context, index: usize) {
        let id = self.threads[index].id.clone();
        let agora = stamp_ms(&crate::local::now_stamp());
        let ocupada = self.runs.contains_key(&id) || !self.composer.trim().is_empty();
        if !logica::deve_retomar(self.t3.estado.recuperacao.get(&id), agora, ocupada) {
            return;
        }
        if let Some(rec) = self.t3.estado.recuperacao.get_mut(&id) {
            rec.auto = false;
        }
        self.composer = "Continuar de onde o limite parou.".into();
        self.send(ctx);
    }

    fn reset_do_limite(&self, index: usize, erro: &str, agora: u64) -> Option<u64> {
        let conta = {
            let thread = &self.threads[index];
            let nome = if thread.account.is_empty() { self.ag.account.as_str() } else { thread.account.as_str() };
            format!("claude:{nome}")
        };
        let do_texto = logica::reset_no_texto(erro, agora);
        let da_conta = self.ag.reset_de_uso_ms(&conta).map(|epoch| {
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            agora.saturating_add(epoch.saturating_sub(unix as i64).max(0) as u64 * 1000)
        });
        da_conta.or(do_texto)
    }

    fn linha_de_pergunta(&self, index: usize) -> Option<logica::LinhaPergunta> {
        let id = &self.threads[index].id;
        let aprovacao = self.runs.get(id).and_then(|run| run.session.as_ref()).is_some_and(|s| s.approval().is_some());
        let pergunta = self.threads[index].messages.last().is_some_and(|m| m.role == Role::Agent && m.ok.is_some() && !m.questions.is_empty()) && !self.runs.contains_key(id);
        logica::linha_pergunta(aprovacao, pergunta)
    }

    fn estado_da_thread(&self, index: usize) -> timeline::ThreadStatus {
        let thread = &self.threads[index];
        let running = self.runs.contains_key(&thread.id) || thread.running();
        let needs = self.linha_de_pergunta(index).is_some();
        let last = thread.messages.iter().rev().find(|m| m.role == Role::Agent);
        timeline::thread_status(&StatusInput {
            running,
            needs_input: needs,
            last_ok: last.and_then(|m| m.ok),
            last_error: last.map(|m| m.text.clone()),
            completed_ms: last.map(|m| stamp_ms(&m.at)).filter(|ms| *ms > 0),
            visited_ms: self.t3.estado.marcas.get(&thread.id).copied(),
        })
    }

    fn atualizar_anuncio(&mut self, index: usize) {
        let id = self.threads[index].id.clone();
        let foto = self.foto_da_thread(index);
        let (memoria, texto) = logica::proximo_anuncio(self.t3.estado.anuncios.get(&id), &foto);
        self.t3.estado.anuncios.insert(id.clone(), memoria);
        if let Some(texto) = texto {
            self.t3.estado.anuncio.insert(id, texto.to_owned());
        }
    }

    fn foto_da_thread(&self, index: usize) -> logica::Foto {
        let thread = &self.threads[index];
        let aprovacao = self.runs.get(&thread.id).and_then(|run| run.session.as_ref()).and_then(|s| s.approval());
        let pergunta = thread.messages.last().filter(|m| m.role == Role::Agent && !m.questions.is_empty());
        let running = self.runs.contains_key(&thread.id) || thread.running();
        let atividade = if aprovacao.is_some() {
            logica::Atividade::Aprovacao
        } else if pergunta.is_some() && !running {
            logica::Atividade::Entrada
        } else if running {
            logica::Atividade::Trabalhando
        } else {
            logica::Atividade::Ociosa
        };
        let last = thread.messages.iter().rev().find(|m| m.role == Role::Agent);
        let estado = if running && aprovacao.is_some() {
            Some(logica::EstadoTurno::Esperando)
        } else if running {
            Some(logica::EstadoTurno::Rodando)
        } else if last.is_some_and(|m| m.text.contains("Parada forçada") || m.text.contains("Parado por você")) {
            Some(logica::EstadoTurno::Interrompido)
        } else if last.and_then(|m| m.ok) == Some(false) {
            Some(logica::EstadoTurno::Falhou)
        } else if last.and_then(|m| m.ok) == Some(true) {
            Some(logica::EstadoTurno::Concluido)
        } else {
            None
        };
        logica::Foto {
            atividade,
            pedido: aprovacao.as_ref().map(|a| a.id.clone()).or_else(|| pergunta.and_then(|m| m.questions.first()).map(|q| q.id.clone())),
            turno: Some(format!("{}:{}", thread.id, thread.messages.len())),
            estado,
        }
    }

    pub(in crate::desktop) fn pedir_volta(&mut self, id: &str, at: usize) {
        self.t3.estado.voltar = Some((id.to_owned(), at));
    }

    fn dialogo_de_voltar(&mut self, ctx: &egui::Context) {
        let Some((id, at)) = self.t3.estado.voltar.clone() else { return };
        let pode_arquivos = self.thread_index(&id).is_some_and(|i| logica::pode_desfazer_arquivos(&self.threads[i], at));
        let mut escolha: Option<bool> = None;
        let mut fechar = false;
        egui::Window::new("Voltar a conversa até esta mensagem?")
            .id(Id::new(("voltar-conversa", &id)))
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(RichText::new("O pedido volta para o compositor. “Desfazer os arquivos também” desfaz as edições dos turnos seguintes.").size(tipo::SECUNDARIO).color(c_muted()));
                ui.add_space(espaco::S);
                ui.horizontal(|ui| {
                    if small_btn(ui, "Cancelar").clicked() {
                        fechar = true;
                    }
                    if pode_arquivos && small_btn(ui, "Desfazer os arquivos também").clicked() {
                        escolha = Some(true);
                    }
                    if small_btn(ui, "Voltar e manter as alterações").clicked() {
                        escolha = Some(false);
                    }
                });
            });
        if fechar {
            self.t3.estado.voltar = None;
        }
        if let Some(desfazer) = escolha {
            self.t3.estado.voltar = None;
            self.aplicar_volta(ctx, &id, at, desfazer);
        }
    }

    fn aplicar_volta(&mut self, ctx: &egui::Context, id: &str, at: usize, desfazer: bool) {
        let Some(index) = self.thread_index(id) else { return };
        if self.runs.contains_key(id) {
            self.notice("Espere o turno terminar para voltar a conversa.", true);
            return;
        }
        let texto = self.threads[index].messages.get(at).map(|m| m.text.clone()).unwrap_or_default();
        let Some(rewind) = logica::rewind_unificado(&mut self.threads[index], at, &crate::local::now_stamp(), desfazer) else {
            self.notice("Não dá para voltar a partir desta mensagem.", true);
            return;
        };
        self.composer = texto;
        self.t3.focus_composer = true;
        self.t3.editing = None;
        self.save_threads();
        let Some(point) = rewind.checkpoint else {
            self.notice("A conversa voltou até esta mensagem. As alterações nos arquivos ficaram.", false);
            return;
        };
        let cwd = self.threads[index].cwd.clone();
        self.background(ctx, move || crate::t3::checkpoint::restore(std::path::Path::new(&cwd), &point), |d, result| match result {
            Ok(_) => d.notice("A conversa voltou e os arquivos foram desfeitos.", false),
            Err(erro) => d.notice(format!("A conversa voltou, mas não desfiz os arquivos: {erro}"), true),
        });
    }
}

fn erro_de_limite(thread: &crate::threads::Thread) -> Option<String> {
    let mensagem = thread.messages.last()?;
    if mensagem.role != Role::Agent || mensagem.ok != Some(false) {
        return None;
    }
    timeline::is_usage_limit(&mensagem.text).then(|| mensagem.text.clone())
}

fn faixa(ui: &mut Ui, corpo: impl FnOnce(&mut Ui)) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        corpo(ui);
    });
    ui.add_space(espaco::XS);
}

fn marca_visita(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(36.0, 18.0), Sense::hover());
        ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
        ui.label(RichText::new(logica::MARCA_VISITA).size(tipo::META).color(c_ink()));
    });
}

/// Texto com a consulta realçada em negrito, no preto da página.
pub(in crate::desktop) fn texto_realcado(ui: &mut Ui, texto: &str, consulta: &str, tamanho: f32) {
    let faixas = logica::faixas(texto, consulta);
    if faixas.is_empty() {
        ui.add(egui::Label::new(RichText::new(texto).size(tamanho).color(c_ink())).wrap().selectable(true));
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let mut cursor = 0;
    for (ini, fim) in faixas {
        if cursor < ini {
            job.append(&texto[cursor..ini], 0.0, egui::TextFormat::simple(egui::FontId::proportional(tamanho), c_ink()));
        }
        let mut forte = egui::TextFormat::simple(egui::FontId::proportional(tamanho), c_ink());
        forte.background = c_line().gamma_multiply(0.55);
        job.append(&texto[ini..fim], 0.0, forte);
        cursor = fim;
    }
    if cursor < texto.len() {
        job.append(&texto[cursor..], 0.0, egui::TextFormat::simple(egui::FontId::proportional(tamanho), c_ink()));
    }
    ui.add(egui::Label::new(job).wrap().selectable(true));
}

pub(in crate::desktop) fn realcar_trecho(ui: &mut Ui, trecho: &str, consulta: &str) {
    texto_realcado(ui, trecho, consulta, tipo::META);
}

#[cfg(test)]
#[path = "../../../tests/regression/turno-anterior-proximo-volta-ao-primeiro.rs"]
mod turno_anterior_proximo_volta_ao_primeiro;
