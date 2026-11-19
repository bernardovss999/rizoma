//! Prévia do site da conversa em celular, tablet e desktop, dentro do Rizoma (o navegador embutido e as prévias de
//! HTML do t3code, `docs/user/html-renders.md`, com o que dá sem webview: capturas do Microsoft Edge sem janela).
//!
//! O endereço é o configurado no projeto (ex.: `http://localhost:3000`) ou o `index.html` da pasta da conversa. O Edge
//! roda com um perfil temporário próprio, então não mexe nas abas nem no login do seu Edge. As capturas podem ir para o
//! próximo pedido como imagens, para o agente ver o layout.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Os três tamanhos da prévia: nome, largura e altura da janela.
pub const SIZES: [(&str, u32, u32); 3] = [("Celular", 390, 844), ("Tablet", 820, 1180), ("Desktop", 1440, 900)];
pub const MISSING_TARGET: &str =
    "Não achei index.html na pasta da conversa. Configure o endereço da prévia no projeto (ex.: http://localhost:3000).";

/// O Edge instalado.
pub fn edge() -> Option<PathBuf> {
    let mut list = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            list.push(PathBuf::from(base).join("Microsoft").join("Edge").join("Application").join("msedge.exe"));
        }
    }
    list.into_iter().find(|p| p.is_file())
}

fn file_url(path: &Path) -> String {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = full.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let encoded: String = text.chars().map(|c| if c == ' ' { "%20".to_owned() } else { c.to_string() }).collect();
    format!("file:///{}", encoded.trim_start_matches('/'))
}

/// O que mostrar: o endereço configurado ou o `index.html` da pasta (raiz, `dist`, `public`, `build`).
pub fn target(cwd: &Path, configured: &str) -> Option<String> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let ok = configured.starts_with("http://") || configured.starts_with("https://") || configured.starts_with("file:///");
        return ok.then(|| configured.to_owned());
    }
    ["index.html", "dist/index.html", "public/index.html", "build/index.html", "out/index.html"]
        .iter()
        .map(|rel| cwd.join(rel))
        .find(|p| p.is_file())
        .map(|p| file_url(&p))
}

fn interactive_args(url: &str, profile: &Path, max_width: u32) -> [Vec<OsString>; SIZES.len()] {
    let total_width: u32 = SIZES.iter().map(|&(_, width, _)| width).sum();
    let available = max_width.min(total_width);
    let scale = |size: u32| u64::from(size) * u64::from(available) / u64::from(total_width);
    let mut profile_arg = OsString::from("--user-data-dir=");
    profile_arg.push(profile);
    let mut x = 0;
    SIZES.map(|(_, width, height)| {
        let (width, height) = (scale(width), scale(height));
        let args = vec![
            format!("--app={url}").into(),
            profile_arg.clone(),
            format!("--window-size={width},{height}").into(),
            format!("--window-position={x},0").into(),
            "--new-window".into(),
            "--no-first-run".into(),
        ];
        x += width;
        args
    })
}

/// Abre as três janelas interativas do Edge com o perfil do Rizoma.
pub fn open_interactive(cwd: &Path, configured: &str) -> Result<(), String> {
    let url = target(cwd, configured).ok_or(MISSING_TARGET)?;
    let edge = edge().ok_or("Não encontrei o Microsoft Edge para abrir a prévia interativa.")?;
    let profile = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA ausente.")?)
        .join("Rizoma/desktop/previa-edge");
    for (args, (name, _, _)) in interactive_args(&url, &profile, 3840).into_iter().zip(SIZES) {
        Command::new(&edge)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Não consegui abrir a prévia interativa ({name}): {e}"))?;
    }
    Ok(())
}

pub fn args(url: &str, width: u32, height: u32, out: &Path, profile: &Path) -> Vec<String> {
    vec![
        "--headless=new".into(),
        "--disable-gpu".into(),
        "--hide-scrollbars".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-extensions".into(),
        format!("--user-data-dir={}", profile.display()),
        "--virtual-time-budget=4000".into(),
        format!("--window-size={width},{height}"),
        format!("--screenshot={}", out.display()),
        url.to_owned(),
    ]
}

