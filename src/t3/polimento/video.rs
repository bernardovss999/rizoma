//! Vídeo no markdown: extensões que o T3 trata como vídeo (`packages/shared/src/video.ts`).
//! O egui não reproduz o arquivo; a tela mostra um cartão e o clique abre o endereço.

const EXTENSOES: &[&str] = &["avi", "m4v", "mkv", "mov", "mp4", "ogv", "webm"];

pub fn eh(url: &str) -> bool {
    let caminho = url.split(['?', '#']).next().unwrap_or(url);
    let nome = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho);
    let ext = nome.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    nome.contains('.') && EXTENSOES.contains(&ext.as_str())
}

/// Parágrafo que é só um vídeo (link ou endereço cru).
pub fn do_paragrafo(inlines: &[crate::t3::markdown::Inline]) -> Option<String> {
    use crate::t3::markdown::Inline;
    match inlines {
        [Inline::Link { url, .. }] if eh(url) => Some(url.clone()),
        [Inline::Text(t)] if eh(t.trim()) => Some(t.trim().to_string()),
        _ => None,
    }
}
