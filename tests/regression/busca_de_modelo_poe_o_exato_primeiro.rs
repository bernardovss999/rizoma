// Porte de modelSearch.test.ts do T3: a busca do seletor de modelos põe o nome exato primeiro, mantém o mais novo na frente e acha pelo provedor.
use crate::contratos::busca_modelos::*;

fn m(driver: &str, provider: &str, name: &str) -> ModeloBuscavel {
    ModeloBuscavel { driver_kind: driver.into(), provider_display_name: provider.into(), name: name.into(), ..Default::default() }
}

fn familia(driver: &str, provider: &str, nomes: &[&str]) -> Vec<ModeloBuscavel> {
    nomes.iter().map(|n| m(driver, provider, n)).collect()
}

fn catalogo() -> Vec<ModeloBuscavel> {
    let mut c = familia("claudeAgent", "Claude", &[
        "Claude Opus 5.5", "Claude Sonnet 5.5", "Claude Fable 5.1", "Claude Fable 5", "Claude Opus 5", "Claude Opus 4.8", "Claude Opus 4.7",
        "Claude Opus 4.6", "Claude Opus 4.5", "Claude Sonnet 5", "Claude Sonnet 4.6", "Claude Haiku 5.5", "Claude Haiku 4.5",
    ]);
    c.extend(familia("codex", "Codex", &["GPT-6.1 Sol", "GPT-6 Astra", "GPT-6 Luna", "GPT-6 Sol", "GPT-5.6 Sol", "GPT-5.6 Terra", "GPT-5.6 Luna", "GPT-5.5"]));
    c.extend(familia("grok", "Grok", &["Grok 4.7", "Grok 4.6", "Grok 4.5"]));
    c.extend(familia("antigravity", "Antigravity", &[
        "Gemini 3.8 Flash (High)", "Gemini 3.8 Flash (Medium)", "Gemini 3.8 Flash (Low)", "Gemini 3.7 Flash (High)", "Gemini 3.7 Flash (Medium)",
        "Gemini 3.7 Flash (Low)", "Gemini 3.6 Flash (High)", "Gemini 3.6 Flash (Medium)", "Gemini 3.6 Flash (Low)", "Gemini 3.1 Pro (High)", "Gemini 3.1 Pro (Low)",
    ]));
    for nome in ["Kimi K3", "Kimi K2.5", "Kimi K2"] {
        c.push(ModeloBuscavel { sub_provider: Some("Moonshot".into()), ..m("opencode", "OpenCode", nome) });
    }
    c
}

fn busca(q: &str, modelos: &[ModeloBuscavel]) -> Vec<String> {
    ordenar(modelos, q, |x| x.clone()).into_iter().map(|x| x.name).collect()
}

#[test]
fn casamento_exato_de_palavra_ganha_do_aproximado() {
    let modelo = ModeloBuscavel { sub_provider: Some("GitHub Copilot".into()), ..m("opencode", "opencode", "Claude Opus 4.7") };
    let exato = pontuar(&modelo, "copilot opus").unwrap();
    let aproximado = pontuar(&modelo, "coplt op").unwrap();
    assert!(exato < aproximado);
}

#[test]
fn favorito_nao_passa_na_frente_de_casamento_melhor() {
    let favorito = pontuar(&ModeloBuscavel { is_favorite: true, ..m("claudeAgent", "Claude", "Claude Opus 4.7") }, "opus 4.7").unwrap();
    let exato = pontuar(&m("cursor", "Cursor", "Opus 4.7"), "opus 4.7").unwrap();
    assert!(exato < favorito);
}

#[test]
fn versao_estreita_a_familia_e_o_mais_novo_fica_na_frente() {
    let c = catalogo();
    assert_eq!(busca("opus 4", &c), ["Claude Opus 4.8", "Claude Opus 4.7", "Claude Opus 4.6", "Claude Opus 4.5"]);
    assert_eq!(busca("opus 5", &c), ["Claude Opus 5.5", "Claude Opus 5", "Claude Opus 4.5"]);
    assert_eq!(busca("opus 5.", &c), ["Claude Opus 5.5"]);
}

#[test]
fn nome_exato_acima_dos_mais_novos_que_o_estendem() {
    let c = catalogo();
    assert_eq!(busca("gpt-6 sol", &c)[..2], ["GPT-6 Sol", "GPT-6.1 Sol"]);
    assert_eq!(busca("claude opus 5", &c)[..2], ["Claude Opus 5", "Claude Opus 5.5"]);
    assert_eq!(busca("Grok 4.6", &c)[0], "Grok 4.6");
}

#[test]
fn acha_pelo_provedor_quando_o_nome_nao_casa() {
    assert_eq!(busca("moonshot", &catalogo()), ["Kimi K3", "Kimi K2.5", "Kimi K2"]);
}

#[test]
fn favorito_sobe_acima_dos_mais_novos_da_familia() {
    let c: Vec<ModeloBuscavel> = catalogo().into_iter().map(|x| if x.name == "Claude Opus 4.5" { ModeloBuscavel { is_favorite: true, ..x } } else { x }).collect();
    assert_eq!(busca("opus", &c)[..3], ["Claude Opus 4.5", "Claude Opus 5.5", "Claude Opus 5"]);
}
