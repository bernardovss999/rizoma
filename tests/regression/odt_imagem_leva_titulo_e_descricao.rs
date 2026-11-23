// Imagem de quadro OpenDocument leva título e descrição (svg:title/svg:desc) como texto alternativo (T3 #41383).
use crate::t3::paineis::odf_alt::{descricoes_das_imagens, marcar_imagens};

/// O `content.xml` do teste do T3 (`FilePreviewPanel.test.ts`), com prefixos que não são os de costume (`s:`, `l:`).
const CONTEUDO: &str = concat!(
    r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:l="http://www.w3.org/1999/xlink" xmlns:s="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0">"#,
    r#"<office:body><office:text><text:p><draw:frame><draw:image l:href="picture.png"/><s:title>Logo</s:title><s:desc>Research &amp; &quot;Design&quot;</s:desc></draw:frame>Visible caption</text:p></office:text></office:body></office:document-content>"#,
);

#[test]
fn titulo_e_descricao_viram_o_texto_alternativo() {
    assert_eq!(descricoes_das_imagens(CONTEUDO), vec![r#"Logo Research & "Design""#.to_owned()]);
}

#[test]
fn a_previa_de_texto_mostra_a_descricao_no_lugar_da_imagem() {
    let marcado = marcar_imagens(CONTEUDO);
    assert!(!marcado.contains("draw:image"), "a imagem saiu: {marcado}");
    assert!(marcado.contains(r#"<draw:frame>[Imagem: Logo Research &amp; "Design"] </draw:frame>Visible caption"#), "título e descrição saem do texto corrido: {marcado}");
    assert!(marcado.ends_with("Visible caption</text:p></office:text></office:body></office:document-content>"));
}

#[test]
fn sem_titulo_nem_descricao_nada_muda_e_espacos_contam() {
    let ns = r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0""#;
    let sem = format!(r#"<doc {ns}><draw:frame><draw:image xlink:href="a.png"/></draw:frame>texto</doc>"#);
    assert_eq!(descricoes_das_imagens(&sem), vec![String::new()]);
    assert_eq!(marcar_imagens(&sem), sem, "sem descrição, o XML fica igual");
    let solto = format!(r#"<doc {ns}><text:p>a<svg:title>t</svg:title>b</text:p></doc>"#);
    assert_eq!(marcar_imagens(&solto), format!(r#"<doc {ns}><text:p>ab</text:p></doc>"#), "título fora de quadro também não é texto");
    // Só filhos diretos do quadro contam; a descrição é aparada; text:s vira espaços.
    let com = format!(r#"<doc {ns}><draw:frame><svg:desc>  Dois<text:s text:c="2"/>espaços  </svg:desc><draw:image/></draw:frame><draw:frame><draw:text-box><svg:title>neta</svg:title></draw:text-box><draw:image/></draw:frame></doc>"#);
    assert_eq!(descricoes_das_imagens(&com), vec!["Dois  espaços".to_owned(), String::new()]);
}
