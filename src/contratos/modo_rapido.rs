//! Modo rápido do Claude (T3 `model-manifest.json`, opção booleana `fastMode`; #33588 pôs o Fable 5.2 na lista).
//!
//! O T3 oferece o interruptor "Fast Mode" no seletor de modelo dos perfis Opus 4.5 a 5.5 e Fable 5.2 (o Fable 5 e o
//! 5.1, o Sonnet e o Haiku não têm). Ligado, o adaptador passa `fastMode: true` nas configurações do Claude Code; o
//! Rizoma faz o mesmo com `--settings {"fastMode":true}` no CLI de cada turno.

/// O id do modelo como o manifesto do T3 compara: minúsculo, sem `claude-`, sem `[1m]`, com `.` virando `-` e sem o
/// sufixo de data (`-20251117`).
fn perfil(modelo: &str) -> String {
    let m = modelo.trim().to_ascii_lowercase();
    let m = m.split('[').next().unwrap_or_default().trim();
    let m = m.strip_prefix("claude-").unwrap_or(m).replace('.', "-");
    match m.rsplit_once('-') {
        Some((resto, data)) if data.len() == 8 && data.bytes().all(|b| b.is_ascii_digit()) => resto.to_owned(),
        _ => m,
    }
}

/// O modelo do Claude oferece o Modo rápido (perfis com `fastMode` no manifesto do T3). Os apelidos `opus` e `fable`
/// apontam para o Opus 5.5 e o Fable 5.2, que oferecem.
pub fn claude_oferece(modelo: &str) -> bool {
    matches!(
        perfil(modelo).as_str(),
        "opus" | "opus-5-5" | "opus-5" | "opus-5-0" | "opus-4-8" | "opus-4-7" | "opus-4-6" | "opus-4-5" | "fable" | "fable-5-2"
    )
}

/// O argumento do CLI do Claude para o Modo rápido (o `fastMode` das configurações do Claude Code).
pub const CLAUDE_ARGUMENTO: &str = r#"{"fastMode":true}"#;

/// O Modo rápido vale para este turno: ligado pela pessoa e oferecido pelo modelo (vazio = o padrão do CLI, que pode
/// não oferecer; então só vale com o modelo escolhido ou o padrão conhecido).
pub fn vale(ligado: bool, modelo: &str) -> bool {
    ligado && !modelo.trim().is_empty() && claude_oferece(modelo)
}
