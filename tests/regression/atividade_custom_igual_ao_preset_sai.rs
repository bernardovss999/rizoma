// Atividade customizada que coincide com um preset volta a ser esse preset.
use crate::contratos::atividade_fundo::{normalize_activity, preset, resolve_activity, resolve_server_activity, ActivityOverrides, ActivitySettings, DEFAULT_FETCH_MS, DEFAULT_HEALTH_MS, DEFAULT_PROFILE};

#[test]
fn preset_e_legado() {
    assert_eq!(preset("performance").unwrap().fetch_ms, 15_000);
    assert_eq!(preset("balanced").unwrap().health_ms, DEFAULT_HEALTH_MS);
    assert_eq!(preset("battery-saver").unwrap().pause_battery, true);
    assert_eq!(DEFAULT_PROFILE, "balanced");
    assert_eq!(DEFAULT_FETCH_MS, 30_000);

    let custom_balanced = ActivitySettings {
        profile: "custom".into(),
        base_profile: Some("performance".into()),
        overrides: ActivityOverrides {
            fetch_ms: Some(30_000),
            health_ms: Some(DEFAULT_HEALTH_MS),
            power_active_ms: Some(30_000),
            power_idle_ms: Some(5 * 60_000),
            pause_locked: Some(true),
            pause_host_low: Some(true),
            pause_client_low: Some(true),
            pause_battery: Some(false),
        },
    };
    let normalized = normalize_activity(&custom_balanced).unwrap();
    assert_eq!(normalized.profile, "balanced");
    assert!(normalized.overrides.is_empty());

    let mut only_fetch = ActivitySettings {
        profile: "custom".into(),
        base_profile: Some("balanced".into()),
        overrides: ActivityOverrides { fetch_ms: Some(15_000), ..ActivityOverrides::default() },
    };
    let kept = normalize_activity(&only_fetch).unwrap();
    assert_eq!(kept.profile, "custom");
    assert_eq!(kept.base_profile.as_deref(), Some("balanced"));
    assert_eq!(kept.overrides.fetch_ms, Some(15_000));
    assert_eq!(resolve_activity(&only_fetch).unwrap().fetch_ms, 15_000);
    only_fetch.profile = "performance".into();
    assert_eq!(normalize_activity(&only_fetch).unwrap().profile, "performance");
    assert!(normalize_activity(&only_fetch).unwrap().overrides.is_empty());

    let default_background = ActivitySettings { profile: "balanced".into(), base_profile: None, overrides: ActivityOverrides::default() };
    let from_legacy = resolve_server_activity(&default_background, "performance", 15_000, 60_000).unwrap();
    assert_eq!(from_legacy.profile, "performance");
    assert_eq!(from_legacy.fetch_ms, 15_000);
    let mixed = resolve_server_activity(&default_background, "balanced", 15_000, DEFAULT_HEALTH_MS).unwrap();
    assert_eq!(mixed.profile, "balanced");
    assert_eq!(mixed.fetch_ms, 15_000);
}
