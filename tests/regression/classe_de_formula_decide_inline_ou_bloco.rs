// A classe language-math do HTML decide se a fórmula é inline, em bloco ou nenhuma.
use crate::contratos::tokens_compositor::math_kind;

#[test]
fn classe_decide_o_tipo() {
    assert_eq!(math_kind(None), None);
    assert_eq!(math_kind(Some("language-js")), None);
    assert_eq!(math_kind(Some("language-math")), None);
    assert_eq!(math_kind(Some("language-math math-inline")), Some("inline"));
    assert_eq!(math_kind(Some("language-math math-display")), Some("display"));
    assert_eq!(math_kind(Some("math-display")), None);
}
