//! O Markdown da resposta desenhado em egui (`ChatMarkdown.tsx`): blocos, trechos em linha e links.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ChatMarkdown.tsx).

use super::*;

#[cfg(test)]
pub(in crate::desktop) fn text_format(size: f32, strong: bool, italic: bool, strike: bool) -> egui::text::TextFormat {
    egui::text::TextFormat {
        font_id: if strong { font(size, "dm-bold") } else { FontId::proportional(size) },
        color: c_ink(),
        italics: italic,
        strikethrough: if strike { Stroke::new(1.0_f32, c_ink()) } else { Stroke::NONE },
        ..Default::default()
    }
}

#[cfg(test)]
pub(in crate::desktop) fn push_inline(job: &mut egui::text::LayoutJob, inlines: &[Inline], size: f32, strong: bool, italic: bool, strike: bool) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => job.append(text, 0.0, text_format(size, strong, italic, strike)),
            Inline::Bold(inner) => push_inline(job, inner, size, true, italic, strike),
            Inline::Italic(inner) => push_inline(job, inner, size, strong, true, strike),
            Inline::Strike(inner) => push_inline(job, inner, size, strong, italic, true),
            Inline::Code(code) => job.append(
                code,
                0.0,
                egui::text::TextFormat {
                    font_id: FontId::monospace(size - 1.5),
                    color: crate::tema::c_md().codigo_fg,
                    background: crate::tema::c_md().codigo_bg,
                    ..Default::default()
                },
            ),
            Inline::Math { tex, .. } => job.append(&crate::t3::formulas::to_unicode(tex), 0.0, text_format(size, strong, italic, strike)),
            Inline::Link { text, .. } => job.append(
                text,
                0.0,
                egui::text::TextFormat {
                    font_id: FontId::proportional(size),
                    color: crate::tema::c_link(),
                    underline: Stroke::new(1.0_f32, crate::tema::c_link()),
                    ..Default::default()
                },
            ),
            Inline::LineBreak => job.append("\n", 0.0, text_format(size, strong, italic, strike)),
        }
    }
}

/// Uma linha de texto com negrito, itálico, riscado, código e links já formatados.
#[cfg(test)]
pub(in crate::desktop) fn inline_job(inlines: &[Inline], size: f32, strong: bool) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    push_inline(&mut job, inlines, size, strong, false, false);
    job
}

pub(in crate::desktop) fn push_inline_widgets(ui: &mut Ui, inlines: &[Inline], size: f32, strong: bool, italic: bool, strike: bool, on_link: &mut dyn FnMut(&str)) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => {
                let mut rich = RichText::new(text).color(c_ink());
                rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
                if italic { rich = rich.italics(); }
                if strike { rich = rich.strikethrough(); }
                ui.add(egui::Label::new(rich).selectable(true).wrap());
            }
            Inline::Bold(inner) => push_inline_widgets(ui, inner, size, true, italic, strike, on_link),
            Inline::Italic(inner) => push_inline_widgets(ui, inner, size, strong, true, strike, on_link),
            Inline::Strike(inner) => push_inline_widgets(ui, inner, size, strong, italic, true, on_link),
            Inline::Code(code) => {
                let rich = RichText::new(code).monospace().size(size - 1.5).color(crate::tema::c_md().codigo_fg).background_color(crate::tema::c_md().codigo_bg);
                ui.add(egui::Label::new(rich).selectable(true).wrap());
            }
            Inline::Math { tex, .. } => {
                let rich = RichText::new(crate::t3::formulas::to_unicode(tex)).size(size).color(c_ink());
                ui.add(egui::Label::new(rich).selectable(true).wrap());
            }
            Inline::Link { text, url } => {
                let mut rich = RichText::new(text).color(crate::tema::c_link()).underline();
                rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
                if italic { rich = rich.italics(); }
                if strike { rich = rich.strikethrough(); }
                let response = ui.add(egui::Label::new(rich).sense(Sense::click()).wrap()).on_hover_text(url);
                if response.clicked() { on_link(url); }
            }
            Inline::LineBreak => { ui.end_row(); }
        }
    }
}

pub(in crate::desktop) fn inline_label_with_links(ui: &mut Ui, inlines: &[Inline], size: f32, strong: bool, on_link: &mut dyn FnMut(&str)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        push_inline_widgets(ui, inlines, size, strong, false, false, on_link);
    });
}

/// O Markdown das respostas, no desenho do t3code: títulos, parágrafos, listas aninhadas e de tarefas, blocos de
/// código com a linguagem e o botão de copiar, citações, tabelas e régua. A leitura do texto é de
/// `crate::t3::markdown`, que aceita Markdown pela metade enquanto a resposta chega.
pub(in crate::desktop) fn markdown(ui: &mut Ui, text: &str, on_link: &mut dyn FnMut(&str)) {
    blocks_ui(ui, &md::parse_cached(text), on_link);
}

