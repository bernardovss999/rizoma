// Streaming: a cada pedaço o Markdown era lido inteiro de novo (custo quadrático), e o cache zerava tudo ao chegar em 512.
use crate::t3::markdown::{parse, parse_cache_tamanho, parse_cached, parse_trechos_lidos};

fn secao(i: usize) -> String {
    format!("## Parte {i}\n\nTexto da parte {i} com **negrito** e `código`.\n\n- item a\n- item b\n\n```rust\nfn parte_{i}() {{}}\n```\n\n")
}

#[test]
fn streaming_le_cada_trecho_fechado_uma_vez_e_o_resultado_e_o_mesmo() {
    let antes = parse_trechos_lidos();
    let mut texto = String::new();
    let passos = 60;
    for i in 0..passos {
        // Cada pedaço do streaming termina no meio de uma frase: o trecho do fim muda, os de trás não.
        let s = secao(i);
        let (a, b) = s.split_at(s.len() / 2);
        texto.push_str(a);
        assert_eq!(*parse_cached(&texto), parse(&texto), "meio da parte {i}");
        texto.push_str(b);
        assert_eq!(*parse_cached(&texto), parse(&texto), "fim da parte {i}");
    }
    let lidos = parse_trechos_lidos() - antes;
    // Quadrático seriam ~passos * passos trechos; incremental é de ordem linear (cada trecho fechado + o do fim).
    assert!(lidos <= (passos as u64) * 8, "trechos lidos: {lidos}");
}

#[test]
fn texto_com_nota_de_rodape_ou_details_continua_lido_inteiro() {
    let t = "# Um\n\ntexto[^1]\n\n## Dois\n\n[^1]: nota\n";
    assert_eq!(*parse_cached(t), parse(t));
    let d = "<details><summary>x</summary>\n\n## dentro\n\ntexto\n\n</details>\n";
    assert_eq!(*parse_cached(d), parse(d));
}

#[test]
fn cache_cheio_solta_so_os_menos_usados() {
    let mantido = "texto que continua na tela\n";
    let primeiro = parse_cached(mantido);
    for i in 0..700 {
        parse_cached(&format!("resposta número {i}\n"));
        // A resposta da tela é usada a cada quadro: nunca é a menos usada.
        parse_cached(mantido);
    }
    assert!(parse_cache_tamanho() <= 512, "o cache tem teto: {}", parse_cache_tamanho());
    assert!(std::sync::Arc::ptr_eq(&primeiro, &parse_cached(mantido)), "a resposta da tela não foi relida depois de o cache encher");
}
