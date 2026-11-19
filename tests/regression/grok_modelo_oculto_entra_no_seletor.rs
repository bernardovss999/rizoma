//! O cache da CLI marca modelos internos com `hidden: true`. O seletor os oferecia como se a CLI os aceitasse.
use std::fs;

use crate::sessions::Provider;
use crate::t3::models::load;

#[test]
fn modelo_oculto_nao_entra_no_seletor() {
    let dir = std::env::temp_dir().join(format!("rizoma-grok-oculto-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join(".grok").join("bin");
    fs::create_dir_all(&bin).unwrap();
    let nome = if cfg!(windows) { "grok.exe" } else { "grok" };
    let exe = bin.join(nome);
    fs::write(&exe, b"x").unwrap();
    fs::write(dir.join(".grok").join("auth.json"), b"{}").unwrap();
    fs::write(
        dir.join(".grok").join("models_cache.json"),
        r#"{"models":{
            "grok-4.7":{"info":{"name":"Grok 4.7","hidden":false,"reasoning_efforts":[{"value":"low","default":true}]}},
            "grok-interno":{"info":{"name":"Grok interno","hidden":true,"reasoning_efforts":[{"value":"low","default":true}]}}
        }}"#,
    )
    .unwrap();
    let cat = load(Provider::Grok, &exe);
    let ids: Vec<&str> = cat.models.iter().map(|m| m.id.as_str()).collect();
    assert!(ids.contains(&"grok-4.7"), "{ids:?}");
    assert!(!ids.contains(&"grok-interno"), "modelo oculto no seletor: {ids:?}");
    assert!(cat.source.starts_with("conta conectada"), "{}", cat.source);
    let _ = fs::remove_dir_all(&dir);
}
