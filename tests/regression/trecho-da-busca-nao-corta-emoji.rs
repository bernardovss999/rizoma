//! O trecho da busca terminava no meio de uma bandeira ou de um emoji composto (T3 #47027), e aparecia como outro caractere.
use super::trecho;

#[test]
fn trecho_nao_termina_no_meio_de_bandeira() {
    // 24 caracteres depois do achado: a janela acabaria entre as duas metades de 🇧🇷.
    let texto = format!("needle{}🇧🇷 fim", "a".repeat(23));
    assert_eq!(trecho(&texto, "needle").unwrap(), format!("needle{}…", "a".repeat(23)));
}

#[test]
fn trecho_nao_termina_no_meio_de_emoji_composto() {
    let familia = "👨\u{200d}👩\u{200d}👧";
    for preenchimento in 20..24 {
        let texto = format!("needle{}{familia} fim", "a".repeat(preenchimento));
        let janela = trecho(&texto, "needle").unwrap();
        assert!(!janela.contains('\u{200d}') || janela.contains(familia), "{preenchimento}: {janela:?}");
        assert!(!janela.ends_with("\u{200d}…") && !janela.ends_with("👨…") && !janela.ends_with("👩…"), "{preenchimento}: {janela:?}");
    }
}

#[test]
fn trecho_nao_comeca_no_meio_de_emoji_composto_nem_separa_acento_combinado() {
    let familia = "👨\u{200d}👩\u{200d}👧";
    let texto = format!("{}{familia}{} needle", "b".repeat(5), "c".repeat(21));
    let janela = trecho(&texto, "needle").unwrap();
    assert!(!janela.starts_with("…\u{200d}") && !janela.starts_with("…👩") && !janela.starts_with("…👧"), "{janela:?}");
    let acento = format!("{}e\u{301}{} needle", "x".repeat(5), "y".repeat(21));
    let janela = trecho(&acento, "needle").unwrap();
    assert!(!janela.starts_with("…\u{301}"), "{janela:?}");
}

#[test]
fn trecho_sem_emoji_continua_igual() {
    let texto = format!("{} needle {}", "b".repeat(40), "c".repeat(40));
    assert_eq!(trecho(&texto, "needle").unwrap(), format!("…{} needle {}…", "b".repeat(24 - 1), "c".repeat(24 - 1)));
}
