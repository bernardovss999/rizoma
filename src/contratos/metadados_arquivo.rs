//! Cache de metadados de arquivo das menções de caminho (os chips `@arquivo` da conversa).
//!
//! Portions adapted from t3code (`packages/client-runtime/src/state/fileMetadata.ts`),
//! Copyright (c) 2026 T3 Tools Inc., MIT.
//!
//! O mesmo comportamento do T3, com o transporte trocado por uma função de leitura em lote (no app
//! local, `std::fs::metadata`; veja [`ler_do_disco`]):
//! - cache por sessão de ambiente, chave pelo caminho normalizado, validade de 60 s, até 1024 entradas;
//! - conversas retidas guardam o que já leram: entrada conhecida não expira, ausência expira em 60 s
//!   (o agente cita caminhos antes de criá-los);
//! - leituras em lotes de até 64 pedidos, sem repetir caminho;
//! - invalidar um caminho com leitura em curso marca o pedido, e só esse caminho é lido de novo;
//! - listagens semeiam pastas e tiram o tipo velho de arquivos (só um `stat` dá o tamanho);
//!   a leitura de um arquivo semeia o tamanho;
//! - reconectar descarta o que a sessão anterior sabia.

use crate::contratos::caminhos::{normalize_project_path_for_comparison, resolve_workspace_file_path};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

pub const METADATA_STALE_TIME_MS: i64 = 60_000;
pub const METADATA_CACHE_LIMIT: usize = 1024;
pub const FILESYSTEM_METADATA_BATCH_LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq)]
struct Guardado {
    value: Option<Value>,
    expires: i64,
}

#[derive(Default)]
struct SessaoCache {
    /// Em ordem de inserção: a mais antiga sai primeiro quando passa do limite.
    entradas: Vec<(String, Guardado)>,
    versao_invalidacao: u64,
    /// Fichas válidas dos pedidos em curso, por caminho.
    em_curso: HashMap<String, Vec<u64>>,
}

impl SessaoCache {
    fn pega(&self, chave: &str) -> Option<&Guardado> {
        self.entradas.iter().find(|(k, _)| k == chave).map(|(_, g)| g)
    }

    fn tira(&mut self, chave: &str) {
        self.entradas.retain(|(k, _)| k != chave);
    }
}

struct ConversaRetida {
    leitores: usize,
    sessoes: HashMap<u64, HashMap<String, Guardado>>,
}

/// Um pedido de leitura: o caminho e, quando é chip de conversa, a conversa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leitura {
    pub environment_id: String,
    pub path: String,
    pub thread_id: Option<String>,
}

impl Leitura {
    pub fn nova(env: &str, path: &str, thread: Option<&str>) -> Self {
        Self { environment_id: env.into(), path: path.into(), thread_id: thread.map(str::to_string) }
    }
}

/// Um lote a buscar: os caminhos, na ordem, de uma sessão.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lote {
    pub environment_id: String,
    sessao: u64,
    pub paths: Vec<String>,
    fichas: Vec<(String, u64)>,
    /// (índice da leitura, caminho, conversa retida)
    esperando: Vec<(usize, String, Option<String>)>,
}

pub type Resultado = Result<Option<Value>, String>;

/// `createFileMetadataAtoms`.
#[derive(Default)]
pub struct CacheMetadados {
    sessao_por_ambiente: HashMap<String, u64>,
    proxima_sessao: u64,
    caches: HashMap<u64, SessaoCache>,
    retidas: HashMap<String, ConversaRetida>,
    proxima_ficha: u64,
    validas: HashMap<u64, bool>,
    revisoes: HashMap<(String, String), u64>,
    /// Os lotes pedidos, em ordem (para a tela de diagnóstico e os testes).
    pub lotes: Vec<Vec<String>>,
}

fn chave_conversa(env: &str, thread: &str) -> String {
    serde_json::to_string(&json!([env, thread])).unwrap_or_default()
}

