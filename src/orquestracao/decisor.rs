//! O decisor: dado o estado (projeção) e um comando, devolve os eventos ou recusa com um motivo. As regras seguem o
//! `decider` do T3 Code: a conversa precisa existir, o id não se repete, só um turno aberto por conversa.

use super::{
    comando::Comando,
    evento::Evento,
    projecao::{Projecao, em_turno},
};
use crate::threads::{Message, Role, Thread};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejeicao {
    pub codigo: &'static str,
    pub texto: String,
}

fn nao(codigo: &'static str, texto: impl Into<String>) -> Rejeicao {
    Rejeicao { codigo, texto: texto.into() }
}

fn existe<'a>(p: &'a Projecao, id: &str) -> Result<&'a Thread, Rejeicao> {
    p.thread(id).ok_or_else(|| nao("thread_inexistente", format!("A conversa {id} não existe.")))
}

/// Quando a mensagem nova só acrescenta texto ao que já existia no índice, grava só o acréscimo.
fn so_o_acrescimo(t: &Thread, index: usize, mensagem: &Message) -> (Message, Option<usize>) {
    if let Some(antiga) = t.messages.get(index)
        && !antiga.text.is_empty()
        && mensagem.text.len() >= antiga.text.len()
        && mensagem.text.starts_with(&antiga.text)
    {
        let n = antiga.text.len();
        return (Message { text: mensagem.text[n..].to_owned(), ..mensagem.clone() }, Some(n));
    }
    (mensagem.clone(), None)
}

pub fn decidir(p: &Projecao, comando: &Comando) -> Result<Vec<Evento>, Rejeicao> {
    match comando {
        Comando::CriarThread { thread } => {
            if thread.id.trim().is_empty() {
                return Err(nao("id_vazio", "A conversa precisa de um id."));
            }
            if thread.title.trim().is_empty() {
                return Err(nao("titulo_vazio", "A conversa precisa de um título."));
            }
            if p.indice(&thread.id).is_some() {
                return Err(nao("thread_ja_existe", format!("A conversa {} já existe.", thread.id)));
            }
            Ok(vec![Evento::ThreadCriada { thread: thread.clone() }])
        }
        Comando::ImportarThread { thread } => {
            if thread.id.trim().is_empty() {
                return Err(nao("id_vazio", "A conversa precisa de um id."));
            }
            Ok(vec![Evento::ThreadImportada { thread: thread.clone() }])
        }
        Comando::ImportarThreads { threads } => Ok(threads
            .iter()
            .filter(|t| !t.id.trim().is_empty() && p.indice(&t.id).is_none())
            .map(|t| Evento::ThreadImportada { thread: t.clone() })
            .collect()),
        Comando::RenomearThread { id, title, titled } => {
            let t = existe(p, id)?;
            let title = title.trim();
            if title.is_empty() {
                return Err(nao("titulo_vazio", "O título não pode ficar vazio."));
            }
            if t.title == title && t.titled == *titled {
                return Ok(Vec::new());
            }
            Ok(vec![Evento::ThreadRenomeada { id: id.clone(), title: title.to_owned(), titled: *titled }])
        }
        Comando::ArquivarThread { id, arquivada } => {
            let t = existe(p, id)?;
            if t.archived == *arquivada {
                return Ok(Vec::new());
            }
            Ok(vec![Evento::ThreadArquivada { id: id.clone(), arquivada: *arquivada }])
        }
        Comando::FixarThread { id, fixada } => {
            let t = existe(p, id)?;
            if t.pinned == *fixada {
                return Ok(Vec::new());
            }
            Ok(vec![Evento::ThreadFixada { id: id.clone(), fixada: *fixada }])
        }
        Comando::RemoverThread { id } => {
            existe(p, id)?;
            Ok(vec![Evento::ThreadRemovida { id: id.clone() }])
        }
        Comando::AtualizarMeta { thread } => {
            existe(p, &thread.id)?;
            Ok(vec![Evento::MetaAtualizada { thread: Thread { messages: Vec::new(), ..thread.clone() } }])
        }
        Comando::EnviarMensagem { id, mensagem } => {
            let t = existe(p, id)?;
            if mensagem.role != Role::User {
                return Err(nao("papel_invalido", "Só a pessoa envia mensagem; o agente responde por turno."));
            }
            if mensagem.text.trim().is_empty() && mensagem.files.is_empty() {
                return Err(nao("mensagem_vazia", "A mensagem está vazia."));
            }
            if em_turno(t) {
                return Err(nao("turno_em_andamento", "Há um turno em andamento: a mensagem vai para a fila."));
            }
            Ok(vec![Evento::MensagemEnviada { id: id.clone(), mensagem: mensagem.clone() }])
        }
        Comando::IniciarTurno { id, mensagem } => {
            let t = existe(p, id)?;
            if mensagem.role != Role::Agent || mensagem.ok.is_some() {
                return Err(nao("turno_invalido", "O turno começa como mensagem do agente em andamento."));
            }
            if em_turno(t) {
                return Err(nao("turno_em_andamento", "Já há um turno em andamento nesta conversa."));
            }
            Ok(vec![Evento::TurnoIniciado { id: id.clone(), mensagem: mensagem.clone() }])
        }
        Comando::AtualizarTurno { id, index, mensagem } => {
            let t = existe(p, id)?;
            if !em_turno(t) || *index + 1 != t.messages.len() {
                return Err(nao("sem_turno", "Não há turno em andamento nesse ponto."));
            }
            if mensagem.ok.is_some() {
                return Err(nao("turno_invalido", "Para terminar o turno use FinalizarTurno."));
            }
            let (mensagem, texto_apos) = so_o_acrescimo(t, *index, mensagem);
            Ok(vec![Evento::MensagemGravada { id: id.clone(), index: *index, mensagem, texto_apos }])
        }
        Comando::FinalizarTurno { id, index, mensagem } => {
            let t = existe(p, id)?;
            if !em_turno(t) || *index + 1 != t.messages.len() {
                return Err(nao("sem_turno", "Não há turno em andamento para finalizar."));
            }
            if mensagem.ok.is_none() {
                return Err(nao("turno_invalido", "O fim do turno precisa dizer se deu certo ou não."));
            }
            let (mensagem, texto_apos) = so_o_acrescimo(t, *index, mensagem);
            Ok(vec![Evento::TurnoFinalizado { id: id.clone(), index: *index, mensagem, texto_apos }])
        }
        Comando::GravarMensagem { id, index, mensagem } => {
            let t = existe(p, id)?;
            if *index > t.messages.len() {
                return Err(nao("indice_invalido", format!("A mensagem {index} fica depois do fim da conversa.")));
            }
            let (mensagem, texto_apos) = so_o_acrescimo(t, *index, mensagem);
            Ok(vec![Evento::MensagemGravada { id: id.clone(), index: *index, mensagem, texto_apos }])
        }
        Comando::TruncarMensagens { id, len } => {
            let t = existe(p, id)?;
            if *len >= t.messages.len() {
                return Ok(Vec::new());
            }
            Ok(vec![Evento::MensagensTruncadas { id: id.clone(), len: *len }])
        }
        Comando::ReordenarThreads { ids } => {
            let atual: Vec<&str> = p.threads.iter().map(|t| t.id.as_str()).collect();
            if atual.len() == ids.len() && atual.iter().zip(ids).all(|(a, b)| *a == b) {
                return Ok(Vec::new());
            }
            Ok(vec![Evento::ThreadsReordenadas { ids: ids.clone() }])
        }
    }
}
