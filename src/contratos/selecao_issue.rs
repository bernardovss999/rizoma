//! Seletores de etiqueta e responsável da issue (`packages/client-runtime/src/issueSelection.ts`).
//! Uma escrita troca o conjunto inteiro, então as escolhas viram uma escrita só quando o seletor fecha.
//! A identidade de objeto do T3 (`basis === detail`, `draft === draft`) vira número de versão aqui.

use super::selecao_revisao::{selection_changes, SelectionDraft};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etiqueta {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Responsavel {
    /// Id do rastreador, usado para escrever quem acabou de ser escolhido.
    pub id: String,
    pub login: String,
}

/// Etiquetas depois das escolhas, ou `None` quando a issue já está assim.
pub fn issue_labels_after_picks(etiquetas: &[String], rascunho: &SelectionDraft<Etiqueta>) -> Option<Vec<String>> {
    let m = selection_changes(rascunho, |nome, _| etiquetas.iter().any(|e| e == nome));
    if m.add.is_empty() && m.remove.is_empty() {
        return None;
    }
    let removidas: Vec<&str> = m.remove.iter().map(|e| e.name.as_str()).collect();
    let mut saida: Vec<String> = etiquetas.iter().filter(|n| !removidas.contains(&n.as_str())).cloned().collect();
    saida.extend(m.add.into_iter().map(|e| e.name));
    Some(saida)
}

pub fn issue_assignee_held(logins: &[String], candidato: &Responsavel) -> bool {
    logins.iter().any(|l| l.to_lowercase() == candidato.login.to_lowercase())
}

/// Quem já estava vai por login; os recém-escolhidos, pelo id do rastreador.
pub fn issue_assignees_after_picks(logins: &[String], rascunho: &SelectionDraft<Responsavel>) -> Option<Vec<String>> {
    let m = selection_changes(rascunho, |_, c| issue_assignee_held(logins, c));
    if m.add.is_empty() && m.remove.is_empty() {
        return None;
    }
    let removidos: Vec<String> = m.remove.iter().map(|c| c.login.to_lowercase()).collect();
    let mut saida: Vec<String> = logins.iter().filter(|l| !removidos.contains(&l.to_lowercase())).cloned().collect();
    saida.extend(m.add.into_iter().map(|c| c.id));
    Some(saida)
}

/// As escolhas de um seletor, a leitura da issue em que foram feitas e o conjunto escrito por último.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscolhasIssue<T> {
    pub base: Option<u64>,
    pub rascunho: SelectionDraft<T>,
    pub versao_rascunho: u64,
    pub escrito: Option<Vec<String>>,
    pub versao_escrita: u64,
}

pub fn no_issue_picks<T>() -> EscolhasIssue<T> {
    EscolhasIssue { base: None, rascunho: super::selecao_revisao::empty_selection(), versao_rascunho: 0, escrito: None, versao_escrita: 0 }
}

/// As escolhas que valem contra a leitura `detalhe`. Sobrevivem à própria escrita até a releitura;
/// uma leitura mais nova as esquece, menos num seletor aberto.
pub fn issue_picks_for<T: Clone>(e: &EscolhasIssue<T>, detalhe: u64, aberto: bool) -> EscolhasIssue<T> {
    if e.base == Some(detalhe) {
        return e.clone();
    }
    EscolhasIssue {
        base: Some(detalhe),
        rascunho: if aberto { e.rascunho.clone() } else { super::selecao_revisao::empty_selection() },
        versao_rascunho: if aberto { e.versao_rascunho } else { e.versao_rascunho + 1 },
        escrito: None,
        versao_escrita: e.versao_escrita + 1,
    }
}

/// Escrita que falhou é esquecida com as escolhas que levava, a não ser que o seletor tenha sido
/// usado de novo: essas ficam, e o próximo fechamento escreve tudo junto.
pub fn issue_picks_after_failed_write<T: Clone>(atual: &EscolhasIssue<T>, enviado: &EscolhasIssue<T>) -> EscolhasIssue<T> {
    if atual.versao_escrita != enviado.versao_escrita {
        return atual.clone();
    }
    if atual.versao_rascunho == enviado.versao_rascunho {
        no_issue_picks()
    } else {
        EscolhasIssue { escrito: None, versao_escrita: atual.versao_escrita + 1, ..atual.clone() }
    }
}

/// O conjunto que o seletor escreve ao fechar: `None` quando o rastreador já tem ou já foi enviado.
pub fn issue_write_after_picks(depois: Option<&[String]>, atual: &[String], escrito: Option<&[String]>) -> Option<Vec<String>> {
    let alvo = depois.unwrap_or(atual);
    let enviado = escrito.unwrap_or(atual);
    let igual = alvo.len() == enviado.len() && alvo.iter().all(|v| enviado.contains(v));
    (!igual).then(|| alvo.to_vec())
}
