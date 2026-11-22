//! Ditado por voz no compositor: o botão de microfone da barra do chat e Ctrl+Shift+D (o `mod+shift+d` do T3), e a
//! seção "Voz" das Configurações (modelos locais para baixar, idioma e o diagnóstico do que falta).
//! A lógica e o que roda fora da janela (`ffmpeg`, `faster-whisper`, `curl`) estão em `t3::voz`.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origens: o botão e os estados de
//! `apps/web/src/components/chat/ComposerSpeechButton.tsx` (gravando com tempo, transcrevendo, erro, dica com o
//! atalho) e a seção de modelos de `apps/mobile/src/features/settings/VoiceModelSection.tsx`,
//! `SettingsVoiceModelsRouteScreen.tsx` e `SettingsVoiceRouteScreen.tsx`.

use super::*;
use super::paineis::section_title;
use crate::t3::voz::{self, Config, Diagnostico, ao_vivo::{self, AoVivo, Parcial}, modelos};
use std::sync::{Arc, Mutex, atomic::Ordering};
use std::time::Duration;

/// O atalho padrão do ditado (`composer.dictate` em `t3::keys`).
pub(super) const ATALHO: &str = "Ctrl+Shift+D";
/// Nome acessível do botão de microfone (testes e leitores de tela).
pub(super) const NOME_MIC: &str = "Ditar por voz";

#[derive(Default)]
pub(super) enum Fase {
    #[default]
    Parado,
    Preparando,
    /// Gravando e transcrevendo aos poucos (o texto parcial aparece em cinza no compositor).
    Gravando(AoVivo),
    Transcrevendo,
}

/// A fase sem a gravação dentro, para a lógica do botão (testável sem microfone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FaseVista {
    Parado,
    Preparando,
    Gravando(u64),
    Transcrevendo,
}

impl Fase {
    fn vista(&self) -> FaseVista {
        match self {
            Fase::Parado => FaseVista::Parado,
            Fase::Preparando => FaseVista::Preparando,
            Fase::Gravando(g) => FaseVista::Gravando(g.desde.elapsed().as_secs()),
            Fase::Transcrevendo => FaseVista::Transcrevendo,
        }
    }
}

/// O que o botão de microfone mostra.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EstadoMic {
    Pronto,
    SemModelo,
    Preparando,
    Gravando(u64),
    Transcrevendo,
    Erro(String),
}

pub(super) fn estado_mic(fase: FaseVista, tem_modelo: bool, erro: Option<&str>) -> EstadoMic {
    match fase {
        FaseVista::Preparando => EstadoMic::Preparando,
        FaseVista::Gravando(s) => EstadoMic::Gravando(s),
        FaseVista::Transcrevendo => EstadoMic::Transcrevendo,
        FaseVista::Parado => match erro {
            Some(e) => EstadoMic::Erro(e.to_owned()),
            None if !tem_modelo => EstadoMic::SemModelo,
            None => EstadoMic::Pronto,
        },
    }
}

