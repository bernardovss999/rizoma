// Colar uma mensagem de chat com texto e figura cola o texto e anexa a imagem (T3 #40909).
use crate::anexos::{DecisaoColar, HtmlImagem, conteudo_html_imagem, decidir_colar_com_html};

const CABECALHO: &str = "Version:0.9\r\nStartHTML:00000097\r\nEndHTML:00000300\r\nStartFragment:00000131\r\nEndFragment:00000264\r\n<html><body>\r\n";

fn html(fragmento: &str) -> String {
    format!("{CABECALHO}<!--StartFragment-->{fragmento}<!--EndFragment-->\r\n</body></html>")
}

#[test]
fn le_o_que_o_html_diz_da_imagem() {
    assert_eq!(conteudo_html_imagem(&html("<img src=\"https://x/y.png\">")), HtmlImagem::SoImagem);
    assert_eq!(conteudo_html_imagem(&html("<div>olha isso</div><img src=\"file:///a.png\">")), HtmlImagem::ImagemETexto);
    assert_eq!(conteudo_html_imagem(&html("<p>texto do Word</p>")), HtmlImagem::Nenhuma);
    assert_eq!(conteudo_html_imagem(&html("<style>p{}</style><img src=a.png>&nbsp;")), HtmlImagem::SoImagem);
}

#[test]
fn decide_texto_imagem_ou_os_dois() {
    let nao = |_: &str| false;
    assert_eq!(decidir_colar_com_html("olha isso", &[], true, Some(HtmlImagem::ImagemETexto), nao), DecisaoColar::TextoEImagem, "mensagem de chat: os dois");
    assert_eq!(decidir_colar_com_html("https://x/y.png", &[], true, Some(HtmlImagem::SoImagem), nao), DecisaoColar::Imagem, "Copiar imagem: só a imagem");
    assert_eq!(decidir_colar_com_html("texto do Word", &[], true, Some(HtmlImagem::Nenhuma), nao), DecisaoColar::Texto, "Word: o retrato do texto não anexa");
    assert_eq!(decidir_colar_com_html("", &[], true, Some(HtmlImagem::Nenhuma), nao), DecisaoColar::Imagem, "sem texto, a imagem anexa");
    assert_eq!(decidir_colar_com_html("legenda", &[], true, None, nao), DecisaoColar::Imagem, "sem HTML, como antes");
}
