//! Pré-visualização de arquivo (`packages/shared/src/filePreview.ts` e o recorte
//! de mídia que ele reexporta). O nome é literal: `?` e `#` não são URL.

pub const FILE_TEXT_PREVIEW_MAX_BYTES: usize = 1024 * 1024;

const GENERIC_MIME: &[&str] = &[
    "application/octet-stream",
    "binary/octet-stream",
    "application/unknown",
    "video/mp2t",
    "video/vnd.dlna.mpeg-tts",
];

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "log", "json", "jsonc", "jsonl", "ndjson", "yaml", "yml", "toml", "ini", "conf", "config",
    "env", "csv", "tsv", "xml", "css", "scss", "sass", "less", "js", "jsx", "mjs", "cjs", "ts", "tsx",
    "mts", "cts", "py", "pyi", "rb", "go", "rs", "swift", "kt", "kts", "java", "c", "h", "cc", "cpp",
    "hpp", "cs", "php", "sh", "bash", "zsh", "fish", "sql", "graphql", "gql", "vue", "svelte", "r",
    "lua", "ex", "exs", "erl", "hs", "clj", "dart", "diff", "patch", "lock", "properties", "gradle",
];

const SPECIAL_BASENAMES: &[&str] = &[
    "dockerfile", "makefile", "gemfile", "rakefile", "license", "readme", ".gitignore",
    ".gitattributes", ".editorconfig", ".env",
];