/// `{...anterior, ...novo}` quando os dois têm o mesmo `kind`.
fn mescla(anterior: Option<&Value>, novo: &Value) -> Value {
    match (anterior.and_then(Value::as_object), novo.as_object()) {
        (Some(a), Some(n)) if a.get("kind") == n.get("kind") => {
            let mut m: Map<String, Value> = a.clone();
            for (k, v) in n {
                m.insert(k.clone(), v.clone());
            }
            Value::Object(m)
        }
        _ => novo.clone(),
    }
}

fn kind(v: Option<&Value>) -> Option<&str> {
    v.and_then(|v| v.get("kind")).and_then(Value::as_str)
}

impl CacheMetadados {
    pub fn novo() -> Self {
        Self::default()
    }

    /// A sessão atual do ambiente (a primeira conexão abre uma).
    fn sessao(&mut self, env: &str) -> u64 {
        if let Some(s) = self.sessao_por_ambiente.get(env) {
            return *s;
        }
        self.proxima_sessao += 1;
        let s = self.proxima_sessao;
        self.sessao_por_ambiente.insert(env.into(), s);
        s
    }

    /// Reconexão: uma sessão nova, sem nada do que a anterior sabia.
    pub fn reconectar(&mut self, env: &str) {
        self.proxima_sessao += 1;
        let s = self.proxima_sessao;
        if let Some(velha) = self.sessao_por_ambiente.insert(env.into(), s) {
            self.caches.remove(&velha);
        }
    }

    /// `retainThread`: enquanto alguém lê a conversa, ela guarda o que leu.
    pub fn reter_conversa(&mut self, env: &str, thread: &str) {
        let r = self.retidas.entry(chave_conversa(env, thread)).or_insert_with(|| ConversaRetida { leitores: 0, sessoes: HashMap::new() });
        r.leitores += 1;
    }

    pub fn soltar_conversa(&mut self, env: &str, thread: &str) {
        let k = chave_conversa(env, thread);
        if let Some(r) = self.retidas.get_mut(&k) {
            r.leitores = r.leitores.saturating_sub(1);
            if r.leitores == 0 {
                self.retidas.remove(&k);
            }
        }
    }

    fn conhecida(&self, sessao: u64, path: &str, agora: i64) -> Option<Guardado> {
        let chave = normalize_project_path_for_comparison(path);
        self.caches.get(&sessao).and_then(|c| c.pega(&chave)).filter(|g| g.expires > agora).cloned()
    }

    fn lembra(&mut self, sessao: u64, path: &str, value: Option<Value>, agora: i64, parcial: bool) {
        let chave = normalize_project_path_for_comparison(path);
        let entrada = Guardado { value: value.clone(), expires: agora + METADATA_STALE_TIME_MS };
        let cache = self.caches.entry(sessao).or_default();
        cache.tira(&chave);
        cache.entradas.push((chave.clone(), entrada.clone()));
        if cache.entradas.len() > METADATA_CACHE_LIMIT {
            cache.entradas.remove(0);
        }
        for conversa in self.retidas.values_mut() {
            if let Some(retida) = conversa.sessoes.get_mut(&sessao) {
                if let Some(anterior) = retida.get(&chave) {
                    let v = match (&value, parcial) {
                        (Some(novo), true) => Some(mescla(anterior.value.as_ref(), novo)),
                        _ => value.clone(),
                    };
                    retida.insert(chave.clone(), Guardado { value: v, expires: entrada.expires });
                }
            }
        }
    }

