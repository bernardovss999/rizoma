// Barra lateral: o título era encurtado refazendo o layout do texto a cada 2 ou 3 caracteres, por thread, por quadro.
use crate::desktop::barra_lateral::truncado_em_uma_linha;
use eframe::egui::{self, Color32, FontId};

#[test]
fn titulo_longo_vira_uma_linha_com_reticencias_numa_medida_so() {
    let ctx = egui::Context::default();
    let _ = ctx.run(Default::default(), |_| {});
    let longo = "Um título de conversa bem comprido que não cabe na linha da barra lateral de jeito nenhum";
    let max = 180.0;
    let galley = ctx.fonts(|f| f.layout_job(truncado_em_uma_linha(longo, FontId::proportional(14.0), Color32::WHITE, max)));
    assert_eq!(galley.rows.len(), 1, "uma linha só");
    assert!(galley.size().x <= max + 1.0, "cabe na largura: {}", galley.size().x);
    assert!(galley.elided, "o texto foi cortado com reticências");
    let curto = ctx.fonts(|f| f.layout_job(truncado_em_uma_linha("Curto", FontId::proportional(14.0), Color32::WHITE, max)));
    assert!(!curto.elided, "o que cabe fica como está");
}
