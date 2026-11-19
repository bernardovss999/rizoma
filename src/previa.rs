//! Prévia do site da conversa em celular, tablet e desktop, dentro do Rizoma (o navegador embutido e as prévias de
//! HTML do t3code, `docs/user/html-renders.md`, com o que dá sem webview: capturas do Microsoft Edge sem janela).
//!
//! O endereço é o configurado no projeto (ex.: `http://localhost:3000`) ou o `index.html` da pasta da conversa. O Edge
//! roda com um perfil temporário próprio, então não mexe nas abas nem no login do seu Edge. As capturas podem ir para o
//! próximo pedido como imagens, para o agente ver o layout.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Os três tamanhos da prévia: nome, largura e altura da janela.
pub const SIZES: [(&str, u32, u32); 3] = [("Celular", 390, 844), ("Tablet", 820, 1180), ("Desktop", 1440, 900)];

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