/// Espaço entre blocos; dentro de item de lista é zero, como no T3 (`li` quase colado ao próximo).
const ESPACO_ENTRE_BLOCOS: f32 = 4.0;
const ESPACO_NA_LISTA: f32 = 0.0;

pub(in crate::desktop) fn blocks_ui(ui: &mut Ui, blocks: &[Block], on_link: &mut dyn FnMut(&str)) {
    blocks_ui_com_espaco(ui, blocks, on_link, ESPACO_ENTRE_BLOCOS);
}

pub(in crate::desktop) fn blocks_ui_com_espaco(ui: &mut Ui, blocks: &[Block], on_link: &mut dyn FnMut(&str), espaco: f32) {
    for block in blocks {
        match block {
            Block::Heading { level, text } => {
                ui.add_space(espaco::LINHA);
                let size = match level {
                    1 => 20.0,
                    2 => 18.0,
                    3 => tipo::TITULO_SECAO,
                    _ => tipo::CORPO,
                };
                inline_label_with_links(ui, text, size, true, on_link);
            }
            Block::Paragraph(text) => inline_label_with_links(ui, text, tipo::LEITURA, false, on_link),
            Block::List { ordered, start, items } => {
                let espaco_anterior = ui.spacing().item_spacing.y;
                ui.spacing_mut().item_spacing.y = espaco::XS - 1.0; // o t3code usa 4 px; o teste de compactação da lista (< 25 px por item) segura aqui
                for (index, item) in items.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let (rect, _) = ui.allocate_exact_size(vec2(espaco::XL - espaco::XS, 21.0), Sense::hover());
                        match item.checked {
                            Some(done) => {
                                let mark = Rect::from_center_size(rect.center(), Vec2::splat(13.0));
                                ui.painter().rect_stroke(mark, 3, Stroke::new(1.2_f32, c_muted()), StrokeKind::Inside);
                                if done {
                                    super::icones::icon(ui.painter(), mark.shrink(1.5), super::icones::Icon::Check, c_destaque_texto());
                                }
                            }
                            None if *ordered => {
                                ui.painter().text(rect.right_center() - vec2(6.0, 0.0), Align2::RIGHT_CENTER, format!("{}.", *start + index as u64), FontId::proportional(14.5), c_muted());
                            }
                            None => {
                                // Na altura do meio da primeira linha do texto (o centro da caixa ficava acima dele).
                                ui.painter().circle_filled(rect.center() + vec2(-2.0, 2.5), 2.2, c_muted());
                            }
                        }
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = espaco::XXS;
                            blocks_ui_com_espaco(ui, &item.blocks, on_link, ESPACO_NA_LISTA);
                        });
                    });
                }
                ui.spacing_mut().item_spacing.y = espaco_anterior;
            }
            Block::CodeBlock { lang, code, .. } => {
                Frame::new().fill(crate::tema::c_md().bloco_bg).corner_radius(raio::CONTROLE).stroke(Stroke::new(1.0_f32, c_line())).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if lang.is_empty() { "código" } else { lang.as_str() }).monospace().size(tipo::META).color(c_muted()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if small_btn(ui, "Copiar").clicked() {
                                ui.ctx().copy_text(code.clone());
                            }
                            super::recursos::html_button(ui, lang, code);
                        });
                    });
                    egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(code.trim_end()).monospace().size(tipo::MONO).color(c_ink())).selectable(true).extend());
                    });
                });
            }
            Block::Quote(inner) => {
                let response = Frame::new()
                    .inner_margin(Margin { left: 14, right: 0, top: 0, bottom: 0 })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        blocks_ui(ui, inner, on_link);
                    })
                    .response;
                let bar = Rect::from_min_max(response.rect.left_top(), pos2(response.rect.left() + 3.0, response.rect.bottom()));
                ui.painter().rect_filled(bar, 2, c_muted().gamma_multiply(0.45));
            }
            Block::Table { header, rows, .. } => {
                egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                    egui::Grid::new(ui.next_auto_id()).striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                        for cell in header {
                            inline_label_with_links(ui, cell, 14.0, true, on_link);
                        }
                        ui.end_row();
                        for row in rows {
                            for cell in row {
                                inline_label_with_links(ui, cell, 14.0, false, on_link);
                            }
                            ui.end_row();
                        }
                    });
                });
            }
            Block::Math(tex) => {
                let rendered = crate::t3::formulas::to_unicode(tex);
                Frame::new().fill(crate::tema::c_md().formula_bg).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                        ui.centered_and_justified(|ui| { ui.add(egui::Label::new(RichText::new(rendered).size(17.0).color(c_ink())).selectable(true)); });
                    });
                });
            }
            Block::Rule => {
                ui.separator();
            }
        }
        if espaco > 0.0 { ui.add_space(espaco); }
    }
}
