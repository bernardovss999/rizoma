use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

pub fn is_supported_image_mime_type(mime_type: &str) -> bool {
    matches!(
        mime_type.to_ascii_lowercase().as_str(),
        "image/gif" | "image/jpeg" | "image/png" | "image/webp"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_tipo_de_anexo_futuro_com_campos_conhecidos() {
        let attachment: ChatAttachment = serde_json::from_value(serde_json::json!({
            "type":"somethingnew",
            "id":"thread-1-00000000-0000-4000-8000-000000000003-glb",
            "name":"scene.glb",
            "mimeType":"model/gltf-binary",
            "sizeBytes":12
        })).unwrap();
        assert_eq!(attachment.kind, "somethingnew");
    }

    #[test]
    fn rejeita_anexo_conhecido_malformado_como_o_schema_do_t3() {
        let base = serde_json::json!({
            "id":"thread-1-00000000-0000-4000-8000-000000000003-pdf",
            "name":"report.pdf",
            "mimeType":"application/pdf"
        });
        let mut oversized = base.clone();
        oversized["type"] = "file".into();
        oversized["sizeBytes"] = (MAX_FILE_BYTES + 1).into();
        assert!(serde_json::from_value::<ChatAttachment>(oversized).is_err());

        let mut bad_image = base;
        bad_image["type"] = "image".into();
        bad_image["sizeBytes"] = 12.into();
        assert!(serde_json::from_value::<ChatAttachment>(bad_image).is_err());
    }

    #[test]
    fn valida_limites_de_imagem_e_mimes_de_envio() {
        let mut image = serde_json::json!({
            "type":"image", "id":"img_1", "name":"capture.png",
            "mimeType":"image/png", "sizeBytes":12
        });
        assert!(serde_json::from_value::<ChatAttachment>(image.clone()).is_ok());
        image["sizeBytes"] = (MAX_IMAGE_BYTES + 1).into();
        assert!(serde_json::from_value::<ChatAttachment>(image).is_err());
        assert!(is_supported_image_mime_type("IMAGE/WEBP"));
        assert!(!is_supported_image_mime_type("image/svg+xml"));
    }
}
