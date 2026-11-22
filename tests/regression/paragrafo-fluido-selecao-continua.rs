// Parágrafo com estilos vira um texto só: a seleção não quebra entre negrito, código e link.
use super::montar;
use crate::t3::markdown::Inline;

fn t(s: &str) -> Inline {
    Inline::Text(s.into())
}

#[test]
fn estilos_e_link_ficam_no_mesmo_texto() {
    let inlines = vec![
        t("Veja "),
        Inline::Bold(vec![t("isto")]),
        t(" e "),
        Inline::Code("x".into()),
        t(" em "),
        Inline::Link { text: "site".into(), url: "https://sett.company".into() },
    ];
    let fluxo = montar(&inlines, 15.0, false, 320.0);
    assert_eq!(fluxo.texto, "Veja isto e x em site");
    assert!(fluxo.job.sections.len() > 1, "os estilos continuam seções do mesmo galley");
    let no_link = fluxo.texto.chars().count() - 2;
    assert_eq!(super::ligacao_no_indice(&fluxo.ligacoes, no_link), Some("https://sett.company"));
    assert_eq!(super::ligacao_no_indice(&fluxo.ligacoes, 0), None);
}

#[test]
fn paragrafo_arabe_alinha_a_direita() {
    let fluxo = montar(&[t("תקן את הבאג")], 15.0, false, 320.0);
    assert_eq!(fluxo.job.halign, eframe::egui::Align::RIGHT);
    let fluxo = montar(&[t("fix the test")], 15.0, false, 320.0);
    assert_eq!(fluxo.job.halign, eframe::egui::Align::LEFT);
}
