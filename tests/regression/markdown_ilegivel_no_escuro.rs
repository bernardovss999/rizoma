// Markdown no tema escuro: código inline, blocos e fórmulas usavam cores fixas do tema claro e ficavam ilegíveis.
use crate::tema::{self, contraste, cores_markdown, CLARA, ESCURA};

#[test]
fn markdown_tem_contraste_legivel_nos_dois_temas() {
    for (escuro, paleta) in [(false, CLARA), (true, ESCURA)] {
        let m = cores_markdown(escuro);
        let apoio = tema::apoio(escuro);
        assert!(contraste(m.codigo_fg, m.codigo_bg) >= 4.5, "código inline (escuro={escuro})");
        assert!(contraste(paleta.ink, m.bloco_bg) >= 7.0, "texto do bloco de código (escuro={escuro})");
        assert!(contraste(paleta.muted, m.bloco_bg) >= 4.5, "rótulo do bloco (escuro={escuro})");
        assert!(contraste(paleta.ink, m.formula_bg) >= 7.0, "fórmula (escuro={escuro})");
        assert!(contraste(apoio.link, paleta.paper) >= 4.5, "link (escuro={escuro})");
        assert!(contraste(paleta.ink, paleta.paper) >= 7.0, "marcador de lista (escuro={escuro})");
    }
}

#[test]
fn cores_fixas_antigas_eram_ilegiveis_no_escuro() {
    // O fundo claro fixo do bloco de código (236,240,236) com a tinta do tema escuro dava contraste ~1,1.
    let antigo = eframe::egui::Color32::from_rgb(236, 240, 236);
    assert!(contraste(ESCURA.ink, antigo) < 2.0);
    assert!(contraste(ESCURA.ink, cores_markdown(true).bloco_bg) > 7.0);
}
