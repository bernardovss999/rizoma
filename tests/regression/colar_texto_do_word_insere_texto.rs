// Colar texto copiado do Word (texto + HTML + figura do texto) insere o texto, não a imagem (T3 #40686).
use crate::anexos::{decidir_colar, decidir_colar_com_html_word, DecisaoColar};
use crate::t3::paridade_b::colar_word::html_so_imagem;

const WORD: &str = "Version:0.9\r\nStartHTML:00000097\r\n<html><head><style>p.MsoNormal{margin:0}</style></head><body><!--StartFragment--><p class=MsoNormal>Olá, <b>mundo</b>&nbsp;</p><!--EndFragment--></body></html>";
const COPIAR_IMAGEM: &str = "Version:0.9\r\n<html><body><!--StartFragment--><img src=\"https://exemplo.com/gato.png\" alt=\"\"><!--EndFragment--></body></html>";

fn nunca(_: &str) -> bool {
    false
}

#[test]
fn texto_do_word_com_figura_cola_o_texto() {
    assert_eq!(decidir_colar_com_html_word("Olá, mundo", &[], true, Some(WORD), nunca), DecisaoColar::Texto);
}

#[test]
fn copiar_imagem_do_navegador_continua_colando_a_imagem() {
    assert!(html_so_imagem(COPIAR_IMAGEM));
    assert!(!html_so_imagem(WORD));
    assert_eq!(decidir_colar_com_html_word("https://exemplo.com/gato.png", &[], true, Some(COPIAR_IMAGEM), nunca), DecisaoColar::Imagem);
}

#[test]
fn sem_html_e_so_imagem_nada_muda() {
    assert_eq!(decidir_colar_com_html_word("", &[], true, None, nunca), DecisaoColar::Imagem);
    assert_eq!(decidir_colar_com_html_word("legenda", &[], true, None, nunca), decidir_colar("legenda", &[], true, nunca));
    assert_eq!(decidir_colar_com_html_word("só texto", &[], false, Some(WORD), nunca), DecisaoColar::Texto);
}
