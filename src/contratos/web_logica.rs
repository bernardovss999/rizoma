//! Lógica de tela do T3 (`apps/web/src/lib`) sem a cola React/DOM: atividade da janela
//! (`documentActivity`), ícone Lucide pelo nome salvo (`lucideIconByName`), descartar o rascunho
//! do compositor com Desfazer (`discardComposerDraft`), navegação de citação do assistente
//! (`assistantCitationNavigation`) e realce incremental que guarda as linhas prontas
//! (`incrementalHighlighting`).
//!
//! Portions adapted from t3code (`apps/web/src/lib/*.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::citacoes::{format_assistant_citation_href, parse_assistant_citation_href, AssistantCitation};
use std::collections::HashMap;
use std::rc::Rc;

// ---------------------------------------------------------------------------------------------
// documentActivity
// ---------------------------------------------------------------------------------------------

/// `DocumentActivity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atividade {
    pub visible: bool,
    pub focused: bool,
}

/// Um evento da janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoJanela {
    Visibilidade { visivel: bool },
    Foco,
    PerdeFoco,
}

/// O estado compartilhado por todos os inscritos (`subscribeDocumentActivity`) e os ouvintes de
/// retorno (`subscribeDocumentReturn`), que disparam a cada foco e a cada volta à aba visível.
#[derive(Debug)]
pub struct AtividadeDocumento {
    visivel: bool,
    focado: bool,
    snapshot: Atividade,
    inscritos: Vec<u64>,
    retorno: Vec<u64>,
    proximo: u64,
}

impl Default for AtividadeDocumento {
    fn default() -> Self {
        Self { visivel: true, focado: true, snapshot: Atividade { visible: true, focused: true }, inscritos: vec![], retorno: vec![], proximo: 0 }
    }
}

impl AtividadeDocumento {
    fn le(&self) -> Atividade {
        Atividade { visible: self.visivel, focused: self.focado }
    }

    /// `getDocumentActivity`: sem inscritos, o retrato não se mantém sozinho.
    pub fn atual(&mut self) -> Atividade {
        if self.inscritos.is_empty() {
            self.snapshot = self.le();
        }
        self.snapshot
    }

    pub fn inscrever(&mut self) -> u64 {
        if self.inscritos.is_empty() {
            self.snapshot = self.le();
        }
        self.proximo += 1;
        self.inscritos.push(self.proximo);
        self.proximo
    }

    pub fn desinscrever(&mut self, id: u64) {
        self.inscritos.retain(|x| *x != id);
    }

    pub fn inscrever_retorno(&mut self) -> u64 {
        self.proximo += 1;
        self.retorno.push(self.proximo);
        self.proximo
    }

    pub fn desinscrever_retorno(&mut self, id: u64) {
        self.retorno.retain(|x| *x != id);
    }

    /// Aplica o evento; devolve quem é avisado (inscritos só quando a atividade muda; ouvintes de
    /// retorno a cada foco e a cada aba que volta a ficar visível).
    pub fn evento(&mut self, e: EventoJanela) -> Vec<u64> {
        match e {
            EventoJanela::Visibilidade { visivel } => self.visivel = visivel,
            EventoJanela::Foco => self.focado = true,
            EventoJanela::PerdeFoco => self.focado = false,
        }
        let mut avisados = vec![];
        if matches!(e, EventoJanela::Foco | EventoJanela::Visibilidade { visivel: true }) {
            avisados.extend(self.retorno.iter().copied());
        }
        if !self.inscritos.is_empty() {
            let novo = self.le();
            if novo != self.snapshot {
                self.snapshot = novo;
                avisados.extend(self.inscritos.iter().copied());
            }
        }
        avisados
    }
}

// ---------------------------------------------------------------------------------------------
// lucideIconByName
// ---------------------------------------------------------------------------------------------

