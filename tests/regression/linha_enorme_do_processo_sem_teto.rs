// Bug: `read_lines` juntava a linha inteira na memória; uma saída de 100 MB sem quebra virava um Vec do tamanho todo.
use super::*;

#[test]
fn linha_acima_do_teto_e_cortada_e_a_seguinte_chega_inteira() {
    let mut dados = vec![b'a'; LINHA_MAX * 2 + 123];
    dados.extend_from_slice(b"\nfim\n");
    let mut lidas = Vec::new();
    read_lines(std::io::Cursor::new(dados), |linha| { lidas.push(linha.len()); true });
    assert_eq!(lidas.len(), 2, "{lidas:?}");
    assert!(lidas[0] <= LINHA_MAX, "a linha passou do teto: {}", lidas[0]);
    assert_eq!(lidas[1], 3);
}

// O mesmo bug no terminal: `split(b'\n')` juntava a barra de progresso inteira (`\r` sem `\n`) na memória.
#[test]
fn terminal_corta_a_linha_no_teto_e_segue_na_proxima() {
    let mut dados = vec![b'\r'; 5000];
    dados.extend_from_slice(b"\nfim\nsem quebra");
    let mut lidas = Vec::new();
    crate::term::linhas_com_teto(std::io::Cursor::new(dados), 1024, |linha| { lidas.push(linha.len()); true });
    assert_eq!(lidas, vec![1024, 3, 10]);
}
