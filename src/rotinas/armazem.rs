//! O arquivo `rotinas.json`: rotinas, situação de cada uma e o histórico. Toda gravação é atômica e acontece como
//! leitura-alteração-gravação sob uma trava única, então o motor e a tela nunca apagam o que o outro gravou.
//!
//! - Uma linha que não se lê não derruba a lista nem some do arquivo (`ilegiveis`).
//! - Um arquivo ilegível inteiro fica onde está (a tela avisa) e vira `.corrompido` antes de alguém gravar por cima.
//! - Erro de leitura (arquivo preso por outro programa, acesso negado) não é arquivo vazio: volta como erro e nada é
//!   gravado.
//! - A leitura também entende a lista da `agenda.json` antiga (a migração e os arquivos escritos à mão).

use super::{Execucao, Rotina};
use crate::agenda::Estado;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const ARQUIVO: &str = "rotinas.json";
/// O formato anterior. Lido uma vez para migrar; nunca alterado nem apagado.
pub const ARQUIVO_ANTIGO: &str = "agenda.json";
const VERSAO: u32 = 1;
const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// O que o motor sabe de uma rotina além do que a pessoa escolheu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Situacao {
    /// O último horário tratado (rodado, pulado ou perdido).
    pub ultimo_ms: i64,
    pub ultimo_estado: Estado,
    pub ultimo_erro: String,
    /// Quantas execuções começaram.
    pub vezes: u32,
    /// Início da última execução.
    pub ultima_execucao_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Registro {
    #[serde(flatten)]
    pub rotina: Rotina,
    #[serde(default)]
    pub situacao: Situacao,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dados {
    pub rotinas: Vec<Registro>,
    /// Na ordem em que entraram (a mais antiga primeiro).
    pub execucoes: Vec<Execucao>,
    pub ilegiveis: Vec<Value>,
}

impl Dados {
    pub fn registro(&self, id: &str) -> Option<&Registro> {
        self.rotinas.iter().find(|r| r.rotina.id == id)
    }

    pub fn registro_mut(&mut self, id: &str) -> Option<&mut Registro> {
        self.rotinas.iter_mut().find(|r| r.rotina.id == id)
    }

    /// Guarda uma execução, mantendo as [`super::HISTORICO`] mais novas de cada rotina (as abertas ficam).
    pub fn registrar(&mut self, execucao: Execucao) {
        let rotina = execucao.rotina_id.clone();
        self.execucoes.push(execucao);
        let mut sobra = self.execucoes.iter().filter(|e| e.rotina_id == rotina).count().saturating_sub(super::HISTORICO);
        self.execucoes.retain(|e| {
            let sai = sobra > 0 && e.rotina_id == rotina && !e.estado.aberta();
            if sai {
                sobra -= 1;
            }
            !sai
        });
    }
}

#[derive(Serialize)]
struct Saida<'a> {
    versao: u32,
    rotinas: &'a [Registro],
    execucoes: &'a [Execucao],
    #[serde(skip_serializing_if = "<[Value]>::is_empty")]
    ilegiveis: &'a [Value],
}

enum Lido {
    /// Sem arquivo ou vazio.
    Nada,
    Bom(Dados),
    Ilegivel(String),
}

fn interpretar(bytes: &[u8]) -> Lido {
    let util = bytes.strip_prefix(BOM).unwrap_or(bytes);
    if util.iter().all(u8::is_ascii_whitespace) {
        return Lido::Nada;
    }
    let valor: Value = match serde_json::from_slice(util) {
        Ok(v) => v,
        Err(e) => return Lido::Ilegivel(e.to_string()),
    };
    match valor {
        Value::Array(linhas) => Lido::Bom(super::ponte::da_lista_antiga(linhas)),
        Value::Object(mut objeto) if objeto.get("rotinas").is_some_and(Value::is_array) => {
            let mut dados = Dados::default();
            let mut linhas = |chave: &str| match objeto.remove(chave) {
                Some(Value::Array(l)) => l,
                _ => Vec::new(),
            };
            for linha in linhas("rotinas") {
                match serde_json::from_value::<Registro>(linha.clone()) {
                    Ok(r) => dados.rotinas.push(r),
                    Err(_) => dados.ilegiveis.push(linha),
                }
            }
            for linha in linhas("execucoes") {
                match serde_json::from_value::<Execucao>(linha.clone()) {
                    Ok(e) => dados.execucoes.push(e),
                    Err(_) => dados.ilegiveis.push(linha),
                }
            }
            dados.ilegiveis.extend(linhas("ilegiveis"));
            Lido::Bom(dados)
        }
        _ => Lido::Ilegivel("o conteúdo não é um arquivo de rotinas".into()),
    }
}

