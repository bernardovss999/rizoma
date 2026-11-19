//! Os eventos da orquestração (o que aconteceu), como o `orchestrationV2` do T3 Code: só os fatos, gravados no log.
//! As conversas do Rizoma são a projeção deles (`projecao.rs`).

use crate::threads::{Message, Thread};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Evento {
    /// Conversa nova (já com as mensagens que ela tiver, como numa bifurcação).
    ThreadCriada { thread: Thread },
    /// Conversa vinda do `harness-threads.json` da v0.1.1 ou de uma divergência corrigida na abertura.
    ThreadImportada { thread: Thread },
    ThreadRenomeada { id: String, title: String, titled: bool },
    ThreadArquivada { id: String, arquivada: bool },
    ThreadFixada { id: String, fixada: bool },
    ThreadRemovida { id: String },
    /// Todos os campos da conversa menos as mensagens (modelo, acesso, fila, sessão, contadores…).
    MetaAtualizada { thread: Thread },
    MensagemEnviada { id: String, mensagem: Message },
    TurnoIniciado { id: String, mensagem: Message },
    /// A mensagem do índice mudou (progresso do turno ou nota). `texto_apos`: o texto gravado é só o que vem depois
    /// dos primeiros `n` bytes do texto que já existia (evita regravar a resposta inteira a cada trecho).
    MensagemGravada {
        id: String,
        index: usize,
        mensagem: Message,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        texto_apos: Option<usize>,
    },
    TurnoFinalizado {
        id: String,
        index: usize,
        mensagem: Message,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        texto_apos: Option<usize>,
    },
    MensagensTruncadas { id: String, len: usize },
    ThreadsReordenadas { ids: Vec<String> },
    /// Ponto de partida depois de compactar o log: todas as conversas de uma vez.
    Base { threads: Vec<Thread> },
}
