//! O controlador do ditado: fases, erros com código e ação, e a ordem dos passos, como o `VoiceInputController` do T3.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem:
//! `packages/client-runtime/src/voice-input/controller.ts` (fases, códigos, mensagens, retenção da gravação que falhou,
//! limite de 5 minutos, limpeza opcional com "Pular") e `apps/web/src/components/chat/VoiceInputErrorPill.tsx` (rótulos).
//!
//! No T3 o controlador espera promessas; aqui ele é uma máquina de estados pura, chamada pela janela a cada evento e
//! devolvendo os [`Efeito`]s que a janela executa em segundo plano (preparar o motor, abrir o microfone, transcrever,
//! limpar, inserir, liberar). Cada operação leva um número (`op`): um resultado que chega depois de cancelar ou de
//! recomeçar traz um número velho e é ignorado, como o `operationToken` do T3.

use super::insercao::{self, Insercao, Rascunho};
use std::path::PathBuf;

/// Teto de uma gravação (`VOICE_RECORDING_LIMIT_SECONDS`).
pub const LIMITE_GRAVACAO_S: u64 = 5 * 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fase {
    #[default]
    Parado,
    Preparando,
    Gravando,
    Transcrevendo,
    /// Limpeza opcional do texto (o "post-processing" do T3), com o botão Pular.
    Limpando,
    Erro,
}

/// O que o botão da pílula de erro faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoErro {
    TentarDeNovo,
    Configuracoes,
}

/// As falhas conhecidas (`VoiceInputErrorCode`), para a pílula nomear o erro sem ler o texto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodigoErro {
    MicrofoneBloqueado,
    RascunhoIndisponivel,
    JaGravando,
    Indisponivel,
    AindaTranscrevendo,
    IdiomaSemSuporte,
    NaoComecou,
    Interrompido,
    NaoTerminou,
    TranscricaoFalhou,
    RascunhoMudou,
    SemFala,
    MicrofoneFalhou,
    MicrofoneDesconectado,
}

impl CodigoErro {
    /// O rótulo curto da pílula (`VOICE_ERROR_LABELS`).
    pub fn rotulo(self) -> &'static str {
        match self {
            CodigoErro::MicrofoneBloqueado => "Microfone bloqueado",
            CodigoErro::RascunhoIndisponivel => "Rascunho indisponível",
            CodigoErro::JaGravando => "Já está gravando",
            CodigoErro::Indisponivel => "Ditado indisponível",
            CodigoErro::AindaTranscrevendo => "Ainda transcrevendo",
            CodigoErro::IdiomaSemSuporte => "Idioma sem suporte",
            CodigoErro::NaoComecou => "Não começou",
            CodigoErro::Interrompido => "Gravação interrompida",
            CodigoErro::NaoTerminou => "Não terminou",
            CodigoErro::TranscricaoFalhou => "A transcrição falhou",
            CodigoErro::RascunhoMudou => "O rascunho mudou",
            CodigoErro::SemFala => "Nenhuma fala ouvida",
            CodigoErro::MicrofoneFalhou => "O microfone falhou",
            CodigoErro::MicrofoneDesconectado => "Microfone desconectado",
        }
    }
}

pub mod mensagens {
    pub const PERMISSAO: &str = "O ditado precisa de acesso ao microfone. Libere em Configurações do Windows › Privacidade › Microfone e tente de novo.";
    pub const RASCUNHO_INDISPONIVEL: &str = "Este rascunho não está mais disponível.";
    pub const JA_GRAVANDO: &str = "Outra gravação de voz já está ativa.";
    pub const INDISPONIVEL: &str = "A transcrição de voz não está disponível.";
    pub const NAO_COMECOU: &str = "Não consegui começar a gravar.";
    pub const NAO_PREPAROU: &str = "Não consegui preparar a transcrição.";
    pub const NAO_TERMINOU: &str = "Não consegui terminar a gravação.";
    pub const RASCUNHO_MUDOU: &str = "O rascunho mudou durante o ditado. O texto não foi inserido.";
    pub const SEM_FALA: &str = "Nenhuma fala foi detectada.";
    pub const INTERROMPIDA: &str = "A gravação de voz foi interrompida.";
    pub const NAO_TRANSCREVEU: &str = "Não consegui transcrever esta gravação.";
    pub const AINDA_TRANSCREVENDO: &str = "A transcrição ainda está terminando. Tente de novo em instantes.";
    pub const IDIOMA: &str = "A transcrição não está disponível para este idioma.";
    pub const DESCONECTADO: &str = "O microfone foi desconectado.";
    pub const MICROFONE_FALHOU: &str = "O processamento do microfone falhou.";
    pub const LIMPEZA_FALHOU: &str = "A limpeza do texto falhou: entrou o texto original.";
}

