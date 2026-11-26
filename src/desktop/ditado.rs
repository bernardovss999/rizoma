//! Ditado por voz como o do T3 Code: o microfone do compositor e dos campos de texto, o atalho (Ctrl+Shift+D, nos
//! modos automático, segurar e alternar), a pílula de gravação (cancelar, tempo, onda do nível, concluir), a prévia
//! ao vivo do texto, "ditar e enviar" (Enter durante o ditado), o assistente do primeiro uso, o indicador quando o
//! campo que grava sai da tela, e Configurações › Voz (entrada, transcrição, dicionário e limpeza).
//! A lógica que não é tela está em `t3::voz` (controlador, captura, motor, limpeza, preferências).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origens:
//! `apps/web/src/components/chat/ComposerSpeechButton.tsx` (botão, pílula, frases de cada fase),
//! `VoiceInputPill.tsx` (cápsula e onda de 24 barras), `VoiceInputErrorPill.tsx` (rótulo, dica e ação do erro),
//! `GlobalVoiceInputIndicator.tsx`, `VoiceInputSetup.tsx` (assistente em dois passos),
//! `apps/web/src/speech/useEnvironmentSpeechInput.ts` (começar, ditar e enviar, campo congelado),
//! `useDictationShortcut.ts` (modos, Esc cancela), `useDictationSubmissionShortcut.ts`, `useTextFieldSpeech.tsx`,
//! `components/settings/VoiceSettingsPanel.tsx`, `MicrophoneOrderList.tsx` e `MicrophoneTest.tsx`.

