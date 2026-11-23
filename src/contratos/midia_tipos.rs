//! Tipos de mídia dos anexos (T3 `packages/shared/src/image.ts`, `video.ts` e `fileIconPathForMimeType`
//! de `mediaPreview.ts`): imagem que o provedor aceita, SVG como arquivo, vídeo pelo nome quando o
//! tipo é genérico, e o ícone de arquivo pelo tipo MIME. O resto da prévia está em `preview_arquivo.rs`.

/// Tipos que não dizem nada (o macOS e o Windows chamam `.ts` de vídeo MPEG-TS).
pub const GENERIC_MIME_TYPES: [&str; 5] = ["application/octet-stream", "binary/octet-stream", "application/unknown", "video/mp2t", "video/vnd.dlna.mpeg-tts"];

const IMAGEM_POR_EXTENSAO: [(&str, &str); 5] = [("gif", "image/gif"), ("jpeg", "image/jpeg"), ("jpg", "image/jpeg"), ("png", "image/png"), ("webp", "image/webp")];

/// `VIDEO_FILE_EXTENSIONS`, na ordem do T3.
pub const VIDEO_FILE_EXTENSIONS: [&str; 7] = ["avi", "m4v", "mkv", "mov", "mp4", "ogv", "webm"];
const VIDEO_POR_EXTENSAO: [(&str, &str); 7] = [("avi", "video/x-msvideo"), ("m4v", "video/mp4"), ("mkv", "video/x-matroska"), ("mov", "video/quicktime"), ("mp4", "video/mp4"), ("ogv", "video/ogg"), ("webm", "video/webm")];

fn tipo_base(mime: &str) -> String {
    mime.split(';').next().unwrap_or("").trim().to_lowercase()
}

fn generico(m: &str) -> bool {
    GENERIC_MIME_TYPES.contains(&m)
}

fn extensao(nome: &str) -> Option<String> {
    nome.rfind('.').map(|i| nome[i + 1..].trim().to_lowercase())
}

/// `isSvgAttachment`: SVG pelo tipo, ou pelo nome quando o tipo falta ou é genérico.
pub fn is_svg_attachment(nome: &str, mime: &str) -> bool {
    let m = tipo_base(mime);
    m == "image/svg+xml" || ((m.is_empty() || generico(&m)) && nome.to_lowercase().ends_with(".svg"))
}

/// `imageMimeType`: a imagem que o provedor aceita (gif, jpeg, png, webp); o nome só decide com tipo genérico.
pub fn image_mime_type(nome: &str, mime: &str) -> Option<String> {
    let m = tipo_base(mime);
    if IMAGEM_POR_EXTENSAO.iter().any(|(_, t)| *t == m) {
        return Some(m);
    }
    if m.starts_with("image/") || (!m.is_empty() && !generico(&m)) {
        return None;
    }
    let ext = extensao(nome)?;
    IMAGEM_POR_EXTENSAO.iter().find(|(e, _)| *e == ext).map(|(_, t)| t.to_string())
}

/// `videoMimeType`: o tipo de vídeo explícito manda; com tipo genérico, o nome decide.
pub fn video_mime_type(nome: &str, mime: &str) -> Option<String> {
    let m = tipo_base(mime);
    if m.starts_with("video/") && !generico(&m) {
        return Some(m);
    }
    if !m.is_empty() && !generico(&m) {
        return None;
    }
    let ext = nome.rfind('.').map(|i| nome[i + 1..].to_lowercase())?;
    VIDEO_POR_EXTENSAO.iter().find(|(e, _)| *e == ext).map(|(_, t)| t.to_string())
}

/// `fileIconPathForMimeType`: um nome de arquivo cuja extensão escolhe o ícone, quando o tipo é conhecido.
pub fn file_icon_path_for_mime_type(caminho: &str, mime: Option<&str>) -> String {
    let ext = match mime.unwrap_or("") {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "application/vnd.sqlite3" => "sqlite",
        "text/x-python" => "py",
        "text/javascript" => "js",
        "text/x-ruby" => "rb",
        "text/x-shellscript" => "sh",
        _ => return caminho.to_string(),
    };
    format!("file.{ext}")
}
