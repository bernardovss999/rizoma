// Tipos de mídia: SVG fica como arquivo, imagem do provedor só pelos tipos aceitos, vídeo pelo nome com tipo genérico, .ts rotulado como MPEG não é vídeo (image.test.ts, video.test.ts).
use crate::contratos::midia_tipos::*;

#[test]
fn svg_e_reconhecido_sem_virar_imagem_do_provedor() {
    for mime in ["image/svg+xml", "IMAGE/SVG+XML; charset=utf-8", "", "application/octet-stream"] {
        assert!(is_svg_attachment("diagram.SVG", mime), "{mime}");
        assert_eq!(image_mime_type("diagram.SVG", mime), None, "{mime}");
    }
    assert!(!is_svg_attachment("diagram.svg", "application/pdf"));
    assert!(!is_svg_attachment("photo.png", "image/png"));
    assert_eq!(image_mime_type("photo.PNG", ""), Some("image/png".into()));
    assert_eq!(image_mime_type("photo.png", "image/heic"), None);
    assert_eq!(image_mime_type("photo.png", "text/plain"), None);
    assert_eq!(image_mime_type("x", "IMAGE/JPEG; q=1"), Some("image/jpeg".into()));
}

#[test]
fn video_pelo_nome_tipo_explicito_manda_e_ts_nao_e_video() {
    assert_eq!(video_mime_type("Recording.MOV", "application/octet-stream"), Some("video/quicktime".into()));
    assert_eq!(video_mime_type("recording.mp4", " VIDEO/WebM; codecs=vp9 "), Some("video/webm".into()));
    assert_eq!(video_mime_type("clamp.ts", "video/mp2t"), None);
    assert_eq!(video_mime_type("clamp.ts", "video/vnd.dlna.mpeg-tts"), None);
    assert_eq!(VIDEO_FILE_EXTENSIONS[0], "avi");
}

#[test]
fn icone_pelo_tipo() {
    assert_eq!(file_icon_path_for_mime_type("anexo", Some("application/pdf")), "file.pdf");
    assert_eq!(file_icon_path_for_mime_type("src/a.rs", Some("text/x-rust")), "src/a.rs");
    assert_eq!(file_icon_path_for_mime_type("a.bin", None), "a.bin");
}
