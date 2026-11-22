//! O arquivo de projeto `t3.json` na raiz do repositório: scripts que a equipe compartilha (nome, comando, ícone,
//! rodar ao criar a worktree) e padrões do projeto. Lido como JSON tolerante (comentários e vírgula sobrando), com
//! as mesmas recusas do esquema do T3. O estado segue `useT3ProjectFileState`: ausente, inválido ou válido.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/contracts/src/t3ProjectFile.ts`,
//! `packages/shared/src/t3ProjectFile.ts`, `packages/shared/src/schemaJson.ts` e
//! `apps/web/src/hooks/useT3ProjectFileScripts.ts`.

use serde_json::{Map, Value};
use std::path::Path;

pub const NOME_DO_ARQUIVO: &str = "t3.json";
pub const URL_DO_ESQUEMA: &str = "https://t3.codes/schema/t3.json";
const MAX_CAMINHO: usize = 512;
const MAX_SCRIPTS: usize = 50;
/// A leitura de arquivo do projeto no T3 corta arquivos grandes (`truncated`); cortado conta como ausente.
const MAX_BYTES: u64 = 1024 * 1024;

pub const ICONES: [&str; 6] = ["play", "test", "lint", "configure", "build", "debug"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Script {
    pub name: String,
    pub command: String,
    pub icon: Option<String>,
    pub run_on_worktree_create: Option<bool>,
    pub run_on_settle: Option<bool>,
    pub stop_on_settle: Option<bool>,
    pub r#async: Option<bool>,
    pub preview_url: Option<String>,
    pub auto_open_preview: Option<bool>,
}

impl Script {
    /// O ícone mostrado no menu de scripts; sem ícone, "play".
    pub fn icone(&self) -> &str {
        self.icon.as_deref().unwrap_or("play")
    }

    /// Só scripts de criação de worktree esperam: `async` vale `true` quando não vem.
    pub fn segura_o_agente(&self) -> bool {
        self.run_on_worktree_create == Some(true) && self.r#async == Some(false)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArquivoProjeto {
    pub schema: Option<String>,
    pub icon_path: Option<String>,
    pub default_thread_env_mode: Option<String>,
    pub worktree_submodules: Option<String>,
    pub worktree_sparse_patterns_path: Option<String>,
    pub scripts: Option<Vec<Script>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Estado {
    Ausente,
    Invalido,
    Valido(ArquivoProjeto),
}

impl Estado {
    pub fn scripts(&self) -> &[Script] {
        match self {
            Estado::Valido(ArquivoProjeto { scripts: Some(scripts), .. }) => scripts,
            _ => &[],
        }
    }
}

/// `parseLenientJsonGetter`: tira comentários `//` e `/* */` (fora de texto entre aspas, então a URL dentro de um
/// bloco some com o bloco) trocando-os por espaço, e depois a vírgula antes de `}` ou `]`.
pub fn json_tolerante(texto: &str) -> String {
    let chars: Vec<char> = texto.chars().collect();
    let mut sem_comentarios = String::with_capacity(texto.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            i = copia_texto(&chars, i, &mut sem_comentarios);
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' && chars[i] != '\r' {
                i += 1;
            }
            sem_comentarios.push(' ');
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            match (i + 2..chars.len().saturating_sub(1)).find(|&j| chars[j] == '*' && chars[j + 1] == '/') {
                Some(fim) => {
                    i = fim + 2;
                    sem_comentarios.push(' ');
                }
                // Bloco sem fim: fica como está e o JSON falha adiante, como no T3.
                None => {
                    sem_comentarios.push(c);
                    i += 1;
                }
            }
        } else {
            sem_comentarios.push(c);
            i += 1;
        }
    }

    let chars: Vec<char> = sem_comentarios.chars().collect();
    let mut saida = String::with_capacity(sem_comentarios.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            i = copia_texto(&chars, i, &mut saida);
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if matches!(chars.get(j), Some('}') | Some(']')) {
                // O espaço entre a vírgula e o fecho fica; só a vírgula sai.
                i += 1;
                continue;
            }
        }
        saida.push(c);
        i += 1;
    }
    saida
}

/// Copia um texto entre aspas inteiro (com escapes) e devolve o índice depois dele.
fn copia_texto(chars: &[char], inicio: usize, saida: &mut String) -> usize {
    saida.push('"');
    let mut i = inicio + 1;
    while i < chars.len() {
        let c = chars[i];
        saida.push(c);
        if c == '\\' && i + 1 < chars.len() {
            saida.push(chars[i + 1]);
            i += 2;
            continue;
        }
        i += 1;
        if c == '"' {
            break;
        }
    }
    i
}

