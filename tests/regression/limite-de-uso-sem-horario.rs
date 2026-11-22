//! O limite de uso no passo não dizia o horário ("Tente após HH:MM").
use super::*;

#[test]
fn limite_de_uso_diz_o_horario() {
    let texto = texto_limite("You've hit your usage limit. Try again after 14:30.").unwrap();
    assert_eq!(texto, "Limite de uso atingido. Tente após 14:30");
    let unix = texto_limite("usage limit reached resets_at=1788321910").unwrap();
    assert!(unix.starts_with("Limite de uso atingido. Tente após "));
    assert!(unix.contains(':'));
    assert!(texto_limite("Agent not found").is_none());
    assert_eq!(hhmm_utc(3_600 + 120), "01:02");
}
