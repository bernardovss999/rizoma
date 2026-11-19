//! A projeção: as conversas do Rizoma como resultado dos eventos. `aplicar` nunca falha nem entra em pânico: um log
//! com evento de conversa que não existe (log cortado, versão futura) é ignorado naquele evento.

use super::evento::Evento;
use crate::threads::{Message, Role, Thread};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Projecao {
    pub threads: Vec<Thread>,
}

impl Projecao {
    pub fn indice(&self, id: &str) -> Option<usize> {
        self.threads.iter().position(|t| t.id == id)
    }

    pub fn thread(&self, id: &str) -> Option<&Thread> {
        self.indice(id).map(|i| &self.threads[i])
    }

    pub fn aplicar(&mut self, evento: &Evento) {
        match evento {
            Evento::ThreadCriada { thread } | Evento::ThreadImportada { thread } => match self.indice(&thread.id) {
                Some(i) => self.threads[i] = thread.clone(),
                None => self.threads.push(thread.clone()),
            },
            Evento::ThreadRenomeada { id, title, titled } => {
                if let Some(t) = self.mutavel(id) {
                    t.title = title.clone();
                    t.titled = *titled;
                }
            }
            Evento::ThreadArquivada { id, arquivada } => {
                if let Some(t) = self.mutavel(id) {
                    t.archived = *arquivada;
                    if *arquivada {
                        t.pinned = false;
                    }
                }
            }
            Evento::ThreadFixada { id, fixada } => {
                if let Some(t) = self.mutavel(id) {
                    t.pinned = *fixada;
                }
            }
            Evento::ThreadRemovida { id } => self.threads.retain(|t| &t.id != id),
            Evento::MetaAtualizada { thread } => {
                if let Some(t) = self.mutavel(&thread.id) {
                    let mensagens = std::mem::take(&mut t.messages);
                    *t = Thread { messages: mensagens, ..thread.clone() };
                }
            }
            Evento::MensagemEnviada { id, mensagem } | Evento::TurnoIniciado { id, mensagem } => {
                if let Some(t) = self.mutavel(id) {
                    if !mensagem.at.is_empty() {
                        t.updated = mensagem.at.clone();
                    }
                    t.messages.push(mensagem.clone());
                }
            }
            Evento::MensagemGravada { id, index, mensagem, texto_apos } | Evento::TurnoFinalizado { id, index, mensagem, texto_apos } => {
                if let Some(t) = self.mutavel(id) {
                    gravar(t, *index, mensagem, *texto_apos);
                }
            }
            Evento::MensagensTruncadas { id, len } => {
                if let Some(t) = self.mutavel(id) {
                    t.messages.truncate(*len);
                }
            }
            Evento::ThreadsReordenadas { ids } => {
                let mut resto = std::mem::take(&mut self.threads);
                for id in ids {
                    if let Some(p) = resto.iter().position(|t| &t.id == id) {
                        self.threads.push(resto.remove(p));
                    }
                }
                self.threads.extend(resto);
            }
            Evento::Base { threads } => self.threads = threads.clone(),
        }
    }

    fn mutavel(&mut self, id: &str) -> Option<&mut Thread> {
        self.threads.iter_mut().find(|t| t.id == id)
    }
}

fn gravar(t: &mut Thread, index: usize, mensagem: &Message, texto_apos: Option<usize>) {
    let mut nova = mensagem.clone();
    if let (Some(n), Some(antiga)) = (texto_apos, t.messages.get(index))
        && n <= antiga.text.len()
        && antiga.text.is_char_boundary(n)
    {
        nova.text = format!("{}{}", &antiga.text[..n], mensagem.text);
    }
    if index < t.messages.len() {
        t.messages[index] = nova;
    } else {
        t.messages.push(nova);
    }
}

/// O turno do agente está aberto (a última mensagem é do agente e não terminou).
pub fn em_turno(t: &Thread) -> bool {
    t.messages.last().is_some_and(|m| m.role == Role::Agent && m.ok.is_none())
}