const OFFICE: &[(&str, &str)] = &[
    ("docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
    ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
    ("pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("rtf", "application/rtf"),
    ("epub", "application/epub+zip"),
    ("ipynb", "application/x-ipynb+json"),
];

const BINARY_EXT: &[(&str, &str)] = &[
    (".zip", "application/zip"),
    (".jar", "application/java-archive"),
    (".tar", "application/x-tar"),
    (".gz", "application/gzip"),
    (".tgz", "application/gzip"),
    (".sqlite", "application/vnd.sqlite3"),
    (".sqlite3", "application/vnd.sqlite3"),
    (".db", "application/vnd.sqlite3"),
];

const IMAGE_EXT: &[(&str, &str)] = &[
    (".avif", "image/avif"),
    (".bmp", "image/bmp"),
    (".heic", "image/heic"),
    (".heif", "image/heif"),
    (".gif", "image/gif"),
    (".ico", "image/x-icon"),
    (".jpeg", "image/jpeg"),
    (".jpg", "image/jpeg"),
    (".png", "image/png"),
    (".svg", "image/svg+xml"),
    (".tif", "image/tiff"),
    (".tiff", "image/tiff"),
    (".webp", "image/webp"),
];

const VIDEO_EXT: &[(&str, &str)] = &[
    ("avi", "video/x-msvideo"),
    ("m4v", "video/mp4"),
    ("mkv", "video/x-matroska"),
    ("mov", "video/quicktime"),
    ("mp4", "video/mp4"),
    ("ogv", "video/ogg"),
    ("webm", "video/webm"),
];

const AUDIO_EXT: &[(&str, &str)] = &[
    (".mp3", "audio/mpeg"),
    (".wav", "audio/wav"),
    (".ogg", "audio/ogg"),
    (".oga", "audio/ogg"),
    (".flac", "audio/flac"),
    (".aac", "audio/aac"),
    (".m4a", "audio/mp4"),
    (".opus", "audio/ogg"),
    (".aiff", "audio/aiff"),
    (".webm-audio", "audio/webm"),
    (".weba", "audio/webm"),
];

const BROWSER_EXT: &[(&str, &str)] = &[(".htm", "text/html"), (".html", "text/html"), (".pdf", "application/pdf")];
const FONT_EXT: &[(&str, &str)] = &[(".ttf", "font/ttf"), (".otf", "font/otf"), (".woff", "font/woff"), (".woff2", "font/woff2")];
const WORKSPACE_IMAGE_EXT: &[&str] = &[".avif", ".bmp", ".gif", ".ico", ".heic", ".heif", ".jpeg", ".jpg", ".png", ".svg", ".tif", ".tiff", ".webp"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedPreview {
    pub text: String,
    pub truncated: bool,
}

pub fn file_preview_kind(name: &str, mime_type: Option<&str>) -> &'static str {
    file_preview_kind_rich(name, mime_type, true)
}

pub fn file_preview_kind_rich(name: &str, mime_type: Option<&str>, rich_documents: bool) -> &'static str {
    let mime = mime_base(mime_type);
    let lowered = name.to_ascii_lowercase();
    let extension = js_extension(&lowered);
    let generic = mime.is_empty() || GENERIC_MIME.contains(&mime.as_str()) || mime == "text/plain";
    if let Some(office) = office_preview_kind(name, mime_type) {
        if rich_documents { return office; }
    }
    if let Some(binary) = binary_preview_kind(name, mime_type) { return binary; }
    if mime == "application/pdf" { return "pdf"; }
    if mime == "text/html" { return "html"; }
    if mime == "text/markdown" || mime == "text/x-markdown" { return "markdown"; }
    if rich_documents && mime == "text/vnd.mermaid" { return "mermaid"; }
    if rich_documents && mime.starts_with("font/") { return "font"; }
    if rich_documents && extension == ".otf" && mime == "application/vnd.oasis.opendocument.formula-template" {
        return "font";
    }
    if mime.starts_with("image/") { return "image"; }
    if mime.starts_with("video/") && !generic { return "video"; }
    if mime.starts_with("audio/") { return "audio"; }
    if generic {
        if extension == ".pdf" { return "pdf"; }
        if extension == ".htm" || extension == ".html" { return "html"; }
        if matches!(extension.as_str(), ".md" | ".markdown" | ".mdown" | ".mkd" | ".mdx") { return "markdown"; }
        if rich_documents && (extension == ".mmd" || extension == ".mermaid") { return "mermaid"; }
        if rich_documents && is_workspace_font_preview_path(&lowered) { return "font"; }
        if rich_documents && extension == ".rtf" { return "text"; }
        if let Some(media) = media_mime_type_from_extension(&extension) {
            if media.starts_with("image/") { return "image"; }
            if media.starts_with("video/") { return "video"; }
        }
        if audio_mime_type_from_extension(&extension).is_some() { return "audio"; }
        if is_text_extension(&extension) || is_special_text_basename(&lowered) { return "text"; }
    }
    if is_text_mime(&mime) { return "text"; }
    "unsupported"
}

pub fn binary_preview_kind(name: &str, mime_type: Option<&str>) -> Option<&'static str> {
    let mime = mime_base(mime_type);
    if matches!(mime.as_str(), "application/vnd.sqlite3" | "application/x-sqlite3" | "application/x-sqlite") {
        return Some("sqlite");
    }
    if matches!(
        mime.as_str(),
        "application/zip" | "application/x-zip-compressed" | "application/java-archive" | "application/x-java-archive"
            | "application/x-tar" | "application/gzip" | "application/x-gzip" | "application/x-compressed-tar"
    ) {
        return Some("archive");
    }
    if !mime.is_empty() && !GENERIC_MIME.contains(&mime.as_str()) && mime != "text/plain" { return None; }
    let extension = js_extension(name).to_ascii_lowercase();
    let inferred = BINARY_EXT.iter().find(|(ext, _)| *ext == extension).map(|(_, mime)| *mime)?;
    Some(if inferred == "application/vnd.sqlite3" { "sqlite" } else { "archive" })
}

pub fn office_preview_kind(name: &str, mime_type: Option<&str>) -> Option<&'static str> {
    let mime = mime_base(mime_type);
    if mime == "text/rtf" { return Some("rtf"); }
    let lowered = name.to_ascii_lowercase();
    for (kind, office_mime) in OFFICE {
        if mime == *office_mime { return Some(kind); }
        let generic = mime.is_empty() || GENERIC_MIME.contains(&mime.as_str()) || mime == "text/plain" || (*kind == "ipynb" && mime == "application/json");
        if generic && lowered.ends_with(&format!(".{kind}")) { return Some(kind); }
    }
    None
}

