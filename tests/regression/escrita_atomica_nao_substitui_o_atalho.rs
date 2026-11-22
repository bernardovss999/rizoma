// A escrita atômica grava no destino do atalho e não deixa a pasta temporária para trás.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::contratos::escrita_atomica::{resolve_symlink_chain, write_file_string_atomically};

fn scratch() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "rizoma-atomica-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn try_link(target: &Path, path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, path)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, path)
    }
}

#[test]
fn grava_o_texto_e_apaga_o_temporario() {
    let root = scratch();
    let file_path = root.join("cache.json");
    fs::write(&file_path, "a much longer previous document").unwrap();
    let chunks = ["é".repeat(700_000), "🙂".repeat(400_000), "end".into()];
    write_file_string_atomically(&file_path, chunks.iter()).unwrap();
    assert_eq!(fs::read_to_string(&file_path).unwrap(), chunks.join(""));
    let names: Vec<_> = fs::read_dir(&root).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names, vec![std::ffi::OsString::from("cache.json")]);
    let created = root.join("novo.json");
    write_file_string_atomically(&created, ["fresh"]).unwrap();
    assert_eq!(fs::read_to_string(&created).unwrap(), "fresh");
    let _ = fs::remove_dir_all(&root);
}

fn by_name(path: &Path, links: &HashMap<String, String>) -> std::io::Result<Option<PathBuf>> {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
    Ok(links.get(name).map(PathBuf::from))
}

#[test]
fn cadeia_de_quarenta_salta_e_o_ciclo_falha() {
    let mut links = HashMap::new();
    for hop in 0..39 {
        links.insert(format!("link-{hop}"), format!("link-{}", hop + 1));
    }
    links.insert("link-39".into(), "settings.json".into());
    let resolved = resolve_symlink_chain(PathBuf::from("link-0"), |path| by_name(path, &links), |parent| parent.to_path_buf()).unwrap();
    assert_eq!(resolved.file_name().unwrap(), "settings.json");

    let mut too_long = HashMap::new();
    for hop in 0..40 {
        too_long.insert(format!("link-{hop}"), format!("link-{}", hop + 1));
    }
    too_long.insert("link-40".into(), "settings.json".into());
    assert!(resolve_symlink_chain(PathBuf::from("link-0"), |path| by_name(path, &too_long), |parent| parent.to_path_buf()).is_err());

    let cycle = HashMap::from([("first.json".into(), "second.json".into()), ("second.json".into(), "first.json".into())]);
    assert!(resolve_symlink_chain(PathBuf::from("first.json"), |path| by_name(path, &cycle), |parent| parent.to_path_buf()).is_err());

    let relative = HashMap::from([("shortcut.json".into(), "../config/settings.json".into())]);
    let resolved = resolve_symlink_chain(
        PathBuf::from("home").join("state").join("shortcut.json"),
        |path| by_name(path, &relative),
        |parent| if parent.ends_with("state") { PathBuf::from("dotfiles").join("state") } else { parent.to_path_buf() },
    )
    .unwrap();
    assert_eq!(resolved.file_name().unwrap(), "settings.json");
    assert_eq!(resolved.parent().unwrap().file_name().unwrap(), "config");
    assert!(resolved.components().any(|part| part.as_os_str() == "dotfiles"));
}

#[test]
fn atalho_real_continua_apontando_para_o_destino() {
    let root = scratch();
    let destination = root.join("dotfiles").join("settings.json");
    let home = root.join("home");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(&destination, "before").unwrap();
    let shortcut = home.join("settings.json");
    if let Err(error) = try_link(&destination, &shortcut) {
        assert_eq!(error.raw_os_error(), Some(1314), "{error}");
        let _ = fs::remove_dir_all(&root);
        return;
    }
    write_file_string_atomically(&shortcut, ["after"]).unwrap();
    assert_eq!(fs::read_link(&shortcut).unwrap(), destination);
    assert_eq!(fs::read_to_string(&destination).unwrap(), "after");
    let _ = fs::remove_dir_all(&root);
}
