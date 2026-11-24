//! Copiar como HTML (T3 #33286): a área de transferência recebe o formato HTML do Windows, para quem cola num e-mail,
//! documento ou wiki ver uma tabela de verdade; quem cola texto puro recebe a marcação. Se o HTML não entra, o botão
//! avisa que falhou, sem copiar só o texto em silêncio (`requireHtml` do `useCopyToClipboard`).
//!
//! O egui só escreve texto puro; o PowerShell do Windows (`Set-Clipboard -AsHtml`) escreve o formato HTML.

use eframe::egui;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Estado {
    Copiando,
    Copiado,
    Falhou,
}

type Compartilhado = Arc<Mutex<Option<(Estado, f64)>>>;

fn estado(ctx: &egui::Context, chave: &str) -> Compartilhado {
    let id = egui::Id::new(("copia-html", chave));
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Compartilhado>(id).clone())
}

/// O comando que põe o arquivo HTML na área de transferência.
pub(in crate::desktop) fn comando(arquivo: &std::path::Path) -> std::process::Command {
    let caminho = arquivo.to_string_lossy().replace('\'', "''");
    let mut c = std::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("Set-Clipboard -AsHtml -Value (Get-Content -Raw -Encoding UTF8 -LiteralPath '{caminho}')")]);
    crate::local::hidden(&mut c);
    c
}

/// Copia `html` como HTML em segundo plano; `chave` identifica o botão que mostra o resultado.
pub(in crate::desktop) fn copiar(ctx: &egui::Context, chave: &str, html: String) {
    let alvo = estado(ctx, chave);
    let agora = ctx.input(|i| i.time);
    *alvo.lock().unwrap() = Some((Estado::Copiando, agora));
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let arquivo = std::env::temp_dir().join(format!("rizoma-copia-{}.html", std::process::id()));
        let ok = std::fs::write(&arquivo, format!("<meta charset=\"utf-8\">{html}")).is_ok() && comando(&arquivo).status().is_ok_and(|s| s.success());
        let _ = std::fs::remove_file(&arquivo);
        let agora = ctx.input(|i| i.time);
        *alvo.lock().unwrap() = Some((if ok { Estado::Copiado } else { Estado::Falhou }, agora));
        ctx.request_repaint();
    });
}

/// O que o botão diz agora: o rótulo normal, "Copiando…", "Copiado" ou a falha (cada aviso some depois de 2 s).
pub(in crate::desktop) fn rotulo(ctx: &egui::Context, chave: &str, normal: &str) -> String {
    let agora = ctx.input(|i| i.time);
    let atual = *estado(ctx, chave).lock().unwrap();
    match atual {
        Some((Estado::Copiando, _)) => "Copiando…".to_owned(),
        Some((Estado::Copiado, desde)) if agora - desde < 2.0 => {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            "Copiado".to_owned()
        }
        Some((Estado::Falhou, desde)) if agora - desde < 4.0 => {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            "Não deu para copiar como HTML".to_owned()
        }
        _ => normal.to_owned(),
    }
}
