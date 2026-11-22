// Bug original (Bernardo, 22/11): "faça a cor da abertura a mesma cor do app todo: preto, branco e cinza" — a abertura
// virava cinza por conta própria enquanto o app tinha fundo azul-petróleo, e a passagem para o app mudava de tom.
use super::*;

#[test]
fn abertura_usa_exatamente_as_cores_do_app_nos_dois_temas() {
    for escuro in [false, true] {
        crate::tema::definir_escuro(escuro);
        let c = cores();
        let tema = if escuro { "escuro" } else { "claro" };
        assert_eq!(c.fundo, crate::tema::c_paper(), "{tema}: o fundo da abertura é o fundo do app");
        assert_eq!(c.tinta, crate::tema::c_ink(), "{tema}: a tinta da abertura é a do app");
        assert_eq!(c.suave, crate::tema::c_muted(), "{tema}: o cinza da abertura é o do app");
        for cor in [c.fundo, c.tinta, c.suave, c.gravura, c.cartao, c.linha] {
            assert!(cor.r() == cor.g() && cor.g() == cor.b(), "{tema}: {cor:?} não é cinza");
        }
    }
    crate::tema::definir_escuro(false);
}