/// Uma falha com mensagem, código e ação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Falha {
    pub mensagem: String,
    pub codigo: Option<CodigoErro>,
    pub acao: Option<AcaoErro>,
}

impl Falha {
    pub fn nova(mensagem: impl Into<String>, codigo: CodigoErro) -> Self {
        Self { mensagem: mensagem.into(), codigo: Some(codigo), acao: Some(AcaoErro::TentarDeNovo) }
    }
    /// Falha cujo botão leva às Configurações (microfone bloqueado, peça faltando).
    pub fn de_configuracao(mensagem: impl Into<String>, codigo: CodigoErro) -> Self {
        Self { mensagem: mensagem.into(), codigo: Some(codigo), acao: Some(AcaoErro::Configuracoes) }
    }
    /// Falha sem botão de ação (o T3 não oferece tentar quando não há transcritor).
    pub fn sem_acao(mensagem: impl Into<String>, codigo: CodigoErro) -> Self {
        Self { mensagem: mensagem.into(), codigo: Some(codigo), acao: None }
    }
}

/// O estado que as telas mostram (`VoiceInputState`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Estado {
    pub fase: Fase,
    pub erro: Option<String>,
    pub acao: Option<AcaoErro>,
    pub codigo: Option<CodigoErro>,
}

impl Estado {
    fn de_falha(f: Falha) -> Self {
        Self { fase: Fase::Erro, erro: Some(f.mensagem), acao: f.acao, codigo: f.codigo }
    }

    /// Ativo = a pílula aparece no lugar do botão de microfone.
    pub fn ativo(&self) -> bool {
        !matches!(self.fase, Fase::Parado)
    }
}

/// `voiceInputBlocksSubmission`: enquanto prepara, grava, transcreve ou limpa, Enviar espera o texto entrar.
pub fn bloqueia_envio(estado: &Estado) -> bool {
    matches!(estado.fase, Fase::Preparando | Fase::Gravando | Fase::Transcrevendo | Fase::Limpando)
}

/// A frase de estado de cada fase (`resolveSpeechPresentation`). `download` = progresso de 0 a 1 do modelo.
pub fn apresentacao(estado: &Estado, download: Option<f32>) -> Option<String> {
    match estado.fase {
        Fase::Parado => None,
        Fase::Erro => Some(estado.erro.clone().unwrap_or_else(|| "O ditado falhou".into())),
        Fase::Preparando => Some(match download {
            Some(p) => format!("Baixando o modelo {}%", (p.clamp(0.0, 1.0) * 100.0).round() as u32),
            None => "Iniciando…".into(),
        }),
        Fase::Gravando => Some("Gravando".into()),
        Fase::Transcrevendo => Some("Transcrevendo…".into()),
        Fase::Limpando => Some("Limpando…".into()),
    }
}

/// O que a janela executa depois de cada evento.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Efeito {
    /// Prepara o motor (modelo, Python, idioma). Responder com [`Controle::preparado`].
    Preparar { op: u64 },
    /// Abre o microfone e começa a capturar. Responder com [`Controle::microfone_aberto`].
    AbrirMicrofone { op: u64 },
    /// Para a captura (o microfone é liberado antes de transcrever) e transcreve; com `gravacao`, transcreve de novo uma
    /// gravação guardada sem gravar outra vez. Responder com [`Controle::transcrito`].
    Transcrever { op: u64, gravacao: Option<PathBuf> },
    /// Limpeza opcional do texto. Responder com [`Controle::limpo`].
    Limpar { op: u64, texto: String },
    /// Grava o texto no campo do dono e põe o cursor na seleção.
    Inserir { dono: String, texto: String, selecao: (usize, usize) },
    /// Para a captura e solta o microfone (sem transcrever).
    Liberar,
    /// Apaga um arquivo de gravação que não será mais usado.
    Apagar(PathBuf),
    /// Avisa que a limpeza falhou e o texto original entrou.
    AvisarLimpezaFalhou,
}

/// A gravação que falhou na transcrição, guardada para "Tentar de novo" (`retryFailedRecording`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Retida {
    gravacao: PathBuf,
    dono: String,
    idioma: String,
}

#[derive(Debug, Default)]
pub struct Controle {
    estado: Estado,
    op: u64,
    capturado: Option<Rascunho>,
    idioma: String,
    gravacao: Option<PathBuf>,
    retida: Option<Retida>,
    bruto: Option<String>,
}

impl Controle {
    pub fn estado(&self) -> &Estado {
        &self.estado
    }

    pub fn op(&self) -> u64 {
        self.op
    }

    /// O dono do rascunho que esta gravação vai receber.
    pub fn dono(&self) -> Option<&str> {
        self.capturado.as_ref().map(|r| r.dono.as_str())
    }

