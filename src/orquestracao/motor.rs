//! O motor: recebe comandos, decide, grava os eventos no log (uma linha por comando) e aplica na projeção.
//! Cada comando vira um registro atômico: se o app cair no meio de uma linha, a linha cortada é descartada ao reabrir e
//! o comando inteiro não existiu. O mesmo id de comando enviado duas vezes vale uma só (recibo), como o
//! `CommandReceiptStore` do T3 Code.

use super::{
    comando::{Comando, Envelope},
    decisor::{Rejeicao, decidir},
    evento::Evento,
    projecao::{Projecao, em_turno},
};
use crate::threads::{Message, Role, Thread};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

/// Uma linha do log: o comando que foi aceito e os eventos que ele gerou.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Registro {
    pub seq: u64,
    pub em: String,
    pub cmd: String,
    #[serde(default)]
    pub thread: String,
    pub nome: String,
    pub eventos: Vec<Evento>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recibo {
    pub comando_id: String,
    pub thread: String,
    pub nome: String,
    /// Sequência do registro gravado (0 quando o comando não gerou eventos ou foi recusado).
    pub seq: u64,
    pub aceito: bool,
    pub erro: Option<String>,
}

const PREFIXO_AUTO: &str = "auto-";
/// Acima disto (e de três vezes o tamanho logo após a última compactação) o log é reescrito como uma base só.
const LIMITE_COMPACTAR: u64 = 16 * 1024 * 1024;

pub struct Motor {
    pub projecao: Projecao,
    recibos: HashMap<String, Recibo>,
    seq: u64,
    arquivo: Option<PathBuf>,
    handle: Option<File>,
    precisa_quebra: bool,
    bytes: u64,
    base_bytes: u64,
    auto: u64,
    /// Linhas do log que não deram para ler ao abrir (a última cortada por queda, por exemplo).
    pub descartadas: usize,
    /// O último erro de gravação do log, se houve.
    pub erro: Option<String>,
}

impl Motor {
    pub fn em_memoria() -> Self {
        Self {
            projecao: Projecao::default(),
            recibos: HashMap::new(),
            seq: 0,
            arquivo: None,
            handle: None,
            precisa_quebra: false,
            bytes: 0,
            base_bytes: 0,
            auto: 0,
            descartadas: 0,
            erro: None,
        }
    }