use super::*;
use super::paineis::section_title;
use crate::t3::voz::{
    self,
    ao_vivo::{self, AoVivo, MotorCompartilhado, Parcial},
    audio,
    captura::{self, Captura, Sinal},
    controle::{self, AcaoErro, Controle, Efeito, Estado, Falha, Fase},
    insercao::Rascunho,
    limpeza,
    microfones::{self, Dispositivo},
    modelos,
    motor::{Motor, Opcoes},
    preferencias::{self, Aceleracao, Descarregar, Escolha, ModoAtalho, PrefsVoz},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use eframe::egui::Id;
use std::time::{Duration, Instant};

/// O atalho padrão do ditado (`composer.dictate` em `t3::keys`).
pub(super) const ATALHO: &str = "Ctrl+Shift+D";
/// Nome acessível do botão de microfone (testes e leitores de tela).
pub(super) const NOME_MIC: &str = "Ditar por voz";
/// O dono do rascunho do compositor (uma gravação do compositor sobrevive à troca de thread, como o rascunho
/// persistente do T3).
pub(super) const DONO_COMPOSITOR: &str = "compositor";
const BARRAS: usize = 24;
/// v0.2.2: a pílula do vídeo dentro do compositor (64 px de vídeo cabem na linha de 36 do rodapé).
const PILULA_ALTURA: f32 = 36.0;
/// Botões ✕ e ✓ da pílula (44 px de vídeo).
const PILULA_BOTAO: f32 = 28.0;
/// Largura da onda de barrinhas.
const PILULA_ONDA: f32 = 140.0;
/// Ponto de gravação (14 px de vídeo).
const PONTO: f32 = 9.0;
/// O teste de microfone grava dez segundos.
const TESTE_S: f32 = 10.0;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Alvo {
    dono: String,
    rotulo: String,
}

#[derive(Clone, Copy, Debug)]
struct Pressionado {
    desde: Instant,
    modo: ModoAtalho,
}

/// O teste de microfone das Configurações (gravar dez segundos e tocar de volta).
#[derive(Default)]
enum Teste {
    #[default]
    Parado,
    Abrindo,
    Gravando(Captura, Instant),
    Pronto(Arc<Vec<f32>>),
    Tocando { audio: Arc<Vec<f32>>, parar: Arc<AtomicBool>, progresso: Arc<AtomicU32> },
    Erro(String),
}

/// O assistente do primeiro uso (`VoiceInputSetup`): 0 = baixar o modelo; 1 = microfone e começar.
struct Assistente {
    passo: u8,
    modelo: &'static modelos::Modelo,
    alvo: Alvo,
}

#[derive(Default)]
pub(super) struct Ditado {
    pub controle: Controle,
    prefs: Option<PrefsVoz>,
    /// O motor do faster-whisper, vivo entre ditados até descarregar.
    pub motor: MotorCompartilhado,
    captura: Option<Captura>,
    ao_vivo: Option<AoVivo>,
    /// O texto que a transcrição ao vivo já mandou (gravando e finalizando).
    pub parcial: Option<Arc<Mutex<Parcial>>>,
    /// Começo da gravação, para todas as telas mostrarem o mesmo tempo (`recordingStartedAt`).
    pub gravando_desde: Option<Instant>,
    /// O consentimento que autorizou esta gravação (`bindAudioGrant`).
    concessao: Option<String>,
    alvo: Option<Alvo>,
    /// Onde a gravação é guardada para "Tentar de novo".
    arquivo: Option<PathBuf>,
    /// Enviar quando o texto entrar (`submitAfterDictation`).
    pub enviar_depois: bool,
    atalho: Option<Pressionado>,
    niveis: Vec<f32>,
    ultimo_nivel: Option<Instant>,
    /// Último quadro em que o compositor desenhou o microfone (o indicador global some quando ele está à vista).
    quadro_compositor: u64,
    /// Instalados (id → onde), relidos só quando algo muda: nada de disco a cada quadro.
    instalados: Option<Vec<(&'static str, modelos::Onde)>>,
    downloads: HashMap<&'static str, Arc<modelos::Progresso>>,
    falhas: HashMap<&'static str, String>,
    diagnostico: Option<voz::Diagnostico>,
    diagnosticando: bool,
    /// Rolar as Configurações até a seção Voz no próximo quadro.
    pub ir_para_voz: bool,
    dispositivos: Option<Vec<Dispositivo>>,
    listando: bool,
    teste: Teste,
    assistente: Option<Assistente>,
    /// Rascunho de cada campo de texto com ditado, atualizado a cada quadro em que o campo aparece.
    campos: HashMap<String, Rascunho>,
    /// Inserções esperando o campo dono aparecer.
    pendentes: HashMap<String, (String, (usize, usize))>,
    /// O campo "Testar transcrição" das Configurações.
    pub teste_transcricao: String,
    descarregando: bool,
}

/// Frase de estado de cada fase, com o progresso do download do modelo (`resolveSpeechPresentation`).
pub(super) fn frase_da_fase(estado: &Estado) -> Option<String> {
    controle::apresentacao(estado, None)
}

pub(super) fn tempo(segundos: u64) -> String {
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

/// A dica do microfone com o atalho (`ShortcutTooltip` do T3), ou o aviso de que outro campo está ditando.
pub(super) fn dica_do_microfone(ocupado: bool) -> String {
    if ocupado { "Outro campo está ditando".to_owned() } else { format!("Ditar por voz ({ATALHO})") }
}

/// O rótulo do botão de ação do erro (`VoiceInputErrorPill`).
pub(super) fn acao_do_erro(estado: &Estado) -> Option<&'static str> {
    match estado.acao? {
        AcaoErro::Configuracoes => Some("Configurações"),
        AcaoErro::TentarDeNovo if estado.codigo == Some(controle::CodigoErro::TranscricaoFalhou) => Some("Tentar de novo"),
        AcaoErro::TentarDeNovo => Some("Gravar de novo"),
    }
}

/// O que um clique na pílula pediu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pedido {
    Cancelar,
    Concluir,
    Pular,
    Acao,
}

impl Desktop {
    fn caminho_prefs_voz(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path("voz.json"))
    }

    /// As preferências da voz (lidas uma vez de `voz.json`).
    pub(super) fn prefs_voz(&mut self) -> PrefsVoz {
        if self.ag.ditado.prefs.is_none() {
            self.ag.ditado.prefs = Some(self.caminho_prefs_voz().map(|c| PrefsVoz::ler(&c)).unwrap_or_default());
        }
        self.ag.ditado.prefs.clone().unwrap_or_default()
    }

    fn salvar_prefs_voz(&mut self, p: PrefsVoz) {
        if self.ag.ditado.prefs.as_ref() == Some(&p) {
            return;
        }
        // Trocar a escolha de ligar o ditado no meio de uma gravação abandona a gravação.
        if let Some(id) = self.ag.ditado.concessao.clone()
            && !preferencias::concessao_vale(&p.escolha, &id)
            && controle::bloqueia_envio(self.ag.ditado.controle.estado())
        {
            let e = self.ag.ditado.controle.cancelar();
            self.ag.ditado.prefs = Some(p.clone());
            self.executar_sem_ctx(e);
        }
        self.ag.ditado.prefs = Some(p.clone());
        if let Some(c) = self.caminho_prefs_voz() {
            std::thread::spawn(move || {
                let _ = p.gravar(&c);
            });
        }
    }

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
    }

    /// Abre Configurações e rola até a seção Voz.
    pub(super) fn abrir_secao_voz(&mut self) {
        self.page = Page::Settings;
        self.ag.ditado.ir_para_voz = true;
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Rascunhos e inserção
    // ----------------------------------------------------------------------------------------------------------------

    fn rascunho_do(&self, ctx: &egui::Context, dono: &str) -> Option<Rascunho> {
        if dono == DONO_COMPOSITOR {
            let n = self.composer.chars().count();
            let selecao = egui::TextEdit::load_state(ctx, Id::new(super::agentico::COMPOSER_ID))
                .and_then(|s| s.cursor.char_range())
                .map(|r| (r.primary.index.min(r.secondary.index).min(n), r.primary.index.max(r.secondary.index).min(n)))
                .unwrap_or((n, n));
            return Some(Rascunho { dono: dono.into(), texto: self.composer.clone(), selecao });
        }
        self.ag.ditado.campos.get(dono).cloned()
    }

    fn inserir(&mut self, ctx: &egui::Context, dono: &str, texto: String, selecao: (usize, usize)) {
        if dono == DONO_COMPOSITOR {
            self.composer = texto;
            let id = Id::new(super::agentico::COMPOSER_ID);
            let mut estado = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
            estado.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(selecao.0), egui::text::CCursor::new(selecao.1))));
            estado.store(ctx, id);
            self.t3.focus_composer = true;
        } else {
            self.ag.ditado.pendentes.insert(dono.to_owned(), (texto, selecao));
        }
        if std::mem::take(&mut self.ag.ditado.enviar_depois) && dono == DONO_COMPOSITOR {
            // "Ditar e enviar": o texto entrou no rascunho; agora envia como o botão Enviar.
            // T3 #40553 (ENCAIXE paridade-b): se a pessoa trocou de conversa, envia na conversa onde o ditado começou.
            let origem: Option<Option<String>> = ctx.data_mut(|d| d.remove_temp(Id::new(crate::t3::paridade_b::ditado_origem::CHAVE_ORIGEM)));
            let desvio = crate::t3::paridade_b::ditado_origem::desviar_envio(origem, self.current.as_deref(), |id| self.threads.iter().any(|t| t.id == id));
            let aberta = desvio.as_ref().map(|_| self.current.clone());
            if let Some(destino) = desvio {
                self.current = destino;
            }
            if self.apply_edit(ctx) && !self.send_many(ctx) {
                self.send(ctx);
            }
            if let Some(aberta) = aberta {
                self.current = aberta;
            }
            self.t3.focus_composer = true;
        }
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Começar, parar, cancelar
    // ----------------------------------------------------------------------------------------------------------------

    /// Ctrl+Shift+D (ou o microfone): começa; de novo, conclui. No modo segurar, soltar a tecla conclui.
    pub(super) fn alternar_ditado(&mut self, ctx: &egui::Context) {
        let fase = self.ag.ditado.controle.estado().fase;
        let tecla = ctx.input(|i| i.key_down(egui::Key::D) && i.modifiers.command && i.modifiers.shift);
        match fase {
            Fase::Gravando => {
                self.ag.ditado.atalho = None;
                self.parar_ditado(ctx);
            }
            Fase::Parado | Fase::Erro => {
                let modo = self.prefs_voz().modo_atalho;
                self.ag.ditado.atalho = tecla.then(|| Pressionado { desde: Instant::now(), modo });
                let alvo = self.alvo_do_atalho();
                self.comecar_ditado_em(ctx, alvo);
            }
            _ => {}
        }
    }

    /// O atalho vale para o campo que está gravando, senão o campo com foco, senão o compositor.
    fn alvo_do_atalho(&self) -> Alvo {
        if let Some(a) = &self.ag.ditado.alvo {
            return a.clone();
        }
        Alvo { dono: DONO_COMPOSITOR.into(), rotulo: self.rotulo_do_compositor() }
    }

    fn rotulo_do_compositor(&self) -> String {
        self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)).map(|t| t.title.clone()).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "Conversa nova".into())
    }

    fn comecar_ditado_em(&mut self, ctx: &egui::Context, alvo: Alvo) {
        // Um microfone só: outra gravação em andamento deixa este campo sem ditado até acabar.
        if let Some(atual) = &self.ag.ditado.alvo
            && atual.dono != alvo.dono
            && controle::bloqueia_envio(self.ag.ditado.controle.estado())
        {
            return;
        }
        let prefs = self.prefs_voz();
        match prefs.escolha {
            Escolha::Desligado => {
                self.notice("O ditado está desligado em Configurações › Voz.", false);
                self.abrir_secao_voz();
                return;
            }
            Escolha::Nenhuma => {
                self.abrir_assistente(ctx, alvo);
                return;
            }
            Escolha::Local { .. } => {}
        }
        if self.modelo_ativo().is_none() {
            self.abrir_assistente(ctx, alvo);
            return;
        }
        let rascunho = self.rascunho_do(ctx, &alvo.dono);
        self.ag.ditado.alvo = Some(alvo);
        self.ag.ditado.concessao = prefs.escolha.id().map(str::to_owned);
        self.ag.ditado.niveis.clear();
        let e = self.ag.ditado.controle.comecar(rascunho);
        self.executar(ctx, e);
    }

    pub(super) fn parar_ditado(&mut self, ctx: &egui::Context) {
        let e = self.ag.ditado.controle.parar();
        self.executar(ctx, e);
    }

    pub(super) fn cancelar_ditado(&mut self, ctx: &egui::Context) {
        self.ag.ditado.enviar_depois = false;
        self.ag.ditado.atalho = None;
        let e = self.ag.ditado.controle.cancelar();
        self.executar(ctx, e);
        if self.ag.ditado.controle.estado().fase == Fase::Parado {
            self.ag.ditado.alvo = None;
        }
    }

    fn pular_limpeza(&mut self, ctx: &egui::Context) {
        let dono = self.ag.ditado.controle.dono().map(str::to_owned);
        let atual = dono.and_then(|d| self.rascunho_do(ctx, &d));
        let e = self.ag.ditado.controle.pular_limpeza(atual);
        self.executar(ctx, e);
    }

    /// Para os testes de interface e os ENCAIXES: o ditado segura o envio agora.
    pub(super) fn ditado_bloqueia_envio(&self) -> bool {
        controle::bloqueia_envio(self.ag.ditado.controle.estado())
    }

    /// O campo do compositor fica congelado enquanto o ditado trabalha (`freezesEditor`).
    pub(super) fn ditado_congela_editor(&self) -> bool {
        self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono == DONO_COMPOSITOR) && self.ditado_bloqueia_envio()
    }

    /// Enviar durante o ditado: para, espera o texto entrar e envia (`submitAfterDictation`). `true` = o envio ficou
    /// para depois do ditado.
    pub(super) fn ditado_enviar_depois(&mut self, ctx: &egui::Context) -> bool {
        if !self.ditado_bloqueia_envio() || self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono != DONO_COMPOSITOR) {
            return false;
        }
        if self.ag.ditado.controle.estado().fase == Fase::Preparando {
            return true;
        }
        self.ag.ditado.enviar_depois = true;
        ctx.data_mut(|d| d.insert_temp(Id::new(crate::t3::paridade_b::ditado_origem::CHAVE_ORIGEM), self.current.clone())); // ENCAIXE paridade-b: T3 #40553
        if self.ag.ditado.controle.estado().fase == Fase::Gravando {
            self.parar_ditado(ctx);
        }
        true
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Efeitos do controlador
    // ----------------------------------------------------------------------------------------------------------------

    fn executar_sem_ctx(&mut self, efeitos: Vec<Efeito>) {
        for e in efeitos {
            match e {
                Efeito::Liberar => self.liberar_captura(),
                Efeito::Apagar(p) => {
                    std::thread::spawn(move || {
                        let _ = std::fs::remove_file(p);
                    });
                }
                _ => {}
            }
        }
    }

    fn liberar_captura(&mut self) {
        self.ag.ditado.ao_vivo = None;
        if let Some(c) = self.ag.ditado.captura.take() {
            std::thread::spawn(move || drop(c));
        }
        self.ag.ditado.gravando_desde = None;
    }

    fn opcoes_da_gravacao(&mut self) -> Opcoes {
        let prefs = self.prefs_voz();
        let idioma = self.padroes().voice_language;
        let vocab = self.vocabulario_da_gravacao(&prefs);
        let dica = limpeza::dica_para_o_modelo(&vocab);
        Opcoes { idioma: if idioma == "auto" { String::new() } else { idioma }, traduzir: prefs.traduzir, filtrar_silencio: prefs.filtrar_silencio, prompt: dica.clone(), hotwords: dica, palavras: false }
    }

    /// O vocabulário de uma gravação (`resolveSpeechVocabulary`): a frase de correção e o nome do projeto como dicas,
    /// o dicionário do projeto e o pessoal.
    fn vocabulario_da_gravacao(&self, prefs: &PrefsVoz) -> Vec<limpeza::Termo> {
        let projeto = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone()).unwrap_or_default();
        let do_projeto = prefs.dicionarios_de_projeto.get(&self.project).cloned().unwrap_or_default();
        let mut dicas: Vec<&str> = Vec::new();
        if !prefs.frase_correcao.trim().is_empty() {
            dicas.push(&prefs.frase_correcao);
        }
        if !projeto.trim().is_empty() {
            dicas.push(&projeto);
        }
        limpeza::vocabulario(&prefs.dicionario, &do_projeto, &dicas)
    }

    fn pasta_do_ditado() -> PathBuf {
        std::env::temp_dir().join("rizoma-ditado")
    }

    fn executar(&mut self, ctx: &egui::Context, efeitos: Vec<Efeito>) {
        for e in efeitos {
            match e {
                Efeito::Preparar { op } => self.efeito_preparar(ctx, op),
                Efeito::AbrirMicrofone { op } => self.efeito_abrir(ctx, op),
                Efeito::Transcrever { op, gravacao } => self.efeito_transcrever(ctx, op, gravacao),
                Efeito::Limpar { op, texto } => {
                    let prefs = self.prefs_voz();
                    let idioma = self.padroes().voice_language;
                    let limpo = limpeza::arrumar(&texto, &prefs.frase_correcao, &idioma);
                    let dono = self.ag.ditado.controle.dono().map(str::to_owned);
                    let atual = dono.and_then(|d| self.rascunho_do(ctx, &d));
                    let mais = self.ag.ditado.controle.limpo(op, Ok(limpo), atual);
                    self.executar(ctx, mais);
                }
                Efeito::Inserir { dono, texto, selecao } => {
                    self.inserir(ctx, &dono, texto, selecao);
                    self.ag.ditado.alvo = None;
                    self.descarregar_se_preciso(ctx, false);
                }
                Efeito::Liberar => {
                    self.liberar_captura();
                    if self.ag.ditado.controle.estado().fase != Fase::Gravando {
                        self.ag.ditado.parcial = None;
                    }
                    self.descarregar_se_preciso(ctx, false);
                }
                Efeito::Apagar(p) => {
                    std::thread::spawn(move || {
                        let _ = std::fs::remove_file(p);
                    });
                }
                Efeito::AvisarLimpezaFalhou => self.notice(controle::mensagens::LIMPEZA_FALHOU, true),
            }
        }
        if !self.ditado_bloqueia_envio() {
            self.ag.ditado.parcial = None;
            if self.ag.ditado.controle.estado().fase == Fase::Parado {
                self.ag.ditado.alvo = None;
            }
        }
        ctx.request_repaint();
    }

    fn efeito_preparar(&mut self, ctx: &egui::Context, op: u64) {
        let Some((_, pasta_modelo)) = self.modelo_ativo() else {
            let e = self.ag.ditado.controle.preparado(op, Err(Falha::de_configuracao(voz::SEM_MODELO, controle::CodigoErro::Indisponivel)));
            self.executar(ctx, e);
            return;
        };
        let python = self.python_do_ditado();
        let candidatos = self.candidatos_python();
        let sabe = self.ag.ditado.diagnostico.as_ref().is_some_and(|d| d.faster_whisper.is_some());
        let aceleracao = self.prefs_voz().aceleracao.argumento().to_owned();
        let idioma = self.padroes().voice_language;
        let motor = self.ag.ditado.motor.clone();
        let c2 = ctx.clone();
        self.background(
            ctx,
            move || -> std::result::Result<String, Falha> {
                let modelo = pasta_modelo.display().to_string();
                let mut guarda = super::carga_bg::trava(&motor);
                let serve = guarda.as_mut().is_some_and(|m| m.modelo == modelo && m.aceleracao == aceleracao && m.vivo());
                if !serve {
                    if let Some(velho) = guarda.take() {
                        velho.fechar();
                    }
                    let python = if sabe { python } else { voz::diagnosticar_candidatos(&candidatos).python_exe.unwrap_or(python) };
                    let config = voz::preparar(&python, Some(pasta_modelo)).map_err(|e| Falha::de_configuracao(e, controle::CodigoErro::Indisponivel))?;
                    let m = Motor::abrir(&config.python, &config.modelo, &aceleracao, &Self::pasta_do_ditado()).map_err(|e| Falha::nova(e, controle::CodigoErro::NaoComecou))?;
                    *guarda = Some(m);
                }
                Ok(if idioma.is_empty() { "auto".into() } else { idioma })
            },
            move |d, r| {
                let e = d.ag.ditado.controle.preparado(op, r);
                d.executar(&c2, e);
            },
        );
    }

    fn efeito_abrir(&mut self, ctx: &egui::Context, op: u64) {
        let ordem = microfones::ordem(&self.prefs_voz().microfones, "");
        let redesenhar = ctx.clone();
        let c2 = ctx.clone();
        let pedido = novo_pedido_de_microfones(ctx);
        self.background(
            ctx,
            move || {
                let vistos = captura::listar();
                let ordem = microfones::lembrar(&ordem, &vistos);
                let id = microfones::id_preferido(&ordem, &vistos);
                (captura::iniciar(captura::Fonte::Microfone(id), false, move || redesenhar.request_repaint_after(Duration::from_millis(40))), ordem, vistos)
            },
            move |d, (r, ordem, vistos)| {
                let mut p = d.prefs_voz();
                if p.microfones != ordem {
                    p.microfones = ordem;
                    d.salvar_prefs_voz(p);
                }
                if pedido_de_microfones_vale(&c2, pedido) {
                    d.ag.ditado.dispositivos = Some(vistos);
                }
                let ctx = c2;
                let dono = d.ag.ditado.controle.dono().map(str::to_owned);
                let atual = dono.and_then(|x| d.rascunho_do(&ctx, &x));
                let arquivo = Self::pasta_do_ditado().join(format!("ditado-{op}-{}.wav", crate::threads::now_ms()));
                let (resultado, captura) = match r {
                    Ok(c) => (Ok(Some(arquivo.clone())), Some(c)),
                    Err(f) => (Err(f), None),
                };
                let e = d.ag.ditado.controle.microfone_aberto(op, resultado, atual);
                if d.ag.ditado.controle.estado().fase == Fase::Gravando
                    && let Some(c) = captura
                {
                    d.ag.ditado.arquivo = Some(arquivo);
                    d.ag.ditado.gravando_desde = Some(c.desde);
                    if d.prefs_voz().ao_vivo {
                        let mut opcoes = d.opcoes_da_gravacao();
                        opcoes.filtrar_silencio = true;
                        let vivo = ao_vivo::iniciar(c.audio.clone(), d.ag.ditado.motor.clone(), opcoes, {
                            let ctx = ctx.clone();
                            move || ctx.request_repaint()
                        });
                        d.ag.ditado.parcial = Some(vivo.parcial());
                        d.ag.ditado.ao_vivo = Some(vivo);
                    }
                    d.ag.ditado.captura = Some(c);
                } else if let Some(c) = captura {
                    std::thread::spawn(move || drop(c));
                }
                d.executar(&ctx, e);
            },
        );
    }

    fn efeito_transcrever(&mut self, ctx: &egui::Context, op: u64, gravacao: Option<PathBuf>) {
        let opcoes = self.opcoes_da_gravacao();
        let prefs = self.prefs_voz();
        // T3 #39884: as dicas (nome do projeto, frase de correção) só ajudam o reconhecimento; o corretor usa só os
        // dicionários, para não trocar a caixa de palavras comuns iguais ao nome do projeto.
        let vocab = limpeza::vocabulario_para_corrigir(&prefs.dicionario, &prefs.dicionarios_de_projeto.get(&self.project).cloned().unwrap_or_default());
        let idioma = self.padroes().voice_language;
        let motor = self.ag.ditado.motor.clone();
        // O microfone é liberado antes de transcrever.
        let captura = self.ag.ditado.captura.take();
        let ao_vivo = self.ag.ditado.ao_vivo.take();
        self.ag.ditado.gravando_desde = None;
        let arquivo = gravacao.clone().or_else(|| self.ag.ditado.arquivo.clone());
        let c2 = ctx.clone();
        self.background(
            ctx,
            move || -> std::result::Result<String, Falha> {
                let falha = |e: String| Falha::nova(e, controle::CodigoErro::TranscricaoFalhou);
                let audio = match (&gravacao, captura) {
                    (Some(wav), _) => audio::carregar_16k(wav).map_err(falha)?,
                    (None, Some(c)) => c.parar(),
                    (None, None) => return Err(Falha::nova(controle::mensagens::NAO_TERMINOU, controle::CodigoErro::NaoTerminou)),
                };
                if gravacao.is_none()
                    && let Some(a) = &arquivo
                {
                    let _ = std::fs::create_dir_all(Self::pasta_do_ditado());
                    let _ = std::fs::write(a, audio::wav_16k(&audio));
                }
                let vivo = ao_vivo.map(AoVivo::terminar).and_then(|r| r.ok()).filter(|t| !t.trim().is_empty());
                let bruto = match vivo {
                    Some(t) => t,
                    None => {
                        let mut guarda = super::carga_bg::trava(&motor);
                        let m = guarda.as_mut().ok_or_else(|| falha("O motor de voz fechou.".into()))?;
                        m.transcrever(&audio, &opcoes).map_err(falha)?.texto
                    }
                };
                let mut texto = bruto;
                if prefs.remover_preenchimento {
                    texto = limpeza::remover_preenchimento(&texto, &idioma, &prefs.frase_correcao);
                }
                Ok(limpeza::corrigir(&texto, &vocab))
            },
            move |d, r| {
                let ctx = c2;
                let limpar = d.prefs_voz().limpar;
                let dono = d.ag.ditado.controle.dono().map(str::to_owned);
                let atual = dono.and_then(|x| d.rascunho_do(&ctx, &x));
                let falhou = r.is_err();
                let e = d.ag.ditado.controle.transcrito(op, r, limpar, atual);
                if !falhou || !d.ag.ditado.controle.tem_retida() {
                    d.ag.ditado.arquivo = None;
                }
                if falhou {
                    d.ag.ditado.enviar_depois = false;
                }
                d.executar(&ctx, e);
            },
        );
    }

    /// "Logo depois de cada ditado" fecha o motor ao terminar; os outros prazos são vigiados em `ditado_quadro`.
    fn descarregar_se_preciso(&mut self, ctx: &egui::Context, por_tempo: bool) {
        if self.ditado_bloqueia_envio() || self.ag.ditado.descarregando {
            return;
        }
        let limite = self.prefs_voz().descarregar.segundos();
        // No quadro: se um trabalho em segundo plano segura o motor (abrindo o modelo, transcrevendo), tenta no próximo.
        let Some(guarda) = super::carga_bg::tentar(&self.ag.ditado.motor) else { return };
        let usado = guarda.as_ref().map(|m| m.usado.elapsed().as_secs());
        drop(guarda);
        let Some(usado) = usado else { return };
        let agora = if por_tempo { crate::t3::voz::motor::hora_de_descarregar(usado, limite) } else { limite == Some(0) };
        if agora {
            self.ag.ditado.descarregando = true;
            let motor = self.ag.ditado.motor.clone();
            self.background(
                ctx,
                move || {
                    if let Some(m) = super::carga_bg::trava(&motor).take() {
                        m.fechar();
                    }
                },
                |d, _| d.ag.ditado.descarregando = false,
            );
        }
    }

    // ----------------------------------------------------------------------------------------------------------------
    // A cada quadro
    // ----------------------------------------------------------------------------------------------------------------

    /// Vigia a captura, o atalho (Esc, soltar no modo segurar, Enter = ditar e enviar), o descarregar do modelo e o
    /// indicador global. Chamado uma vez por quadro (ENCAIXE em `desktop.rs`).
    pub(super) fn ditado_quadro(&mut self, ctx: &egui::Context) {
        // Sinais da captura: teto de 5 minutos ou microfone que caiu.
        if let Some(sinal) = self.ag.ditado.captura.as_ref().and_then(Captura::sinal) {
            match sinal {
                Sinal::Teto => self.parar_ditado(ctx),
                Sinal::Falha(f) => {
                    let e = self.ag.ditado.controle.interromper(Some(f));
                    self.ag.ditado.enviar_depois = false;
                    self.executar(ctx, e);
                }
            }
        }
        // O consentimento mudou no meio (outra janela, outro lugar): a gravação é abandonada.
        if let (Some(id), Some(p)) = (self.ag.ditado.concessao.clone(), self.ag.ditado.prefs.clone())
            && self.ditado_bloqueia_envio()
            && !preferencias::concessao_vale(&p.escolha, &id)
        {
            self.cancelar_ditado(ctx);
        }
        let fase = self.ag.ditado.controle.estado().fase;
        // Modo segurar/automático: soltar a tecla conclui.
        if let Some(press) = self.ag.ditado.atalho {
            let solta = ctx.input(|i| !(i.key_down(egui::Key::D) && i.modifiers.command && i.modifiers.shift));
            if solta {
                self.ag.ditado.atalho = None;
                let segurou = press.desde.elapsed().as_millis() as u64;
                if preferencias::termina_ao_soltar(press.modo, segurou) {
                    match fase {
                        Fase::Gravando => self.parar_ditado(ctx),
                        // Soltou antes de o microfone abrir: conclui assim que abrir.
                        Fase::Preparando => self.ag.ditado.atalho = Some(Pressionado { desde: press.desde, modo: ModoAtalho::Hold }),
                        _ => {}
                    }
                }
            }
        }
        if !matches!(fase, Fase::Parado | Fase::Erro) {
            // Esc cancela (fora das janelas que usam o Esc para fechar).
            if self.t3.palette.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.cancelar_ditado(ctx);
                return;
            }
            // Enter durante o ditado do compositor: para, insere e envia.
            if self.ditado_congela_editor() && fase != Fase::Preparando && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                self.ditado_enviar_depois(ctx);
            }
        }
        if fase == Fase::Gravando {
            let agora = Instant::now();
            if self.ag.ditado.ultimo_nivel.is_none_or(|t| agora.duration_since(t) >= Duration::from_millis(50)) {
                let n = self.ag.ditado.captura.as_ref().map(Captura::nivel).unwrap_or(0.0);
                self.ag.ditado.niveis.push(n);
                if self.ag.ditado.niveis.len() > BARRAS {
                    self.ag.ditado.niveis.remove(0);
                }
                self.ag.ditado.ultimo_nivel = Some(agora);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if fase == Fase::Parado && super::carga_bg::tentar(&self.ag.ditado.motor).is_some_and(|m| m.is_some()) {
            self.descarregar_se_preciso(ctx, true);
            ctx.request_repaint_after(Duration::from_secs(15));
        }
        // Pedidos pendentes de campos que saíram da tela continuam esperando; o assistente e o indicador.
        self.assistente_ui(ctx);
        self.indicador_global(ctx);
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Telas
    // ----------------------------------------------------------------------------------------------------------------

    /// A prévia do texto ao vivo dentro do compositor, abaixo do campo (a caixa "Live transcription" do T3).
    pub(super) fn ditado_indicador(&mut self, ui: &mut Ui) {
        if !self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono == DONO_COMPOSITOR) {
            return;
        }
        let Some(p) = self.ag.ditado.parcial.as_ref().and_then(|p| super::carga_bg::tentar(p).map(|g| g.clone())) else { return };
        if p.texto().is_empty() {
            return;
        }
        ui.add_space(espaco::XS);
        previa(ui, &p, "Transcrição ao vivo");
        ui.add_space(espaco::S);
    }

    /// Só nas capturas (`RIZOMA_PREVIEW_T3=ditado`): a pílula gravando no compositor, com uma onda de exemplo e sem
    /// abrir o microfone (os efeitos do controlador não rodam).
    #[cfg(feature = "preview")]
    pub(super) fn ditado_de_previa(&mut self) {
        self.ag.ditado.alvo = Some(Alvo { dono: DONO_COMPOSITOR.into(), rotulo: "Conversa nova".into() });
        let c = &mut self.ag.ditado.controle;
        c.comecar(Some(Rascunho::no_fim(DONO_COMPOSITOR, "")));
        let op = c.op();
        c.preparado(op, Ok("pt".into()));
        c.microfone_aberto(op, Ok(None), Some(Rascunho::no_fim(DONO_COMPOSITOR, "")));
        self.ag.ditado.gravando_desde = Some(Instant::now());
        self.ag.ditado.niveis = (0..BARRAS).map(|i| 0.35 + 0.6 * ((i as f32 * 0.7).sin().abs())).collect();
    }

    /// O microfone do rodapé do compositor; enquanto o ditado trabalha, a pílula ocupa o lugar dele.
    pub(super) fn botao_microfone(&mut self, ui: &mut Ui) {
        self.ag.ditado.quadro_compositor = ui.ctx().cumulative_frame_nr();
        let estado = self.ag.ditado.controle.estado().clone();
        let meu = self.ag.ditado.alvo.as_ref().is_none_or(|a| a.dono == DONO_COMPOSITOR);
        if estado.ativo() && meu {
            if let Some(pedido) = self.pilula(ui, &estado, false) {
                self.atender(ui.ctx(), pedido, DONO_COMPOSITOR);
            }
            return;
        }
        let ocupado = estado.ativo() && !meu;
        // v0.2.2: o microfone do vídeo, em botão redondo escuro com contorno.
        let r = super::t3::botao_redondo(ui, Icon::Mic, super::t3::REDONDO, false, false, !ocupado);
        let r = labeled(r, NOME_MIC).on_hover_text(dica_do_microfone(ocupado));
        if r.clicked() && !ocupado {
            let alvo = Alvo { dono: DONO_COMPOSITOR.into(), rotulo: self.rotulo_do_compositor() };
            let ctx = ui.ctx().clone();
            self.comecar_ditado_em(&ctx, alvo);
        }
    }

    fn atender(&mut self, ctx: &egui::Context, pedido: Pedido, dono: &str) {
        match pedido {
            Pedido::Cancelar => self.cancelar_ditado(ctx),
            Pedido::Concluir => self.parar_ditado(ctx),
            Pedido::Pular => self.pular_limpeza(ctx),
            Pedido::Acao => match self.ag.ditado.controle.estado().acao {
                Some(AcaoErro::Configuracoes) => {
                    self.cancelar_ditado(ctx);
                    self.abrir_secao_voz();
                }
                _ => {
                    let rotulo = self.ag.ditado.alvo.as_ref().map(|a| a.rotulo.clone()).unwrap_or_else(|| self.rotulo_do_compositor());
                    self.comecar_ditado_em(ctx, Alvo { dono: dono.into(), rotulo });
                }
            },
        }
    }

    /// A cápsula de cada fase (`ComposerSpeechRecordingPill` e `VoiceInputErrorPill`).
    /// v0.2.2: o desenho do vídeo (q_021): pílula preta com contorno fino; gravando, ponto branco, tempo tabular, onda
    /// de barrinhas brancas, ✕ redondo escuro e ✓ redondo branco à direita. As outras fases usam a mesma cápsula, com
    /// o ✕ sempre na ponta direita.
    fn pilula(&mut self, ui: &mut Ui, estado: &Estado, compacta: bool) -> Option<Pedido> {
        let h = if compacta { altura::PEQUENO } else { PILULA_ALTURA };
        let botao = if compacta { altura::MICRO } else { PILULA_BOTAO };
        let folga = (h - botao) / 2.0;
        let erro = estado.fase == Fase::Erro;
        let gravando = estado.fase == Fase::Gravando;
        let texto = if erro { estado.codigo.map(|c| c.rotulo()).unwrap_or("O ditado falhou").to_owned() } else { frase_da_fase(estado).unwrap_or_default() };
        let acao = if erro { acao_do_erro(estado) } else { None };
        let galeria = |s: &str, tam: f32, cor: Color32, ui: &Ui| ui.painter().layout_no_wrap(s.to_owned(), FontId::proportional(tam), cor);
        let largura_texto = galeria(&texto, tipo::CONTROLE, c_muted(), ui).size().x.min(220.0);
        let largura_acao = acao.map(|a| galeria(a, tipo::CONTROLE, c_ink(), ui).size().x + 20.0).unwrap_or(0.0);
        let largura_pular = galeria("Pular", tipo::CONTROLE, c_ink(), ui).size().x + 20.0;
        let onda_largura = if compacta { 48.0 } else { PILULA_ONDA };
        let (fonte_tempo, largura_tempo) = if compacta { (tipo::META, 30.0) } else { (tipo::CORPO, 36.0) };
        // Recuo esquerdo de 32 px de vídeo (≈ 14) antes do ponto; à direita, os botões a `folga` da borda.
        let inicio = if compacta { 8.0 } else { 14.0 };
        let miolo = if gravando {
            PONTO + 9.0 + largura_tempo + 8.0 + onda_largura + 8.0 + botao + 6.0 + botao
        } else if erro {
            14.0 + 6.0 + largura_texto + 6.0 + if acao.is_some() { largura_acao + 6.0 } else { 0.0 } + 2.0 + botao
        } else {
            16.0 + 8.0 + largura_texto + 8.0 + if estado.fase == Fase::Limpando { largura_pular + 6.0 } else { 0.0 } + botao
        };
        let largura = inicio + miolo + folga;
        let (rect, _) = ui.allocate_exact_size(vec2(largura, h), Sense::hover());
        let raio = (h / 2.0) as u8;
        // Preta de verdade (o vídeo põe a ilha em `#000` sobre o cartão), contorno fino; o erro só tinge a borda.
        let borda = if erro { mix(c_line(), c_perigo(), 0.45) } else { mix(c_card(), c_ink(), 0.14) };
        ui.painter().rect(rect, raio, c_paper(), Stroke::new(1.0_f32, borda), StrokeKind::Inside);
        let mut pedido = None;
        let mut x = rect.left() + inicio;
        let cy = rect.center().y;
        let botao_cancelar = |ui: &mut Ui, x: f32, pedido: &mut Option<Pedido>| {
            let r_x = Rect::from_center_size(pos2(x + botao / 2.0, cy), Vec2::splat(botao));
            let resp = ui.interact(r_x, ui.id().with(("ditado-x", compacta)), Sense::click());
            super::visual::pintar_botao_redondo(ui, &resp, r_x, Icon::Close, false);
            if resp.has_focus() {
                ui.painter().circle_stroke(r_x.center(), botao / 2.0 + 1.0, Stroke::new(1.5_f32, c_foco()));
            }
            let dica_x = if erro { "Dispensar (Esc)" } else { "Cancelar o ditado (Esc)" };
            if labeled(resp, if erro { "Dispensar o erro do ditado" } else { "Cancelar o ditado" }).on_hover_text(dica_x).clicked() {
                *pedido = Some(Pedido::Cancelar);
            }
        };
        if gravando {
            // O ponto acende e apaga devagar enquanto grava, como no vídeo.
            let s = self.ag.ditado.gravando_desde.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
            let pulso = if self.motion_on { 0.55 + 0.45 * (s * std::f32::consts::PI).cos().abs() } else { 1.0 };
            ui.painter().circle_filled(pos2(x + PONTO / 2.0, cy), PONTO / 2.0, c_ink().gamma_multiply(pulso));
            x += PONTO + 9.0;
            let r_tempo = Rect::from_min_size(pos2(x, cy - 10.0), vec2(largura_tempo, 20.0));
            ui.painter().text(pos2(x, cy), Align2::LEFT_CENTER, tempo(s as u64), FontId::proportional(fonte_tempo), c_ink());
            ui.interact(r_tempo, ui.id().with(("ditado-tempo", compacta)), Sense::hover())
                .on_hover_text(format!("Até {} por gravação", tempo(controle::LIMITE_GRAVACAO_S)));
            x += largura_tempo + 8.0;
            let onda = Rect::from_min_size(pos2(x, cy - h * 0.3), vec2(onda_largura, h * 0.6));
            onda_de_nivel(ui, onda, &self.ag.ditado.niveis, !self.motion_on);
            x += onda_largura + 8.0;
            botao_cancelar(ui, x, &mut pedido);
            x += botao + 6.0;
            let r_ok = Rect::from_center_size(pos2(x + botao / 2.0, cy), Vec2::splat(botao));
            let resp = ui.interact(r_ok, ui.id().with(("ditado-ok", compacta)), Sense::click());
            super::visual::pintar_botao_redondo(ui, &resp, r_ok, Icon::Check, true);
            if labeled(resp, "Concluir o ditado").on_hover_text(format!("Concluir o ditado ({ATALHO})")).clicked() {
                pedido = Some(Pedido::Concluir);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        } else if erro {
            icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, cy), Vec2::splat(14.0)), Icon::Alert, c_perigo());
            x += 14.0 + 6.0;
            let r_txt = Rect::from_min_size(pos2(x, cy - 9.0), vec2(largura_texto, 18.0));
            ui.painter().with_clip_rect(r_txt).text(pos2(x, cy), Align2::LEFT_CENTER, &texto, FontId::proportional(tipo::CONTROLE), c_ink());
            let completo = estado.erro.clone().unwrap_or_default();
            labeled(ui.interact(r_txt, ui.id().with(("ditado-erro", compacta)), Sense::hover()), &texto).on_hover_text(completo);
            x += largura_texto + 6.0;
            if let Some(a) = acao {
                let r_a = Rect::from_min_size(pos2(x, cy - botao / 2.0), vec2(largura_acao, botao));
                let resp = ui.interact(r_a, ui.id().with(("ditado-acao", compacta)), Sense::click());
                let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                ui.painter().rect(r_a, (botao / 2.0) as u8, mix(c_ink(), c_muted(), 0.25 * hover), Stroke::NONE, StrokeKind::Inside);
                ui.painter().text(r_a.center(), Align2::CENTER_CENTER, a, FontId::proportional(tipo::CONTROLE), c_paper());
                // O nome acessível do T3 (`aria-label`): "Open voice settings", "Retry transcription", "Record again".
                let nome = match estado.acao {
                    Some(AcaoErro::Configuracoes) => "Abrir as configurações de voz",
                    _ if estado.codigo == Some(controle::CodigoErro::TranscricaoFalhou) => "Tentar a transcrição de novo",
                    _ => "Gravar de novo",
                };
                if labeled(resp, nome).clicked() {
                    pedido = Some(Pedido::Acao);
                }
                x += largura_acao + 6.0;
            }
            x += 2.0;
            botao_cancelar(ui, x, &mut pedido);
        } else {
            super::t3::giro(ui, pos2(x + 8.0, cy), 14.0, c_muted());
            x += 16.0 + 8.0;
            let r_txt = Rect::from_min_size(pos2(x, cy - 9.0), vec2(largura_texto, 18.0));
            ui.painter().with_clip_rect(r_txt).text(pos2(x, cy), Align2::LEFT_CENTER, &texto, FontId::proportional(tipo::CONTROLE), c_muted());
            labeled(ui.interact(r_txt, ui.id().with(("ditado-fase", compacta)), Sense::hover()), &texto);
            x += largura_texto + 8.0;
            if estado.fase == Fase::Limpando {
                let r_p = Rect::from_min_size(pos2(x, cy - botao / 2.0), vec2(largura_pular, botao));
                let resp = ui.interact(r_p, ui.id().with(("ditado-pular", compacta)), Sense::click());
                let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                ui.painter().rect(r_p, (botao / 2.0) as u8, mix(c_paper(), c_ink(), 0.06 * hover), Stroke::new(1.0_f32, super::t3::c_contorno()), StrokeKind::Inside);
                ui.painter().text(r_p.center(), Align2::CENTER_CENTER, "Pular", FontId::proportional(tipo::CONTROLE), c_ink());
                if labeled(resp, "Pular a limpeza").clicked() {
                    pedido = Some(Pedido::Pular);
                }
                x += largura_pular + 6.0;
            }
            botao_cancelar(ui, x, &mut pedido);
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        }
        pedido
    }

    /// Enquanto o campo que grava está fora da tela, a pílula aparece no alto, com o nome do rascunho para voltar a ele
    /// (`GlobalVoiceInputIndicator`).
    fn indicador_global(&mut self, ctx: &egui::Context) {
        let estado = self.ag.ditado.controle.estado().clone();
        let Some(alvo) = self.ag.ditado.alvo.clone() else { return };
        if !estado.ativo() {
            return;
        }
        let quadro = ctx.cumulative_frame_nr();
        let compositor_a_vista = alvo.dono == DONO_COMPOSITOR && quadro.saturating_sub(self.ag.ditado.quadro_compositor) <= 1;
        let campo_a_vista = alvo.dono != DONO_COMPOSITOR && self.ag.ditado.campos.contains_key(&alvo.dono);
        if compositor_a_vista || campo_a_vista || self.entrada.is_some() {
            return;
        }
        let mut pedido = None;
        let mut voltar = false;
        egui::Area::new(Id::new("ditado-indicador-global"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, vec2(0.0, 12.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(c_bright())
                    .stroke(Stroke::new(1.0_f32, c_line()))
                    .corner_radius(raio::BOLHA + 4)
                    .shadow(Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::BLACK.gamma_multiply(0.18) })
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = espaco::XS;
                            let rotulo: String = alvo.rotulo.chars().take(40).collect();
                            let r = ui.add(egui::Button::new(RichText::new(rotulo).size(tipo::CONTROLE).color(c_ink())).frame(false).min_size(vec2(0.0, altura::CONTROLE)));
                            if labeled(r, "Voltar ao rascunho que está ditando").on_hover_text("Voltar ao rascunho").clicked() {
                                voltar = true;
                            }
                            pedido = self.pilula(ui, &estado, false);
                        });
                    });
            });
        if voltar {
            self.page = Page::Home;
            self.t3.focus_composer = true;
        }
        if let Some(p) = pedido {
            self.atender(ctx, p, &alvo.dono);
        }
    }

    /// Microfone e pílula compactos para um campo de texto simples (`useTextFieldSpeech`). `id` é o do `TextEdit`
    /// (para ler o cursor). Devolve `true` se o texto mudou.
    pub(super) fn ditado_campo(&mut self, ui: &mut Ui, dono: &str, rotulo: &str, texto: &mut String, id: Id) -> bool {
        let mut mudou = false;
        if let Some((novo, selecao)) = self.ag.ditado.pendentes.remove(dono) {
            *texto = novo;
            let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(selecao.0))));
            st.store(ui.ctx(), id);
            ui.ctx().memory_mut(|m| m.request_focus(id));
            mudou = true;
        }
        let n = texto.chars().count();
        let selecao = egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range()).map(|r| (r.primary.index.min(r.secondary.index).min(n), r.primary.index.max(r.secondary.index).min(n))).unwrap_or((n, n));
        self.ag.ditado.campos.insert(dono.to_owned(), Rascunho { dono: dono.into(), texto: texto.clone(), selecao });
        let estado = self.ag.ditado.controle.estado().clone();
        let meu = self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono == dono);
        if estado.ativo() && meu {
            if let Some(p) = self.ag.ditado.parcial.as_ref().and_then(|p| super::carga_bg::tentar(p).map(|g| g.clone())).filter(|p| !p.texto().is_empty()) {
                previa(ui, &p, "Transcrição ao vivo");
            }
            if let Some(pedido) = self.pilula(ui, &estado, true) {
                self.atender(ui.ctx(), pedido, dono);
            }
        } else {
            let ocupado = estado.ativo();
            let r = labeled(botao_icone(ui, Icon::Mic, altura::PEQUENO, !ocupado), NOME_MIC).on_hover_text(if ocupado { "Outro campo está ditando".to_owned() } else { format!("Ditar por voz ({ATALHO})") });
            if r.clicked() && !ocupado {
                let ctx = ui.ctx().clone();
                self.comecar_ditado_em(&ctx, Alvo { dono: dono.into(), rotulo: rotulo.into() });
            }
        }
        mudou
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Assistente do primeiro uso
    // ----------------------------------------------------------------------------------------------------------------

    fn abrir_assistente(&mut self, ctx: &egui::Context, alvo: Alvo) {
        let instalado = self.modelo_ativo().map(|(m, _)| m);
        let modelo = instalado.unwrap_or_else(|| modelos::por_id("small").unwrap_or(&modelos::CATALOGO[0]));
        let passo = if instalado.is_some() { 1 } else { 0 };
        self.ag.ditado.assistente = Some(Assistente { passo, modelo, alvo });
        if self.ag.ditado.dispositivos.is_none() {
            self.atualizar_microfones_em_fundo(&ctx);
        }
    }

    fn atualizar_microfones_em_fundo(&mut self, ctx: &egui::Context) {
        if self.ag.ditado.listando {
            return;
        }
        self.ag.ditado.listando = true;
        let pedido = novo_pedido_de_microfones(ctx);
        let c2 = ctx.clone();
        self.background(ctx, captura::listar, move |d, lista| {
            d.ag.ditado.listando = false;
            if !pedido_de_microfones_vale(&c2, pedido) {
                return;
            }
            let mut p = d.prefs_voz();
            let ordem = microfones::lembrar(&microfones::ordem(&p.microfones, ""), &lista);
            if ordem != p.microfones {
                p.microfones = ordem;
                d.salvar_prefs_voz(p);
            }
            d.ag.ditado.dispositivos = Some(lista);
        });
    }

    fn assistente_ui(&mut self, ctx: &egui::Context) {
        let Some(a) = self.ag.ditado.assistente.as_ref() else { return };
        let (passo, modelo, alvo) = (a.passo, a.modelo, a.alvo.clone());
        let progresso = self.ag.ditado.downloads.get(modelo.id).cloned();
        let falha = self.ag.ditado.falhas.get(modelo.id).cloned();
        let pronto_agora = progresso.is_none() && self.instalados().iter().any(|(id, _)| *id == modelo.id);
        if passo == 0 && pronto_agora {
            if let Some(a) = self.ag.ditado.assistente.as_mut() {
                a.passo = 1;
            }
        }
        let mut fechar = false;
        let mut baixar = false;
        let mut cancelar = false;
        let mut comecar = false;
        let mut configuracoes = false;
        let dispositivos = self.ag.ditado.dispositivos.clone().unwrap_or_default();
        let mut prefs = self.prefs_voz();
        let ordem = microfones::ordem(&prefs.microfones, "");
        let preferido = microfones::preferido(&ordem, &dispositivos);
        let mut escolhido = None;
        let modal = egui::Modal::new(Id::new("ditado-assistente")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = espaco::S;
            let (titulo, descricao) = if passo == 0 {
                ("Configurar o ditado", "Baixe um modelo de voz uma vez. Seu áudio é transcrito neste computador e não sai dele.")
            } else {
                ("O ditado está pronto", "Escolha um microfone e comece a falar.")
            };
            ui.label(bold(titulo, tipo::TITULO_SECAO, c_ink()));
            ui.label(RichText::new(descricao).size(tipo::SECUNDARIO).color(c_muted()));
            ui.add_space(espaco::XS);
            if passo == 0 {
                Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).inner_margin(Margin::same(espaco::M as i8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(bold(modelo.nome, tipo::CORPO, c_ink()));
                        if modelo.recomendado {
                            tag(ui, "Recomendado", c_ink().gamma_multiply(0.08), c_ink());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(modelos::formatar_bytes(modelo.tamanho())).size(tipo::SECUNDARIO).color(c_muted())));
                    });
                    ui.label(RichText::new(format!("Português: {} · {}", modelo.qualidade_pt, modelo.velocidade)).size(tipo::SECUNDARIO).color(c_muted()));
                    if let Some(p) = &progresso {
                        let pct = modelos::percentual(p.feito.load(Ordering::Relaxed), modelo.tamanho());
                        ui.add(egui::ProgressBar::new(pct as f32 / 100.0).desired_height(6.0).fill(c_ink()));
                        ui.label(RichText::new(if pct == 0 { "Começando o download…".to_owned() } else { format!("{pct}% baixado") }).size(tipo::META).color(c_muted()));
                        ui.ctx().request_repaint_after(Duration::from_millis(250));
                    }
                });
                if let Some(f) = &falha {
                    ui.label(RichText::new(f).size(tipo::SECUNDARIO).color(c_perigo()));
                }
            } else {
                ui.label(RichText::new("Microfone").size(tipo::CONTROLE).color(c_ink()));
                let nome_atual = microfones::nome(&preferido, &dispositivos);
                egui::ComboBox::from_id_salt("ditado-assistente-mic").width(ui.available_width()).selected_text(nome_atual).show_ui(ui, |ui| {
                    if ui.selectable_label(preferido == microfones::PADRAO, "Padrão do sistema").clicked() {
                        escolhido = Some(microfones::PADRAO);
                    }
                    for d in &dispositivos {
                        let e = microfones::Entrada::Device { id: d.id.clone(), label: d.nome.clone() };
                        if ui.selectable_label(preferido == e, &d.nome).clicked() {
                            escolhido = Some(e);
                        }
                    }
                });
                if dispositivos.is_empty() && self.ag.ditado.dispositivos.is_some() {
                    ui.label(RichText::new("O Windows não listou microfone; o padrão do sistema continua valendo.").size(tipo::META).color(c_muted()));
                }
            }
            ui.add_space(espaco::S);
            ui.horizontal(|ui| {
                if passo == 0 {
                    if small_btn(ui, "Outros modelos").clicked() {
                        configuracoes = true;
                    }
                } else if small_btn(ui, "Configurações de voz").clicked() {
                    configuracoes = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if passo == 0 {
                        if progresso.is_some() {
                            if small_btn(ui, "Cancelar download").clicked() {
                                cancelar = true;
                            }
                        } else if primary(ui, if falha.is_some() { "Tentar de novo" } else { "Baixar modelo" }).clicked() {
                            baixar = true;
                        }
                    } else if primary(ui, "Começar a ditar").clicked() {
                        comecar = true;
                    }
                    if small_btn(ui, "Agora não").clicked() {
                        fechar = true;
                    }
                });
            });
        });
        if modal.should_close() {
            fechar = true;
        }
        if let Some(e) = escolhido {
            prefs.microfones = microfones::preferir(&ordem, &e);
            self.salvar_prefs_voz(prefs.clone());
        }
        if baixar {
            self.baixar_modelo(ctx, modelo);
        }
        if cancelar && let Some(p) = progresso {
            p.cancelar.store(true, Ordering::Relaxed);
        }
        if configuracoes {
            self.ag.ditado.assistente = None;
            self.abrir_secao_voz();
        } else if comecar {
            self.ag.ditado.assistente = None;
            let mut p = self.prefs_voz();
            if !p.ligado() {
                p.ligar();
                self.salvar_prefs_voz(p);
            }
            self.comecar_ditado_em(ctx, alvo);
        } else if fechar {
            self.ag.ditado.assistente = None;
        }
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Configurações › Voz
    // ----------------------------------------------------------------------------------------------------------------

    fn baixar_modelo(&mut self, ctx: &egui::Context, m: &'static modelos::Modelo) {
        let (Some(pasta), Some(curl)) = (self.pasta_modelos(), modelos::achar_curl()) else {
            self.ag.ditado.falhas.insert(m.id, "Sem pasta local ou sem curl nesta sessão: não dá para baixar.".into());
            return;
        };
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

    /// Seção "Voz" das Configurações, nas seções do `VoiceSettingsPanel` do T3.
    pub(super) fn secao_voz(&mut self, ui: &mut Ui, p: &mut crate::padroes::Padroes) {
        if self.ag.ditado.ir_para_voz {
            ui.scroll_to_cursor(Some(Align::TOP));
            self.ag.ditado.ir_para_voz = false;
        }
        section_title(ui, "Voz", "Ditado neste computador: o microfone do compositor grava e um modelo Whisper local transcreve. Nada sai da máquina, e o modelo só é baixado quando você pede.");
        if self.ag.ditado.diagnostico.is_none() {
            self.ler_diagnostico(ui.ctx());
        }
        if self.ag.ditado.dispositivos.is_none() {
            self.atualizar_microfones_em_fundo(ui.ctx());
        }
        let mut prefs = self.prefs_voz();
        let antes = prefs.clone();

        subtitulo(ui, "Entrada");
        grupo(ui, |ui| {
            let dispositivos = self.ag.ditado.dispositivos.clone().unwrap_or_default();
            let ordem = microfones::ordem(&prefs.microfones, "");
            let mut atualizar = false;
            linha(ui, "Microfone", "O ditado usa o primeiro microfone conectado desta lista.", |ui| {
                let r = labeled(botao_icone(ui, Icon::Refresh, altura::CONTROLE, !self.ag.ditado.listando), "Atualizar microfones").on_hover_text("Atualizar microfones");
                atualizar = r.clicked();
            });
            if let Some(nova) = lista_de_microfones(ui, &ordem, &dispositivos) {
                prefs.microfones = nova;
            }
            if atualizar {
                self.ag.ditado.dispositivos = None;
                self.atualizar_microfones_em_fundo(ui.ctx());
            }
            divisor(ui);
            self.teste_de_microfone(ui, &prefs);
            divisor(ui);
            linha(ui, "Atalho do ditado", &format!("{}. Tecla: {ATALHO}.", prefs.modo_atalho.dica()), |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-modo-atalho").selected_text(prefs.modo_atalho.rotulo()).show_ui(ui, |ui| {
                    for m in ModoAtalho::TODOS {
                        ui.selectable_value(&mut prefs.modo_atalho, m, m.rotulo()).on_hover_text(m.dica());
                    }
                });
                labeled(r.response, "Escolher o modo do atalho");
            });
        });

        subtitulo(ui, "Transcrição");
        grupo(ui, |ui| {
            linha(ui, "Transcrever com", "Onde sua fala vira texto. O áudio nunca sai deste computador.", |ui| {
                let atual = match prefs.escolha {
                    Escolha::Local { .. } => "Este computador",
                    Escolha::Desligado => "Desligado",
                    Escolha::Nenhuma => "Não escolhido",
                };
                let r = egui::ComboBox::from_id_salt("ditado-destino").selected_text(atual).show_ui(ui, |ui| {
                    if ui.selectable_label(prefs.ligado(), "Este computador").clicked() && !prefs.ligado() {
                        prefs.ligar();
                    }
                    if ui.selectable_label(prefs.escolha == Escolha::Desligado, "Desligado").clicked() {
                        prefs.escolha = Escolha::Desligado;
                    }
                });
                labeled(r.response, "Escolher onde transcrever");
            });
            divisor(ui);
            let sistema = preferencias::idiomas_do_sistema();
            linha(ui, "Idioma do ditado", "O português vem primeiro; depois os idiomas do Windows.", |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-idioma").selected_text(preferencias::nome_do_idioma(&p.voice_language)).height(320.0).show_ui(ui, |ui| {
                    for codigo in preferencias::ordem_do_seletor(&sistema) {
                        if ui.selectable_label(p.voice_language == codigo, preferencias::nome_do_idioma(codigo)).clicked() {
                            p.voice_language = codigo.to_owned();
                        }
                    }
                });
                labeled(r.response, "Escolher o idioma do ditado");
            });
            divisor(ui);
            linha(ui, "Traduzir para o inglês", "Fale em qualquer idioma e receba o texto em inglês.", |ui| {
                interruptor(ui, &mut prefs.traduzir, "Traduzir para o inglês");
            });
            divisor(ui);
            linha(ui, "Filtrar silêncio", "Pula silêncio e ruído de fundo antes de transcrever.", |ui| {
                interruptor(ui, &mut prefs.filtrar_silencio, "Filtrar silêncio");
            });
            divisor(ui);
            linha(ui, "Remover palavras de preenchimento", "Tira “hã” e “hum” do texto.", |ui| {
                interruptor(ui, &mut prefs.remover_preenchimento, "Remover palavras de preenchimento");
            });
            divisor(ui);
            linha(ui, "Transcrição ao vivo", "Mostra o texto enquanto você fala; ao concluir, o texto final entra no rascunho.", |ui| {
                interruptor(ui, &mut prefs.ao_vivo, "Transcrição ao vivo");
            });
            divisor(ui);
            linha(ui, "Hardware", "O automático usa a placa de vídeo (CUDA) quando houver e volta para o processador se ela falhar.", |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-hardware").selected_text(prefs.aceleracao.rotulo()).show_ui(ui, |ui| {
                    for a in Aceleracao::TODAS {
                        ui.selectable_value(&mut prefs.aceleracao, a, a.rotulo());
                    }
                });
                labeled(r.response, "Escolher o hardware da transcrição");
            });
            divisor(ui);
            linha(ui, "Descarregar modelo", "Libera a memória do modelo depois que ele fica parado.", |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-descarregar").selected_text(prefs.descarregar.rotulo()).show_ui(ui, |ui| {
                    for dsc in Descarregar::TODOS {
                        ui.selectable_value(&mut prefs.descarregar, dsc, dsc.rotulo());
                    }
                });
                labeled(r.response, "Escolher quando descarregar o modelo");
            });
            divisor(ui);
            self.lista_de_modelos(ui, p);
            divisor(ui);
            linha(ui, "Testar transcrição", "Clique no microfone, fale e veja o texto chegar neste campo.", |_| {});
            let mut texto = std::mem::take(&mut self.ag.ditado.teste_transcricao);
            let id = Id::new("ditado-teste-transcricao");
            ui.horizontal(|ui| {
                let largura = ui.available_width() - altura::PEQUENO - espaco::S;
                ui.add_sized(vec2(largura.max(120.0), altura::CONTROLE), egui::TextEdit::singleline(&mut texto).id(id).hint_text("O texto ditado aparece aqui"));
                self.ditado_campo(ui, "configuracoes:teste", "Testar transcrição", &mut texto, id);
            });
            self.ag.ditado.teste_transcricao = texto;
        });

        subtitulo(ui, "Dicionário");
        grupo(ui, |ui| {
            linha(ui, "Seu dicionário", "Nomes e termos escritos do seu jeito, guardados neste computador. Grafias erradas viram o termo.", |_| {});
            dicionario_ui(ui, "pessoal", &mut prefs.dicionario);
            let projeto = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone());
            if let Some(nome) = projeto {
                divisor(ui);
                linha(ui, "Dicionário do projeto", &format!("Vale para quem dita em “{nome}” e passa na frente do seu."), |_| {});
                let lista = prefs.dicionarios_de_projeto.entry(self.project.clone()).or_default();
                dicionario_ui(ui, "projeto", lista);
                if lista.is_empty() {
                    prefs.dicionarios_de_projeto.remove(&self.project);
                }
            }
        });

        subtitulo(ui, "Limpeza");
        grupo(ui, |ui| {
            linha(ui, "Limpar transcrições", "Arruma pontuação falada, maiúscula no começo e correções faladas, neste computador e sem IA.", |ui| {
                interruptor(ui, &mut prefs.limpar, "Limpar transcrições");
            });
            if prefs.limpar {
                divisor(ui);
                linha(ui, "Frase de correção", "A frase que você diz para corrigir um erro, como “apaga isso”.", |ui| {
                    ui.add_sized(vec2(180.0, altura::CONTROLE), egui::TextEdit::singleline(&mut prefs.frase_correcao).hint_text("apaga isso"));
                });
            }
        });

        subtitulo(ui, "O que o ditado precisa");
        self.diagnostico_ui(ui);

        if prefs != antes {
            prefs.dicionario = limpeza::normalizar(&prefs.dicionario);
            self.salvar_prefs_voz(prefs);
        }
    }

    fn diagnostico_ui(&mut self, ui: &mut Ui) {
        let python = self.python_do_ditado();
        grupo(ui, |ui| {
            let mut verificar = false;
            linha(ui, "Peças deste computador", "Python com faster-whisper, microfone e curl (para baixar os modelos).", |ui| {
                if self.ag.ditado.diagnosticando {
                    ui.spinner();
                } else if small_btn(ui, "Verificar de novo").clicked() {
                    verificar = true;
                }
            });
            if verificar {
                self.ag.ditado.diagnostico = None;
                self.esquecer_modelos();
            }
            let Some(d) = self.ag.ditado.diagnostico.clone() else {
                ui.label(RichText::new("Procurando Python, faster-whisper, microfone e curl…").size(tipo::SECUNDARIO).color(c_muted()));
                return;
            };
            let item = |ui: &mut Ui, ok: bool, peca: &str, detalhe: String| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    icon(ui.painter(), r, if ok { Icon::Check } else { Icon::Close }, if ok { c_ink() } else { c_perigo() });
                    ui.allocate_ui_with_layout(vec2(120.0, 20.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(120.0);
                        ui.label(RichText::new(peca).size(tipo::CONTROLE).color(c_ink()));
                    });
                    ui.add(egui::Label::new(RichText::new(detalhe).size(tipo::SECUNDARIO).color(c_muted())).truncate());
                });
            };
            let faltas = d.faltas(&python);
            if faltas.is_empty() {
                // Tudo pronto: uma linha só, como as linhas de estado do T3.
                let resumo = format!("Tudo pronto: {}, faster-whisper {}, {} e curl.", d.python.clone().unwrap_or_default(), d.faster_whisper.clone().unwrap_or_default(), d.microfones.first().cloned().unwrap_or_default());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    icon(ui.painter(), r, Icon::Check, c_ink());
                    ui.add(egui::Label::new(RichText::new(resumo).size(tipo::SECUNDARIO).color(c_muted())).truncate());
                });
                return;
            }
            item(ui, d.python.is_some(), "Python", d.python.clone().unwrap_or_else(|| "não encontrado".into()));
            item(ui, d.faster_whisper.is_some(), "faster-whisper", d.faster_whisper.clone().map(|v| format!("versão {v}")).unwrap_or_else(|| "não instalado".into()));
            item(ui, !d.microfones.is_empty(), "Microfone", d.microfones.first().cloned().unwrap_or_else(|| "nenhum".into()));
            item(ui, d.curl.is_some(), "curl", d.curl.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "não encontrado".into()));
            for falta in faltas {
                ui.add(egui::Label::new(RichText::new(format!("{}: {}", falta.peca, falta.instrucao)).size(tipo::SECUNDARIO).color(c_perigo())).wrap());
            }
        });
    }

    /// Os modelos no formato do navegador do T3 (`speechModelBrowser`): busca, só os baixados, ordem, selos e a
    /// comparação; cada modelo numa linha com baixar (progresso e cancelar), usar e apagar.
    fn lista_de_modelos(&mut self, ui: &mut Ui, p: &mut crate::padroes::Padroes) {
        linha(ui, "Modelos de transcrição", "Whisper local (faster-whisper), baixado do Hugging Face quando você pede. Velocidade comparada ao large; qualidade medida em português.", |_| {});
        let instalados = self.instalados();
        let ativo = modelos::ativo(&p.voice_model, |m| instalados.iter().any(|(id, _)| *id == m.id)).map(|m| m.id);
        let pasta = self.pasta_modelos();
        let tem_curl = self.ag.ditado.diagnostico.as_ref().is_none_or(|d| d.curl.is_some());
        let (mut baixar, mut apagar, mut cancelar) = (None, None, None);
        if pasta.is_none() {
            ui.label(RichText::new("Sem pasta local nesta sessão: não dá para baixar modelos.").size(tipo::SECUNDARIO).color(c_perigo()));
        }
        let ids = (Id::new("ditado-modelos-busca"), Id::new("ditado-modelos-baixados"), Id::new("ditado-modelos-ordem"));
        let mut busca = ui.data_mut(|d| d.get_temp::<String>(ids.0)).unwrap_or_default();
        let mut so_baixados = ui.data_mut(|d| d.get_temp::<bool>(ids.1)).unwrap_or(false);
        let mut ordem = ui.data_mut(|d| d.get_temp::<modelos::Ordem>(ids.2)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add_sized(vec2(220.0, altura::CONTROLE), egui::TextEdit::singleline(&mut busca).hint_text("Buscar modelos"));
            ui.checkbox(&mut so_baixados, "Só os baixados");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-modelos-ordem").selected_text(ordem.rotulo()).show_ui(ui, |ui| {
                    for o in modelos::Ordem::TODAS {
                        ui.selectable_value(&mut ordem, o, o.rotulo());
                    }
                });
                labeled(r.response, "Ordenar os modelos");
            });
        });
        ui.data_mut(|d| {
            d.insert_temp(ids.0, busca.clone());
            d.insert_temp(ids.1, so_baixados);
            d.insert_temp(ids.2, ordem);
        });
        let lista = modelos::navegar(&busca, so_baixados, ordem, |m| instalados.iter().any(|(id, _)| *id == m.id));
        Frame::new().stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if lista.is_empty() {
                Frame::new().inner_margin(Margin::same(espaco::M as i8)).show(ui, |ui| {
                    ui.label(RichText::new("Nenhum modelo com esse filtro.").size(tipo::SECUNDARIO).color(c_muted()));
                });
            }
            for (i, m) in lista.iter().enumerate() {
                if i > 0 {
                    divisor(ui);
                }
                let onde = instalados.iter().find(|(id, _)| *id == m.id).map(|(_, o)| o.clone());
                let progresso = self.ag.ditado.downloads.get(m.id).cloned();
                Frame::new().inner_margin(Margin::symmetric(espaco::M as i8, espaco::XS as i8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = espaco::S;
                                ui.label(bold(m.nome, tipo::CORPO, c_ink()));
                                if let Some(selo) = modelos::selo(m) {
                                    tag(ui, selo, c_ink().gamma_multiply(0.08), c_ink());
                                }
                                if ativo == Some(m.id) {
                                    tag(ui, "Em uso", c_ink().gamma_multiply(0.16), c_ink());
                                }
                                if m.so_ingles {
                                    tag(ui, "Só inglês", c_ink().gamma_multiply(0.05), c_muted());
                                }
                            });
                            ui.label(RichText::new(format!("Português: {} · {} · {}", m.qualidade_pt, m.velocidade, modelos::formatar_bytes(m.tamanho()))).size(tipo::META).color(c_muted()))
                                .on_hover_text(m.nota);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(progresso) = &progresso {
                                if labeled(botao_icone(ui, Icon::Close, altura::CONTROLE, true), &format!("Cancelar o download de {}", m.nome)).on_hover_text("Cancelar").clicked() {
                                    cancelar = Some(progresso.clone());
                                }
                                let pct = modelos::percentual(progresso.feito.load(Ordering::Relaxed), m.tamanho());
                                ui.label(RichText::new(format!("{pct}%")).size(tipo::SECUNDARIO).color(c_muted()));
                                ui.add(egui::ProgressBar::new(pct as f32 / 100.0).desired_width(120.0).desired_height(6.0).fill(c_ink()));
                                ui.ctx().request_repaint_after(Duration::from_millis(300));
                            } else {
                                match &onde {
                                    Some(onde) => {
                                        if matches!(onde, modelos::Onde::Rizoma(_)) {
                                            if small_btn(ui, "Apagar").on_hover_text("Apaga os arquivos do modelo desta máquina.").clicked() {
                                                apagar = Some(**m);
                                            }
                                        } else {
                                            ui.label(RichText::new("no cache do Hugging Face").size(tipo::META).color(c_muted()));
                                        }
                                        if ativo != Some(m.id) && small_btn(ui, "Usar este").clicked() {
                                            p.voice_model = m.id.to_owned();
                                        }
                                    }
                                    None => {
                                        let pode = pasta.is_some() && tem_curl;
                                        if ui.add_enabled(pode, egui::Button::new(RichText::new(format!("Baixar {}", modelos::formatar_bytes(m.tamanho()))).size(tipo::CONTROLE).color(c_ink())).fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).min_size(vec2(0.0, altura::CONTROLE))).clicked() {
                                            baixar = Some(**m);
                                        }
                                    }
                                }
                            }
                        });
                    });
                    if let Some(falha) = self.ag.ditado.falhas.get(m.id) {
                        ui.add(egui::Label::new(RichText::new(falha).size(tipo::SECUNDARIO).color(c_perigo())).wrap());
                    }
                });
            }
        });
        // A comparação lado a lado (`SpeechModelComparison`), recolhida.
        egui::CollapsingHeader::new(RichText::new("Comparar modelos").size(tipo::CONTROLE).color(c_ink())).id_salt("ditado-comparar").default_open(false).show(ui, |ui| {
            egui::Grid::new("ditado-comparacao").striped(true).spacing(vec2(espaco::L, espaco::XS)).show(ui, |ui| {
                for cab in ["Modelo", "Português", "Velocidade", "Tamanho", "Idiomas"] {
                    ui.label(RichText::new(cab).size(tipo::META).color(c_muted()));
                }
                ui.end_row();
                for m in modelos::CATALOGO.iter() {
                    ui.label(RichText::new(m.nome).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(format!("{} ({}/5)", m.qualidade_pt, m.nota_pt)).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(m.velocidade).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(modelos::formatar_bytes(m.tamanho())).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(if m.so_ingles { "só inglês" } else { "99 idiomas" }).size(tipo::CONTROLE).color(c_ink()));
                    ui.end_row();
                }
            });
        });
        if let Some(progresso) = cancelar {
            progresso.cancelar.store(true, Ordering::Relaxed);
        }
        if let Some(m) = baixar
            && let Some(m) = modelos::por_id(m.id)
        {
            self.baixar_modelo(ui.ctx(), m);
        }
        if let Some(m) = apagar
            && let Some(pasta) = &pasta
        {
            if let Err(e) = modelos::apagar(pasta, &m) {
                self.ag.ditado.falhas.insert(m.id, format!("Não consegui apagar: {e}"));
            }
            if p.voice_model == m.id {
                p.voice_model.clear();
            }
            self.esquecer_modelos();
        }
    }

    /// Gravar dez segundos e tocar de volta, sem sair do computador (`MicrophoneTest`).
    fn teste_de_microfone(&mut self, ui: &mut Ui, prefs: &PrefsVoz) {
        let mut acao: Option<u8> = None; // 0 gravar, 1 parar, 2 tocar, 3 pausar, 4 descartar
        let fase = std::mem::take(&mut self.ag.ditado.teste);
        let descricao = match &fase {
            Teste::Erro(e) => e.clone(),
            _ => "Grave dez segundos e ouça de volta. O áudio fica neste computador.".into(),
        };
        linha(ui, "Testar microfone", &descricao, |ui| match &fase {
            Teste::Parado | Teste::Erro(_) => {
                if small_btn(ui, "Gravar").clicked() {
                    acao = Some(0);
                }
            }
            Teste::Abrindo => {
                ui.spinner();
                ui.label(RichText::new("Abrindo o microfone…").size(tipo::SECUNDARIO).color(c_muted()));
            }
            Teste::Gravando(c, desde) => {
                if small_btn(ui, "Parar").clicked() {
                    acao = Some(1);
                }
                let (r, _) = ui.allocate_exact_size(vec2(90.0, 6.0), Sense::hover());
                ui.painter().rect_filled(r, 3, c_line());
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * c.nivel().clamp(0.0, 1.0), r.height())), 3, c_ink());
                ui.label(RichText::new(tempo(desde.elapsed().as_secs())).size(tipo::META).color(c_muted()));
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
            Teste::Pronto(_) => {
                if labeled(botao_icone(ui, Icon::Close, altura::CONTROLE, true), "Descartar a gravação").clicked() {
                    acao = Some(4);
                }
                if small_btn(ui, "Gravar de novo").clicked() {
                    acao = Some(0);
                }
                if labeled(botao_icone(ui, Icon::Play, altura::CONTROLE, true), "Ouvir a gravação").on_hover_text("Ouvir").clicked() {
                    acao = Some(2);
                }
            }
            Teste::Tocando { progresso, .. } => {
                if labeled(botao_icone(ui, Icon::Pause, altura::CONTROLE, true), "Pausar a gravação").clicked() {
                    acao = Some(3);
                }
                let p = progresso.load(Ordering::Relaxed) as f32 / 1000.0;
                ui.add(egui::ProgressBar::new(p).desired_width(120.0).desired_height(6.0).fill(c_ink()));
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            }
        });
        self.ag.ditado.teste = match (fase, acao) {
            (Teste::Gravando(c, desde), a) if a == Some(1) || desde.elapsed().as_secs_f32() >= TESTE_S => {
                let audio = c.parar();
                if audio.len() < audio::TAXA as usize / 4 { Teste::Erro("Nenhum áudio foi gravado. Tente de novo.".into()) } else { Teste::Pronto(Arc::new(audio)) }
            }
            (Teste::Tocando { audio, parar, progresso }, a) => {
                if a == Some(3) || progresso.load(Ordering::Relaxed) >= 1000 {
                    parar.store(true, Ordering::SeqCst);
                    Teste::Pronto(audio)
                } else {
                    Teste::Tocando { audio, parar, progresso }
                }
            }
            (Teste::Pronto(audio), Some(2)) => {
                let (parar, progresso) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
                let (a, pa, pr) = (audio.clone(), parar.clone(), progresso.clone());
                std::thread::spawn(move || {
                    if captura::tocar(&a, &pa, &pr).is_err() {
                        pr.store(1000, Ordering::Relaxed);
                    }
                });
                Teste::Tocando { audio, parar, progresso }
            }
            (Teste::Pronto(_), Some(4)) => Teste::Parado,
            (_, Some(0)) => {
                let ordem = microfones::ordem(&prefs.microfones, "");
                let dispositivos = self.ag.ditado.dispositivos.clone().unwrap_or_default();
                let id = microfones::id_preferido(&ordem, &dispositivos);
                let ctx = ui.ctx().clone();
                let redesenhar = ctx.clone();
                self.background(&ctx, move || captura::iniciar(captura::Fonte::Microfone(id), false, move || redesenhar.request_repaint()), |d, r| {
                    d.ag.ditado.teste = match r {
                        Ok(c) => Teste::Gravando(c, Instant::now()),
                        Err(f) => Teste::Erro(f.mensagem),
                    };
                });
                Teste::Abrindo
            }
            (outra, _) => outra,
        };
    }
}

