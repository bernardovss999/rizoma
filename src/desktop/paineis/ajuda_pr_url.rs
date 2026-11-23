//! `useOpenPanelPullRequestUrl` do T3: o endereço do PR aberto no painel. Vale o do detalhe lido (`gh pr view`); antes
//! de ele chegar (ou se a leitura falhar), o endereço ligado à conversa quando é o mesmo PR (o `fallbackUrl` do T3,
//! montado do repositório e do número). Sem PR aberto no painel, nenhum.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useOpenPanelPullRequestUrl.ts).

/// `selecionado`: o PR aberto no painel; `detalhe`: número e endereço do detalhe lido; `ligado`: o PR ligado à conversa.
pub(in crate::desktop) fn url_do_pr_no_painel(selecionado: Option<u64>, detalhe: Option<(u64, &str)>, ligado: &str) -> Option<String> {
    let numero = selecionado?;
    if let Some((n, url)) = detalhe
        && n == numero
        && !url.trim().is_empty()
    {
        return Some(url.trim().to_owned());
    }
    let ligado = ligado.trim();
    (ligado.starts_with("http") && crate::desktop::atalhos_extra::numero_do_pr(ligado) == Some(numero)).then(|| ligado.trim_end_matches('/').to_owned())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn detalhe_manda_e_o_ligado_cobre_ate_ele_chegar() {
        let ligado = "https://github.com/o/r/pull/42";
        assert_eq!(url_do_pr_no_painel(None, None, ligado), None, "sem PR no painel");
        assert_eq!(url_do_pr_no_painel(Some(42), None, ligado).as_deref(), Some(ligado), "antes do detalhe");
        assert_eq!(url_do_pr_no_painel(Some(42), Some((42, "https://github.com/o/r/pull/42/x")), ligado).as_deref(), Some("https://github.com/o/r/pull/42/x"));
        assert_eq!(url_do_pr_no_painel(Some(7), None, ligado), None, "outro PR: sem endereço");
        assert_eq!(url_do_pr_no_painel(Some(42), Some((42, "")), "#42"), None, "número sem endereço não vira link");
    }
}