/// Os bytes do arquivo; `None` se ele não existe. Nos testes, a falha de leitura é simulada (sem depender de trava de
/// outro programa).
fn bytes_do_disco(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    #[cfg(test)]
    falha_simulada::conferir(path)?;
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
pub(crate) mod falha_simulada {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    thread_local!(static FALHA: RefCell<Option<(PathBuf, u32)>> = const { RefCell::new(None) });

    /// Enquanto existe, a falha está armada (só na thread do teste).
    pub(crate) struct Falha;

    impl Drop for Falha {
        fn drop(&mut self) {
            FALHA.with(|f| *f.borrow_mut() = None);
        }
    }

    /// As próximas `vezes` leituras de `path` falham com "acesso negado".
    pub(crate) fn nas_proximas(path: &Path, vezes: u32) -> Falha {
        FALHA.with(|f| *f.borrow_mut() = Some((path.to_owned(), vezes)));
        Falha
    }

    pub(super) fn conferir(path: &Path) -> std::io::Result<()> {
        FALHA.with(|f| match f.borrow_mut().as_mut() {
            Some((alvo, vezes)) if alvo == path && *vezes > 0 => {
                *vezes -= 1;
                Err(std::io::ErrorKind::PermissionDenied.into())
            }
            _ => Ok(()),
        })
    }
}

/// Só lê: nunca mexe no arquivo. Sem arquivo, vazio ou ilegível: nada. Não conseguir ler é erro.
pub fn ler(path: &Path) -> std::io::Result<Dados> {
    Ok(match bytes_do_disco(path)?.map(|b| interpretar(&b)) {
        Some(Lido::Bom(dados)) => dados,
        _ => Dados::default(),
    })
}

/// Por que o arquivo existe e não se lê (para a tela avisar).
pub fn erro_de_leitura(path: &Path) -> Option<String> {
    match bytes_do_disco(path).ok().flatten().map(|b| interpretar(&b)) {
        Some(Lido::Ilegivel(erro)) => Some(erro),
        _ => None,
    }
}

/// Como [`ler`], e um arquivo bom com BOM (Notepad, PowerShell) é regravado sem ele.
pub fn ler_e_arrumar(path: &Path) -> std::io::Result<Dados> {
    let Some(bytes) = bytes_do_disco(path)? else { return Ok(Dados::default()) };
    let Lido::Bom(dados) = interpretar(&bytes) else { return Ok(Dados::default()) };
    if let Some(util) = bytes.strip_prefix(BOM) {
        let _guarda = trava();
        let _ = crate::contratos::escrita_atomica::escrever_atomico(path, util);
    }
    Ok(dados)
}

/// Antes de gravar: se o que está no disco não se lê, vira `.corrompido` em vez de ser apagado.
fn preservar_se_ilegivel(path: &Path) -> std::io::Result<()> {
    // Sem conseguir ler o que está no disco, também não se grava por cima.
    let Some(bytes) = bytes_do_disco(path)? else { return Ok(()) };
    if !matches!(interpretar(&bytes), Lido::Ilegivel(_)) {
        return Ok(());
    }
    let nome = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "rotinas".into());
    let mut destino: PathBuf = path.with_file_name(format!("{nome}.corrompido"));
    let mut n = 1;
    while destino.exists() {
        n += 1;
        destino = path.with_file_name(format!("{nome}.corrompido-{n}"));
    }
    // Sem conseguir guardar a cópia, a gravação não acontece: melhor o erro que a perda.
    std::fs::rename(path, &destino).or_else(|_| std::fs::copy(path, &destino).map(|_| ()))
}

fn escrever(path: &Path, dados: &Dados) -> std::io::Result<()> {
    preservar_se_ilegivel(path)?;
    let saida = Saida { versao: VERSAO, rotinas: &dados.rotinas, execucoes: &dados.execucoes, ilegiveis: &dados.ilegiveis };
    let bytes = serde_json::to_vec_pretty(&saida).map_err(std::io::Error::other)?;
    crate::contratos::escrita_atomica::escrever_atomico(path, &bytes)
}

static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn trava() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Grava o conteúdo inteiro (substitui o que havia).
pub fn gravar(path: &Path, dados: &Dados) -> std::io::Result<()> {
    let _guarda = trava();
    escrever(path, dados)
}

/// Lê, altera e grava sob a trava. Sem mudança, o arquivo não é regravado.
pub fn atualizar<R>(path: &Path, mudar: impl FnOnce(&mut Dados) -> R) -> std::io::Result<R> {
    let _guarda = trava();
    let mut dados = ler(path)?;
    let antes = dados.clone();
    let resultado = mudar(&mut dados);
    if dados != antes || !path.exists() {
        escrever(path, &dados)?;
    }
    Ok(resultado)
}