    /// `metadata(...)` de um caminho já resolvido pelo que se sabe; `None` quando é preciso buscar.
    fn do_que_se_sabe(&mut self, leitura: &Leitura, agora: i64) -> Option<Option<Value>> {
        let sessao = self.sessao(&leitura.environment_id);
        let path = normalize_project_path_for_comparison(&leitura.path);
        let conversa = leitura.thread_id.as_deref().map(|t| chave_conversa(&leitura.environment_id, t)).filter(|k| self.retidas.contains_key(k));
        if let Some(k) = &conversa {
            let retida = self.retidas.get_mut(k).unwrap().sessoes.entry(sessao).or_default();
            if let Some(g) = retida.get(&path) {
                if g.value.is_some() || g.expires > agora {
                    return Some(g.value.clone());
                }
            }
        }
        let cached = self.conhecida(sessao, &path, agora)?;
        if let Some(k) = &conversa {
            self.retidas.get_mut(k).unwrap().sessoes.entry(sessao).or_default().insert(path, cached.clone());
        }
        Some(cached.value)
    }

    /// Primeira fase: responde o que já se sabe e agrupa o resto em lotes por sessão.
    pub fn pedir(&mut self, leituras: &[Leitura], agora: i64) -> (Vec<Option<Resultado>>, Vec<Lote>) {
        let mut prontos: Vec<Option<Resultado>> = vec![None; leituras.len()];
        let mut lotes: Vec<Lote> = vec![];
        for (i, l) in leituras.iter().enumerate() {
            if let Some(v) = self.do_que_se_sabe(l, agora) {
                prontos[i] = Some(Ok(v));
                continue;
            }
            let sessao = self.sessao(&l.environment_id);
            let path = normalize_project_path_for_comparison(&l.path);
            let conversa = l.thread_id.as_deref().map(|t| chave_conversa(&l.environment_id, t)).filter(|k| self.retidas.contains_key(k));
            let lote = match lotes.iter_mut().rev().find(|b| b.sessao == sessao && b.esperando.len() < FILESYSTEM_METADATA_BATCH_LIMIT) {
                Some(b) => b,
                None => {
                    lotes.push(Lote { environment_id: l.environment_id.clone(), sessao, paths: vec![], fichas: vec![], esperando: vec![] });
                    lotes.last_mut().unwrap()
                }
            };
            if !lote.paths.contains(&path) {
                lote.paths.push(path.clone());
            }
            lote.esperando.push((i, path, conversa));
        }
        for lote in &mut lotes {
            self.abre_fichas(lote);
        }
        (prontos, lotes)
    }

    fn abre_fichas(&mut self, lote: &mut Lote) {
        lote.fichas.clear();
        let cache = self.caches.entry(lote.sessao).or_default();
        for p in &lote.paths {
            self.proxima_ficha += 1;
            let f = self.proxima_ficha;
            self.validas.insert(f, true);
            cache.em_curso.entry(p.clone()).or_default().push(f);
            lote.fichas.push((p.clone(), f));
        }
        self.lotes.push(lote.paths.clone());
    }

    /// Segunda fase: a resposta do lote. Devolve o que se resolveu e, se algum caminho foi
    /// invalidado no meio, o lote a repetir só com ele.
    pub fn concluir(&mut self, mut lote: Lote, resposta: Result<Vec<Option<Value>>, String>, agora: i64) -> (Vec<(usize, Resultado)>, Option<Lote>) {
        let fichas = std::mem::take(&mut lote.fichas);
        if let Some(cache) = self.caches.get_mut(&lote.sessao) {
            for (p, f) in &fichas {
                if let Some(v) = cache.em_curso.get_mut(p) {
                    v.retain(|x| x != f);
                    if v.is_empty() {
                        cache.em_curso.remove(p);
                    }
                }
            }
        }
        let valida = |p: &str, validas: &HashMap<u64, bool>| fichas.iter().find(|(q, _)| q == p).is_some_and(|(_, f)| validas.get(f).copied().unwrap_or(false));
        let resposta = match resposta {
            Err(e) => {
                for (_, f) in &fichas {
                    self.validas.remove(f);
                }
                return (lote.esperando.iter().map(|(i, _, _)| (*i, Err(e.clone()))).collect(), None);
            }
            Ok(r) => r,
        };
        let por_caminho: HashMap<&str, Option<Value>> = lote.paths.iter().enumerate().map(|(i, p)| (p.as_str(), resposta.get(i).cloned().flatten())).collect();
        let mut feitos = vec![];
        let mut repetir: Vec<(usize, String, Option<String>)> = vec![];
        for (i, p, conversa) in lote.esperando.clone() {
            if !valida(&p, &self.validas) {
                repetir.push((i, p, conversa));
                continue;
            }
            let v = por_caminho.get(p.as_str()).cloned().flatten();
            self.lembra(lote.sessao, &p, v.clone(), agora, false);
            if let Some(k) = conversa {
                if let Some(r) = self.retidas.get_mut(&k) {
                    r.sessoes.entry(lote.sessao).or_default().insert(p.clone(), Guardado { value: v.clone(), expires: agora + METADATA_STALE_TIME_MS });
                }
            }
            feitos.push((i, Ok(v)));
        }
        for (_, f) in &fichas {
            self.validas.remove(f);
        }
        if repetir.is_empty() {
            return (feitos, None);
        }
        let mut paths: Vec<String> = vec![];
        for (_, p, _) in &repetir {
            if !paths.contains(p) {
                paths.push(p.clone());
            }
        }
        let mut novo = Lote { environment_id: lote.environment_id, sessao: lote.sessao, paths, fichas: vec![], esperando: repetir };
        self.abre_fichas(&mut novo);
        (feitos, Some(novo))
    }

