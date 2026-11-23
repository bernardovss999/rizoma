//! A linha "PDF · 12.3 KB" embaixo do nome de um anexo na mensagem (`UserFileCard` do T3, com `formatBytes`).
//! O tamanho vem do arquivo guardado e fica em memória por caminho: a linha do tempo desenha a cada quadro.

use eframe::egui;

/// `PDF · 12.3 KB`: a extensão (1 a 8 letras/números, maiúscula) ou "Arquivo", e o tamanho como o T3 formata.
pub(in crate::desktop) fn rotulo(nome: &str, bytes: u64) -> String {
    let ext = nome
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| (1..=8).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(str::to_ascii_uppercase)
        .unwrap_or_else(|| "Arquivo".to_owned());
    format!("{ext} · {}", crate::contratos::utilitarios_web::format_bytes(bytes as f64))
}

/// O rótulo do anexo guardado em `caminho`, lido do disco uma vez por caminho (`None` se o arquivo sumiu).
pub(in crate::desktop) fn do_anexo(ctx: &egui::Context, nome: &str, caminho: &str) -> Option<String> {
    let id = egui::Id::new(("tamanho-anexo", caminho));
    if let Some(guardado) = ctx.data(|d| d.get_temp::<Option<String>>(id)) {
        return guardado;
    }
    let lido = std::fs::metadata(caminho).ok().filter(|m| m.is_file()).map(|m| rotulo(nome, m.len()));
    ctx.data_mut(|d| d.insert_temp(id, lido.clone()));
    lido
}
