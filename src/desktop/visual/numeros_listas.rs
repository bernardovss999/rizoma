//! Visual › número grande e linha de lista.

use super::*;

// ------------------------------------------------------------------------------------------------------------------
// Número grande e linha de lista
// ------------------------------------------------------------------------------------------------------------------

/// O número grande do vídeo ("3,2 bi"): 40/600 com a explicação ao lado em 14 texto 2, na linha de base. (O vídeo
/// usa 56; 40 cabe nas telas de dados sem dominar.)
pub(in crate::desktop) fn numero_grande(ui: &mut Ui, numero: &str, explicacao: &str) {
    numero_grande_em(ui, numero, explicacao, 40.0)
}

/// O número grande em outro tamanho (56 = o "enorme" do Uso no vídeo), com o espaçamento de −3 % do vídeo.
pub(in crate::desktop) fn numero_grande_em(ui: &mut Ui, numero: &str, explicacao: &str, tamanho: f32) {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let mut job = egui::text::LayoutJob::default();
        job.append(numero, 0.0, egui::TextFormat { font_id: negrito(tamanho), color: v.texto, extra_letter_spacing: -0.03 * tamanho, ..Default::default() });
        let n = ui.label(job);
        if !explicacao.is_empty() {
            let g = galeria(ui, explicacao, normal(14.0), v.texto_2);
            let (r, _) = ui.allocate_exact_size(vec2(g.size().x, n.rect.height()), Sense::hover());
            // Alinha pela linha de base do número (o número grande desce ~22 % da altura abaixo da base).
            let base = n.rect.bottom() - n.rect.height() * 0.2;
            ui.painter().galley(pos2(r.left(), base - g.size().y * 0.78), g, v.texto_2);
        }
    });
}

/// Uma linha de lista em cartão (46 px): ícone/logo opcional pintado por `antes`, rótulo 15/500 e meta 12,5 em texto 2
/// abaixo, e o que vier à direita por `direita`. Devolve a resposta da linha (hover/clique).
pub(in crate::desktop) fn linha_de_lista(ui: &mut Ui, rotulo: &str, meta: &str, antes: impl FnOnce(&mut Ui), direita: impl FnOnce(&mut Ui)) -> Response {
    let v = c_visual();
    let altura = if meta.is_empty() { 40.0 } else { medida::LINHA + 8.0 };
    let (rect, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), altura), Sense::hover());
    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    filho.spacing_mut().item_spacing.x = 12.0;
    antes(&mut filho);
    filho.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(rotulo).font(medio(15.0)).color(v.texto));
        if !meta.is_empty() {
            ui.label(RichText::new(meta).font(normal(12.5)).color(v.texto_2));
        }
    });
    filho.with_layout(Layout::right_to_left(Align::Center), direita);
    resposta
}