/// Tira as três capturas em `out_dir`. Devolve `(nome, arquivo)` de cada uma que deu certo.
pub fn capture(edge: &Path, url: &str, out_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let profile = out_dir.join("perfil-edge");
    let mut done = Vec::new();
    let mut last_error = String::new();
    for (name, w, h) in SIZES {
        let out = out_dir.join(format!("{}.png", name.to_lowercase()));
        let _ = std::fs::remove_file(&out);
        let mut command = Command::new(edge);
        command.args(args(url, w, h, &out, &profile)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = crate::local::hidden(&mut command).spawn().map_err(|e| format!("Não consegui abrir o Edge: {e}"))?;
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if started.elapsed() > Duration::from_secs(40) => {
                    crate::sessions::kill_tree(child.id());
                    let _ = child.wait();
                    last_error = "O Edge demorou demais para desenhar a página.".into();
                    break;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => {
                    last_error = e.to_string();
                    break;
                }
            }
        }
        if out.is_file() {
            done.push((name.to_owned(), out));
        }
    }
    let _ = std::fs::remove_dir_all(&profile);
    if done.is_empty() {
        return Err(if last_error.is_empty() { "O Edge não gerou nenhuma captura.".into() } else { last_error });
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argumentos_interativos_com_tamanhos_e_posicoes_lado_a_lado() {
        let args = interactive_args("file:///C:/Meu%20site/index.html", Path::new(r"C:\Meu perfil\previa-edge"), 3840);
        for (args, (size, position)) in args.iter().zip([
            ("--window-size=390,844", "--window-position=0,0"),
            ("--window-size=820,1180", "--window-position=390,0"),
            ("--window-size=1440,900", "--window-position=1210,0"),
        ]) {
            assert_eq!(args, &[
                "--app=file:///C:/Meu%20site/index.html",
                r"--user-data-dir=C:\Meu perfil\previa-edge",
                size,
                position,
                "--new-window",
                "--no-first-run",
            ]);
        }
    }

    #[test]
    fn argumentos_interativos_reduzem_tamanhos_e_recalculam_posicoes() {
        let args = interactive_args("http://localhost:3000", Path::new("perfil"), 1325);
        for (args, (size, position)) in args.iter().zip([
            ("--window-size=195,422", "--window-position=0,0"),
            ("--window-size=410,590", "--window-position=195,0"),
            ("--window-size=720,450", "--window-position=605,0"),
        ]) {
            assert_eq!(args[2], size);
            assert_eq!(args[3], position);
        }
    }

    #[test]
    fn endereco_configurado_ou_index_da_pasta() {
        let dir = std::env::temp_dir().join(format!("rizoma-previa-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(dir.join("dist")).unwrap();
        assert_eq!(target(&dir, "http://localhost:3000").as_deref(), Some("http://localhost:3000"));
        assert_eq!(target(&dir, "javascript:alert(1)"), None, "só http, https e arquivo");
        assert_eq!(target(&dir, ""), None, "sem index.html");
        std::fs::write(dir.join("dist/index.html"), "<h1>oi</h1>").unwrap();
        let url = target(&dir, "").unwrap();
        assert!(url.starts_with("file:///") && url.ends_with("dist/index.html") && !url.contains('\\'), "{url}");
        std::fs::write(dir.join("index.html"), "<h1>raiz</h1>").unwrap();
        assert!(target(&dir, "").unwrap().ends_with(&format!("{}/index.html", dir.file_name().unwrap().to_string_lossy())), "a raiz vem antes de dist");
        let a = args("http://x", 390, 844, Path::new("C:/o.png"), Path::new("C:/p"));
        assert!(a.contains(&"--window-size=390,844".to_string()) && a.iter().any(|s| s.starts_with("--user-data-dir=")) && a.last().unwrap() == "http://x");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "abre o Edge de verdade"]
    fn captura_real_nos_tres_tamanhos() {
        let dir = std::env::temp_dir().join(format!("rizoma-previa-real-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<html><body style='margin:0;background:#62f2dd'><h1 style='font:40px sans-serif'>Prévia do Rizoma</h1></body></html>").unwrap();
        let shots = capture(&edge().expect("Edge instalado"), &target(&dir, "").unwrap(), &dir.join("capturas")).unwrap();
        assert_eq!(shots.len(), 3, "{shots:?}");
        for (_, png) in &shots {
            let img = image::open(png).unwrap();
            assert!(img.width() > 300 && img.height() > 300);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
