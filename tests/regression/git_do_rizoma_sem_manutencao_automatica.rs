// Os git do próprio Rizoma não disparam a manutenção automática nem abrem bare implícito (T3 #41200).
use crate::gitops::config_git_do_rizoma;

fn mapa(v: &[(String, String)]) -> std::collections::HashMap<String, String> {
    v.iter().cloned().collect()
}

#[test]
fn soma_as_tres_chaves_ao_ambiente() {
    let env = mapa(&config_git_do_rizoma(&[]));
    assert_eq!(env["GIT_CONFIG_COUNT"], "3");
    assert_eq!((env["GIT_CONFIG_KEY_0"].as_str(), env["GIT_CONFIG_VALUE_0"].as_str()), ("safe.bareRepository", "explicit"));
    assert_eq!((env["GIT_CONFIG_KEY_1"].as_str(), env["GIT_CONFIG_VALUE_1"].as_str()), ("maintenance.auto", "false"));
    assert_eq!((env["GIT_CONFIG_KEY_2"].as_str(), env["GIT_CONFIG_VALUE_2"].as_str()), ("gc.auto", "0"));
}

#[test]
fn continua_a_contagem_herdada_e_respeita_a_ilegivel() {
    let env = mapa(&config_git_do_rizoma(&[("git_config_count".into(), "2".into())]));
    assert_eq!(env["git_config_count"], "5", "no Windows o nome vale em qualquer caixa");
    assert_eq!(env["GIT_CONFIG_KEY_2"], "safe.bareRepository");
    assert_eq!(env["GIT_CONFIG_KEY_4"], "gc.auto");
    assert!(config_git_do_rizoma(&[("GIT_CONFIG_COUNT".into(), "x".into())]).is_empty(), "contagem ilegível: não mexe");
}

#[test]
fn git_real_le_a_configuracao() {
    let dir = std::env::temp_dir().join(format!("rz-git-manut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    crate::gitops::git_output(&dir, &["init", "-q"]).expect("git init");
    let valor = crate::gitops::git_output(&dir, &["config", "--get", "gc.auto"]).expect("gc.auto lido");
    assert_eq!(valor, "0");
    let valor = crate::gitops::git_output(&dir, &["config", "--get", "maintenance.auto"]).expect("maintenance.auto lido");
    assert_eq!(valor, "false");
    let _ = std::fs::remove_dir_all(&dir);
}
