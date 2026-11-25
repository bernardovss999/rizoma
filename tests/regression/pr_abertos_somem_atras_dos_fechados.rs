// Bug (v0.2.0): a lista pedia os 60 PRs mais novos de qualquer estado; os abertos antigos sumiam do filtro "Abertos".
use super::ler_lista_com;

#[test]
fn pr_abertos_somem_atras_dos_fechados() {
    let lista = ler_lista_com(&|args| {
        let estado = args.iter().position(|a| *a == "--state").and_then(|i| args.get(i + 1)).copied().unwrap_or("");
        Ok(match estado {
            // O corte por quantidade deixou o aberto antigo de fora da consulta "todos".
            "open" => r#"[{"number":1,"title":"Aberto antigo","state":"OPEN"},{"number":90,"title":"Aberto novo","state":"OPEN"}]"#,
            _ => r#"[{"number":90,"title":"Aberto novo","state":"OPEN"},{"number":89,"title":"Mesclado","state":"MERGED"}]"#,
        }
        .into())
    })
    .unwrap();
    let mut numeros: Vec<u64> = lista.iter().map(|p| p.numero).collect();
    numeros.sort();
    assert_eq!(numeros, [1, 89, 90], "todos os abertos, os fechados recentes e nenhum repetido");
}
