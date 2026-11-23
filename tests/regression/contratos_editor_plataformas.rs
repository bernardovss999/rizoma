// Editor fora do PATH no macOS e no Linux (pacotes .app versionados, Toolbox, zeditor antes de zed) e a sonda zed --version que recusa o zed do OpenZFS (shared/editor.ts).
use crate::contratos::editor_contrato::*;

fn pasta(map: &'static [(&'static str, &'static [&'static str])]) -> impl Fn(&str) -> Vec<String> {
    move |p: &str| map.iter().find(|(k, _)| *k == p).map(|(_, v)| v.iter().map(|s| s.to_string()).collect()).unwrap_or_default()
}

#[test]
fn macos_pacotes_versionados_e_toolbox() {
    let idea = editor("idea").unwrap();
    let ler = pasta(&[
        ("/Applications", &["IntelliJ IDEA 2024.3.app", "IntelliJ IDEA Beta.app", "Visual Studio Code - Insiders.app"]),
        ("/Users/u/Library/Application Support/JetBrains/Toolbox/scripts", &["idea2", "idea10", "idea", "ideax"]),
    ]);
    let c = macos_editor_candidates(idea, Some("/Users/u"), &ler);
    assert!(c.contains(&"/Applications/IntelliJ IDEA 2024.3.app/Contents/MacOS/idea".to_string()));
    assert!(!c.iter().any(|x| x.contains("Beta")));
    assert_eq!(c[0], "/Users/u/Applications/IntelliJ IDEA.app/Contents/MacOS/idea");
    let n = c.len();
    assert_eq!(&c[n - 2..], &["/Users/u/Library/Application Support/JetBrains/Toolbox/scripts/idea2".to_string(), "/Users/u/Library/Application Support/JetBrains/Toolbox/scripts/idea10".to_string()]);
    let vscode = editor("vscode").unwrap();
    let c = macos_editor_candidates(vscode, None, &pasta(&[("/Applications", &["Visual Studio Code - Insiders.app"])]));
    assert_eq!(c, vec!["/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code".to_string(), "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code".to_string()]);
    let zed = editor("zed").unwrap();
    let c = macos_editor_candidates(zed, None, &pasta(&[]));
    assert_eq!(c, vec!["/Applications/Zed.app/Contents/MacOS/cli".to_string(), "zed".into(), "zeditor".into()]);
}

#[test]
fn linux_zeditor_antes_de_zed_e_toolbox_no_xdg() {
    let zed = editor("zed").unwrap();
    let env = |k: &str| (k == "HOME").then(|| "/home/u".to_string());
    let c = linux_editor_candidates(zed, &env, &pasta(&[]));
    assert_eq!(c[0], "zeditor");
    assert_eq!(c[1], "/home/u/.local/bin/zeditor");
    assert_eq!(c[5], "zed");
    let idea = editor("idea").unwrap();
    let env = |k: &str| match k {
        "HOME" => Some("/home/u".to_string()),
        "XDG_DATA_HOME" => Some("/data".to_string()),
        _ => None,
    };
    let c = linux_editor_candidates(idea, &env, &pasta(&[("/data/JetBrains/Toolbox/scripts", &["idea1"])]));
    assert!(c.contains(&"/data/JetBrains/Toolbox/scripts/idea".to_string()));
    assert_eq!(c.last().unwrap(), "/data/JetBrains/Toolbox/scripts/idea1");
    assert!(c.contains(&"/snap/bin/idea".to_string()));
}

#[test]
fn sonda_do_zed_recusa_outro_programa() {
    assert!(is_zed_version_output(Some(0), "Zed 0.160.4"));
    assert!(!is_zed_version_output(Some(1), "Zed 0.160.4"));
    assert!(!is_zed_version_output(Some(0), "zed (OpenZFS) 2.2"));
    assert!(!is_zed_editor("rizoma-comando-que-nao-existe"));
    // Processo real: um script que responde como o Zed e outro que falha.
    let d = std::env::temp_dir().join(format!("rz-zed-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let (bom, ruim) = if cfg!(windows) { (d.join("zed.cmd"), d.join("zfs.cmd")) } else { (d.join("zed"), d.join("zfs")) };
    if cfg!(windows) {
        std::fs::write(&bom, "@echo Zed 0.160.4\r\n").unwrap();
        std::fs::write(&ruim, "@echo zed: unknown option 1>&2\r\n@exit /b 1\r\n").unwrap();
    } else {
        std::fs::write(&bom, "#!/bin/sh\necho Zed 0.160.4\n").unwrap();
        std::fs::write(&ruim, "#!/bin/sh\nexit 1\n").unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for f in [&bom, &ruim] {
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    // Prazo folgado para o processo real: com a máquina carregada o cmd.exe passa de 2 s.
    let folga = std::time::Duration::from_secs(10);
    assert!(is_zed_editor_com_prazo(bom.to_str().unwrap(), folga));
    assert!(!is_zed_editor_com_prazo(ruim.to_str().unwrap(), folga));
    // O prazo vale: um programa que não responde a tempo não é o Zed.
    assert!(!is_zed_editor_com_prazo(bom.to_str().unwrap(), std::time::Duration::ZERO));
    let _ = std::fs::remove_dir_all(&d);
}
