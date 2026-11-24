// Buscar "OTHER-42" não acha a ENG-42; "eng-42", "42" e "#42" acham (T3 #39809).
use crate::contratos::issues_servico::consulta_casa_numero;

#[test]
fn numero_com_equipe_so_vale_para_ela() {
    assert!(consulta_casa_numero(" eng-42 ", "ENG-42"));
    assert!(!consulta_casa_numero("OTHER-42", "ENG-42"));
    assert!(consulta_casa_numero("42", "ENG-42"));
    assert!(consulta_casa_numero("#42", "ENG-42"));
    assert!(!consulta_casa_numero("#42", "ENG-420"));
    assert!(!consulta_casa_numero("#4x", "ENG-4"));
    assert!(!consulta_casa_numero("texto", "ENG-42"));
}

#[test]
fn chave_do_github_com_cerquilha() {
    assert!(consulta_casa_numero("#7", "t3/rizoma#7"));
    assert!(consulta_casa_numero("7", "t3/rizoma#7"));
    assert!(!consulta_casa_numero("ENG-7", "t3/rizoma#7"));
}