pub(super) fn tempo(segundos: u64) -> String {
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

/// A dica do botão, com o atalho, como o `ShortcutTooltip` do T3.
pub(super) fn dica_mic(estado: &EstadoMic) -> String {
    match estado {
        EstadoMic::Pronto => format!("Ditar por voz ({ATALHO})"),
        EstadoMic::SemModelo => "Ditar por voz: baixe um modelo em Configurações › Voz".into(),
        EstadoMic::Preparando => "Preparando o microfone…".into(),
        EstadoMic::Gravando(s) => format!("Gravando {} · clique para parar e inserir o texto ({ATALHO})", tempo(*s)),
        EstadoMic::Transcrevendo => "Transcrevendo neste computador…".into(),
        EstadoMic::Erro(e) => format!("{e} Clique para tentar de novo."),
    }
}

#[derive(Default)]
pub(super) struct Ditado {
    pub fase: Fase,
    config: Option<Config>,
    /// Último erro do ditado (fica no botão até a próxima tentativa).
    pub erro: Option<String>,
    /// Modelos instalados (id → onde), relidos só quando algo muda: nada de disco a cada quadro.
    instalados: Option<Vec<(&'static str, modelos::Onde)>>,
    /// Downloads em andamento.
    downloads: HashMap<&'static str, Arc<modelos::Progresso>>,
    /// Falha do último download de cada modelo.
    falhas: HashMap<&'static str, String>,
    diagnostico: Option<Diagnostico>,
    diagnosticando: bool,
    /// Rolar as Configurações até a seção Voz no próximo quadro.
    pub ir_para_voz: bool,
    /// O texto que a transcrição ao vivo já mandou (gravando e finalizando).
    pub parcial: Option<Arc<Mutex<Parcial>>>,
}

impl Desktop {
    /// O Python do ditado: o que o diagnóstico achou com o faster-whisper; antes dele, o do Rizoma.
    fn python_do_ditado(&self) -> PathBuf {
        if let Some(p) = self.ag.ditado.diagnostico.as_ref().filter(|d| d.faster_whisper.is_some()).and_then(|d| d.python_exe.clone()) {
            return p;
        }
        self.candidatos_python().remove(0)
    }

    /// O Python do Rizoma (`settings.json`) e depois o `python` do PATH, sem repetir.
    fn candidatos_python(&self) -> Vec<PathBuf> {
        let mut lista: Vec<PathBuf> = self.local.as_ref().map(|l| l.python().to_path_buf()).into_iter().collect();
        for nome in ["python", "py"] {
            if !lista.iter().any(|p| p.as_os_str() == nome) {
                lista.push(nome.into());
            }
        }
        lista
    }

    fn pasta_modelos(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path("voz").join("modelos"))
    }

    fn instalados(&mut self) -> Vec<(&'static str, modelos::Onde)> {
        if self.ag.ditado.instalados.is_none() {
            let pasta = self.pasta_modelos();
            let cache = voz::cache_hf();
            let lista = modelos::CATALOGO.iter().filter_map(|m| modelos::instalado(m, pasta.as_deref(), cache.as_deref()).map(|o| (m.id, o))).collect();
            self.ag.ditado.instalados = Some(lista);
        }
        self.ag.ditado.instalados.clone().unwrap_or_default()
    }

    /// O modelo que o ditado usa agora e a pasta dele.
    fn modelo_ativo(&mut self) -> Option<(&'static modelos::Modelo, PathBuf)> {
        let instalados = self.instalados();
        let escolhido = self.padroes().voice_model;
        let m = modelos::ativo(&escolhido, |m| instalados.iter().any(|(id, _)| *id == m.id))?;
        instalados.iter().find(|(id, _)| *id == m.id).map(|(_, onde)| (m, onde.pasta().to_path_buf()))
    }

    fn esquecer_modelos(&mut self) {
        self.ag.ditado.instalados = None;
        self.ag.ditado.config = None;
    }

    /// Abre Configurações e rola até a seção Voz.
    pub(super) fn abrir_secao_voz(&mut self) {
        self.page = Page::Settings;
        self.ag.ditado.ir_para_voz = true;
    }

    /// Ctrl+Shift+D ou o microfone: começa a gravar; de novo, para e põe o texto transcrito no fim do rascunho.
    pub(super) fn alternar_ditado(&mut self, ctx: &egui::Context) {
        match std::mem::take(&mut self.ag.ditado.fase) {
            Fase::Parado => self.comecar_ditado(ctx),
            Fase::Gravando(gravacao) => self.parar_ditado(ctx, gravacao),
            ocupado => {
                self.ag.ditado.fase = ocupado;
                self.notice("O ditado ainda está terminando.", false);
            }
        }
    }

    fn comecar_ditado(&mut self, ctx: &egui::Context) {
        self.ag.ditado.erro = None;
        let Some((_, pasta_modelo)) = self.modelo_ativo() else {
            self.ag.ditado.erro = Some(voz::SEM_MODELO.into());
            self.notice(voz::SEM_MODELO, true);
            self.abrir_secao_voz();
            return;
        };
        self.ag.ditado.fase = Fase::Preparando;
        let python = self.python_do_ditado();
        let candidatos = self.candidatos_python();
        let sabe = self.ag.ditado.diagnostico.as_ref().is_some_and(|d| d.faster_whisper.is_some());
        let conhecida = self.ag.ditado.config.clone();
        let pasta = std::env::temp_dir().join("rizoma-ditado").join(crate::threads::now_ms().to_string());
        let idioma = self.padroes().voice_language;
        let redesenhar = ctx.clone();
        self.background(
            ctx,
            move || {
                let config = match conhecida {
                    Some(c) => c,
                    // Sem diagnóstico ainda, procura o Python que tem o faster-whisper antes de preparar.
                    None if !sabe => {
                        let achado = voz::diagnosticar_candidatos(&candidatos).python_exe.unwrap_or(python);
                        voz::preparar(&achado, Some(pasta_modelo))?
                    }
                    None => voz::preparar(&python, Some(pasta_modelo))?,
                };
                ao_vivo::iniciar(&config, ao_vivo::Entrada::Microfone, &pasta, &idioma, move || redesenhar.request_repaint()).map(|g| (config, g))
            },
            |d, resultado| match resultado {
                Ok((config, gravacao)) => {
                    d.ag.ditado.config = Some(config);
                    d.ag.ditado.parcial = Some(gravacao.parcial());
                    d.ag.ditado.fase = Fase::Gravando(gravacao);
                }
                Err(erro) => {
                    d.ag.ditado.fase = Fase::Parado;
                    if erro == voz::SEM_MODELO {
                        d.abrir_secao_voz();
                    }
                    d.ag.ditado.erro = Some(erro.clone());
                    d.notice(erro, true);
                }
            },
        );
    }

    /// Para a gravação: só a cauda é transcrita de novo (o resto já chegou ao vivo); se o modo ao vivo caiu, o WAV
    /// inteiro é transcrito, como antes.
    fn parar_ditado(&mut self, ctx: &egui::Context, gravacao: AoVivo) {
        self.ag.ditado.fase = Fase::Transcrevendo;
        self.background(
            ctx,
            move || gravacao.parar(),
            |d, resultado| {
                d.ag.ditado.fase = Fase::Parado;
                d.ag.ditado.parcial = None;
                match resultado {
                    Ok(texto) if texto.is_empty() => d.notice("Não ouvi nada para transcrever.", false),
                    Ok(texto) => {
                        d.composer = voz::inserir_no_rascunho(&d.composer, &texto);
                        d.t3.focus_composer = true;
                    }
                    Err(erro) => {
                        d.ag.ditado.erro = Some(erro.clone());
                        d.notice(erro, true);
                    }
                }
            },
        );
    }

    /// O texto que a transcrição ao vivo já mandou (confirmado e provisório), enquanto grava ou finaliza.
    pub(super) fn ditado_parcial(&self) -> Option<Parcial> {
        self.ag.ditado.parcial.as_ref().map(|p| p.lock().unwrap().clone())
    }

    /// A faixa sobre o compositor enquanto o ditado trabalha (ponto vermelho e tempo, como o `RecordingStatus` do T3)
    /// e, logo abaixo, o texto que a transcrição ao vivo já ouviu, em cinza: ele entra no rascunho ao parar.
    pub(super) fn ditado_indicador(&mut self, ui: &mut Ui) {
        let parcial = self.ditado_parcial();
        let (texto, parar) = match &self.ag.ditado.fase {
            Fase::Parado => return,
            Fase::Preparando => ("Preparando o microfone…".to_owned(), false),
            Fase::Gravando(g) => (format!("Gravando {}{}", tempo(g.desde.elapsed().as_secs()), rotulo_ao_vivo(parcial.as_ref())), true),
            Fase::Transcrevendo => ("Finalizando o texto…".to_owned(), false),
        };
        let mut clicou = false;
        ui.horizontal(|ui| {
            if parar {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, c_perigo());
            } else {
                ui.spinner();
            }
            ui.label(RichText::new(texto).size(12.5).color(c_muted()));
            if parar && small_btn(ui, "Parar e inserir").clicked() {
                clicou = true;
            }
        });
        if let Some(p) = parcial.filter(|p| !p.texto().is_empty()) {
            ui.add_space(2.0);
            ui.add(egui::Label::new(texto_parcial(&p, ui.available_width())).wrap());
            ui.add_space(4.0);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        if clicou {
            let ctx = ui.ctx().clone();
            self.alternar_ditado(&ctx);
        }
    }

    /// O botão de microfone da barra do chat (ao lado do enviar).
    pub(super) fn botao_microfone(&mut self, ui: &mut Ui) {
        let tem_modelo = !self.instalados().is_empty();
        let estado = estado_mic(self.ag.ditado.fase.vista(), tem_modelo, self.ag.ditado.erro.as_deref());
        // Do tamanho do clipe ao lado (`altura::PADRAO`), como os botões de ícone do compositor do t3code.
        let tamanho = altura::PADRAO;
        let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(tamanho), Sense::click());
        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), 0.12);
        let p = ui.painter();
        let centro = rect.center();
        let (fundo, tinta) = match &estado {
            EstadoMic::Gravando(_) => (c_perigo(), crate::tema::texto_legivel(Color32::WHITE, c_perigo())),
            EstadoMic::Erro(_) => (mix(c_bright(), c_perigo(), 0.22), c_perigo()),
            _ => (c_bright(), if tem_modelo { c_ink() } else { c_muted() }),
        };
        p.circle_filled(centro, tamanho / 2.0, mix(fundo, Color32::WHITE, hover * 0.12));
        if !matches!(estado, EstadoMic::Gravando(_)) {
            p.circle_stroke(centro, tamanho / 2.0 - 0.5, Stroke::new(1.0_f32, c_line()));
        }
        match &estado {
            EstadoMic::Gravando(_) => {
                p.rect_filled(Rect::from_center_size(centro, Vec2::splat(11.0)), 2, tinta);
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            }
            EstadoMic::Preparando | EstadoMic::Transcrevendo => {
                egui::Spinner::new().size(16.0).color(c_muted()).paint_at(ui, Rect::from_center_size(centro, Vec2::splat(16.0)));
            }
            _ => desenhar_microfone(p, Rect::from_center_size(centro, Vec2::splat(tamanho * 0.46)), tinta),
        }
        let resposta = labeled(resposta, NOME_MIC).on_hover_text(dica_mic(&estado));
        if resposta.clicked() {
            match estado {
                EstadoMic::SemModelo => {
                    self.notice(voz::SEM_MODELO, false);
                    self.abrir_secao_voz();
                }
                EstadoMic::Preparando | EstadoMic::Transcrevendo => {}
                _ => {
                    let ctx = ui.ctx().clone();
                    self.alternar_ditado(&ctx);
                }
            }
        }
    }

    fn baixar_modelo(&mut self, ctx: &egui::Context, m: &'static modelos::Modelo) {
        let (Some(pasta), Some(curl)) = (self.pasta_modelos(), modelos::achar_curl()) else { return };
        let progresso = Arc::new(modelos::Progresso::default());
        self.ag.ditado.downloads.insert(m.id, progresso.clone());
        self.ag.ditado.falhas.remove(m.id);
        self.background(ctx, move || modelos::baixar(m, &pasta, &curl, &progresso), move |d, resultado| {
            d.ag.ditado.downloads.remove(m.id);
            d.esquecer_modelos();
            match resultado {
                Ok(_) => {
                    // Como o T3: o primeiro modelo baixado vira o ativo.
                    let mut p = d.padroes();
                    if p.voice_model.is_empty() || modelos::por_id(&p.voice_model).is_none() {
                        p.voice_model = m.id.to_owned();
                        d.save_padroes(p);
                    }
                    d.ag.ditado.erro = None;
                    d.notice(format!("{} baixado. O ditado já pode usar.", m.nome), false);
                }
                Err(erro) if erro == modelos::CANCELADO => {}
                Err(erro) => {
                    d.ag.ditado.falhas.insert(m.id, erro);
                }
            }
        });
    }

    fn ler_diagnostico(&mut self, ctx: &egui::Context) {
        if self.ag.ditado.diagnosticando {
            return;
        }
        self.ag.ditado.diagnosticando = true;
        let candidatos = self.candidatos_python();
        self.background(ctx, move || voz::diagnosticar_candidatos(&candidatos), |d, diagnostico| {
            d.ag.ditado.diagnostico = Some(diagnostico);
            d.ag.ditado.diagnosticando = false;
        });
    }

    /// Seção "Voz" das Configurações: o que falta, idioma e os modelos para baixar, usar e apagar.
    pub(super) fn secao_voz(&mut self, ui: &mut Ui, p: &mut crate::padroes::Padroes) {
        if self.ag.ditado.ir_para_voz {
            ui.scroll_to_cursor(Some(Align::TOP));
            self.ag.ditado.ir_para_voz = false;
        }
        section_title(ui, "Voz", "Ditado neste computador: o microfone da barra do chat grava e um modelo Whisper local transcreve. Nada sai da máquina, e o modelo só é baixado quando você clica em Baixar.");
        if self.ag.ditado.diagnostico.is_none() {
            self.ler_diagnostico(ui.ctx());
        }
        let python = self.python_do_ditado();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("O que o ditado precisa", 14.0, c_ink()));
                if self.ag.ditado.diagnosticando {
                    ui.spinner();
                } else if small_btn(ui, "Verificar de novo").clicked() {
                    self.ag.ditado.diagnostico = None;
                    self.esquecer_modelos();
                }
            });
            let Some(d) = self.ag.ditado.diagnostico.clone() else {
                ui.label(RichText::new("Procurando Python, faster-whisper, ffmpeg, microfone e curl…").size(12.5).color(c_muted()));
                return;
            };
            let linha = |ui: &mut Ui, ok: bool, peca: &str, detalhe: String| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, if ok { c_sucesso() } else { c_perigo() });
                    ui.allocate_ui_with_layout(vec2(120.0, 20.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(120.0);
                        ui.label(RichText::new(peca).size(13.0).color(c_ink()));
                    });
                    ui.add(egui::Label::new(RichText::new(detalhe).size(12.5).color(c_muted())).truncate());
                });
            };
            linha(ui, d.python.is_some(), "Python", d.python.clone().unwrap_or_else(|| "não encontrado".into()));
            linha(ui, d.faster_whisper.is_some(), "faster-whisper", d.faster_whisper.clone().map(|v| format!("versão {v}")).unwrap_or_else(|| "não instalado".into()));
            linha(ui, d.ffmpeg.is_some(), "ffmpeg", d.ffmpeg.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "não encontrado".into()));
            linha(ui, !d.microfones.is_empty(), "Microfone", d.microfones.first().cloned().unwrap_or_else(|| "nenhum".into()));
            linha(ui, d.curl.is_some(), "curl", d.curl.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "não encontrado".into()));
            let faltas = d.faltas(&python);
            if faltas.is_empty() {
                ui.label(RichText::new("Tudo pronto. Falta só ter um modelo baixado abaixo.").size(12.5).color(c_sucesso()));
            }
            for falta in faltas {
                ui.add(egui::Label::new(RichText::new(format!("{}: {}", falta.peca, falta.instrucao)).size(12.5).color(c_perigo())).wrap());
            }
        });

        card(ui, |ui| {
            ui.label(bold("Idioma do ditado", 14.0, c_ink()));
            ui.horizontal_wrapped(|ui| {
                for (codigo, nome) in modelos::IDIOMAS {
                    if chip(ui, nome, p.voice_language == codigo).clicked() {
                        p.voice_language = codigo.to_owned();
                    }
                }
            });
        });

        let instalados = self.instalados();
        let ativo = modelos::ativo(&p.voice_model, |m| instalados.iter().any(|(id, _)| *id == m.id)).map(|m| m.id);
        let pasta = self.pasta_modelos();
        let tem_curl = self.ag.ditado.diagnostico.as_ref().is_none_or(|d| d.curl.is_some());
        let mut baixar = None;
        let mut apagar = None;
        let mut cancelar = None;
        card(ui, |ui| {
            ui.label(bold("Modelos de transcrição", 14.0, c_ink()));
            ui.label(RichText::new("Whisper em formato CTranslate2 (faster-whisper), do Hugging Face. Velocidade comparada ao large; qualidade medida para português.").size(12.0).color(c_muted()));
            if pasta.is_none() {
                ui.label(RichText::new("Sem pasta local nesta sessão: não dá para baixar modelos.").size(12.5).color(c_perigo()));
            }
            for m in modelos::CATALOGO.iter() {
                ui.add_space(6.0);
                ui.separator();
                let onde = instalados.iter().find(|(id, _)| *id == m.id).map(|(_, o)| o.clone());
                let progresso = self.ag.ditado.downloads.get(m.id).cloned();
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(m.nome, 14.0, c_ink()));
                    if m.recomendado {
                        tag(ui, "Recomendado", c_destaque().gamma_multiply(0.55), DEEP);
                    }
                    if ativo == Some(m.id) {
                        tag(ui, "Em uso", c_destaque().gamma_multiply(0.35), DEEP);
                    }
                    if m.so_ingles {
                        tag(ui, "Só inglês", c_aviso().gamma_multiply(0.3), DEEP);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Português").size(12.5).color(c_muted()));
                    let (r, _) = ui.allocate_exact_size(vec2(5.0 * 9.0, 12.0), Sense::hover());
                    for i in 0..5u8 {
                        let c = pos2(r.left() + 4.0 + i as f32 * 9.0, r.center().y);
                        ui.painter().circle_filled(c, 3.2, if i < m.nota_pt { c_destaque_texto() } else { c_line() });
                    }
                    ui.label(RichText::new(format!("{} · {} · {}", m.qualidade_pt, m.velocidade, modelos::formatar_bytes(m.tamanho()))).size(12.5).color(c_muted()));
                });
                ui.label(RichText::new(m.nota).size(12.0).color(c_muted()));
                if let Some(progresso) = progresso {
                    let feito = progresso.feito.load(Ordering::Relaxed);
                    let pct = modelos::percentual(feito, m.tamanho());
                    ui.horizontal(|ui| {
                        ui.add(egui::ProgressBar::new(pct as f32 / 100.0).desired_width(260.0).desired_height(8.0).fill(c_destaque_texto()));
                        ui.label(RichText::new(format!("{pct} % · {} de {}", modelos::formatar_bytes(feito), modelos::formatar_bytes(m.tamanho()))).size(12.5).color(c_muted()));
                        if small_btn(ui, "Cancelar").clicked() {
                            cancelar = Some(progresso.clone());
                        }
                    });
                    ui.ctx().request_repaint_after(Duration::from_millis(300));
                } else {
                    ui.horizontal_wrapped(|ui| match &onde {
                        Some(onde) => {
                            if ativo == Some(m.id) {
                                ui.label(RichText::new("Modelo do ditado").size(12.5).color(c_destaque_texto()));
                            } else if small_btn(ui, "Usar este").clicked() {
                                p.voice_model = m.id.to_owned();
                            }
                            match onde {
                                modelos::Onde::Rizoma(_) => {
                                    if small_btn(ui, "Apagar").on_hover_text("Apaga os arquivos do modelo desta máquina.").clicked() {
                                        apagar = Some(m);
                                    }
                                }
                                modelos::Onde::CacheHf(_) => {
                                    ui.label(RichText::new("já estava no cache do Hugging Face").size(12.0).color(c_muted()));
                                }
                            }
                        }
                        None => {
                            let pode = pasta.is_some() && tem_curl;
                            if ui.add_enabled(pode, egui::Button::new(bold(format!("Baixar {}", modelos::formatar_bytes(m.tamanho())), 12.5, c_ink())).fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS - 2).min_size(vec2(0.0, 28.0))).clicked() {
                                baixar = Some(m);
                            }
                        }
                    });
                }
                if let Some(falha) = self.ag.ditado.falhas.get(m.id) {
                    ui.add(egui::Label::new(RichText::new(falha).size(12.5).color(c_perigo())).wrap());
                }
            }
        });
        if let Some(progresso) = cancelar {
            progresso.cancelar.store(true, Ordering::Relaxed);
        }
        if let Some(m) = baixar {
            self.baixar_modelo(ui.ctx(), m);
        }
        if let Some(m) = apagar
            && let Some(pasta) = &pasta
        {
            if let Err(e) = modelos::apagar(pasta, m) {
                self.ag.ditado.falhas.insert(m.id, format!("Não consegui apagar: {e}"));
            }
            if p.voice_model == m.id {
                p.voice_model.clear();
            }
            self.esquecer_modelos();
        }
        if p.voice_model != self.padroes().voice_model {
            self.ag.ditado.config = None;
        }
    }
}

