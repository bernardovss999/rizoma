// Prévia de RTF abre arquivos que declaram página de código 0 ou 866 (T3 #41277) e mostra o texto formatado (openRtf).
use crate::t3::paineis::rtf::{abrir_rtf, texto_da_pagina};

#[test]
fn pagina_de_codigo_0_le_como_windows_1252() {
    let p = abrir_rtf(b"{\\rtf1\\ansi\\ansicpg0 Caf\\'e9 \\'80 5}").expect("abre");
    assert_eq!(texto_da_pagina(&p[0]), "Café € 5");
}

#[test]
fn pagina_de_codigo_866_le_cirilico() {
    let p = abrir_rtf(b"{\\rtf1\\ansi\\ansicpg866 \\'8f\\'e0\\'a8\\'a2\\'a5\\'e2}").expect("abre");
    assert_eq!(texto_da_pagina(&p[0]), "Привет");
}

#[test]
fn formatacao_paragrafos_paginas_e_o_que_fica_fora() {
    let rtf = b"{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}{\\colortbl;\\red0;}{\\*\\generator X;}\\b negrito\\b0  e \\i it\\i0\\par {\\v oculto}vis\\u237?vel\\page segunda}";
    let p = abrir_rtf(rtf).expect("abre");
    assert_eq!(p.len(), 2, "\\page abre outra página");
    assert_eq!(texto_da_pagina(&p[0]), "negrito e it\nvisível");
    assert!(p[0].iter().any(|t| t.negrito && t.texto == "negrito"));
    assert!(p[0].iter().any(|t| t.italico && t.texto == "it"));
    assert_eq!(texto_da_pagina(&p[1]), "segunda");
}

#[test]
fn documento_invalido_ou_danificado_vira_erro() {
    assert_eq!(abrir_rtf(b"ola"), Err("rtf-invalid"));
    assert_eq!(abrir_rtf(b"{\\rtf1 aberto"), Err("rtf-damaged"));
}
