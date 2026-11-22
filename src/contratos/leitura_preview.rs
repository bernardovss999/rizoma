//! Leitura limitada do preview (`packages/client-runtime/src/filePreview.ts`).
//! Mesmo que o host ignore o intervalo HTTP, só entra o prefixo combinado.

use super::preview_arquivo::{decode_file_preview_text, DecodedPreview, FILE_TEXT_PREVIEW_MAX_BYTES};

pub const PREVIEW_LOAD_ERROR: &str = "The file could not be loaded. Reconnect and try again.";
pub const PREVIEW_CANCELLED: &str = "Preview cancelled.";
pub const PREVIEW_STREAM_UNAVAILABLE: &str = "Streaming file previews are unavailable in this runtime.";

pub enum PreviewBody<'a> {
    Missing,
    /// Leitura que não produz bytes até o cancelamento.
    Pending,
    Chunks(&'a [&'a [u8]]),
    /// `pull` que nunca sinaliza fim, como o teste do fluxo sem limite.
    Repeat { byte: u8, len: usize },
}

pub struct PreviewRead {
    pub cancelled: bool,
    pub outcome: Result<DecodedPreview, String>,
}

pub fn read_file_preview_response(ok: bool, body: PreviewBody<'_>, abort_while_pending: bool) -> PreviewRead {
    if !ok {
        let cancelled = !matches!(body, PreviewBody::Missing);
        return PreviewRead { cancelled, outcome: Err(PREVIEW_LOAD_ERROR.into()) };
    }
    if matches!(body, PreviewBody::Missing) {
        return PreviewRead { cancelled: false, outcome: Err(PREVIEW_STREAM_UNAVAILABLE.into()) };
    }
    if matches!(body, PreviewBody::Pending) || abort_while_pending {
        return PreviewRead { cancelled: true, outcome: Err(PREVIEW_CANCELLED.into()) };
    }
    let limit = FILE_TEXT_PREVIEW_MAX_BYTES + 1;
    let mut bytes = Vec::new();
    match body {
        PreviewBody::Chunks(chunks) => {
            for chunk in chunks {
                if bytes.len() >= limit { break; }
                let room = limit - bytes.len();
                let take = chunk.len().min(room);
                bytes.extend_from_slice(&chunk[..take]);
            }
        }
        PreviewBody::Repeat { byte, len } => {
            if len == 0 {
                return PreviewRead { cancelled: true, outcome: Err(PREVIEW_CANCELLED.into()) };
            }
            while bytes.len() < limit {
                let room = limit - bytes.len();
                let take = len.min(room);
                bytes.resize(bytes.len() + take, byte);
            }
        }
        PreviewBody::Missing | PreviewBody::Pending => unreachable!(),
    }
    let outcome = decode_file_preview_text(&bytes, false).map_err(str::to_owned);
    PreviewRead { cancelled: true, outcome }
}