/// O que a faixa do ditado diz além do tempo: carregando o modelo, ou que o modo ao vivo caiu (o texto vem ao parar).
fn rotulo_ao_vivo(parcial: Option<&Parcial>) -> &'static str {
    match parcial {
        Some(p) if p.erro.is_some() => " · o texto aparece ao parar",
        Some(p) if !p.pronto => " · carregando o modelo de voz…",
        Some(p) if p.texto().is_empty() => " · ouvindo…",
        _ => "",
    }
}

/// O texto ao vivo no tamanho do rascunho e em cinza; a parte provisória (que ainda pode mudar) mais clara e em itálico.
fn texto_parcial(p: &Parcial, largura: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let formato = |cor: Color32, italico: bool| egui::TextFormat { font_id: FontId::proportional(15.5), color: cor, italics: italico, ..Default::default() };
    job.append(&p.confirmado, 0.0, formato(c_muted(), false));
    if !p.provisorio.is_empty() {
        let espaco = if p.confirmado.is_empty() { "" } else { " " };
        job.append(&format!("{espaco}{}", p.provisorio), 0.0, formato(c_muted().gamma_multiply(0.75), true));
    }
    job.wrap.max_width = largura;
    job
}

/// O microfone (cápsula, arco e haste), como o `MicIcon` do T3, desenhado com o pincel do egui.
fn desenhar_microfone(p: &egui::Painter, r: Rect, cor: Color32) {
    let traço = Stroke::new((r.width() * 0.11).max(1.4), cor);
    let w = r.width();
    let capsula = Rect::from_min_max(pos2(r.center().x - w * 0.18, r.top()), pos2(r.center().x + w * 0.18, r.top() + w * 0.6));
    p.rect_stroke(capsula, egui::CornerRadius::same((w * 0.18) as u8), traço, egui::StrokeKind::Middle);
    let centro = pos2(r.center().x, r.top() + w * 0.42);
    let raio = w * 0.32;
    let pontos: Vec<egui::Pos2> = (0..=12).map(|i| {
        let a = std::f32::consts::PI * (i as f32 / 12.0);
        pos2(centro.x + raio * a.cos(), centro.y + raio * a.sin())
    }).collect();
    p.add(egui::Shape::line(pontos, traço));
    p.line_segment([pos2(r.center().x, centro.y + raio), pos2(r.center().x, r.bottom())], traço);
    p.line_segment([pos2(r.center().x - w * 0.2, r.bottom()), pos2(r.center().x + w * 0.2, r.bottom())], traço);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estados_do_botao_de_microfone() {
        assert_eq!(estado_mic(FaseVista::Parado, true, None), EstadoMic::Pronto);
        assert_eq!(estado_mic(FaseVista::Parado, false, None), EstadoMic::SemModelo);
        assert_eq!(estado_mic(FaseVista::Parado, true, Some("falhou")), EstadoMic::Erro("falhou".into()));
        assert_eq!(estado_mic(FaseVista::Gravando(65), true, Some("antigo")), EstadoMic::Gravando(65), "gravando vale sobre erro antigo");
        assert_eq!(estado_mic(FaseVista::Preparando, true, None), EstadoMic::Preparando);
        assert_eq!(estado_mic(FaseVista::Transcrevendo, true, None), EstadoMic::Transcrevendo);
    }

    #[test]
    fn dica_do_microfone_tem_o_atalho_e_o_tempo() {
        assert_eq!(dica_mic(&EstadoMic::Pronto), "Ditar por voz (Ctrl+Shift+D)");
        assert!(dica_mic(&EstadoMic::Gravando(65)).contains("1:05"));
        assert!(dica_mic(&EstadoMic::SemModelo).contains("Configurações › Voz"));
        assert_eq!(tempo(0), "0:00");
        assert_eq!(tempo(600), "10:00");
    }

    fn app_em(page: Page, w: f32, h: f32) -> egui_kittest::Harness<'static, Desktop> {
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(move |cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = page;
            app
        });
        harness.run_steps(8);
        harness
    }

    #[test]
    fn configuracoes_tem_a_secao_voz_com_os_modelos_e_o_recomendado() {
        use egui_kittest::kittest::Queryable;
        let h = app_em(Page::Settings, 1280.0, 6000.0);
        for label in ["Voz", "Modelos de transcrição", "Whisper tiny", "Whisper small", "Whisper large-v3 turbo", "Distil-Whisper large-v3", "Idioma do ditado", "Português", "Detectar sozinho", "O que o ditado precisa"] {
            assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
        }
        assert!(h.query_all_by_label_contains("Baixar 78 MB").next().is_some(), "botão de baixar o tiny com o tamanho");
    }

    #[test]
    fn microfone_na_barra_do_chat_sem_modelo_leva_a_secao_voz() {
        use egui_kittest::kittest::Queryable;
        let mut h = app_em(Page::Home, 1280.0, 850.0);
        // Sem pasta local nem modelo no cache: força o estado "sem modelo" sem depender desta máquina.
        h.state_mut().ag.ditado.instalados = Some(Vec::new());
        h.run_steps(2);
        let mic = h.get_by_label(NOME_MIC);
        assert!(mic.rect().max.x <= 1280.0, "o microfone cabe na barra");
        mic.click();
        h.run_steps(4);
        assert!(matches!(h.state_mut().page, Page::Settings), "o clique sem modelo abre as Configurações");
        assert!(h.query_all_by_label("Modelos de transcrição").next().is_some());
        assert!(!h.state_mut().ag.ditado.ir_para_voz, "rolou até a seção Voz");
    }

    /// Pedido do Bernardo (20/11): o ditado só mostrava o texto no fim. Enquanto grava (ou finaliza), o que a
    /// transcrição ao vivo já ouviu aparece em cinza dentro do compositor, e o rótulo diz o que está acontecendo.
    #[test]
    fn texto_ao_vivo_aparece_em_cinza_no_compositor() {
        use egui_kittest::kittest::Queryable;
        let mut h = app_em(Page::Home, 1280.0, 850.0);
        let parcial = Arc::new(Mutex::new(Parcial { confirmado: "Abrir o arquivo".into(), provisorio: "de configuração".into(), pronto: true, atualizacoes: 2, erro: None }));
        h.state_mut().ag.ditado.parcial = Some(parcial.clone());
        h.state_mut().ag.ditado.fase = Fase::Transcrevendo;
        h.run_steps(3);
        assert!(h.query_all_by_label_contains("Abrir o arquivo de configuração").next().is_some(), "o texto parcial aparece no compositor");
        assert!(h.query_all_by_label_contains("Finalizando o texto").next().is_some());
        parcial.lock().unwrap().provisorio = "de configuração do projeto".into();
        h.run_steps(2);
        assert!(h.query_all_by_label_contains("de configuração do projeto").next().is_some(), "o texto acompanha a transcrição");
        assert_eq!(h.state_mut().composer, "", "o rascunho só recebe o texto ao parar");
        assert_eq!(rotulo_ao_vivo(Some(&Parcial::default())), " · carregando o modelo de voz…");
        assert_eq!(rotulo_ao_vivo(Some(&Parcial { pronto: true, ..Default::default() })), " · ouvindo…");
        assert_eq!(rotulo_ao_vivo(Some(&Parcial { erro: Some("caiu".into()), ..Default::default() })), " · o texto aparece ao parar");
        let job = texto_parcial(&Parcial { confirmado: "a".into(), provisorio: "b".into(), ..Default::default() }, 300.0);
        assert_eq!(job.text, "a b");
        assert!(job.sections[1].format.italics, "o provisório fica em itálico");
    }

    #[test]
    fn escolher_idioma_grava_nos_padroes() {
        use egui_kittest::kittest::Queryable;
        let mut h = app_em(Page::Settings, 1280.0, 6000.0);
        assert_eq!(h.state_mut().padroes().voice_language, "pt");
        h.get_by_label("Inglês").click();
        h.run_steps(4);
        assert_eq!(h.state_mut().padroes().voice_language, "en");
    }
}
