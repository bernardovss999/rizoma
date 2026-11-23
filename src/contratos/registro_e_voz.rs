//! Registro de trabalho e voz do cliente do T3:
//! - `packages/client-runtime/src/work-log/scrollAnchor.ts` (linha âncora da rolagem por busca binária);
//! - `packages/client-runtime/src/voice-input/transcription.ts` (códigos de erro da transcrição e cancelamento).

#[derive(Debug, Clone, PartialEq)]
pub struct AncoraRolagem {
    pub linha: String,
    pub deslocamento_na_linha: f64,
    pub rolagem: f64,
}

/// Guarda a linha no deslocamento atual; a faixa visível em cache do virtualizador pode atrasar.
pub fn resolve_work_group_scroll_anchor(ids: &[&str], rolagem: f64, topo: impl Fn(usize) -> Option<f64>) -> Option<AncoraRolagem> {
    if ids.is_empty() || !rolagem.is_finite() {
        return None;
    }
    let r = rolagem.max(0.0);
    let (mut baixo, mut alto) = (0i64, ids.len() as i64 - 1);
    let mut indice = 0usize;
    let mut topo_linha = topo(0).filter(|t| t.is_finite())?;
    while baixo <= alto {
        let meio = ((baixo + alto) / 2) as usize;
        let t = topo(meio).filter(|t| t.is_finite())?;
        if t <= r {
            indice = meio;
            topo_linha = t;
            baixo = meio as i64 + 1;
        } else {
            alto = meio as i64 - 1;
        }
    }
    Some(AncoraRolagem { linha: ids[indice].to_string(), deslocamento_na_linha: (r - topo_linha).max(0.0), rolagem: r })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodigoErroTranscricao {
    Unavailable,
    UnsupportedLocale,
    PreparationFailed,
    TranscriptionFailed,
    Cancelled,
}

impl CodigoErroTranscricao {
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::UnsupportedLocale => "unsupported-locale",
            Self::PreparationFailed => "preparation-failed",
            Self::TranscriptionFailed => "transcription-failed",
            Self::Cancelled => "cancelled",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Unavailable, Self::UnsupportedLocale, Self::PreparationFailed, Self::TranscriptionFailed, Self::Cancelled]
            .into_iter()
            .find(|c| c.codigo() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErroTranscricao {
    pub codigo: CodigoErroTranscricao,
    pub mensagem: String,
}

/// O cancelamento é cooperativo: quem transcreve confere o sinal e para com este erro.
pub fn throw_if_voice_transcription_aborted(cancelado: bool) -> Result<(), ErroTranscricao> {
    if cancelado {
        Err(ErroTranscricao { codigo: CodigoErroTranscricao::Cancelled, mensagem: "A transcrição de voz foi cancelada.".into() })
    } else {
        Ok(())
    }
}