/// `toPascalName`: `arrow-up-right` → `ArrowUpRight` (resolve os aliases antigos também).
pub fn to_pascal_name(name: &str) -> String {
    name.split('-')
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect::<String>(),
                None => String::new(),
            }
        })
        .collect()
}

/// `toKebabName`: `ArrowUpRight` → `arrow-up-right`; dígitos viram segmento próprio.
pub fn to_kebab_name(pascal: &str) -> String {
    let c: Vec<char> = pascal.chars().collect();
    let mut partes: Vec<String> = vec![];
    let mut i = 0;
    while i < c.len() {
        let ini = i;
        if c[i].is_ascii_uppercase() {
            i += 1;
            while i < c.len() && c[i].is_ascii_lowercase() {
                i += 1;
            }
        } else if c[i].is_ascii_digit() {
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            while i < c.len() && c[i].is_ascii_lowercase() {
                i += 1;
            }
        } else {
            i += 1;
            continue;
        }
        partes.push(c[ini..i].iter().collect());
    }
    partes.join("-").to_lowercase()
}

/// `lucideIconByName`: o ícone do conjunto conhecido (nomes Pascal), ou `None`.
pub fn lucide_icon_by_name<'a>(name: &str, conhecidos: &[&'a str]) -> Option<&'a str> {
    let p = to_pascal_name(name);
    conhecidos.iter().copied().find(|k| *k == p)
}

// ---------------------------------------------------------------------------------------------
// discardComposerDraft
// ---------------------------------------------------------------------------------------------

/// Uma imagem do rascunho: a prévia (`blob:` é do app e precisa ser liberada) e os bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagemRascunho {
    pub preview_url: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rascunho {
    pub prompt: String,
    pub images: Vec<ImagemRascunho>,
    pub files: Vec<String>,
}

impl Rascunho {
    /// `composerDraftHasUserContent`.
    pub fn tem_conteudo(&self) -> bool {
        !self.prompt.trim().is_empty() || !self.images.is_empty() || !self.files.is_empty()
    }
}

/// O que o armazém de rascunhos guarda (`useComposerDraftStore`), com as prévias vivas.
#[derive(Debug, Default)]
pub struct ArmazemRascunhos {
    pub drafts: HashMap<String, Rascunho>,
    /// A sessão de conversa nova que o rascunho cria.
    pub sessoes: HashMap<String, String>,
    pub projeto_logico: HashMap<String, String>,
    /// Prévias `blob:` vivas e seus bytes.
    pub blobs: HashMap<String, Vec<u8>>,
    pub anexos_liberados: Vec<String>,
    proximo_blob: u64,
}

impl ArmazemRascunhos {
    pub fn cria_blob(&mut self, bytes: &[u8]) -> String {
        self.proximo_blob += 1;
        let url = format!("blob:rizoma/{}", self.proximo_blob);
        self.blobs.insert(url.clone(), bytes.to_vec());
        url
    }

    pub fn le_blob(&self, url: &str) -> Option<&Vec<u8>> {
        self.blobs.get(url)
    }

    fn revoga(&mut self, url: &str) {
        if url.starts_with("blob:") {
            self.blobs.remove(url);
        }
    }
}

/// O que o aviso de Desfazer leva.
#[derive(Clone, Debug)]
pub struct DescarteFeito {
    key: String,
    rascunho: Rascunho,
    sessao: Option<String>,
    chaves_logicas: Vec<String>,
    descarta_sessao: bool,
}

/// `discardComposerDraft`: tira o rascunho (e a sessão, quando o alvo é a conversa nova) e
/// devolve o Desfazer; `None` sem rascunho.
pub fn discard_composer_draft(a: &mut ArmazemRascunhos, key: &str, descarta_sessao: bool) -> Option<DescarteFeito> {
    let rascunho = a.drafts.get(key)?.clone();
    let sessao = a.sessoes.get(key).cloned();
    let chaves_logicas: Vec<String> = a.projeto_logico.iter().filter(|(_, d)| *d == key).map(|(k, _)| k.clone()).collect();
    a.drafts.remove(key);
    if descarta_sessao {
        a.sessoes.remove(key);
        for k in &chaves_logicas {
            a.projeto_logico.remove(k);
        }
        // Remover a sessão já revoga as prévias.
        for i in &rascunho.images {
            a.revoga(&i.preview_url);
        }
    }
    Some(DescarteFeito { key: key.into(), rascunho, sessao, chaves_logicas, descarta_sessao })
}