    fn falhar(&mut self, f: Falha) {
        self.estado = Estado::de_falha(f);
    }

    fn parado(&mut self) {
        self.estado = Estado::default();
        self.capturado = None;
        self.bruto = None;
    }

    /// Começa (ou tenta de novo a transcrição guardada). `rascunho` é o do campo agora.
    pub fn comecar(&mut self, rascunho: Option<Rascunho>) -> Vec<Efeito> {
        if !matches!(self.estado.fase, Fase::Parado | Fase::Erro) {
            return Vec::new();
        }
        let Some(rascunho) = rascunho else {
            self.falhar(Falha::nova(mensagens::RASCUNHO_INDISPONIVEL, CodigoErro::RascunhoIndisponivel));
            return Vec::new();
        };
        self.op += 1;
        let mut efeitos = Vec::new();
        if let Some(retida) = self.retida.take() {
            if retida.dono == rascunho.dono {
                self.idioma = retida.idioma;
                self.capturado = Some(rascunho);
                self.gravacao = Some(retida.gravacao.clone());
                self.estado = Estado { fase: Fase::Transcrevendo, ..Default::default() };
                return vec![Efeito::Transcrever { op: self.op, gravacao: Some(retida.gravacao) }];
            }
            efeitos.push(Efeito::Apagar(retida.gravacao));
        }
        self.capturado = Some(rascunho);
        self.estado = Estado { fase: Fase::Preparando, ..Default::default() };
        efeitos.push(Efeito::Preparar { op: self.op });
        efeitos
    }

    /// O motor ficou pronto (com o idioma efetivo) ou falhou.
    pub fn preparado(&mut self, op: u64, resultado: Result<String, Falha>) -> Vec<Efeito> {
        if op != self.op || self.estado.fase != Fase::Preparando {
            return Vec::new();
        }
        match resultado {
            Ok(idioma) => {
                self.idioma = idioma;
                vec![Efeito::AbrirMicrofone { op }]
            }
            Err(f) => {
                self.falhar(f);
                vec![Efeito::Liberar]
            }
        }
    }

    /// O microfone abriu (com o arquivo onde grava, se houver) ou falhou. `rascunho` é o do campo agora: se o dono
    /// mudou durante a preparação, o microfone não começa.
    pub fn microfone_aberto(&mut self, op: u64, resultado: Result<Option<PathBuf>, Falha>, rascunho: Option<Rascunho>) -> Vec<Efeito> {
        if op != self.op || self.estado.fase != Fase::Preparando {
            return match resultado {
                Ok(_) => vec![Efeito::Liberar],
                Err(_) => Vec::new(),
            };
        }
        match resultado {
            Err(f) => {
                self.falhar(f);
                vec![Efeito::Liberar]
            }
            Ok(gravacao) => {
                let dono = self.capturado.as_ref().map(|r| r.dono.clone());
                match rascunho.filter(|r| Some(&r.dono) == dono.as_ref()) {
                    Some(r) => {
                        self.capturado = Some(r);
                        self.gravacao = gravacao;
                        self.estado = Estado { fase: Fase::Gravando, ..Default::default() };
                        Vec::new()
                    }
                    None => {
                        self.falhar(Falha::nova(mensagens::RASCUNHO_INDISPONIVEL, CodigoErro::RascunhoIndisponivel));
                        let mut e = vec![Efeito::Liberar];
                        e.extend(gravacao.map(Efeito::Apagar));
                        e
                    }
                }
            }
        }
    }

    /// Parar e inserir (o ✓ da pílula, o atalho de novo, ou o teto de 5 minutos).
    pub fn parar(&mut self) -> Vec<Efeito> {
        if self.estado.fase != Fase::Gravando {
            return Vec::new();
        }
        self.estado = Estado { fase: Fase::Transcrevendo, ..Default::default() };
        vec![Efeito::Transcrever { op: self.op, gravacao: None }]
    }

    /// A transcrição chegou. `limpar` = a limpeza está ligada; `atual` = o rascunho do dono agora.
    pub fn transcrito(&mut self, op: u64, resultado: Result<String, Falha>, limpar: bool, atual: Option<Rascunho>) -> Vec<Efeito> {
        if op != self.op || self.estado.fase != Fase::Transcrevendo {
            return Vec::new();
        }
        match resultado {
            Err(f) => {
                // A gravação fica guardada: o próximo começo transcreve de novo sem gravar outra vez.
                if let (Some(g), Some(c)) = (self.gravacao.take(), self.capturado.as_ref()) {
                    self.retida = Some(Retida { gravacao: g, dono: c.dono.clone(), idioma: self.idioma.clone() });
                }
                self.falhar(f);
                self.capturado = None;
                vec![Efeito::Liberar]
            }
            Ok(texto) if limpar && !texto.trim().is_empty() => {
                self.bruto = Some(texto.clone());
                self.estado = Estado { fase: Fase::Limpando, ..Default::default() };
                vec![Efeito::Limpar { op, texto }]
            }
            Ok(texto) => self.finalizar(&texto, atual),
        }
    }