/// As grafias erradas escritas num campo só, separadas por vírgula.
fn separar_grafias(texto: &str) -> Vec<String> {
    texto.split(',').map(str::trim).filter(|a| !a.is_empty()).map(str::to_owned).collect()
}

/// Um dicionário editável (pessoal ou do projeto): campo para acrescentar termos separados por vírgula e, em cada
/// termo, as grafias erradas que viram ele.
fn dicionario_ui(ui: &mut Ui, sal: &str, lista: &mut Vec<limpeza::Termo>) {
    let id = Id::new(("ditado-novo-termo", sal));
    let mut novo = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let mut adicionar = false;
    ui.horizontal(|ui| {
        let largura = ui.available_width() - 90.0;
        let r = ui.add_sized(vec2(largura.max(120.0), altura::CONTROLE), egui::TextEdit::singleline(&mut novo).hint_text("Adicione palavras, separadas por vírgula"));
        adicionar = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if small_btn(ui, "Adicionar").clicked() {
            adicionar = true;
        }
    });
    if adicionar {
        for t in novo.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            lista.push(limpeza::Termo { termo: t.into(), apelidos: Vec::new() });
        }
        novo.clear();
    }
    ui.data_mut(|d| d.insert_temp(id, novo));
    let mut remover = None;
    for (i, termo) in lista.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&termo.termo, tipo::CONTROLE, c_ink()));
            // O texto digitado fica à parte enquanto o campo tem o foco: refazê-lo da lista a cada quadro apagava o
            // espaço e a vírgula recém-digitados. Se a lista mudar por fora, vale a lista.
            let chave = Id::new(("ditado-grafias", sal, i, &termo.termo));
            let mut apelidos = ui
                .data_mut(|d| d.get_temp::<String>(chave))
                .filter(|cru| separar_grafias(cru) == termo.apelidos)
                .unwrap_or_else(|| termo.apelidos.join(", "));
            let r = ui.add_sized(vec2(220.0, altura::PEQUENO), egui::TextEdit::singleline(&mut apelidos).hint_text("Grafias erradas, separadas por vírgula"));
            if r.changed() {
                termo.apelidos = separar_grafias(&apelidos);
            }
            let focado = r.has_focus(); // fora do `data_mut`: perguntar o foco lá dentro trava o contexto do egui
            ui.data_mut(|d| {
                if focado {
                    d.insert_temp(chave, apelidos);
                } else {
                    d.remove_temp::<String>(chave);
                }
            });
            if labeled(botao_icone(ui, Icon::Close, altura::PEQUENO, true), &format!("Remover {}", termo.termo)).clicked() {
                remover = Some(i);
            }
        });
    }
    if let Some(i) = remover {
        lista.remove(i);
    }
    if lista.is_empty() {
        ui.label(RichText::new("Nenhum termo ainda. Nomes de pessoas, projetos e siglas são os que mais ajudam.").size(tipo::META).color(c_muted()));
    }
}