fn libera(a: &mut ArmazemRascunhos, d: &DescarteFeito) {
    a.anexos_liberados.extend(d.rascunho.images.iter().map(|i| i.preview_url.clone()).chain(d.rascunho.files.iter().cloned()));
    if !d.descarta_sessao {
        for i in &d.rascunho.images {
            a.revoga(&i.preview_url);
        }
    }
}

/// Desfazer: recusa se o rascunho já tem conteúdo novo (e libera o descartado); senão devolve
/// rascunho, sessão e mapeamento do projeto, com prévias novas onde a sessão as revogou.
pub fn desfazer_descarte(a: &mut ArmazemRascunhos, d: &DescarteFeito) -> Result<(), String> {
    if a.drafts.get(&d.key).is_some_and(Rascunho::tem_conteudo) {
        libera(a, d);
        return Err("The draft has new content.".into());
    }
    for k in &d.chaves_logicas {
        a.projeto_logico.entry(k.clone()).or_insert_with(|| d.key.clone());
    }
    let mut r = d.rascunho.clone();
    if d.descarta_sessao {
        for img in &mut r.images {
            if img.preview_url.starts_with("blob:") {
                img.preview_url = a.cria_blob(&img.bytes);
            }
        }
    }
    a.drafts.insert(d.key.clone(), r);
    if let Some(s) = &d.sessao {
        a.sessoes.insert(d.key.clone(), s.clone());
    }
    Ok(())
}

/// O aviso fechou sem Desfazer: libera os anexos e as prévias.
pub fn confirmar_descarte(a: &mut ArmazemRascunhos, d: &DescarteFeito) {
    libera(a, d);
}

// ---------------------------------------------------------------------------------------------
// assistantCitationNavigation
// ---------------------------------------------------------------------------------------------

