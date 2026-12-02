//! Automações (rotinas e agentes), IAs locais (ferramentas de texto, assinaturas e uso) e o painel
//! de detalhes do grafo de ferramentas. Tudo vem de [`Fontes`], lido ao vivo e só para leitura.

use super::inicio::plan_name;
use super::*;
mod painel_ferramenta;
mod uso_assinaturas;
mod automacoes_pagina;
mod terminal_links;
mod diff_extra;
mod painel_direito;
mod ajuda_scripts;
pub(in crate::desktop) mod ajuda_largura;
mod ajuda_fechar;
mod ajuda_pr_url;
mod ajuda_metadados;
mod ajuda_anuncio;
pub(in crate::desktop) mod ajuda_ajustes;
#[cfg(test)]
pub(in crate::desktop) use ajuda_ajustes::usar_arquivo as usar_arquivo_de_ajustes_do_painel;
#[cfg(test)]
pub(in crate::desktop) use ajuda_fechar::ROTULO as ROTULO_FECHAR_PAINEL;
#[cfg(test)]
pub(in crate::desktop) use ajuda_largura::guardada as largura_guardada_do_painel;
#[cfg(test)]
pub(in crate::desktop) use ajuda_scripts::AVISO_INVALIDO as AVISO_T3_INVALIDO;
pub(in crate::desktop) use painel_direito::abrir_no_sistema;
pub(in crate::desktop) use painel_direito::invalidar_pasta;
#[cfg(test)]
pub(in crate::desktop) use arquivos_extra::{salvar_script, scripts_personalizados};
#[cfg(test)]
pub(in crate::desktop) use painel_direito::scripts_do_projeto;
mod diff_lado;
mod arquivos_extra;
mod pr_painel;
mod forja_tela; // ENCAIXE v021-bugs: telas de pull requests e issues
pub(in crate::desktop) use forja_tela::{Forja, PedidoDeConversa, Tela, falha_da_gh, frase_com_acao};
mod arquivos_visualizador;
mod previa_aba;
pub(in crate::desktop) use previa_aba::{abrir_link_na_previa, comando_da_previa, link_local};
#[cfg(test)]
pub(in crate::desktop) use previa_aba::zoom_da_previa;
pub(in crate::desktop) use painel_direito::AbaDireita;
pub(in crate::desktop) use pr_painel::abrir_pr_no_painel;
#[cfg(test)]
pub(in crate::desktop) use pr_painel::url_no_painel as url_do_pr_no_painel;
#[cfg(test)] // ENCAIXE integração: paridade-d (desenhar_prs) e paridade-c (desenhar_pr)
pub(in crate::desktop) use pr_painel::{EstadoPr, desenhar as desenhar_prs, desenhar as desenhar_pr};
/// Só para os testes: o estado do painel direito de PRs.
#[cfg(test)]
pub(in crate::desktop) use pr_painel::estado_pr as estado_do_painel_de_prs;
/// Só para os testes: o PR selecionado no painel de PRs.
#[cfg(test)]
pub(in crate::desktop) fn estado_pr_para_teste(ctx: &egui::Context) -> Option<u64> {
    pr_painel::estado_pr(ctx).lock().unwrap_or_else(|x| x.into_inner()).selecionado
}
pub(in crate::desktop) use diff_extra::visible_with_hide_tests;
pub(in crate::desktop) use terminal_links::{abrir_link, is_activation, link_na_coluna};
pub(in crate::desktop) use diff_lado::{caixa_de_comentario, linhas_lado_a_lado};
use crate::fontes::{Totals, human_tokens, money};

/// Título de seção de uma página (`SettingsSection` do T3): 16 px em negrito, abaixo dos 20 px do título da página,
/// com a nota em cinza logo embaixo e 16 px de folga em cima.
pub(super) fn section_title(ui: &mut Ui, title: &str, note: &str) {
    ui.add_space(espaco::L);
    ui.label(display(title, tipo::TITULO_SECAO, c_ink()));
    if !note.is_empty() {
        ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(c_muted()));
    }
    ui.add_space(espaco::XS);
}

