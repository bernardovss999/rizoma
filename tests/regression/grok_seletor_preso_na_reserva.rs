//! O seletor do Grok mostrava só "Grok 4.7" de reserva e ignorava o cache da CLI e o login.
use std::fs;

use crate::sessions::Provider;
use crate::t3::models::load;

#[test]
fn cache_da_cli_entra_no_seletor_como_conta_conectada() {
    let dir = std::env::temp_dir().join(format!("rizoma-grok-seletor-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join(".grok").join("bin");
    fs::create_dir_all(&bin).unwrap();
    let nome = if cfg!(windows) { "grok.exe" } else { "grok" };
    let exe = bin.join(nome);
    fs::write(&exe, b"x").unwrap();
    fs::write(dir.join(".grok").join("auth.json"), b"{}").unwrap();
    fs::write(
        dir.join(".grok").join("settings_cache.json"),
        r#"{"payload":"{\"settings\":{\"subscription_tier_display\":\"SuperGrok Plus\"}}"}"#,
    )
    .unwrap();
    fs::write(
        dir.join(".grok").join("models_cache.json"),
        r#"{"grok_version":"1.0.89","models":{
            "grok-4.7":{"info":{"name":"Grok 4.7","reasoning_efforts":[{"value":"high","default":true},{"value":"low","default":false}]}},
            "grok-4.6":{"info":{"name":"Grok 4.6","reasoning_efforts":[{"value":"medium","default":true}]}}
        }}"#,
    )
    .unwrap();
    let cat = load(Provider::Grok, &exe);
    let ids: Vec<&str> = cat.models.iter().map(|m| m.id.as_str()).collect();
    assert!(ids.contains(&"grok-4.7") && ids.contains(&"grok-4.6"), "ficou na reserva: {ids:?}");
    assert_eq!(cat.models.iter().find(|m| m.id == "grok-4.7").map(|m| m.label.as_str()), Some("Grok 4.7"));
    assert!(cat.source.starts_with("conta conectada"), "{}", cat.source);
    assert!(cat.source.contains("SuperGrok Plus"), "{}", cat.source);
    assert_ne!(cat.source, "reserva");
    let _ = fs::remove_dir_all(&dir);
}