/// O botão só com ícone, fantasma como o `variant="ghost"` do T3 (hover acende uma camada da tinta).
fn botao_icone(ui: &mut Ui, qual: Icon, tamanho: f32, ativo: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tamanho), if ativo { Sense::click() } else { Sense::hover() });
    pintar_botao_fantasma(ui, &resp, rect, qual, if ativo { c_ink() } else { c_muted().gamma_multiply(estado::DESABILITADO) }, tamanho < altura::CONTROLE);
    resp
}

fn pintar_botao_fantasma(ui: &Ui, resp: &egui::Response, rect: Rect, qual: Icon, cor: Color32, pequeno: bool) {
    let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), estado::TRANSICAO);
    let apertado = if resp.is_pointer_button_down_on() { estado::PRESSIONADO } else { estado::HOVER };
    ui.painter().rect_filled(rect, raio::CONTROLE, camada(apertado, hover));
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), raio::CONTROLE, Stroke::new(1.5_f32, c_foco()), StrokeKind::Inside);
    }
    let lado = if pequeno { icone::PEQUENO } else { icone::PADRAO };
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(lado)), qual, cor);
}

/// A onda de barras do nível (`VoiceWaveform`): a mais nova à direita, altura `max(0,2; nível)` e opacidade
/// `0,3 + nível × 0,55`; com movimento reduzido, todas em 0,4.
/// v0.2.2: as barrinhas do vídeo: 3 px de largura, pontas redondas, brancas, 3 px de intervalo, centradas na faixa.
fn onda_de_nivel(ui: &Ui, rect: Rect, niveis: &[f32], reduzido: bool) {
    let (largura, folga) = (3.0, 3.0);
    let cabe = ((rect.width() + folga) / (largura + folga)).floor() as usize;
    let n = cabe.min(BARRAS);
    let usado = n as f32 * (largura + folga) - folga;
    let x0 = rect.center().x - usado / 2.0;
    for i in 0..n {
        let nivel = niveis.len().checked_sub(n - i).and_then(|k| niveis.get(k)).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let escala = if reduzido { 0.4 } else { nivel.max(0.35) };
        let x = x0 + i as f32 * (largura + folga);
        let h = rect.height() * escala;
        let barra = Rect::from_center_size(pos2(x + largura / 2.0, rect.center().y), vec2(largura, h));
        ui.painter().rect_filled(barra, 2, c_ink().gamma_multiply(0.45 + nivel * 0.55));
    }
}

