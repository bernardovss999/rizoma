// Oito imagens de 10 MiB cabem junto com um vídeo; mais um byte de imagem passa de 80 MiB. A causa do feedback não entra na mensagem.
use crate::contratos::provedor::{decode_provider_send_turn, ProviderUploadFeedbackError};
use serde_json::json;

fn image(kind: &str, bytes: u64) -> serde_json::Value {
    json!({"type": kind, "id": "image", "name": "image.png", "mimeType": "image/png", "sizeBytes": bytes})
}

#[test]
fn imagens_passam_de_80_mib() {
    let video = json!({"type": "file", "id": "video", "name": "video.mp4", "mimeType": "video/mp4", "sizeBytes": 50 * 1024 * 1024});
    for kind in ["image", "file"] {
        let mut attachments = vec![image(kind, 10 * 1024 * 1024); 8];
        attachments.push(video.clone());
        let ok = decode_provider_send_turn(&json!({"threadId": "thread-1", "attachments": attachments})).unwrap();
        assert_eq!(ok.attachments.len(), 9);
        let mut over = vec![image(kind, 10 * 1024 * 1024); 8];
        over.push(image(kind, 1));
        let err = decode_provider_send_turn(&json!({"threadId": "thread-1", "attachments": over})).unwrap_err();
        assert!(err.contains("80 MiB"), "{err}");
    }
    let feedback = ProviderUploadFeedbackError::new("thread-1", "provider request secret");
    assert_eq!(feedback.message(), "Failed to upload feedback for thread thread-1.");
    assert!(!feedback.message().contains("provider request secret"));
    assert_eq!(feedback.cause(), "provider request secret");
}
