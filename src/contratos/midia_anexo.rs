//! Mídia e anexos do cliente do T3:
//! - `packages/client-runtime/src/imageAttachmentSize.ts` (lado máximo de 2000 px para imagem anexada);
//! - `packages/client-runtime/src/mediaActions.ts` (caminho para a área de transferência e ações de mídia);
//! - `packages/client-runtime/src/assemblyHighlighting.ts` (extensões de assembly mapeadas para `asm`).

use super::caminhos::is_windows_absolute_path;

/// A Anthropic recusa imagem com lado acima de 2000 px quando o pedido tem mais de 20 imagens.
pub const IMAGE_ATTACHMENT_MAX_EDGE: u32 = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MimeReduzivel {
    Png,
    Jpeg,
}

impl MimeReduzivel {
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

pub fn downscalable_image_mime_type(mime: &str) -> Option<MimeReduzivel> {
    match mime.to_ascii_lowercase().as_str() {
        "image/png" => Some(MimeReduzivel::Png),
        "image/jpeg" | "image/jpg" => Some(MimeReduzivel::Jpeg),
        _ => None,
    }
}

/// Novo tamanho com o lado maior em 2000 px, ou `None` quando a imagem já cabe.
pub fn fit_image_attachment_size(largura: u32, altura: u32) -> Option<(u32, u32)> {
    let maior = largura.max(altura);
    if maior <= IMAGE_ATTACHMENT_MAX_EDGE {
        return None;
    }
    let escala = IMAGE_ATTACHMENT_MAX_EDGE as f64 / maior as f64;
    // Math.round do JS arredonda .5 para cima.
    let ajusta = |v: u32| ((v as f64 * escala + 0.5).floor() as u32).clamp(1, IMAGE_ATTACHMENT_MAX_EDGE);
    Some((ajusta(largura), ajusta(altura)))
}

/// O host do arquivo pode usar outro estilo de caminho que o cliente.
pub fn format_file_path_for_clipboard(caminho: &str, caminho_host: Option<&str>) -> String {
    if is_windows_absolute_path(caminho_host.unwrap_or(caminho)) {
        caminho.replace('/', "\\")
    } else {
        caminho.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaActionId {
    CopyFullPath,
    CopyRelativePath,
    CopyUrl,
    OpenFile,
    Save,
    SaveImage,
    CopyImage,
}

impl MediaActionId {
    pub fn id(self) -> &'static str {
        match self {
            Self::CopyFullPath => "copy-full-path",
            Self::CopyRelativePath => "copy-relative-path",
            Self::CopyUrl => "copy-url",
            Self::OpenFile => "open-file",
            Self::Save => "save",
            Self::SaveImage => "save-image",
            Self::CopyImage => "copy-image",
        }
    }
}

/// O `.s` padrão do realce é RISC-V, que o backend não suporta; estas extensões viram `asm`.
pub const EXTENSOES_ASSEMBLY: &[&str] = &["asm", "ASM", "s", "S", "nasm", "NASM"];

pub fn linguagem_de_assembly(extensao: &str) -> Option<&'static str> {
    EXTENSOES_ASSEMBLY.contains(&extensao).then_some("asm")
}