/// A caixa do texto ao vivo: confirmado na cor do texto e provisório em cinza, presa no fim.
fn previa(ui: &mut Ui, p: &Parcial, nome: &str) {
    let resp = Frame::new()
        .fill(mix(c_card(), c_ink(), 0.03))
        .stroke(Stroke::new(1.0_f32, c_line().gamma_multiply(0.8)))
        .corner_radius(raio::CONTROLE)
        .inner_margin(Margin::symmetric(espaco::M as i8, espaco::S as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(128.0).stick_to_bottom(true).id_salt(("ditado-previa", nome)).show(ui, |ui| {
                ui.add(egui::Label::new(texto_parcial(p, ui.available_width())).wrap());
            });
        });
    labeled(resp.response, nome);
}

/// O texto ao vivo: o confirmado na cor do texto; o provisório (que ainda pode mudar) em cinza.
fn texto_parcial(p: &Parcial, largura: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let formato = |cor: Color32| egui::TextFormat { font_id: FontId::proportional(tipo::CORPO), color: cor, ..Default::default() };
    job.append(&p.confirmado, 0.0, formato(c_ink()));
    if !p.provisorio.is_empty() {
        let espaco = if p.confirmado.is_empty() { "" } else { " " };
        job.append(&format!("{espaco}{}", p.provisorio), 0.0, formato(c_muted()));
    }
    job.wrap.max_width = largura;
    job
}