    /// As duas fases de uma vez, com a função que lê um lote.
    pub fn ler(&mut self, leituras: &[Leitura], agora: i64, buscar: &mut dyn FnMut(&str, &[String]) -> Result<Vec<Option<Value>>, String>) -> Vec<Resultado> {
        let (prontos, lotes) = self.pedir(leituras, agora);
        let mut out: Vec<Option<Resultado>> = prontos;
        let mut fila: Vec<Lote> = lotes;
        while let Some(lote) = (!fila.is_empty()).then(|| fila.remove(0)) {
            let resposta = buscar(&lote.environment_id, &lote.paths);
            let (feitos, repetir) = self.concluir(lote, resposta, agora);
            for (i, r) in feitos {
                out[i] = Some(r);
            }
            if let Some(r) = repetir {
                fila.push(r);
            }
        }
        out.into_iter().map(|r| r.unwrap_or(Ok(None))).collect()
    }

    /// `rememberEntries`: pastas da listagem entram como pasta; um arquivo listado tira o tipo velho.
    pub fn lembrar_entradas(&mut self, env: &str, cwd: &str, entradas: &[(String, bool)], agora: i64) {
        let sessao = self.sessao(env);
        for (caminho, eh_pasta) in entradas {
            let path = resolve_workspace_file_path(caminho, cwd);
            if *eh_pasta {
                if kind(self.conhecida(sessao, &path, agora).and_then(|g| g.value).as_ref()) != Some("directory") {
                    self.lembra(sessao, &path, Some(json!({"kind": "directory"})), agora, true);
                }
                continue;
            }
            let chave = normalize_project_path_for_comparison(&path);
            if let Some(cache) = self.caches.get_mut(&sessao) {
                if kind(cache.pega(&chave).and_then(|g| g.value.as_ref())) == Some("file") {
                    continue;
                }
                cache.tira(&chave);
            }
            for conversa in self.retidas.values_mut() {
                if let Some(retida) = conversa.sessoes.get_mut(&sessao) {
                    if retida.get(&chave).is_some_and(|g| kind(g.value.as_ref()) != Some("file")) {
                        retida.remove(&chave);
                    }
                }
            }
        }
    }

    /// `rememberFile`: a leitura de um arquivo dá o tipo e o tamanho.
    pub fn lembrar_arquivo(&mut self, env: &str, cwd: &str, relative_path: &str, byte_length: u64, agora: i64) {
        let sessao = self.sessao(env);
        let path = resolve_workspace_file_path(relative_path, cwd);
        let anterior = self.conhecida(sessao, &path, agora).and_then(|g| g.value);
        let mut v = anterior.and_then(|a| a.as_object().cloned()).unwrap_or_default();
        v.insert("kind".into(), json!("file"));
        v.insert("byteLength".into(), json!(byte_length));
        self.lembra(sessao, &path, Some(Value::Object(v)), agora, true);
    }

