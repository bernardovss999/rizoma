//! Agrupamento de projetos por repositório e o checkout em que a conversa nova do grupo começa: a raiz do
//! repositório no mesmo ambiente, senão o próprio projeto (T3 #37191).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/client-runtime/src/state/
//! projectGrouping.ts` (`isRepositoryRootProject`, `selectGroupDefaultProject`, `deriveLogicalProjectKeyFromSettings`,
//! `resolveGroupDefaultProject`) e `packages/shared/src/path.ts` (`normalizeProjectPathForComparison`).

use std::collections::HashMap;

/// A identidade do repositório do projeto: a chave canônica (remoto) e a pasta de topo do git.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repositorio {
    pub chave: String,
    pub raiz: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projeto {
    pub id: String,
    pub ambiente: String,
    pub pasta: String,
    pub repositorio: Option<Repositorio>,
}

/// `sidebarProjectGroupingMode` e as exceções por pasta (`sidebarProjectGroupingOverrides`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Agrupamento {
    /// `separate`, `repository` ou `repository_path`.
    pub modo: String,
    pub excecoes: HashMap<String, String>,
}

fn unidade_ou_unc(p: &str) -> bool {
    let b = p.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || p.starts_with("\\\\") || p.starts_with("//")
}

/// `normalizeProjectPathForComparison`: sem a barra do fim; no Windows, barras invertidas e minúsculas.
pub fn normalizar_pasta(valor: &str) -> String {
    let t = valor.trim();
    let mut s = t.trim_end_matches(['/', '\\']).to_owned();
    if s.is_empty() && !t.is_empty() {
        s = t[..1].to_owned();
    }
    if unidade_ou_unc(&s) {
        return s.replace('/', "\\").to_lowercase();
    }
    s
}

fn caminho_relativo(p: &Projeto) -> Option<String> {
    let raiz = p.repositorio.as_ref()?.raiz.trim();
    if raiz.is_empty() {
        return None;
    }
    let pasta = normalizar_pasta(&p.pasta);
    let raiz = normalizar_pasta(raiz);
    if pasta.is_empty() || raiz.is_empty() {
        return None;
    }
    if pasta == raiz {
        return Some(String::new());
    }
    let sep = if raiz.contains('\\') { "\\" } else { "/" };
    pasta.strip_prefix(&format!("{raiz}{sep}")).map(|r| r.replace('\\', "/"))
}

/// `isRepositoryRootProject`: a pasta do projeto é o topo do git, não uma subpasta.
pub fn eh_raiz_do_repositorio(p: &Projeto) -> bool {
    caminho_relativo(p).as_deref() == Some("")
}

/// `selectGroupDefaultProject`: a raiz do repositório entre os membros, senão o primeiro.
pub fn padrao_entre_membros(membros: &[Projeto]) -> Option<&Projeto> {
    membros.iter().find(|p| eh_raiz_do_repositorio(p)).or(membros.first())
}

/// `derivePhysicalProjectKey`: `ambiente:pasta normalizada`.
pub fn chave_fisica(p: &Projeto) -> String {
    format!("{}:{}", p.ambiente, normalizar_pasta(&p.pasta))
}

/// `deriveLogicalProjectKeyFromSettings`: a chave do grupo do projeto pelo modo (com a exceção da pasta).
pub fn chave_logica(p: &Projeto, ajustes: &Agrupamento) -> String {
    let fisica = chave_fisica(p);
    let modo = ajustes.excecoes.get(&fisica).map(String::as_str).unwrap_or(ajustes.modo.as_str());
    if modo == "separate" {
        return fisica;
    }
    let Some(canonica) = p.repositorio.as_ref().map(|r| r.chave.trim()).filter(|c| !c.is_empty() && !c.contains('\0')) else {
        return fisica;
    };
    if modo == "repository" {
        return canonica.to_owned();
    }
    match caminho_relativo(p) {
        Some(rel) if !rel.is_empty() => format!("{canonica}::{rel}"),
        _ => canonica.to_owned(),
    }
}

/// `resolveGroupDefaultProject`: o checkout do grupo do projeto, no mesmo ambiente, em que a conversa nova começa.
pub fn projeto_padrao_do_grupo<'a>(projeto: &'a Projeto, projetos: &'a [Projeto], ajustes: &Agrupamento) -> &'a Projeto {
    let grupo = chave_logica(projeto, ajustes);
    projetos
        .iter()
        .find(|c| c.ambiente == projeto.ambiente && eh_raiz_do_repositorio(c) && chave_logica(c, ajustes) == grupo)
        .unwrap_or(projeto)
}

/// `resolveScopedNewThreadProjectRef` (T3 #35185): com a barra lateral filtrada a um projeto, o botão Nova começa a
/// conversa nele, sem perguntar. Shift+clique, nenhum escopo ou mais de um projeto no escopo devolvem `None` (vale a
/// regra de sempre). O Rizoma tem um ambiente só, então o projeto do escopo é o próprio membro.
pub fn projeto_do_escopo_para_nova(shift: bool, escopo: &[&str]) -> Option<String> {
    match escopo {
        [unico] if !shift && !unico.trim().is_empty() => Some((*unico).to_owned()),
        _ => None,
    }
}
