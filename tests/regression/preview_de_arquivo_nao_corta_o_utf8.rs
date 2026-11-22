// Classificação pelo nome literal; um caractere UTF-8 cortado no teto não vira U+FFFD.
use crate::contratos::preview_arquivo::{
    decode_file_preview_text, file_preview_kind, host_preview_mime_type_from_extension, is_workspace_font_preview_path,
    is_workspace_image_preview_path, is_workspace_preview_entry_path, media_kind_from_path, office_preview_kind,
    FILE_TEXT_PREVIEW_MAX_BYTES,
};

#[test]
fn preview_reconhece_binario_fonte_e_midia() {
    let genericos = ["", "application/octet-stream", "binary/octet-stream", "application/unknown", " APPLICATION/UNKNOWN ; charset=utf-8", "text/plain"];
    let binarios = [
        ("zip", "archive", "application/zip"),
        ("jar", "archive", "application/java-archive"),
        ("tar", "archive", "application/x-tar"),
        ("gz", "archive", "application/gzip"),
        ("tgz", "archive", "application/gzip"),
        ("sqlite", "sqlite", "application/vnd.sqlite3"),
        ("sqlite3", "sqlite", "application/vnd.sqlite3"),
        ("db", "sqlite", "application/vnd.sqlite3"),
    ];
    for (extension, kind, mime) in binarios {
        let name = format!("files#draft/sample.{}", extension.to_ascii_uppercase());
        for generic in genericos {
            assert_eq!(file_preview_kind(&name, Some(generic)), kind, "{name} {generic}");
        }
        assert_eq!(file_preview_kind("download", Some(mime)), kind);
        assert!(is_workspace_preview_entry_path(&name));
        assert!(!is_workspace_preview_entry_path(&format!("{name}?download=1")));
        assert_eq!(host_preview_mime_type_from_extension(&format!(".{extension}")), Some(mime));
    }
    assert_eq!(file_preview_kind("clamp.ts", Some("video/mp2t")), "text");
    assert_eq!(file_preview_kind("archive.tar.gz", None), "archive");
    assert_eq!(file_preview_kind("download", Some("application/x-gzip")), "archive");
    assert_eq!(file_preview_kind("download", Some("application/x-sqlite3")), "sqlite");
    assert_eq!(file_preview_kind("misleading.zip", Some("application/pdf")), "pdf");

    for extension in ["ttf", "otf", "woff", "woff2"] {
        let sample = format!("sample.{extension}");
        assert_eq!(file_preview_kind(&sample, Some("application/octet-stream")), "font");
        assert_eq!(file_preview_kind("download", Some(&format!("font/{extension}"))), "font");
        assert!(is_workspace_font_preview_path(&format!("/tmp/sample.{}", extension.to_ascii_uppercase())));
        assert!(is_workspace_preview_entry_path(&sample));
        let esperado = format!("font/{extension}");
        assert_eq!(host_preview_mime_type_from_extension(&format!(".{extension}")), Some(esperado.as_str()));
        assert!(!is_workspace_font_preview_path(&format!("{sample}?download=1")));
        assert_eq!(file_preview_kind(&sample, Some("application/zip")), "archive");
    }
}