    /// `invalidate`: marca a leitura em curso e esquece o caminho no cache e nas conversas.
    pub fn invalidar(&mut self, env: &str, path: &str) {
        let sessao = self.sessao(env);
        let chave = normalize_project_path_for_comparison(path);
        let cache = self.caches.entry(sessao).or_default();
        cache.versao_invalidacao += 1;
        for f in cache.em_curso.get(&chave).cloned().unwrap_or_default() {
            self.validas.insert(f, false);
        }
        cache.tira(&chave);
        for conversa in self.retidas.values_mut() {
            if let Some(r) = conversa.sessoes.get_mut(&sessao) {
                r.remove(&chave);
            }
        }
    }

    /// A versão de invalidação da sessão atual (`seedAfterRead` só semeia se ela não mudou).
    pub fn versao(&mut self, env: &str) -> (u64, u64) {
        let s = self.sessao(env);
        (s, self.caches.get(&s).map(|c| c.versao_invalidacao).unwrap_or(0))
    }

    /// `seedAfterRead`: a resposta só semeia se a sessão e a versão continuam as mesmas.
    pub fn ainda_vale(&mut self, env: &str, antes: (u64, u64)) -> bool {
        self.versao(env) == antes
    }

    /// `refreshPath`: sobe a revisão do caminho (a tela relê o chip montado).
    pub fn atualizar_caminho(&mut self, env: &str, path: &str) -> u64 {
        let r = self.revisoes.entry((env.into(), normalize_project_path_for_comparison(path))).or_insert(0);
        *r += 1;
        *r
    }

    pub fn revisao(&self, env: &str, path: &str) -> u64 {
        self.revisoes.get(&(env.into(), normalize_project_path_for_comparison(path))).copied().unwrap_or(0)
    }
}

/// O leitor de lote do app local: `stat` de cada caminho; ausente vira `None`.
pub fn ler_do_disco(paths: &[String]) -> Result<Vec<Option<Value>>, String> {
    Ok(paths
        .iter()
        .map(|p| {
            std::fs::metadata(p).ok().map(|m| if m.is_dir() { json!({"kind": "directory"}) } else { json!({"kind": "file", "byteLength": m.len()}) })
        })
        .collect())
}

/// `getFileMetadataQueryAtom` (de `apps/web/src/hooks/useFileMetadata.ts`): o caminho que o chip
/// pergunta, ou `None` quando não se pergunta nada — caminho relativo sem pasta, caminho de rede
/// (vazaria a credencial NTLM do usuário do Windows para o host) ou mais de 512 caracteres.
pub fn caminho_do_chip(path: &str, cwd: Option<&str>) -> Option<String> {
    use crate::contratos::caminhos::{is_absolute_path, is_network_path};
    use crate::contratos::links_arquivo::{parse_file_url_href, resolve_path_link_target, split_file_path_position};
    use crate::contratos::registro_controle::decode_uri_component;
    let eh_uri = path.len() >= 7 && path[..7].eq_ignore_ascii_case("file://");
    let uri = if eh_uri { parse_file_url_href(path, None) } else { None };
    let host_path = split_file_path_position(path, "").path;
    let alvo = match (&uri, cwd) {
        (Some((p, _)), _) => decode_uri_component(p).unwrap_or_else(|| p.clone()),
        (None, Some(c)) if !host_path.starts_with("~/") && !c.is_empty() => resolve_path_link_target(&host_path, c),
        _ => host_path,
    };
    let alvo = normalize_project_path_for_comparison(&alvo);
    let absoluto = is_absolute_path(&alvo) || alvo.starts_with("~/");
    (absoluto && !is_network_path(&alvo) && alvo.chars().count() <= 512).then_some(alvo)
}
