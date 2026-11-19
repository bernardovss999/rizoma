//! Os comandos (o que se quer que aconteça). O decisor (`decisor.rs`) transforma cada um em eventos ou o recusa.

use crate::threads::{Message, Thread};

#[derive(Clone, Debug, PartialEq)]
pub enum Comando {
    CriarThread { thread: Thread },
    /// Como `CriarThread`, sem as regras de conteúdo: usada na migração e para alinhar com o disco.
    ImportarThread { thread: Thread },
    ImportarThreads { threads: Vec<Thread> },
    RenomearThread { id: String, title: String, titled: bool },
    ArquivarThread { id: String, arquivada: bool },
    FixarThread { id: String, fixada: bool },
    RemoverThread { id: String },
    AtualizarMeta { thread: Thread },
    EnviarMensagem { id: String, mensagem: Message },
    IniciarTurno { id: String, mensagem: Message },
    AtualizarTurno { id: String, index: usize, mensagem: Message },
    FinalizarTurno { id: String, index: usize, mensagem: Message },
    GravarMensagem { id: String, index: usize, mensagem: Message },
    TruncarMensagens { id: String, len: usize },
    ReordenarThreads { ids: Vec<String> },
}

/// O comando com o seu identificador: o mesmo identificador enviado duas vezes vale uma só (recibo).
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    pub id: String,
    pub comando: Comando,
}

impl Comando {
    /// A conversa que o comando toca (vazio nos que tocam várias).
    pub fn thread_id(&self) -> &str {
        match self {
            Self::CriarThread { thread } | Self::ImportarThread { thread } | Self::AtualizarMeta { thread } => &thread.id,
            Self::RenomearThread { id, .. }
            | Self::ArquivarThread { id, .. }
            | Self::FixarThread { id, .. }
            | Self::RemoverThread { id }
            | Self::EnviarMensagem { id, .. }
            | Self::IniciarTurno { id, .. }
            | Self::AtualizarTurno { id, .. }
            | Self::FinalizarTurno { id, .. }
            | Self::GravarMensagem { id, .. }
            | Self::TruncarMensagens { id, .. } => id,
            Self::ImportarThreads { .. } | Self::ReordenarThreads { .. } => "",
        }
    }

    pub fn nome(&self) -> &'static str {
        match self {
            Self::CriarThread { .. } => "criar_thread",
            Self::ImportarThread { .. } => "importar_thread",
            Self::ImportarThreads { .. } => "importar_threads",
            Self::RenomearThread { .. } => "renomear_thread",
            Self::ArquivarThread { .. } => "arquivar_thread",
            Self::FixarThread { .. } => "fixar_thread",
            Self::RemoverThread { .. } => "remover_thread",
            Self::AtualizarMeta { .. } => "atualizar_meta",
            Self::EnviarMensagem { .. } => "enviar_mensagem",
            Self::IniciarTurno { .. } => "iniciar_turno",
            Self::AtualizarTurno { .. } => "atualizar_turno",
            Self::FinalizarTurno { .. } => "finalizar_turno",
            Self::GravarMensagem { .. } => "gravar_mensagem",
            Self::TruncarMensagens { .. } => "truncar_mensagens",
            Self::ReordenarThreads { .. } => "reordenar_threads",
        }
    }
}