fn totals_lines(ui: &mut Ui, totals: &Totals) {
    ui.label(RichText::new(format!("{} sessões nos últimos 30 dias", totals.sessions)).size(tipo::CORPO));
    ui.label(
        RichText::new(format!(
            "{} de entrada · {} de saída · custo registrado {}",
            human_tokens(totals.input),
            human_tokens(totals.output),
            money(totals.cost)
        ))
        .size(tipo::CONTROLE)
        .color(c_muted()),
    );
    if !totals.models.is_empty() {
        let names = model_names(&totals.models);
        ui.label(RichText::new(format!("Modelos: {}", names.join(", "))).size(tipo::SECUNDARIO).color(c_muted()));
    }
    if !totals.providers.is_empty() {
        ui.label(RichText::new(format!("Cobrança por: {}", totals.providers.join(", "))).size(tipo::SECUNDARIO).color(c_muted()));
    }
    if !totals.last_at.is_empty() {
        ui.label(RichText::new(format!("Último uso: {}", totals.last_at)).size(tipo::SECUNDARIO).color(c_muted()));
    }
}

/// Os nomes de modelo para mostrar. O OpenCode grava o modelo como objeto (`{"id":"big Pickle","providerID":"opencode"}`)
/// e ele chegava cru na tela; aqui vale só o `id`, sem repetir o que já saiu.
fn model_names(raw: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for item in raw {
        let id = match serde_json::from_str::<serde_json::Value>(item.trim()) {
            Ok(value) if value.is_object() => value["id"].as_str().map(str::to_owned),
            _ => Some(item.clone()),
        };
        let Some(id) = id.filter(|id| !id.trim().is_empty()) else { continue };
        let name = crate::ecosystem::pretty(&id);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn billing_name(billing: &str) -> String {
    match billing {
        "google_play_subscription" => "assinatura pelo Google Play".into(),
        "apple_subscription" | "app_store_subscription" => "assinatura pela App Store".into(),
        "stripe_subscription" => "assinatura no site (cartão)".into(),
        "" => "sem dado".into(),
        other => other.replace('_', " "),
    }
}

impl Desktop {
    pub(in crate::desktop) fn open_harness(&mut self, ctx: &egui::Context, label: &str) {
        let Some(harness) = self.harnesses.iter().find(|h| h.label == label).cloned() else {
            return;
        };
        let local = self.local.clone();
        let label = label.to_owned();
        // A pasta do cofre fica no Drive: abrir o processo nela é feito fora da thread da janela.
        self.background(ctx, move || {
            let result = match &harness.delivery {
                harness::Delivery::Cli { exe, .. } => {
                    let dir = local.as_ref().map(|l| l.vault().to_path_buf()).unwrap_or_default();
                    harness::open_cli(exe, &dir)
                }
                harness::Delivery::App(open) => harness::launch_app(open),
            };
            result.map_err(|e| e.to_string())
        }, move |d, result| match result {
            Ok(()) => d.notice(format!("{label} abrindo."), false),
            Err(error) => d.notice(error, true),
        });
    }

    /// Leva o harness para o compositor do Início.
    pub(in crate::desktop) fn talk_to(&mut self, target: Target) {
        self.target = Some(target);
        self.current = None;
        self.page = Page::Home;
    }

}

/// As contas que têm dado real neste computador, na ordem da tela. Uma conta sem plano e sem uso não entra.
#[cfg(test)]
fn real_accounts(fontes: &Fontes) -> Vec<(&'static str, Option<&'static str>, crate::ecosystem::Logo)> {
    use crate::ecosystem::Logo;
    let mut list = Vec::new();
    if fontes.subs.claude.is_some() {
        list.push(("Claude (Claude Code e Desktop)", Some("claude"), Logo::Claude));
    }
    if fontes.subs.codex.is_some() {
        list.push(("ChatGPT / Codex", Some("codex"), Logo::OpenAi));
    }
    if fontes.subs.grok.is_some() {
        list.push(("Grok", Some("grok"), Logo::Xai));
    }
    if fontes.subs.hermes.is_some() {
        list.push(("Hermes Agent", Some("hermes"), Logo::Hermes));
    }
    if fontes.subs.opencode.is_some() {
        list.push(("OpenCode", Some("opencode"), Logo::OpenCode));
    }
    list
}

/// Como conseguir o dado quando o app não grava plano nem uso em arquivo local.
fn no_data_hint(label: &str) -> String {
    let lower = label.to_lowercase();
    let what = if lower.contains("grok bot") {
        "O app Grok Bot não registra conta nem uso neste computador. A conta Grok (plano e uso) está no cartão Grok, em IAs locais."
    } else if lower.contains("grok") || lower.contains("xai") {
        "O Grok Bot e o runtime grok não gravam plano nem uso em arquivo local legível. O plano aparece nas configurações da conta no grok.com; o uso de API, no console da xAI."
    } else if lower.contains("antigravity") || lower.contains("gemini") {
        "O Antigravity não grava plano nem uso em arquivo local legível. O plano do Google aparece em one.google.com, na conta Google usada."
    } else if lower.contains("deepseek") || lower.contains("copilot") {
        "Esses apps não gravam plano nem uso em arquivo local legível. Consulte a página da conta de cada um."
    } else {
        "Nenhum arquivo local deste app registra plano ou uso."
    };
    format!("{what} Para trazer ao Rizoma, uma chave de leitura precisaria ser guardada neste computador, nunca enviada pelo chat.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A página Uso mostrava o JSON cru do modelo do OpenCode (`{"id":"big Pickle","providerID":"opencode"}`).
    #[test]
    fn modelo_do_opencode_em_json_mostra_so_o_nome() {
        let raw: Vec<String> = [
            r#"{"id":"big Pickle","providerID":"opencode"}"#,
            r#"{"id":"glm 5.3 Flash Free","providerID":"opencode","variant":"high"}"#,
            r#"{"id":"big Pickle","providerID":"opencode","variant":"max"}"#,
            "gpt-6.1-sol",
            "{sem fechar",
        ]
        .map(String::from)
        .into();
        let names = model_names(&raw);
        assert!(names.iter().all(|n| !n.contains("providerID") && !n.contains('{') || n == "{sem fechar"), "{names:?}");
        assert_eq!(names.iter().filter(|n| n.to_lowercase().contains("big pickle")).count(), 1, "sem repetir: {names:?}");
        assert!(names.len() == 4, "{names:?}");
    }

    #[test]
    fn cobranca_e_dica_sem_dado_em_portugues() {
        assert_eq!(billing_name("google_play_subscription"), "assinatura pelo Google Play");
        assert_eq!(billing_name(""), "sem dado");
        assert!(no_data_hint("Grok / xAI").contains("grok.com"));
        assert!(no_data_hint("Google Antigravity / Gemini").contains("one.google.com"));
        assert!(no_data_hint("x").contains("nunca enviada pelo chat"));
    }

    /// Pedido do Bernardo: só as contas com dado real; o Grok normal entra, o Grok Bot e os sem dado não.
    #[test]
    fn so_contas_com_dado_real_entram_nas_assinaturas() {
        let mut fontes = Fontes::default();
        assert!(real_accounts(&fontes).is_empty(), "sem fonte, nenhum cartão");
        fontes.subs.grok = Some(crate::fontes::Grok { plan: "SuperGrok Plus".into(), ..Default::default() });
        fontes.subs.claude = Some(Default::default());
        let titles: Vec<&str> = real_accounts(&fontes).iter().map(|(t, _, _)| *t).collect();
        assert_eq!(titles, ["Claude (Claude Code e Desktop)", "Grok"]);
        assert!(titles.iter().all(|t| !t.contains("Grok Bot") && !t.contains("DeepSeek") && !t.contains("Copilot")));
    }

}

#[cfg(test)]
#[path = "../../tests/regression/painel-diff-ocultar-testes-ligado.rs"]
mod painel_diff_ocultar_testes_ligado;