/// Um título de seção das Configurações (`SettingsSection`).
fn subtitulo(ui: &mut Ui, texto: &str) {
    ui.add_space(espaco::L);
    ui.label(RichText::new(texto).size(tipo::CONTROLE).color(c_muted()));
    ui.add_space(espaco::XS);
}

/// O grupo de linhas de uma seção: cartão com borda fina e linhas separadas.
fn grupo(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CARTAO).inner_margin(Margin::symmetric(espaco::L as i8, espaco::M as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = espaco::S;
        add(ui);
    });
}

fn divisor(ui: &mut Ui) {
    let r = ui.available_rect_before_wrap();
    let y = ui.cursor().top() + 1.0;
    ui.painter().hline(r.x_range(), y, Stroke::new(1.0_f32, c_line().gamma_multiply(0.7)));
    ui.add_space(3.0);
}

/// Uma linha de configuração (`SettingsRow`): título e descrição à esquerda, controle à direita.
fn linha(ui: &mut Ui, titulo: &str, descricao: &str, controle: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let largura = ui.available_width();
        let esquerda = (largura - 280.0).max(largura * 0.5);
        ui.allocate_ui_with_layout(vec2(esquerda, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(esquerda);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(titulo).size(tipo::CORPO).color(c_ink()));
            if !descricao.is_empty() {
                ui.add(egui::Label::new(RichText::new(descricao).size(tipo::SECUNDARIO).color(c_muted())).wrap());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), controle);
    });
}

