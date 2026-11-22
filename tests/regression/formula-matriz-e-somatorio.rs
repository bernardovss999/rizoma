// Matriz e somatório deixam de ser uma linha Unicode só: a leitura separa células e limites.
use crate::t3::polimento::formula;

#[test]
fn matriz_com_delimitadores_e_celulas() {
    let m = formula::matriz(r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}").unwrap();
    assert_eq!(m.abre, "[");
    assert_eq!(m.fecha, "]");
    assert_eq!(m.linhas, vec![vec!["a".to_string(), "b".into()], vec!["c".into(), "d".into()]]);
    let p = formula::matriz(r"\begin{pmatrix} \alpha & 1 \\ 2 & \beta \end{pmatrix}").unwrap();
    assert_eq!(p.abre, "(");
    assert_eq!(p.linhas[0][0], "α");
    assert!(formula::matriz(r"\frac{1}{2}").is_none());
}

#[test]
fn somatorio_empilha_limites_em_qualquer_ordem() {
    let s = formula::somatorio(r"\sum_{i=1}^{n} x_i").unwrap();
    assert_eq!(s.inferior, "i=1");
    assert_eq!(s.superior, "n");
    assert_eq!(s.depois, "xᵢ");
    let invertido = formula::somatorio(r"E=\sum^{n}_{i=1} i").unwrap();
    assert_eq!(invertido.antes, "E=");
    assert_eq!(invertido.superior, "n");
    assert_eq!(invertido.inferior, "i=1");
    assert_eq!(invertido.depois, "i");
}
