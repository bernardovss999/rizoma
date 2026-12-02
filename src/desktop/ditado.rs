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

mod assistente;
mod configuracoes;
mod controlador;
mod telas;
mod widgets;
use self::widgets::*;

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
