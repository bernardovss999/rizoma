//! `[^a]` em código recuado (4 espaços, tab ou 1 a 3 espaços e tab) ou entre crases virava número de nota (T3 #46987).
use super::aplicar;

#[test]
fn codigo_recuado_nao_vira_nota() {
    for recuo in ["    ", "\t", " \t", "  \t", "   \t"] {
        let texto = format!("Parágrafo\n\n{recuo}code[^a]\n\n[^a]: nota");
        let r = aplicar(&texto);
        assert!(r.contains("code[^a]") && !r.contains("code[1]") && !r.contains("1. nota"), "recuo {recuo:?}: {r:?}");
    }
}

#[test]
fn definicao_dentro_de_codigo_recuado_nao_conta() {
    let texto = "Veja[^a].\n\n    [^a]: isto é código\n\n[^a]: nota de verdade";
    let r = aplicar(texto);
    assert!(r.starts_with("Veja[1]."), "{r}");
    assert!(r.contains("    [^a]: isto é código"), "{r}");
    assert!(r.contains("1. nota de verdade"), "{r}");
}

#[test]
fn referencia_entre_crases_fica_literal() {
    let r = aplicar("Use `[^a]` assim e depois[^a].\n\n[^a]: nota");
    assert!(r.starts_with("Use `[^a]` assim e depois[1]."), "{r}");
    let r = aplicar("Só `[^a]` aqui.\n\n[^a]: nota");
    assert!(r.contains("`[^a]`") && !r.contains("1. nota"), "{r}");
}

#[test]
fn recuo_dentro_de_lista_continua_texto() {
    let r = aplicar("- item\n\n    continua[^a]\n\n[^a]: nota");
    assert!(r.contains("continua[1]"), "{r}");
}

#[test]
fn continuacao_de_paragrafo_recuada_continua_texto() {
    let r = aplicar("texto\n    segue[^a]\n\n[^a]: nota");
    assert!(r.contains("segue[1]"), "{r}");
}
