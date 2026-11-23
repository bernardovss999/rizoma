//! "Ditar e enviar" depois de trocar de conversa. Origem: apps/web/src/components/chat/useComposerSend.ts e
//! speech/voiceInputSession.ts (T3 #40553): a transcrição que chega depois da troca é enviada na conversa onde o
//! ditado começou, não na que está aberta agora.

/// Chave do contexto do egui onde fica a conversa de origem do "ditar e enviar".
pub const CHAVE_ORIGEM: &str = "paridade-b-ditado-origem";

/// Para onde o envio tem de ir, se não for a conversa aberta: `Some(origem)` quando a origem é outra e ainda existe
/// (`None` dentro é a conversa nova, ainda sem id).
pub fn desviar_envio(origem: Option<Option<String>>, atual: Option<&str>, existe: impl Fn(&str) -> bool) -> Option<Option<String>> {
    let origem = origem?;
    if origem.as_deref() == atual {
        return None;
    }
    match &origem {
        Some(id) if !existe(id) => None,
        _ => Some(origem),
    }
}
