// Localizar a citação do assistente: deslocamento salvo com contexto, única com o mesmo contexto, ambígua dá nada (findAssistantCitationText).
use crate::contratos::citacoes::*;

fn sel(text: &str, start: u64, end: u64, prefix: &str, suffix: &str) -> AssistantCitation {
    AssistantCitation { environment_id: "e".into(), thread_id: "t".into(), message_id: "m".into(), text: text.into(), comment: None, start, end, prefix: prefix.into(), suffix: suffix.into() }
}

#[test]
fn acha_pelo_deslocamento_pelo_contexto_ou_pela_unica_ocorrencia() {
    let texto = "Use cargo test.\n\nThen   cargo test again.";
    // Deslocamento salvo que ainda casa.
    assert_eq!(find_assistant_citation_text(texto, &sel("cargo test", 4, 14, "Use ", ".")), Some((4, 14)));
    // Deslocamento velho: o contexto acha a segunda (espaços colapsados).
    assert_eq!(find_assistant_citation_text(texto, &sel("cargo test", 0, 10, "Then ", " again")), Some((21, 31)));
    // Contexto que não casa em nenhuma e frase repetida: nada.
    assert_eq!(find_assistant_citation_text(texto, &sel("cargo test", 99, 109, "xx", "yy")), None);
    // Frase única sem contexto que case: ela mesma.
    assert_eq!(find_assistant_citation_text("só uma frase aqui", &sel("frase", 0, 0, "zz", "zz")), Some((7, 12)));
    // Mesmo contexto duas vezes: ambíguo.
    assert_eq!(find_assistant_citation_text("a x b a x b", &sel("x", 50, 51, "a ", " b")), None);
    assert_eq!(find_assistant_citation_text("abc", &sel("  ", 0, 2, "", "")), None);
    // Ida e volta com o seletor criado do texto.
    let c = create_assistant_text_selector(texto, 24, 34).unwrap();
    assert_eq!(c.text, "cargo test");
}
