// Tema padrão do ambiente reaplicava a cada abertura e sobrescrevia a escolha local.
use crate::contratos::tema_padrao::{DefaultThemeInput, default_theme_generation, default_theme_to_apply, theme_sets_own_mode};

const BASE: DefaultThemeInput = DefaultThemeInput {
    environment_id: Some("env-1"),
    default_theme: "nightfall",
    default_theme_set_at: "2026-08-28T00:00:00.000Z",
    applied_generation: None,
    resolves: true,
};

#[test]
fn nao_repete_geracao_ja_aplicada() {
    let g = default_theme_generation("nightfall", "2026-08-28T00:00:00.000Z");
    let input = DefaultThemeInput { applied_generation: Some(&g), ..BASE };
    assert_eq!(default_theme_to_apply(&input), None);
}

#[test]
fn reafirmar_o_mesmo_tema_aplica_de_novo() {
    let aplicada = default_theme_generation("nightfall", "2026-08-28T00:00:00.000Z");
    let input = DefaultThemeInput {
        default_theme_set_at: "2026-08-29T00:00:00.000Z",
        applied_generation: Some(&aplicada),
        ..BASE
    };
    let proxima = default_theme_to_apply(&input).unwrap();
    assert_ne!(proxima, aplicada);
}

#[test]
fn tema_de_fabrica_so_quando_o_ambiente_o_definiu() {
    let sem = DefaultThemeInput { default_theme: "", default_theme_set_at: "", ..BASE };
    assert_eq!(default_theme_to_apply(&sem), None);
    let com = DefaultThemeInput { default_theme: "", ..BASE };
    assert!(default_theme_to_apply(&com).is_some());
}

#[test]
fn id_que_ainda_nao_resolve_ou_sem_ambiente_nao_aplica() {
    assert_eq!(default_theme_to_apply(&DefaultThemeInput { resolves: false, ..BASE }), None);
    assert_eq!(default_theme_to_apply(&DefaultThemeInput { environment_id: None, ..BASE }), None);
}

#[test]
fn tema_define_o_proprio_modo_so_sem_modo_junto_ou_depois() {
    let tema = "2026-11-13T10:00:00.000Z";
    assert!(theme_sets_own_mode(tema, "", ""));
    assert!(theme_sets_own_mode(tema, "dark", "2026-11-13T09:00:00.000Z"));
    assert!(!theme_sets_own_mode(tema, "dark", tema));
    assert!(!theme_sets_own_mode(tema, "light", "2026-11-13T11:00:00.000Z"));
}