    /// A limpeza terminou (ou falhou: entra o texto original e um aviso).
    pub fn limpo(&mut self, op: u64, resultado: Result<String, String>, atual: Option<Rascunho>) -> Vec<Efeito> {
        if op != self.op || self.estado.fase != Fase::Limpando {
            return Vec::new();
        }
        let bruto = self.bruto.take().unwrap_or_default();
        match resultado {
            Ok(texto) if !texto.trim().is_empty() => self.finalizar(&texto, atual),
            Ok(_) => self.finalizar(&bruto, atual),
            Err(_) => {
                let mut e = vec![Efeito::AvisarLimpezaFalhou];
                e.extend(self.finalizar(&bruto, atual));
                e
            }
        }
    }

    /// "Pular": insere o texto original na hora; a limpeza que chegar depois é ignorada.
    pub fn pular_limpeza(&mut self, atual: Option<Rascunho>) -> Vec<Efeito> {
        if self.estado.fase != Fase::Limpando {
            return Vec::new();
        }
        let bruto = self.bruto.take().unwrap_or_default();
        self.op += 1;
        self.finalizar(&bruto, atual)
    }

    fn finalizar(&mut self, texto: &str, atual: Option<Rascunho>) -> Vec<Efeito> {
        let mut efeitos: Vec<Efeito> = self.gravacao.take().map(Efeito::Apagar).into_iter().collect();
        let Some(capturado) = self.capturado.take() else {
            self.falhar(Falha::nova(mensagens::NAO_TERMINOU, CodigoErro::NaoTerminou));
            return efeitos;
        };
        match insercao::resolver(&capturado, atual.as_ref(), texto, &self.idioma) {
            Insercao::Obsoleto => self.falhar(Falha::nova(mensagens::RASCUNHO_MUDOU, CodigoErro::RascunhoMudou)),
            Insercao::Vazio => self.falhar(Falha::nova(mensagens::SEM_FALA, CodigoErro::SemFala)),
            Insercao::Inserir { texto, selecao } => {
                efeitos.insert(0, Efeito::Inserir { dono: capturado.dono, texto, selecao });
                self.parado();
            }
        }
        efeitos
    }

    /// Cancelar (X da pílula ou Esc): em qualquer fase volta ao parado sem inserir nada.
    pub fn cancelar(&mut self) -> Vec<Efeito> {
        match self.estado.fase {
            Fase::Parado => Vec::new(),
            Fase::Erro => {
                self.parado();
                self.retida.take().map(|r| vec![Efeito::Apagar(r.gravacao)]).unwrap_or_default()
            }
            Fase::Preparando | Fase::Transcrevendo | Fase::Limpando => {
                self.op += 1;
                self.parado();
                let mut e = vec![Efeito::Liberar];
                e.extend(self.gravacao.take().map(Efeito::Apagar));
                e
            }
            Fase::Gravando => {
                self.op += 1;
                self.parado();
                let mut e = vec![Efeito::Liberar];
                e.extend(self.gravacao.take().map(Efeito::Apagar));
                e
            }
        }
    }

    /// A captura caiu (microfone desconectado, bloqueado, motor ocupado): descarta sem transcrever.
    pub fn interromper(&mut self, falha: Option<Falha>) -> Vec<Efeito> {
        let falha = falha.unwrap_or_else(|| Falha::nova(mensagens::INTERROMPIDA, CodigoErro::Interrompido));
        match self.estado.fase {
            Fase::Preparando | Fase::Gravando => {
                self.op += 1;
                self.falhar(falha);
                self.capturado = None;
                let mut e = vec![Efeito::Liberar];
                e.extend(self.gravacao.take().map(Efeito::Apagar));
                e
            }
            _ => Vec::new(),
        }
    }

    /// O campo passou a mostrar outro rascunho (`ownerChanged`): uma gravação que não pode sobreviver é cancelada e um
    /// erro antigo some.
    pub fn dono_mudou(&mut self) -> Vec<Efeito> {
        if self.estado.fase == Fase::Parado {
            return Vec::new();
        }
        self.cancelar()
    }

    /// Há uma gravação guardada esperando "Tentar de novo".
    pub fn tem_retida(&self) -> bool {
        self.retida.is_some()
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/ditado-controlador-do-t3.rs"]
mod ditado_controlador_do_t3;