/// A chave liga/desliga do T3 (`Switch`): trilho de 32×18, bolinha que corre, só preto/branco/cinza.
fn interruptor(ui: &mut Ui, valor: &mut bool, nome: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    if resp.clicked() {
        *valor = !*valor;
        resp.mark_changed();
    }
    let t = motion::toggle(ui.ctx(), resp.id.with("liga"), *valor, estado::TRANSICAO);
    // O `Switch` do T3: desligado = trilho do campo e bolinha clara; ligado = trilho na tinta e bolinha no fundo.
    let escuro = crate::tema::escuro();
    let trilho_desligado = if escuro { mix(c_card(), c_ink(), 0.22) } else { Color32::from_gray(212) };
    let bolinha_desligada = if escuro { c_ink() } else { Color32::WHITE };
    let trilho = mix(trilho_desligado, c_ink(), t);
    ui.painter().rect_filled(rect, 9, trilho);
    let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, mix(bolinha_desligada, crate::tema::c_sobre_destaque(), t));
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 11, Stroke::new(1.5_f32, c_foco()), StrokeKind::Outside);
    }
    labeled(resp, nome)
}

/// A ordem dos microfones (`MicrophoneOrderList`): número, nome, "Em uso"/"Desconectado", subir, descer, esquecer.
fn lista_de_microfones(ui: &mut Ui, ordem: &[microfones::Entrada], dispositivos: &[Dispositivo]) -> Option<Vec<microfones::Entrada>> {
    let em_uso = microfones::preferido(ordem, dispositivos).chave();
    let conhecidos = dispositivos.iter().any(|d| !d.id.is_empty());
    let mut nova = None;
    Frame::new().stroke(Stroke::new(1.0_f32, c_line().gamma_multiply(0.8))).corner_radius(raio::CONTROLE).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (i, e) in ordem.iter().enumerate() {
            if i > 0 {
                divisor(ui);
            }
            let chave = e.chave();
            let nome = microfones::nome(e, dispositivos);
            let desconectado = matches!(e, microfones::Entrada::Device { id, .. } if conhecidos && !dispositivos.iter().any(|d| d.id == *id));
            Frame::new().inner_margin(Margin { left: espaco::M as i8, right: espaco::XS as i8, top: 2, bottom: 2 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new((i + 1).to_string()).size(tipo::META).color(c_muted()));
                    ui.label(RichText::new(&nome).size(tipo::CONTROLE).color(c_ink()));
                    if chave == em_uso {
                        tag(ui, "Em uso", c_ink().gamma_multiply(0.1), c_ink());
                    } else if desconectado {
                        ui.label(RichText::new("Desconectado").size(tipo::SELO).color(c_muted()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if matches!(e, microfones::Entrada::Device { .. }) && labeled(botao_icone(ui, Icon::Close, altura::PEQUENO, true), &format!("Esquecer {nome}")).on_hover_text("Esquecer").clicked() {
                            nova = Some(microfones::esquecer(ordem, &chave));
                        }
                        if labeled(botao_icone(ui, Icon::ArrowDown, altura::PEQUENO, i + 1 < ordem.len()), &format!("Descer {nome}")).clicked() {
                            nova = Some(microfones::mover(ordem, &chave, 1));
                        }
                        if labeled(botao_icone(ui, Icon::ArrowUp, altura::PEQUENO, i > 0), &format!("Subir {nome}")).clicked() {
                            nova = Some(microfones::mover(ordem, &chave, -1));
                        }
                    });
                });
            });
        }
    });
    nova
}

