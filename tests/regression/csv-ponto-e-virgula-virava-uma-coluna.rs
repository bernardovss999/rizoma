//! O CSV do Excel em português usa `;` e a prévia mostrava tudo numa coluna só; o T3 passou a achar o separador
//! (`createCsvPreviewDetector`, 02/12/2026) e a pular linhas em branco antes do cabeçalho.
use super::{analisar_tabela, detectar_separador_csv, tabela_do_arquivo};

fn linhas(texto: &str) -> Vec<Vec<String>> {
    tabela_do_arquivo("dados.csv", texto)
}

#[test]
fn csv_com_ponto_e_virgula_vira_colunas() {
    assert_eq!(linhas("nome;valor\nAna;1,5\nBia;2,25\n"), vec![vec!["nome", "valor"], vec!["Ana", "1,5"], vec!["Bia", "2,25"]]);
    assert_eq!(linhas("Mass, kg;Count\n5;2"), vec![vec!["Mass, kg", "Count"], vec!["5", "2"]]);
    assert_eq!(linhas("a;b\r\n1;2,5"), vec![vec!["a", "b"], vec!["1", "2,5"]]);
}

#[test]
fn csv_com_virgula_continua_igual() {
    assert_eq!(linhas("name,notes\nAlice,\"a;b;c\""), vec![vec!["name", "notes"], vec!["Alice", "a;b;c"]]);
    assert_eq!(detectar_separador_csv("a,b\n1,2\n"), ',');
    assert_eq!(detectar_separador_csv(""), ',');
    assert_eq!(detectar_separador_csv("so uma coluna\nlinha 2\n"), ',');
}

#[test]
fn cabecalho_com_virgula_e_dados_com_ponto_e_virgula_segue_lendo_ate_desempatar() {
    let t = linhas("Name, full;Role\nDoe, Jane;Engineer\nRoe, Rick;Designer\nPrince;Artist\n");
    assert_eq!(t[0], ["Name, full", "Role"]);
    assert_eq!(t[3], ["Prince", "Artist"]);
    assert_eq!(linhas("a,b;c\n1,2;3\n4,5;6\n7,8").last().unwrap(), &vec!["7", "8"]);
}

#[test]
fn aspas_no_inicio_do_registro_decidem_pelo_que_vem_depois() {
    let amostra = "head;other,notes\r\n\"first;value\r\nwith \"\"quotes\"\"\";last,more\r\n";
    assert_eq!(detectar_separador_csv(amostra), ';');
    assert_eq!(linhas("head,other;notes\nfoo;\"bar\";baz,qux\n"), vec![vec!["head", "other;notes"], vec!["foo;\"bar\";baz", "qux"]]);
}

#[test]
fn bom_e_linha_em_branco_antes_do_cabecalho_sao_ignorados() {
    assert_eq!(linhas("\u{feff}\r\nnome;valor\r\nAna;1\r\n"), vec![vec!["nome", "valor"], vec!["Ana", "1"]]);
    assert_eq!(linhas("\n\n\"Item, nome\",Qtd\nParafuso,30\n")[0], ["Item, nome", "Qtd"]);
    // linha em branco no meio continua sendo linha (célula vazia).
    assert_eq!(analisar_tabela("a,b\n\nc,d\n", ',').len(), 3);
}

#[test]
fn tsv_nao_e_adivinhado() {
    assert_eq!(tabela_do_arquivo("x.tsv", "a;b\tc\n1;2\t3"), vec![vec!["a;b", "c"], vec!["1;2", "3"]]);
}
