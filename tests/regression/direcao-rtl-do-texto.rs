// Direção da prosa: árabe e hebraico à direita, inglês à esquerda, código e URL não votam.
use crate::t3::polimento::direcao::{self, Lado};

#[test]
fn arabe_e_hebraico_vao_para_a_direita_e_ingles_para_a_esquerda() {
    assert_eq!(direcao::do_texto("اكتب دالة تجمع الأرقام"), Some(Lado::Rtl));
    assert_eq!(direcao::do_texto("תקן את הבאג"), Some(Lado::Rtl));
    assert_eq!(direcao::do_texto("fix the failing test"), Some(Lado::Ltr));
    assert_eq!(direcao::do_texto("StrictMode: يعيد الـ render مرتين في التطوير"), Some(Lado::Rtl));
    assert_eq!(direcao::do_texto("translate the label مرحبا for the login screen"), Some(Lado::Ltr));
    assert_eq!(direcao::do_texto("42 — 7 ✓"), None);
}

#[test]
fn empate_de_frases_usa_a_maioria_das_palavras() {
    assert_eq!(direcao::do_texto("Done. تم إصلاح المشكلة في الملف الرئيسي"), Some(Lado::Rtl));
    assert_eq!(direcao::do_texto("React مكتبة"), Some(Lado::Ltr));
    assert_eq!(direcao::do_texto("مكتبة React"), Some(Lado::Rtl));
}

#[test]
fn codigo_e_url_nao_viram_a_prosa_hebraica() {
    let md = "תתקן את זה:\n```ts\nexport function useCheckout(props: CheckoutProps) {\n  return props.items.length;\n}\n```\nותריץ שוב";
    assert_eq!(direcao::da_prosa_markdown(md), Some(Lado::Rtl));
    assert_eq!(direcao::da_prosa_markdown("ראה https://github.com/pingdotgg/t3code/pull/24050 לפני"), Some(Lado::Rtl));
    assert_eq!(direcao::da_prosa_markdown("Should I edit `useMemo` or keep it?"), Some(Lado::Ltr));
}