pub fn decode_file_preview_text(bytes: &[u8], truncated: bool) -> Result<DecodedPreview, &'static str> {
    let end = bytes.len().min(FILE_TEXT_PREVIEW_MAX_BYTES);
    let bounded = &bytes[..end];
    if bounded.contains(&0) {
        return Err("This file contains binary data and cannot be shown as text.");
    }
    let stream = truncated || bytes.len() > bounded.len();
    let text = decode_utf8_preview(bounded, stream).map_err(|_| "This file is not UTF-8 text. Open it in another app to view its contents.")?;
    Ok(DecodedPreview { text, truncated: stream })
}

pub fn is_workspace_font_preview_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".woff") || lower.ends_with(".woff2")
}

pub fn is_workspace_image_preview_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    WORKSPACE_IMAGE_EXT.iter().any(|extension| lower.ends_with(extension))
}

pub fn is_workspace_browser_preview_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    BROWSER_EXT.iter().any(|(extension, _)| lower.ends_with(extension))
}

pub fn is_workspace_audio_preview_path(path: &str) -> bool {
    let Some(index) = path.rfind('.') else { return false };
    audio_mime_type_from_extension(&path[index..]).is_some()
}

pub fn is_workspace_preview_entry_path(path: &str) -> bool {
    is_workspace_browser_preview_path(path)
        || is_workspace_image_preview_path(path)
        || is_workspace_font_preview_path(path)
        || office_preview_kind(path, None).is_some()
        || binary_preview_kind(path, None).is_some()
}

pub fn host_preview_mime_type_from_extension(extension: &str) -> Option<&'static str> {
    if !extension_token(extension, true) { return None; }
    if let Some(media) = media_mime_type_from_extension(extension) { return Some(media); }
    if let Some(audio) = audio_mime_type_from_extension(extension) { return Some(audio); }
    let lower = extension.to_ascii_lowercase();
    if let Some((_, mime)) = BROWSER_EXT.iter().find(|(ext, _)| *ext == lower) { return Some(mime); }
    if let Some((_, mime)) = FONT_EXT.iter().find(|(ext, _)| *ext == lower) { return Some(mime); }
    if let Some((_, mime)) = BINARY_EXT.iter().find(|(ext, _)| *ext == lower) { return Some(mime); }
    let bare = lower.trim_start_matches('.');
    OFFICE.iter().find(|(kind, _)| *kind == bare).map(|(_, mime)| *mime)
}

pub fn media_kind_from_path(path: &str) -> Option<&'static str> {
    let mime = media_mime_type(path)?;
    Some(if mime.starts_with("audio/") { "audio" } else if mime.starts_with("video/") { "video" } else { "image" })
}

pub fn media_mime_type_from_extension(extension: &str) -> Option<&'static str> {
    if !extension_token(extension, false) { return None; }
    let lower = extension.to_ascii_lowercase();
    if let Some((_, mime)) = IMAGE_EXT.iter().find(|(ext, _)| *ext == lower) { return Some(mime); }
    video_mime_type(&format!("media{lower}"), "")
}

pub fn audio_mime_type_from_extension(extension: &str) -> Option<&'static str> {
    if !extension_token(extension, true) { return None; }
    let lower = extension.to_ascii_lowercase();
    AUDIO_EXT.iter().find(|(ext, _)| *ext == lower).map(|(_, mime)| *mime)
}

pub fn media_mime_type(path: &str) -> Option<String> {
    let trimmed = path.trim();
    let source = if trimmed.starts_with('<') && trimmed.ends_with('>') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    if let Some(data) = data_mime(source) { return Some(data); }
    let mut source_path = source.split(['?', '#']).next().unwrap_or(source).to_owned();
    if is_url_source(source) {
        source_path = url_pathname(source)?;
    }
    if let Ok(decoded) = percent_decode(&source_path) { source_path = decoded; }
    let basename = source_path.rsplit(['\\', '/']).next().unwrap_or(&source_path);
    let extension = match basename.rfind('.') {
        Some(index) => &basename[index..],
        None => return None,
    };
    media_mime_type_from_extension(extension).or_else(|| audio_mime_type_from_extension(extension)).map(str::to_owned)
}

