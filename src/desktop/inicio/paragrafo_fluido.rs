//! Parágrafo num único galley: negrito, código e link fluem e selecionam juntos.
//! Antes cada trecho era um `Label` dentro de `horizontal_wrapped`, e a seleção quebrava no estilo.

use super::*;
use crate::t3::markdown::Inline;

pub(in crate::desktop) struct Ligacao {
    pub inicio: usize,
    pub fim: usize,
    pub url: String,
}

pub(in crate::desktop) struct Fluxo {
    pub texto: String,
    pub job: egui::text::LayoutJob,
    pub ligacoes: Vec<Ligacao>,
}

pub(in crate::desktop) fn montar(inlines: &[Inline], size: f32, forte: bool, largura: f32) -> Fluxo {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = largura.max(1.0);
    job.halign = if crate::t3::polimento::direcao::dos_trechos(inlines) == Some(crate::t3::polimento::direcao::Lado::Rtl) {
        egui::Align::RIGHT
    } else {
        egui::Align::LEFT
    };
    let mut fluxo = Fluxo { texto: String::new(), job, ligacoes: Vec::new() };
    empurrar(&mut fluxo, inlines, size, forte, false, false);
    fluxo
}

fn formato(size: f32, forte: bool, italico: bool, riscado: bool, cor: Color32) -> egui::TextFormat {
    egui::TextFormat {
        font_id: if forte { font(size, "dm-bold") } else { FontId::proportional(size) },
        color: cor,
        italics: italico,
        strikethrough: if riscado { Stroke::new(1.0_f32, cor) } else { Stroke::NONE },
        ..Default::default()
    }
}

fn empurrar(fluxo: &mut Fluxo, inlines: &[Inline], size: f32, forte: bool, italico: bool, riscado: bool) {
    for inline in inlines {
        match inline {
            Inline::Text(texto) => anexar(fluxo, texto, formato(size, forte, italico, riscado, c_ink())),
            Inline::Bold(interno) => empurrar(fluxo, interno, size, true, italico, riscado),
            Inline::Italic(interno) => empurrar(fluxo, interno, size, forte, true, riscado),
            Inline::Strike(interno) => empurrar(fluxo, interno, size, forte, italico, true),
            Inline::Code(codigo) => {
                let mut f = egui::TextFormat {
                    font_id: FontId::monospace(size - 1.5),
                    color: crate::tema::c_md().codigo_fg,
                    background: crate::tema::c_md().codigo_bg,
                    ..Default::default()
                };
                if riscado {
                    f.strikethrough = Stroke::new(1.0_f32, f.color);
                }
                anexar(fluxo, codigo, f);
            }
            Inline::Math { tex, .. } => anexar(fluxo, &crate::t3::formulas::to_unicode(tex), formato(size, forte, italico, riscado, c_ink())),
            Inline::Link { text, url } => {
                let inicio = fluxo.texto.chars().count();
                let mut f = formato(size, forte, italico, riscado, crate::tema::c_link());
                f.underline = Stroke::new(1.0_f32, crate::tema::c_link());
                anexar(fluxo, text, f);
                fluxo.ligacoes.push(Ligacao { inicio, fim: fluxo.texto.chars().count(), url: url.clone() });
            }
            Inline::LineBreak => anexar(fluxo, "\n", formato(size, forte, italico, riscado, c_ink())),
        }
    }
}

fn anexar(fluxo: &mut Fluxo, texto: &str, formato: egui::TextFormat) {
    if texto.is_empty() {
        return;
    }
    fluxo.texto.push_str(texto);
    fluxo.job.append(texto, 0.0, formato);
}

pub(in crate::desktop) fn ligacao_no_indice(ligacoes: &[Ligacao], indice: usize) -> Option<&str> {
    ligacoes.iter().find(|l| indice >= l.inicio && indice < l.fim).map(|l| l.url.as_str())
}

pub(in crate::desktop) fn mostrar(ui: &mut Ui, inlines: &[Inline], size: f32, forte: bool, on_link: &mut dyn FnMut(&str)) {
    let fluxo = montar(inlines, size, forte, ui.available_width());
    let resposta = ui.add(egui::Label::new(fluxo.job.clone()).selectable(true).wrap());
    let Some(ponteiro) = resposta.hover_pos().or(resposta.interact_pointer_pos()) else { return };
    let galley = ui.painter().layout_job(fluxo.job);
    let cursor = galley.cursor_from_pos(ponteiro - resposta.rect.min);
    let Some(url) = ligacao_no_indice(&fluxo.ligacoes, cursor.index) else { return };
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    resposta.clone().on_hover_text(url);
    if resposta.clicked() {
        on_link(url);
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/paragrafo-fluido-selecao-continua.rs"]
mod paragrafo_fluido_selecao_continua;
