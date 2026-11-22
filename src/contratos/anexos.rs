use serde::{Deserialize, Deserializer, Serialize, de::Error as _};

pub const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// Anexo compatível com `ChatAttachment`; tipos futuros são aceitos sem relaxar imagem/arquivo.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChatAttachment {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub name: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(rename = "sizeBytes")]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatAttachmentWire {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    name: String,
    mime_type: String,
    size_bytes: u64,
    #[serde(default)]
    source: Option<serde_json::Value>,
}

impl<'de> Deserialize<'de> for ChatAttachment {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let mut wire = ChatAttachmentWire::deserialize(deserializer)?;
        wire.kind = wire.kind.trim().to_owned();
        wire.id = wire.id.trim().to_owned();
        wire.name = wire.name.trim().to_owned();
        wire.mime_type = wire.mime_type.trim().to_owned();
        if !valid_attachment_id(&wire.id) {
            return Err(D::Error::custom("id de anexo inválido"));
        }
        if wire.name.is_empty() || wire.name.chars().count() > 255 {
            return Err(D::Error::custom("nome de anexo inválido"));
        }
        if wire.mime_type.is_empty() || wire.mime_type.chars().count() > 100 {
            return Err(D::Error::custom("MIME de anexo inválido"));
        }
        match wire.kind.as_str() {
            "image" => {
                if !wire.mime_type.to_ascii_lowercase().starts_with("image/") {
                    return Err(D::Error::custom("MIME de imagem inválido"));
                }
                if wire.size_bytes > MAX_IMAGE_BYTES {
                    return Err(D::Error::custom("imagem excede 10 MiB"));
                }
            }
            "file" => {
                if wire.size_bytes == 0 || wire.size_bytes > MAX_FILE_BYTES {
                    return Err(D::Error::custom("tamanho de arquivo inválido"));
                }
            }
            _ => {
                if wire.kind.is_empty()
                    || wire.kind.chars().count() > 50
                    || wire.kind == "image"
                    || wire.kind == "file"
                {
                    return Err(D::Error::custom("tipo de anexo inválido"));
                }
            }
        }
        Ok(Self {
            kind: wire.kind,
            id: wire.id,
            name: wire.name,
            mime_type: wire.mime_type,
            size_bytes: wire.size_bytes,
            source: wire.source,
        })
    }
}

fn valid_attachment_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

pub fn is_supported_image_mime_type(mime_type: &str) -> bool {
    matches!(
        mime_type.to_ascii_lowercase().as_str(),
        "image/gif" | "image/jpeg" | "image/png" | "image/webp"
    )
}

pub const MAX_ATTACHMENTS: usize = 100;
pub const MAX_TOTAL_IMAGE_BYTES: u64 = 80 * 1024 * 1024;

/// Teto do `getProviderAttachmentLimitError`: vídeo não entra na soma; arquivo com MIME de imagem entra.
pub fn provider_attachment_limit_error(attachments: &[ChatAttachment]) -> Option<&'static str> {
    if attachments.len() > MAX_ATTACHMENTS {
        return Some(
            "You can attach up to 100 files per message or question response.",
        );
    }
    let image_bytes = attachments.iter().fold(0u64, |total, attachment| {
        let counts = attachment.kind == "image"
            || is_supported_image_mime_type(&attachment.mime_type);
        total.saturating_add(if counts { attachment.size_bytes } else { 0 })
    });
    if image_bytes > MAX_TOTAL_IMAGE_BYTES {
        return Some(
            "Images can total up to 80 MiB per message or question response. Use smaller images or send fewer at once.",
        );
    }
    None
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
