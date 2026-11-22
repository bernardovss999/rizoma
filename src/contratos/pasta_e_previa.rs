//! Duas regras pequenas do T3: abrir uma pasta deste computador como projeto (a que já é projeto abre, e volta do
//! arquivo; a nova entra com o nome da última parte do caminho, comparando caminhos do Windows sem diferenciar
//! maiúsculas nem barra) e o teto de largura do painel de prévia (70% da janela, deixando 360 px para a coluna da
//! conversa, nunca abaixo do mínimo, para o arrasto não gravar uma largura invertida).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useOpenLocalWorkspace.ts`,
//! `apps/web/src/hooks/usePreviewPanelInlineSize.ts`, `packages/shared/src/path.ts` e
//! `packages/client-runtime/src/state/projects.ts`.

pub const PREVIA_MIN: f32 = 360.0;
pub const PREVIA_PADRAO: f32 = 540.0;
const PREVIA_FRACAO: f32 = 0.7;
const COLUNA_IRMA_MIN: f32 = 360.0;

/// `getPreviewPanelMaxWidth`.
pub fn largura_maxima_previa(janela: f32, linha: Option<f32>) -> f32 {
    let pela_janela = (janela * PREVIA_FRACAO).floor();
    let pela_linha = linha.map(|l| l.floor() - COLUNA_IRMA_MIN).unwrap_or(f32::INFINITY);
    PREVIA_MIN.max(pela_janela.min(pela_linha))
}

fn sem_barra_final(p: &str) -> &str {
    let t = p.trim_end_matches(['/', '\\']);
    // A raiz fica como está (`C:\`, `/`).
    if t.is_empty() || (t.len() == 2 && t.ends_with(':')) { p } else { t }
}

fn e_windows(p: &str) -> bool {
    let b = p.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || p.starts_with("\\\\") || p.starts_with("//")
}

/// `normalizeProjectPathForComparison`.
pub fn caminho_para_comparar(p: &str) -> String {
    let n = sem_barra_final(p.trim());
    if e_windows(n) { n.replace('/', "\\").to_lowercase() } else { n.to_owned() }
}

/// `inferProjectTitleFromPath`: a última parte não vazia do caminho.
pub fn titulo_da_pasta(p: &str) -> String {
    let n = sem_barra_final(p.trim());
    n.split(['/', '\\']).filter(|s| !s.is_empty()).last().unwrap_or(n).to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjetoComPasta {
    pub id: String,
    pub pasta: String,
    pub arquivado: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbrirPasta {
    /// Já é projeto: abre uma conversa nele (e desarquiva se estava arquivado).
    Existente { id: String, desarquivar: bool },
    /// Novo projeto com este título.
    Novo { titulo: String, pasta: String },
    /// Caminho vazio, ou os projetos ainda não carregaram (não acrescenta a mesma pasta duas vezes).
    Esperar,
}

/// `useOpenLocalWorkspace.open`.
pub fn abrir_pasta(projetos: &[ProjetoComPasta], pasta: &str, carregados: bool) -> AbrirPasta {
    let alvo = caminho_para_comparar(pasta);
    if alvo.is_empty() || !carregados {
        return AbrirPasta::Esperar;
    }
    match projetos.iter().find(|p| caminho_para_comparar(&p.pasta) == alvo) {
        Some(p) => AbrirPasta::Existente { id: p.id.clone(), desarquivar: p.arquivado },
        None => AbrirPasta::Novo { titulo: titulo_da_pasta(pasta), pasta: sem_barra_final(pasta.trim()).to_owned() },
    }
}
