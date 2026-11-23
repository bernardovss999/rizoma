// Menções de conversa no @ do compositor: ordem da paleta, sem subagentes nem laterais alheias, máquinas ligadas com nome (porte do composerThreadItems.test.ts).
use std::collections::BTreeMap;

use crate::contratos::itens_conversa_compositor::*;

const ENV: &str = "env-composer";
const NOW: i64 = 1_792_713_600_000; // 2026-10-23

fn shell(id: &str, title: &str) -> ComposerThreadCandidate {
    ComposerThreadCandidate {
        environment_id: ENV.into(),
        id: id.into(),
        title: title.into(),
        created_at: "2026-10-01T00:00:00.000Z".into(),
        updated_at: "2026-10-01T00:00:00.000Z".into(),
        lineage: ThreadLineage { root_thread_id: id.into(), ..Default::default() },
        ..Default::default()
    }
}

fn consulta<'a>(shells: &'a [ComposerThreadCandidate], linked: &'a BTreeMap<String, String>, exclude: Option<&'a str>, query: &'a str) -> ComposerThreadQuery<'a> {
    ComposerThreadQuery { shells, environment_id: ENV, linked_environments: linked, exclude_thread_id: exclude, query, now: NOW }
}

#[test]
fn ordena_como_a_paleta_e_deixa_subagentes_de_fora() {
    let shells = vec![
        ComposerThreadCandidate { updated_at: "2026-10-20T00:00:00.000Z".into(), ..shell("newer-mid-word", "Remodel the settings page") },
        shell("word", "Fix model picker"),
        ComposerThreadCandidate {
            lineage: ThreadLineage { root_thread_id: "word".into(), parent_thread_id: Some("word".into()), relationship_to_parent: Some("subagent".into()), side_chat: false },
            ..shell("subagent", "Model review")
        },
        ComposerThreadCandidate { environment_id: "env-other".into(), ..shell("other-environment", "Model docs") },
    ];
    let linked = BTreeMap::new();
    let itens = match_composer_thread_items(&consulta(&shells, &linked, None, "model"));
    assert_eq!(itens.iter().map(|i| i.thread_id.as_str()).collect::<Vec<_>>(), vec!["word", "newer-mid-word"]);
    assert!(match_composer_thread_items(&consulta(&shells, &linked, None, "  ")).is_empty());
}

#[test]
fn oferece_a_lateral_usada_da_propria_conversa_mas_nao_as_dos_outros() {
    let lateral = |pai: &str| ThreadLineage { root_thread_id: pai.into(), parent_thread_id: Some(pai.into()), relationship_to_parent: Some("fork".into()), side_chat: true };
    let msg = Some("2026-10-22T00:00:00.000Z".to_string());
    let shells = vec![
        ComposerThreadCandidate { lineage: lateral("main"), latest_user_message_at: msg.clone(), ..shell("mine", "Why is the build slow?") },
        ComposerThreadCandidate { lineage: lateral("main"), ..shell("unused", "Slow side chat") },
        ComposerThreadCandidate { lineage: lateral("other"), latest_user_message_at: msg, ..shell("theirs", "Why is the test slow?") },
    ];
    let linked = BTreeMap::new();
    let itens = match_composer_thread_items(&consulta(&shells, &linked, Some("main"), "slow"));
    assert_eq!(itens.iter().map(|i| (i.thread_id.as_str(), i.description.as_str())).collect::<Vec<_>>(), vec![("mine", "Side chat")]);
}

#[test]
fn oferece_conversas_de_maquinas_ligadas_com_o_nome_e_nenhuma_outra() {
    let shells = vec![
        shell("here", "Deploy script"),
        ComposerThreadCandidate { environment_id: "env-vps".into(), ..shell("there", "Deploy script") },
        ComposerThreadCandidate { environment_id: "env-unlinked".into(), ..shell("unlinked", "Deploy notes") },
    ];
    let linked = BTreeMap::from([("env-vps".to_string(), "Hetzner VPS".to_string())]);
    let itens = match_composer_thread_items(&consulta(&shells, &linked, None, "deploy"));
    assert_eq!(
        itens,
        vec![
            ComposerThreadItem { id: "thread:env-composer:here".into(), environment_id: ENV.into(), thread_id: "here".into(), label: "Deploy script".into(), description: "Thread".into() },
            ComposerThreadItem { id: "thread:env-vps:there".into(), environment_id: "env-vps".into(), thread_id: "there".into(), label: "Deploy script".into(), description: "Thread on Hetzner VPS".into() },
        ]
    );
}

#[test]
fn maquinas_que_casam_a_busca_nunca_a_propria() {
    let e = |id: &str, label: &str, m: &str| ComposerEnvironmentCandidate { environment_id: id.into(), label: label.into(), machine: m.into() };
    let envs = vec![e("env-here", "Laptop", "laptop"), e("env-vps", "Hetzner VPS", "cloud"), e("env-mini", "Mac mini", "mac-mini")];
    assert_eq!(
        match_composer_environment_items(&envs, "env-here", "  vps "),
        vec![ComposerEnvironmentItem { id: "environment:env-vps".into(), environment_id: "env-vps".into(), machine: "cloud".into(), label: "Hetzner VPS".into(), description: "Machine".into() }]
    );
    assert!(match_composer_environment_items(&envs, "env-here", "lap").is_empty());
    assert!(match_composer_environment_items(&envs, "env-here", "").is_empty());
}