    /// Reidrata a projeção do log em `arquivo` (que pode não existir ainda).
    pub fn abrir(arquivo: &Path) -> Self {
        let mut motor = Self::em_memoria();
        motor.arquivo = Some(arquivo.to_path_buf());
        let Ok(bruto) = fs::read(arquivo) else { return motor };
        motor.bytes = bruto.len() as u64;
        motor.precisa_quebra = bruto.last().is_some_and(|b| *b != b'\n');
        let texto = String::from_utf8_lossy(&bruto);
        let mut linhas = 0;
        for linha in texto.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim().is_empty()) {
            linhas += 1;
            match serde_json::from_str::<Registro>(linha) {
                Ok(registro) => {
                    for evento in &registro.eventos {
                        motor.projecao.aplicar(evento);
                    }
                    motor.seq = motor.seq.max(registro.seq);
                    if !registro.cmd.starts_with(PREFIXO_AUTO) {
                        motor.recibos.insert(
                            registro.cmd.clone(),
                            Recibo { comando_id: registro.cmd, thread: registro.thread, nome: registro.nome, seq: registro.seq, aceito: true, erro: None },
                        );
                    }
                }
                Err(_) => motor.descartadas += 1,
            }
        }
        if linhas == 1 && motor.descartadas == 0 {
            motor.base_bytes = motor.bytes;
        }
        motor
    }

    pub fn threads(&self) -> &[Thread] {
        &self.projecao.threads
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn recibo(&self, id: &str) -> Option<&Recibo> {
        self.recibos.get(id)
    }

    /// Decide e, se aceito, grava e aplica. Reenviar o mesmo id devolve o recibo antigo sem repetir nada; o mesmo id
    /// para outra conversa é recusado.
    pub fn despachar(&mut self, envelope: Envelope) -> Result<Recibo, Rejeicao> {
        let Envelope { id, comando } = envelope;
        let thread = comando.thread_id().to_owned();
        if let Some(antigo) = self.recibos.get(&id) {
            if !antigo.thread.is_empty() && !thread.is_empty() && antigo.thread != thread {
                return Err(Rejeicao { codigo: "comando_reutilizado", texto: format!("O comando {id} já foi usado em outra conversa.") });
            }
            return match &antigo.erro {
                Some(erro) => Err(Rejeicao { codigo: "recusado_antes", texto: erro.clone() }),
                None => Ok(antigo.clone()),
            };
        }
        let guardar = !id.starts_with(PREFIXO_AUTO);
        let nome = comando.nome();
        let eventos = match decidir(&self.projecao, &comando) {
            Ok(eventos) => eventos,
            Err(rejeicao) => {
                if guardar {
                    self.recibos.insert(id.clone(), Recibo { comando_id: id, thread, nome: nome.into(), seq: 0, aceito: false, erro: Some(rejeicao.texto.clone()) });
                }
                return Err(rejeicao);
            }
        };
        let mut seq = 0;
        if !eventos.is_empty() {
            self.seq += 1;
            seq = self.seq;
            for evento in &eventos {
                self.projecao.aplicar(evento);
            }
            let registro = Registro { seq, em: crate::local::now_stamp(), cmd: id.clone(), thread: thread.clone(), nome: nome.into(), eventos };
            self.anexar(&registro);
        }
        let recibo = Recibo { comando_id: id.clone(), thread, nome: nome.into(), seq, aceito: true, erro: None };
        if guardar {
            self.recibos.insert(id, recibo.clone());
        }
        Ok(recibo)
    }

    /// Comando gerado pelo próprio motor (ao alinhar com a lista da tela): id automático, sem recibo guardado.
    fn interno(&mut self, comando: Comando) -> bool {
        self.auto += 1;
        let id = format!("{PREFIXO_AUTO}{}-{}", crate::threads::now_ms(), self.auto);
        self.despachar(Envelope { id, comando }).is_ok()
    }

    fn anexar(&mut self, registro: &Registro) {
        let Some(caminho) = self.arquivo.clone() else { return };
        let Ok(mut linha) = serde_json::to_string(registro) else { return };
        linha.push('\n');
        if self.handle.is_none() {
            match OpenOptions::new().create(true).append(true).open(&caminho) {
                Ok(f) => self.handle = Some(f),
                Err(e) => {
                    self.erro = Some(e.to_string());
                    return;
                }
            }
            if self.precisa_quebra {
                linha.insert(0, '\n');
                self.precisa_quebra = false;
            }
        }
        if let Some(f) = self.handle.as_mut() {
            match f.write_all(linha.as_bytes()) {
                Ok(()) => self.bytes += linha.len() as u64,
                Err(e) => self.erro = Some(e.to_string()),
            }
        }
    }

    pub fn deve_compactar(&self) -> bool {
        self.arquivo.is_some() && self.bytes > LIMITE_COMPACTAR && self.bytes > self.base_bytes.saturating_mul(3)
    }

    /// Reescreve o log como um único registro `Base` com o estado de agora (grava ao lado e troca).
    pub fn compactar(&mut self) -> Result<(), String> {
        let Some(caminho) = self.arquivo.clone() else { return Ok(()) };
        self.handle = None;
        self.seq += 1;
        let registro = Registro {
            seq: self.seq,
            em: crate::local::now_stamp(),
            cmd: format!("{PREFIXO_AUTO}compactacao-{}", self.seq),
            thread: String::new(),
            nome: "compactar".into(),
            eventos: vec![Evento::Base { threads: self.projecao.threads.clone() }],
        };
        let mut linha = serde_json::to_string(&registro).map_err(|e| e.to_string())?;
        linha.push('\n');
        let provisorio = caminho.with_extension("jsonl.tmp");
        fs::write(&provisorio, &linha).map_err(|e| e.to_string())?;
        fs::rename(&provisorio, &caminho).map_err(|e| e.to_string())?;
        self.bytes = linha.len() as u64;
        self.base_bytes = self.bytes;
        self.precisa_quebra = false;
        self.recibos.clear();
        Ok(())
    }

    /// Faz a projeção ficar igual a `alvo` (a lista que a tela tem) gerando comandos: o que é um fato conhecido
    /// (conversa criada, mensagem enviada, turno iniciado/finalizado, renomear, arquivar, fixar, remover) vira o
    /// comando próprio, passando pelas regras do decisor; o que sobra vira `AtualizarMeta`/`GravarMensagem`.
    /// Devolve quantas conversas ficaram sem poder entrar (id vazio).
    pub fn reconciliar(&mut self, alvo: &mut [Thread]) -> usize {
        let mut ignoradas = 0;
        let ids: Vec<String> = alvo.iter().map(|t| t.id.clone()).collect();
        let sobrando: Vec<String> = self.projecao.threads.iter().filter(|p| !ids.contains(&p.id)).map(|p| p.id.clone()).collect();
        for id in sobrando {
            self.interno(Comando::RemoverThread { id });
        }
        for t in alvo.iter_mut() {
            match self.projecao.indice(&t.id) {
                None => {
                    if !self.interno(Comando::CriarThread { thread: t.clone() }) && !self.interno(Comando::ImportarThread { thread: t.clone() }) {
                        ignoradas += 1;
                    }
                }
                Some(i) => self.reconciliar_thread(i, t),
            }
        }
        let ordem: Vec<String> = alvo.iter().filter(|t| self.projecao.indice(&t.id).is_some()).map(|t| t.id.clone()).collect();
        self.interno(Comando::ReordenarThreads { ids: ordem });
        ignoradas
    }

    fn meta_igual(&mut self, i: usize, t: &mut Thread) -> bool {
        let p = &mut self.projecao.threads[i];
        let (pm, tm) = (std::mem::take(&mut p.messages), std::mem::take(&mut t.messages));
        let igual = *p == *t;
        p.messages = pm;
        t.messages = tm;
        igual
    }

    fn reconciliar_thread(&mut self, i: usize, t: &mut Thread) {
        let id = t.id.clone();
        // Mensagens: o prefixo igual fica; o resto vira comandos.
        let (plen, tlen, comum) = {
            let p = &self.projecao.threads[i];
            let comum = p.messages.iter().zip(&t.messages).take_while(|(a, b)| a == b).count();
            (p.messages.len(), t.messages.len(), comum)
        };
        if tlen < plen {
            self.interno(Comando::TruncarMensagens { id: id.clone(), len: comum.min(tlen) });
        }
        for j in comum..tlen {
            let nova = t.messages[j].clone();
            let atual = self.projecao.threads[i].messages.len();
            let especifico = if j >= atual {
                match (nova.role, nova.ok) {
                    (Role::User, _) => Some(Comando::EnviarMensagem { id: id.clone(), mensagem: nova.clone() }),
                    (Role::Agent, None) => Some(Comando::IniciarTurno { id: id.clone(), mensagem: nova.clone() }),
                    _ => None,
                }
            } else {
                let aberto = em_turno(&self.projecao.threads[i]) && j + 1 == atual;
                match (aberto, nova.ok) {
                    (true, Some(_)) => Some(Comando::FinalizarTurno { id: id.clone(), index: j, mensagem: nova.clone() }),
                    (true, None) => Some(Comando::AtualizarTurno { id: id.clone(), index: j, mensagem: nova.clone() }),
                    _ => None,
                }
            };
            let feito = especifico.is_some_and(|c| self.interno(c));
            if !feito {
                self.interno(Comando::GravarMensagem { id: id.clone(), index: j.min(self.projecao.threads[i].messages.len()), mensagem: nova });
            }
        }
        // Metadados: os fatos conhecidos primeiro, o resto de uma vez.
        if self.meta_igual(i, t) {
            return;
        }
        let (titulo, titulado, arquivada, fixada) = {
            let p = &self.projecao.threads[i];
            (p.title != t.title || p.titled != t.titled, t.titled, p.archived != t.archived, p.pinned != t.pinned)
        };
        if titulo {
            self.interno(Comando::RenomearThread { id: id.clone(), title: t.title.clone(), titled: titulado });
        }
        if arquivada {
            self.interno(Comando::ArquivarThread { id: id.clone(), arquivada: t.archived });
        }
        if fixada && self.projecao.threads[i].pinned != t.pinned {
            self.interno(Comando::FixarThread { id: id.clone(), fixada: t.pinned });
        }
        if !self.meta_igual(i, t) {
            let meta = Thread { messages: Vec::new(), ..t.clone() };
            self.interno(Comando::AtualizarMeta { thread: meta });
        }
    }
}

/// Uma mensagem de usuário simples, para os testes e para quem despacha comandos sem montar a `Message` toda.
pub fn mensagem_do_usuario(texto: &str, at: &str) -> Message {
    Message { role: Role::User, text: texto.to_owned(), at: at.to_owned(), ok: Some(true), ..Default::default() }
}