fn video_mime_type(name: &str, mime_type: &str) -> Option<&'static str> {
    let mime = mime_base(Some(mime_type));
    if mime.starts_with("video/") && !GENERIC_MIME.contains(&mime.as_str()) { return None; }
    // O mapa de vídeo devolve o mime concreto só pela extensão quando o tipo é genérico ou vazio.
    // Um `video/*` que não está na lista genérica já foi recusado acima quando o chamador pede o mapa.
    if !mime.is_empty() && !GENERIC_MIME.contains(&mime.as_str()) { return None; }
    let dot = name.rfind('.')?;
    let ext = name[dot + 1..].to_ascii_lowercase();
    VIDEO_EXT.iter().find(|(key, _)| *key == ext).map(|(_, mime)| *mime)
}

fn data_mime(source: &str) -> Option<String> {
    let rest = source.strip_prefix("data:").or_else(|| source.strip_prefix("DATA:"))?;
    let lower = rest.to_ascii_lowercase();
    let kind = lower.split([':', ';', ',']).next().unwrap_or("");
    if !(kind.starts_with("image/") || kind.starts_with("video/") || kind.starts_with("audio/")) { return None; }
    let token_end = rest.find([';', ','])?;
    Some(rest[..token_end].to_ascii_lowercase())
}

fn is_url_source(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    lower.starts_with("https:") || lower.starts_with("http:") || lower.starts_with("file:") || source.starts_with("//")
}

fn url_pathname(source: &str) -> Option<String> {
    let lower = source.to_ascii_lowercase();
    let after_scheme = if lower.starts_with("https://") {
        &source[8..]
    } else if lower.starts_with("http://") {
        &source[7..]
    } else if lower.starts_with("file://") {
        &source[7..]
    } else if source.starts_with("//") {
        &source[2..]
    } else {
        return None;
    };
    let before_query = after_scheme.split(['?', '#']).next().unwrap_or(after_scheme);
    if before_query.is_empty() { return None; }
    Some(match before_query.find('/') {
        Some(index) => before_query[index..].to_owned(),
        None => "/".to_owned(),
    })
}

fn mime_base(mime_type: Option<&str>) -> String {
    mime_type.unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase()
}

/// `name.slice(name.lastIndexOf("."))` — sem ponto, o JS devolve o último caractere.
fn js_extension(name: &str) -> String {
    match name.rfind('.') {
        Some(index) => name[index..].to_owned(),
        None if name.is_empty() => String::new(),
        None => name.chars().last().map(|ch| ch.to_string()).unwrap_or_default(),
    }
}

fn is_text_extension(extension: &str) -> bool {
    let Some(bare) = extension.strip_prefix('.') else { return false };
    TEXT_EXTENSIONS.contains(&bare)
}

fn is_special_text_basename(lowered_name: &str) -> bool {
    let base = lowered_name.rsplit(['\\', '/']).next().unwrap_or(lowered_name);
    SPECIAL_BASENAMES.iter().any(|name| base == *name || base.starts_with(&format!("{name}.")))
}

fn is_text_mime(mime: &str) -> bool {
    if mime.starts_with("text/") { return true; }
    let Some(rest) = mime.strip_prefix("application/") else { return false };
    matches!(rest, "json" | "xml" | "javascript" | "x-javascript" | "yaml" | "x-yaml" | "toml" | "sql")
        || rest.ends_with("+json")
        || rest.ends_with("+xml")
}

fn extension_token(extension: &str, hyphen: bool) -> bool {
    let Some(bare) = extension.strip_prefix('.') else { return false };
    if bare.is_empty() { return false; }
    bare.chars().all(|ch| ch.is_ascii_alphanumeric() || (hyphen && ch == '-'))
}

fn decode_utf8_preview(bytes: &[u8], stream: bool) -> Result<String, ()> {
    let input = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(input) {
        Ok(text) => Ok(text.to_owned()),
        Err(error) if stream && error.error_len().is_none() => {
            std::str::from_utf8(&input[..error.valid_up_to()]).map(|text| text.to_owned()).map_err(|_| ())
        }
        Err(_) => Err(()),
    }
}

fn percent_decode(input: &str) -> Result<String, ()> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() { return Err(()); }
            let high = hex_digit(bytes[index + 1]).ok_or(())?;
            let low = hex_digit(bytes[index + 2]).ok_or(())?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|_| ())
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
