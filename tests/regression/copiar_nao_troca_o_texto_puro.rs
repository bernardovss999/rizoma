// Porte de useCopyToClipboard.test.ts e composerContextClipboard do T3: um formato extra não troca o texto puro copiado, e o fragmento de contexto vai dentro do HTML rico de quem chamou e volta ao colar.
use crate::contratos::area_transferencia::*;

#[test]
fn texto_puro_e_sempre_o_valor_copiado() {
    let f = formatos("original", &[("text/plain", "replacement"), ("text/html", "<b>original</b>")]).unwrap();
    assert_eq!(f[0], ("text/plain".to_string(), "original".to_string()));
    assert_eq!(f.iter().filter(|(t, _)| t == "text/plain").count(), 1);
    assert!(formatos("", &[]).is_none());
}

#[test]
fn fragmento_de_contexto_vai_dentro_do_html_rico() {
    let fragmento = r#"{"version":1,"source":{},"records":[]}"#;
    let rico = "<p><strong>Message</strong></p>";
    let f = formatos("Message", &[(MIME_CONTEXTO, fragmento), ("text/html", rico)]).unwrap();
    let html = &f.iter().find(|(t, _)| t == "text/html").unwrap().1;
    assert!(html.contains(rico));
    assert!(html.contains("data-t3-context-fragment="));
    assert_eq!(f.iter().filter(|(t, _)| t == "text/html").count(), 1);
    assert_eq!(fragmento_do_html(Some(html)).as_deref(), Some(fragmento));
}

#[test]
fn sem_html_rico_o_texto_vai_escapado_num_pre_e_aspas_simples_sao_lidas() {
    let html = html_com_fragmento("a < b & c", "{\"x\":\"é'\"}", None);
    assert!(html.starts_with("<pre data-t3-context-fragment=\""));
    assert!(html.contains("a &lt; b &amp; c"));
    assert_eq!(fragmento_do_html(Some(&html)).as_deref(), Some("{\"x\":\"é'\"}"));
    assert_eq!(fragmento_do_html(Some("<div data-t3-context-fragment='%7B%7D'>x</div>")).as_deref(), Some("{}"));
    assert_eq!(fragmento_do_html(Some("<p>nada</p>")), None);
    assert_eq!(fragmento_do_html(Some("<div data-t3-context-fragment=\"%ZZ\">")), None);
    assert_eq!(fragmento_do_html(None), None);
}