/// `trimmedNonEmpty`: texto aparado e não vazio (o limite vale para o texto como veio).
fn texto(obj: &Map<String, Value>, chave: &str, max: Option<usize>) -> Result<Option<String>, ()> {
    match obj.get(chave) {
        None => Ok(None),
        Some(Value::String(s)) => {
            if s.is_empty() || max.is_some_and(|m| s.chars().count() > m) {
                return Err(());
            }
            let aparado = s.trim();
            if aparado.is_empty() { Err(()) } else { Ok(Some(aparado.to_owned())) }
        }
        Some(_) => Err(()),
    }
}

fn booleano(obj: &Map<String, Value>, chave: &str) -> Result<Option<bool>, ()> {
    match obj.get(chave) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(()),
    }
}

fn literal(obj: &Map<String, Value>, chave: &str, aceitos: &[&str]) -> Result<Option<String>, ()> {
    match obj.get(chave) {
        None => Ok(None),
        Some(Value::String(s)) if aceitos.contains(&s.as_str()) => Ok(Some(s.clone())),
        Some(_) => Err(()),
    }
}

fn script(valor: &Value) -> Result<Script, ()> {
    let obj = valor.as_object().ok_or(())?;
    Ok(Script {
        name: texto(obj, "name", None)?.ok_or(())?,
        command: texto(obj, "command", None)?.ok_or(())?,
        icon: literal(obj, "icon", &ICONES)?,
        run_on_worktree_create: booleano(obj, "runOnWorktreeCreate")?,
        run_on_settle: booleano(obj, "runOnSettle")?,
        stop_on_settle: booleano(obj, "stopOnSettle")?,
        r#async: booleano(obj, "async")?,
        preview_url: texto(obj, "previewUrl", None)?,
        auto_open_preview: booleano(obj, "autoOpenPreview")?,
    })
}

/// `parseT3ProjectFile`: o arquivo decodificado, ou `None` se o JSON ou algum campo não passa no esquema.
/// Chaves desconhecidas são ignoradas, como no decode do esquema.
pub fn ler(conteudo: &str) -> Option<ArquivoProjeto> {
    let valor: Value = serde_json::from_str(&json_tolerante(conteudo)).ok()?;
    let obj = valor.as_object()?;
    let campos = || -> Result<ArquivoProjeto, ()> {
        let schema = match obj.get("$schema") {
            None => None,
            Some(Value::String(s)) => Some(s.clone()),
            Some(_) => return Err(()),
        };
        let scripts = match obj.get("scripts") {
            None => None,
            Some(Value::Array(lista)) if lista.len() <= MAX_SCRIPTS => Some(lista.iter().map(script).collect::<Result<Vec<_>, _>>()?),
            Some(_) => return Err(()),
        };
        Ok(ArquivoProjeto {
            schema,
            icon_path: texto(obj, "iconPath", Some(MAX_CAMINHO))?,
            default_thread_env_mode: literal(obj, "defaultThreadEnvMode", &["local", "worktree"])?,
            worktree_submodules: literal(obj, "worktreeSubmodules", &["recursive", "top-level", "none"])?,
            worktree_sparse_patterns_path: texto(obj, "worktreeSparsePatternsPath", Some(MAX_CAMINHO))?,
            scripts,
        })
    };
    campos().ok()
}

/// `useT3ProjectFileState`: sem conteúdo (sem pasta, sem arquivo ou cortado) é ausente; senão inválido ou válido.
pub fn estado_do_conteudo(conteudo: Option<&str>) -> Estado {
    match conteudo {
        None => Estado::Ausente,
        Some(texto) => ler(texto).map(Estado::Valido).unwrap_or(Estado::Invalido),
    }
}

/// Lê `t3.json` na raiz de `cwd`. Sem pasta (`None`), arquivo ausente ou grande demais: ausente.
pub fn estado_da_pasta(cwd: Option<&Path>) -> Estado {
    let Some(cwd) = cwd else { return Estado::Ausente };
    let caminho = cwd.join(NOME_DO_ARQUIVO);
    let cabe = std::fs::metadata(&caminho).map(|m| m.is_file() && m.len() <= MAX_BYTES).unwrap_or(false);
    if !cabe {
        return Estado::Ausente;
    }
    estado_do_conteudo(std::fs::read_to_string(&caminho).ok().as_deref())
}

/// `useT3ProjectFileScripts`: os scripts do `t3.json`, ou nenhum.
pub fn scripts_da_pasta(cwd: Option<&Path>) -> Vec<Script> {
    estado_da_pasta(cwd).scripts().to_vec()
}

/// Os scripts que rodam sozinhos depois de criar a worktree de uma conversa nova, na ordem do arquivo.
pub fn scripts_ao_criar_worktree(scripts: &[Script]) -> Vec<&Script> {
    scripts.iter().filter(|s| s.run_on_worktree_create == Some(true)).collect()
}