const CITATION_HASH_PREFIX: &str = "assistant-citation=";
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url sem preenchimento.
pub fn base64url(bytes: &[u8]) -> String {
    let mut out = String::new();
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        let k = ch.len() + 1;
        for i in 0..k {
            out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

pub fn de_base64url(s: &str) -> Option<Vec<u8>> {
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = vec![];
    for c in s.bytes() {
        let v = B64.iter().position(|b| *b == c)? as u32;
        bits = bits << 6 | v;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    Some(out)
}

fn hash_da_citacao(c: &AssistantCitation) -> String {
    format!("{CITATION_HASH_PREFIX}{}", base64url(format_assistant_citation_href(c).as_bytes()))
}

/// `assistantCitationFromLocation`: a citação no hash da URL (base64url, até 140 mil caracteres).
pub fn assistant_citation_from_location(href: &str) -> Option<AssistantCitation> {
    let hash = &href[href.find('#')? + 1..];
    let resto = hash.strip_prefix(CITATION_HASH_PREFIX)?;
    if hash.len() > 140_000 {
        return None;
    }
    let texto = String::from_utf8(de_base64url(resto)?).ok()?;
    parse_assistant_citation_href(&texto)
}

/// `withoutAssistantCitationHash`: o caminho de volta sem o hash da citação.
pub fn without_assistant_citation_hash(href: &str) -> &str {
    match href.find('#') {
        Some(i) if href[i + 1..].starts_with(CITATION_HASH_PREFIX) => &href[..i],
        _ => href,
    }
}

/// A rota de uma citação: a conversa lateral abre na conversa mãe, onde ela é uma aba.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RotaCitacao {
    pub environment_id: String,
    pub thread_id: String,
    pub hash: String,
    pub activation: Option<String>,
}

/// `assistantCitationRoute` (`mae_da_lateral` é o pai quando a origem é uma conversa lateral).
pub fn assistant_citation_route(c: &AssistantCitation, mae_da_lateral: Option<&str>) -> RotaCitacao {
    RotaCitacao { environment_id: c.environment_id.clone(), thread_id: mae_da_lateral.unwrap_or(&c.thread_id).to_string(), hash: hash_da_citacao(c), activation: None }
}

/// `assistantCitationNavigation`: uma ativação nova deixa o mesmo link revelar a fonte de novo.
pub fn assistant_citation_navigation(c: &AssistantCitation, mae_da_lateral: Option<&str>, ativacao: &str) -> RotaCitacao {
    RotaCitacao { activation: Some(ativacao.into()), ..assistant_citation_route(c, mae_da_lateral) }
}

/// O que `revealSideChatCitation` faz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevelarLateral {
    /// Abre a aba da conversa lateral na mãe e, se a rota é a da lateral, troca para a mãe.
    Abrir { env: String, mae: String, lateral: String, navegar_para_mae: bool },
}

/// `revealSideChatCitation`: só a citação da lateral, do mesmo ambiente, vista da mãe ou da própria.
pub fn reveal_side_chat_citation(href: &str, rota_env: &str, rota_thread: &str, lateral: &str, mae: &str) -> Option<RevelarLateral> {
    let c = assistant_citation_from_location(href)?;
    if c.thread_id != lateral || c.environment_id != rota_env || (rota_thread != mae && rota_thread != c.thread_id) {
        return None;
    }
    Some(RevelarLateral::Abrir { env: c.environment_id, mae: mae.into(), lateral: c.thread_id, navegar_para_mae: rota_thread != mae })
}

// ---------------------------------------------------------------------------------------------
// incrementalHighlighting
// ---------------------------------------------------------------------------------------------

/// Uma linha realçada; o `Rc` deixa as linhas prontas manterem a identidade.
pub type LinhaRealcada = Rc<Vec<(String, Option<String>)>>;

/// `createIncrementalHighlightedDocument`: enquanto o texto só cresce, as linhas completas ficam
/// e só a última é refeita; edição, truncamento, `\r` ou ANSI refazem tudo.
pub struct DocumentoIncremental {
    linguagem: String,
    anterior: String,
    completas: Vec<LinhaRealcada>,
    pub reinicios: u32,
}

impl DocumentoIncremental {
    pub fn novo(linguagem: &str) -> Self {
        Self { linguagem: linguagem.into(), anterior: String::new(), completas: vec![], reinicios: 0 }
    }

    pub fn dispose(&mut self) {
        self.anterior.clear();
        self.completas.clear();
    }

    pub fn atualiza(&mut self, code: &str, realca: &dyn Fn(&str) -> Vec<(String, Option<String>)>) -> Vec<LinhaRealcada> {
        let tudo = |code: &str| -> Vec<LinhaRealcada> {
            let normalizado = code.replace("\r\n", "\n").replace('\r', "\n");
            normalizado.split('\n').map(|l| Rc::new(realca(l))).collect()
        };
        if self.linguagem == "ansi" || code.contains('\r') {
            self.dispose();
            self.reinicios += 1;
            return tudo(code);
        }
        if !code.starts_with(&self.anterior) {
            self.dispose();
            self.reinicios += 1;
        }
        let linhas: Vec<&str> = code.split('\n').collect();
        let prontas = linhas.len() - 1;
        for l in linhas.iter().take(prontas).skip(self.completas.len()) {
            self.completas.push(Rc::new(realca(l)));
        }
        self.anterior = code.to_string();
        let mut out = self.completas.clone();
        out.push(Rc::new(realca(linhas[prontas])));
        out
    }
}