#[test]
fn preview_de_office_imagem_e_texto_segue_o_nome() {
    let offices = [
        ("quarterly-report.DOCX", "docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        ("finance#q4/operating-plan.xlsx", "xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        ("slides?review/quarterly-review.pptx", "pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        ("notes.odt", "odt", "application/vnd.oasis.opendocument.text"),
        ("budget.ods", "ods", "application/vnd.oasis.opendocument.spreadsheet"),
        ("deck.odp", "odp", "application/vnd.oasis.opendocument.presentation"),
        ("notes.rtf", "rtf", "application/rtf"),
        ("guide.epub", "epub", "application/epub+zip"),
        ("analysis.ipynb", "ipynb", "application/x-ipynb+json"),
    ];
    let genericos = ["", "application/octet-stream", "binary/octet-stream", "application/unknown", " APPLICATION/UNKNOWN ; charset=utf-8", "text/plain"];
    for (name, kind, mime) in offices {
        assert_eq!(office_preview_kind(name, None), Some(kind));
        for generic in genericos {
            assert_eq!(file_preview_kind(name, Some(generic)), kind, "{name}");
        }
        assert!(is_workspace_preview_entry_path(name));
        assert_eq!(host_preview_mime_type_from_extension(&format!(".{kind}")), Some(mime));
        assert_eq!(file_preview_kind("download", Some(mime)), kind);
        assert_eq!(file_preview_kind(name, Some("application/zip")), "archive");
    }
    for path in [
        "image.png.ts", "image.png#notes.txt", "image%2Epng", "report.docx#notes.txt", "report.xlsx?download=1",
        "slides%2Epptx", "report.docm", "guide.epub?download=1", "analysis.ipynb#notes.txt", "report.odt.ts", "slides.ppt",
    ] {
        assert!(!is_workspace_preview_entry_path(path), "{path}");
    }
    for path in ["picture.bmp", "photo.heic", "photo.heif", "scan.tif", "scan.TIFF"] {
        assert!(is_workspace_image_preview_path(path));
        assert!(is_workspace_preview_entry_path(path));
    }
    assert_eq!(host_preview_mime_type_from_extension(".m4a"), Some("audio/mp4"));
    assert_eq!(host_preview_mime_type_from_extension(".weba"), Some("audio/webm"));
    assert_eq!(host_preview_mime_type_from_extension(".mp4"), Some("video/mp4"));
    assert_eq!(host_preview_mime_type_from_extension(".txt"), None);
    assert_eq!(host_preview_mime_type_from_extension(".constructor"), None);
    assert_eq!(host_preview_mime_type_from_extension(".toString"), None);
    assert_eq!(host_preview_mime_type_from_extension(".__proto__"), None);
    assert_eq!(host_preview_mime_type_from_extension(".webm-audio"), Some("audio/webm"));

    let midias = [
        ("https://cdn.example/clip.webm?download=1#t=2", Some("video")),
        ("https://example.com/download?name=recording.mp4", None),
        ("images%2Fresult%2Epng", Some("image")),
        ("images/result.png%23secret.txt", None),
        ("/tmp/tone.MP3", Some("audio")),
        ("./tone.wav", Some("audio")),
        ("tone.ogg", Some("audio")),
        ("tone.m4a", Some("audio")),
        ("tone.flac", Some("audio")),
        ("tone.aac", Some("audio")),
        ("tone.opus", Some("audio")),
        ("tone.webm-audio", Some("audio")),
        ("tone.webm", Some("video")),
        ("https://example.com/tone%2Emp3?download=1", Some("audio")),
        ("data.csv", None),
        ("report.pdf", None),
        ("report.docx", None),
        ("archive.zip", None),
    ];
    for (source, kind) in midias {
        assert_eq!(media_kind_from_path(source), kind, "{source}");
    }

    let classes = [
        ("example.json", "application/octet-stream", "text"),
        ("report.pdf", "application/pdf", "pdf"),
        ("page.HTML", "", "html"),
        ("diagram.mmd", "", "mermaid"),
        ("diagram.MERMAID", "text/plain", "mermaid"),
        ("download", "text/vnd.mermaid", "mermaid"),
        ("source-code.otf", "application/vnd.oasis.opendocument.formula-template", "font"),
        ("download", "text/rtf", "rtf"),
        ("analysis.IPYNB", "application/json", "ipynb"),
        ("clip.weba", "", "audio"),
        ("image.bmp", "application/octet-stream", "image"),
        ("photo.heic", "application/octet-stream", "image"),
        ("scan.tiff", "application/octet-stream", "image"),
        ("recording.mp3", "", "audio"),
        ("recording.webm-audio", "", "audio"),
        ("recording.webm", "audio/webm", "audio"),
        ("payload", "application/problem+json", "text"),
        ("archive.zip", "application/zip", "archive"),
        ("misleading.json", "application/pdf", "pdf"),
        ("misleading.pdf", "application/zip", "archive"),
    ];
    for (name, mime, expected) in classes {
        let mime = if mime.is_empty() { None } else { Some(mime) };
        assert_eq!(file_preview_kind(name, mime), expected, "{name}");
    }
    assert!(decode_file_preview_text(&[65, 0, 66], false).unwrap_err().contains("binary"));
    assert!(decode_file_preview_text(&[255], false).unwrap_err().contains("UTF-8"));
    for extension in ["doc", "xls", "ppt", "7z", "rar"] {
        assert_eq!(file_preview_kind(&format!("sample.{extension}"), None), "unsupported");
    }

    let mut bytes = vec![b'a'; FILE_TEXT_PREVIEW_MAX_BYTES + 1];
    bytes[FILE_TEXT_PREVIEW_MAX_BYTES - 1] = 0xe2;
    bytes[FILE_TEXT_PREVIEW_MAX_BYTES] = 0x82;
    let preview = decode_file_preview_text(&bytes, false).unwrap();
    assert!(preview.truncated);
    assert!(!preview.text.contains('\u{FFFD}'));
    assert_eq!(preview.text.chars().count(), FILE_TEXT_PREVIEW_MAX_BYTES - 1);
}
