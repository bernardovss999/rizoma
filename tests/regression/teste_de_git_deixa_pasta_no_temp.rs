// Bug (v0.0.10, durante o desenvolvimento): o teste de commit deixava pastas `rizoma-ui-git-*` no temp. O app ainda
// rodava `git` dentro da pasta em segundo plano, o `remove_dir_all` falhava com "arquivo em uso" (erro 32) e o erro era
// ignorado.
use std::{fs, process::Command, time::Duration};

#[test]
fn pasta_de_teste_em_uso_por_um_processo_some_quando_ele_termina() {
    let dir = std::env::temp_dir().join(format!("rizoma-limpeza-git-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::write(dir.join(".git").join("index"), "x").unwrap();
    // Um processo com a pasta como diretório de trabalho por ~1 s, como o `git status` que o app roda.
    let mut busy = if cfg!(windows) {
        Command::new("cmd").args(["/c", "ping -n 2 127.0.0.1 >NUL"]).current_dir(&dir).spawn().unwrap()
    } else {
        Command::new("sleep").arg("1").current_dir(&dir).spawn().unwrap()
    };
    std::thread::sleep(Duration::from_millis(150));
    // Teto de 30 s: sob a suíte inteira o `cmd` que segura a pasta demora mais a terminar; a pasta ainda tem de sumir.
    let removed = crate::gitops::remove_tree(&dir, Duration::from_secs(30));
    let _ = busy.wait();
    assert!(removed.is_ok() && !dir.exists(), "a pasta de teste ficou no temp: {removed:?}");
}
