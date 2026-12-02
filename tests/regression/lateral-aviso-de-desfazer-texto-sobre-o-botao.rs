// Bug: no aviso "Arquivada: 1 conversa" o texto passava por baixo do botão "Ctrl+Z para desfazer" (sobrepostos).
use super::{dispor, resumo, rotulo_botao};
use crate::t3::navegacao::{UndoKind, UndoNotice};
use eframe::egui::{self, FontId};

#[test]
fn texto_e_botao_do_aviso_de_desfazer_ficam_lado_a_lado() {
    let ctx = egui::Context::default();
    let _ = ctx.run(Default::default(), |_| {});
    let medir = |t: &str| ctx.fonts(|f| f.layout_no_wrap(t.to_owned(), FontId::proportional(13.0), egui::Color32::WHITE).size().x);
    let aviso = UndoNotice::new(UndoKind::Archived, vec!["a".into()], 0.0);
    for largura in [180.0_f32, 200.0, 224.0, 256.0, 300.0, 420.0] {
        let d = dispor(&medir, &medir, &resumo(&aviso), &rotulo_botao("Ctrl+Z"), largura);
        let fim_do_texto = d.texto_x + medir(&d.texto);
        assert!(fim_do_texto <= d.botao_x, "largura {largura}: o texto ({fim_do_texto}) passa do botão ({})", d.botao_x);
        assert!(d.botao_x + d.botao_largura <= largura, "largura {largura}: o botão passa da pílula");
        assert!(!d.texto.is_empty(), "largura {largura}: o texto sumiu");
    }
}