#[cfg(test)]
#[path = "../../tests/regression/grafias_erradas_apaga_espaco_e_virgula.rs"]
mod grafias_erradas_apaga_espaco_e_virgula;

#[cfg(test)]
#[path = "../../tests/regression/ditado-interface-do-t3.rs"]
mod ditado_interface_do_t3;

#[cfg(test)]
#[path = "../../tests/regression/ditado_congelado_nao_recebe_tab_e_chip_sai.rs"]
mod ditado_congelado_paridade_b; // ENCAIXE paridade-b
/// Cada leitura da lista de microfones ganha um número; só a mais nova grava a lista (T3 #39552): uma leitura antiga
/// que termina depois não troca o microfone recém-conectado pela lista velha.
pub(super) fn novo_pedido_de_microfones(ctx: &egui::Context) -> u64 {
    let id = egui::Id::new("ditado-microfones-pedido");
    ctx.data_mut(|d| {
        let n = d.get_temp::<u64>(id).unwrap_or(0) + 1;
        d.insert_temp(id, n);
        n
    })
}

/// A leitura `pedido` ainda é a mais nova?
pub(super) fn pedido_de_microfones_vale(ctx: &egui::Context, pedido: u64) -> bool {
    ctx.data(|d| d.get_temp::<u64>(egui::Id::new("ditado-microfones-pedido"))) == Some(pedido)
}
