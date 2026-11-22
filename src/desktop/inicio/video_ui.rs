//! Cartão de vídeo do markdown. O egui não tem reprodutor: o cartão mostra o nome e o clique abre o endereço.

use super::*;

pub(in crate::desktop) fn paragrafo(ui: &mut Ui, inlines: &[crate::t3::markdown::Inline], on_link: &mut dyn FnMut(&str)) -> bool {
    let Some(url) = crate::t3::polimento::video::do_paragrafo(inlines) else { return false };
    mostrar(ui, "", &url, on_link);
    true
}

pub(in crate::desktop) fn mostrar(ui: &mut Ui, alt: &str, url: &str, on_link: &mut dyn FnMut(&str)) {
    let nome = url.split(['?', '#']).next().unwrap_or(url).rsplit(['/', '\\']).next().unwrap_or(url);
    let rotulo = if alt.is_empty() { nome.to_string() } else { alt.to_string() };
    let resposta = Frame::new()
        .fill(c_card())
        .stroke(Stroke::new(1.0_f32, c_line()))
        .corner_radius(raio::CONTROLE)
        .inner_margin(margem(espaco::M, espaco::S))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().min(360.0));
            ui.label(RichText::new("Vídeo").size(tipo::META).color(c_muted()));
            ui.label(RichText::new(rotulo).size(tipo::CORPO).color(c_ink()));
            ui.label(RichText::new("Abrir").size(tipo::SECUNDARIO).color(crate::tema::c_link()).underline());
        })
        .response;
    let resposta = ui.interact(resposta.rect, resposta.id, Sense::click()).on_hover_text(url);
    if resposta.clicked() {
        on_link(url);
    }
}
