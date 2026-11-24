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
    // ENCAIXE: o desenho de chip, host, thread, <br> e <kbd> está em markdown_vista.
    let mut i = 0;
    while i < inlines.len() {
        i += super::markdown_vista::empurrar(ui, inlines, i, size, strong, italic, strike, on_link);
    }
}

pub(in crate::desktop) fn inline_label_with_links(ui: &mut Ui, inlines: &[Inline], size: f32, strong: bool, on_link: &mut dyn FnMut(&str)) {
    // Integração v0.1.7: texto simples flui num galley só (c-polimento); link, chip de arquivo/thread, <kbd> e <br>
    // passam pelo desenho de chips do a-markdown (`markdown_vista::empurrar`).
    if precisa_de_widgets(inlines) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            push_inline_widgets(ui, inlines, size, strong, false, false, on_link);
        });
    } else {
        super::paragrafo_fluido::mostrar(ui, inlines, size, strong, on_link);
    }
}

fn precisa_de_widgets(inlines: &[Inline]) -> bool {
    inlines.iter().any(|i| match i {
        Inline::Link { .. } => true,
        Inline::Text(t) => t.contains('<'),
        Inline::Bold(v) | Inline::Italic(v) | Inline::Strike(v) => precisa_de_widgets(v),
        _ => false,
    })
}

/// O Markdown das respostas, no desenho do t3code: títulos, parágrafos, listas aninhadas e de tarefas, blocos de
/// código com a linguagem e o botão de copiar, citações, tabelas e régua. A leitura do texto é de
/// `crate::t3::markdown`, que aceita Markdown pela metade enquanto a resposta chega.
pub(in crate::desktop) fn markdown(ui: &mut Ui, text: &str, on_link: &mut dyn FnMut(&str)) {
    let blocks = md::parse_cached(text);
    super::markdown_vista::preparar(ui, &blocks);
    blocks_ui(ui, &blocks, on_link);
    super::markdown_vista::dialogos(ui, text);
}

/// Espaço entre blocos; dentro de item de lista é zero, como no T3 (`li` quase colado ao próximo).
const ESPACO_ENTRE_BLOCOS: f32 = 4.0;
const ESPACO_NA_LISTA: f32 = 0.0;

pub(in crate::desktop) fn blocks_ui(ui: &mut Ui, blocks: &[Block], on_link: &mut dyn FnMut(&str)) {
    blocks_ui_com_espaco(ui, blocks, on_link, ESPACO_ENTRE_BLOCOS);
}

pub(in crate::desktop) fn blocks_ui_com_espaco(ui: &mut Ui, blocks: &[Block], on_link: &mut dyn FnMut(&str), espaco: f32) {
    for block in blocks {
        let topo_do_bloco = ui.cursor().top(); // T3 #41184: a conversa ancora a leitura no bloco (posicao_de_leitura)
        match block {
            Block::Heading { level, text } => {
                ui.add_space(espaco::LINHA);
                let ancora = super::markdown_vista::reservar_id(ui, &md::to_plain(text));
                let size = crate::t3::markdown_conversa::tamanho_titulo(*level);
                super::markdown_vista::visto(ui, &format!("h{level}:{size}"));
                let resposta = ui.push_id(&ancora, |ui| inline_label_with_links(ui, text, size, true, on_link)).response;
                super::markdown_vista::guardar_ancora(ui, &ancora, resposta.rect);
            }
            Block::Paragraph(text) => {
                if !super::video_ui::paragrafo(ui, text, on_link) {
                    inline_label_with_links(ui, text, tipo::LEITURA, false, on_link);
                }
            }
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
            Block::CodeBlock { lang, code, .. } => codigo_ui(ui, lang, code), // cerca, mermaid e quadro HTML entram em codigo_ui
            Block::Quote(inner) => {
                let alerta = crate::t3::markdown_blocos::alerta(inner);
                let (corpo, titulo) = match &alerta {
                    Some((tipo_alerta, corpo)) => (corpo.as_slice(), Some(tipo_alerta.titulo())),
                    None => (inner.as_slice(), None),
                };
                let response = Frame::new()
                    .inner_margin(Margin { left: 14, right: 0, top: 0, bottom: 0 })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if let Some(titulo) = titulo {
                            ui.label(bold(titulo, tipo::CONTROLE, c_ink()));
                        }
                        blocks_ui(ui, corpo, on_link);
                    })
                    .response;
                let bar = Rect::from_min_max(response.rect.left_top(), pos2(response.rect.left() + 3.0, response.rect.bottom()));
                ui.painter().rect_filled(bar, 2, if titulo.is_some() { c_ink().gamma_multiply(0.7) } else { c_muted().gamma_multiply(0.45) });
            }
            Block::Table { header, align, rows } => {
                let id = ui.next_auto_id();
                egui::ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
                    egui::Grid::new(id).striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                        let celula = |ui: &mut Ui, i: usize, cell: &Vec<md::Inline>, negrito: bool, on_link: &mut dyn FnMut(&str)| {
                            let lado = match align.get(i).copied().unwrap_or(md::Align::None) {
                                md::Align::Right => Align::Max,
                                md::Align::Center => Align::Center,
                                _ => Align::Min,
                            };
                            ui.with_layout(Layout::top_down(lado), |ui| inline_label_with_links(ui, cell, 14.0, negrito, on_link));
                        };
                        for (i, cell) in header.iter().enumerate() {
                            celula(ui, i, cell, true, on_link);
                        }
                        ui.end_row();
                        for row in rows {
                            for (i, cell) in row.iter().enumerate() {
                                celula(ui, i, cell, false, on_link);
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if small_btn(ui, "Copiar Markdown").clicked() {
                        ui.ctx().copy_text(crate::t3::markdown_blocos::tabela_markdown(header, align, rows));
                    }
                    if small_btn(ui, "Copiar CSV").clicked() {
                        ui.ctx().copy_text(crate::t3::markdown_blocos::tabela_csv(header, rows));
                    }
                    // T3 #33286: "Copiar como HTML" leva uma tabela de verdade para e-mail, documento e wiki.
                    let chave = format!("{:?}", ui.id());
                    if small_btn(ui, crate::desktop::copia_html::rotulo(ui.ctx(), &chave, "Copiar HTML")).clicked() {
                        crate::desktop::copia_html::copiar(ui.ctx(), &chave, crate::t3::markdown_blocos::tabela_html(header, align, rows));
                    }
                });
            }
            Block::Math(tex) => {
                if super::formula_ui::tentar(ui, tex) {
                    if espaco > 0.0 { ui.add_space(espaco); }
                    continue;
                }
                let rendered = crate::t3::formulas::to_unicode(tex);
                Frame::new().fill(crate::tema::c_md().formula_bg).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                        ui.centered_and_justified(|ui| { ui.add(egui::Label::new(RichText::new(rendered).size(17.0).color(c_ink())).selectable(true)); });
                    });
                });
            }
            Block::Details { summary, open, body } => {
                egui::CollapsingHeader::new(bold(summary, tipo::CONTROLE, c_ink()))
                    .id_salt(("md_details", summary.as_str(), body.len()))
                    .default_open(*open)
                    .show(ui, |ui| blocks_ui(ui, body, on_link));
            }
            Block::Image { alt, url } => {
                if crate::t3::markdown_conversa::eh_video(url) {
                    super::markdown_vista::video(ui, alt, url, on_link);
                } else {
                    imagem_ui(ui, alt, url, on_link);
                }
            }
            Block::Rule => {
                ui.separator();
            }
        }
        crate::t3::posicao_de_leitura::anotar_bloco(ui.ctx(), topo_do_bloco, ui.cursor().top());
        if espaco > 0.0 { ui.add_space(espaco); }
    }
}

/// A pasta do projeto da conversa que está sendo desenhada (para imagens com caminho relativo).
pub(in crate::desktop) fn pasta_do_markdown_id() -> egui::Id {
    egui::Id::new("markdown-pasta-do-projeto")
}

/// Imagem local PNG do Markdown (`ChatMarkdownMedia.tsx`): até 480 px de largura, borda fina, clique abre no visualizador.
/// Endereço remoto não é baixado (sem rede na tela): vira link com o texto alternativo.
fn imagem_ui(ui: &mut Ui, alt: &str, url: &str, on_link: &mut dyn FnMut(&str)) {
    let cwd = ui.data(|d| d.get_temp::<String>(pasta_do_markdown_id())).unwrap_or_default();
    let caminho = match crate::t3::markdown::resolve_link_target(url, &cwd) {
        Some(crate::t3::markdown::LinkTarget::Editor { path, .. }) => Some(path),
        _ => None,
    };
    let id = egui::Id::new(("md-imagem", url, &cwd));
    let textura = caminho.as_ref().and_then(|p| {
        if let Some(pronta) = ui.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
            return pronta;
        }
        let carregada = crate::t3::markdown_blocos::decodificar_png(p).map(|(tam, rgba)| ui.ctx().load_texture(format!("md-{url}"), egui::ColorImage::from_rgba_unmultiplied(tam, &rgba), egui::TextureOptions::LINEAR));
        ui.data_mut(|d| d.insert_temp(id, carregada.clone()));
        carregada
    });
    match textura {
        Some(t) => {
            let natural = t.size_vec2();
            let largura = natural.x.min(ui.available_width().min(480.0)).max(1.0);
            let tam = vec2(largura, natural.y * largura / natural.x.max(1.0));
            let resposta = ui.add(egui::Image::new((t.id(), tam)).corner_radius(raio::CONTROLE).sense(Sense::click())).on_hover_text(if alt.is_empty() { url } else { alt });
            ui.painter().rect_stroke(resposta.rect, raio::CONTROLE, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
            if resposta.clicked() {
                super::markdown_vista::ampliar(ui, url, alt);
            }
        }
        None => {
            let rotulo = if alt.is_empty() { url } else { alt };
            let resposta = ui.add(egui::Label::new(RichText::new(format!("Imagem: {rotulo}")).color(crate::tema::c_link()).underline()).sense(Sense::click()).wrap()).on_hover_text(url);
            super::markdown_vista::visto_rect(ui, &format!("Imagem: {rotulo}"), resposta.rect);
            if resposta.clicked() {
                super::markdown_vista::ampliar(ui, url, alt);
                on_link(url);
            }
        }
    }
}

fn cor_do_tom(tom: crate::t3::realce::Tom) -> Color32 {
    use crate::t3::realce::Tom;
    match tom {
        Tom::Palavra | Tom::Tipo => c_ink(),
        Tom::Normal => mix(c_ink(), c_muted(), 0.3),
        Tom::Texto => mix(c_ink(), c_muted(), 0.55),
        Tom::Numero => mix(c_ink(), c_muted(), 0.45),
        Tom::Comentario | Tom::Pontuacao => c_muted(),
        Tom::Adicao => crate::tema::c_add_fg(),
        Tom::Remocao => crate::tema::c_del_fg(),
        Tom::Cabecalho => c_muted(),
    }
}

/// O código com realce em tons de cinza, "Mostrar mais" nos blocos longos e quebra de linha opcional.
fn codigo_ui(ui: &mut Ui, lang: &str, code: &str) {
    use crate::t3::{markdown_blocos as blocos, realce};
    let cerca = crate::t3::markdown_conversa::cerca(lang);
    let lang = cerca.linguagem.clone();
    let id = ui.next_auto_id();
    let (aberto, quebra) = ui.data(|d| d.get_temp::<(bool, bool)>(id)).unwrap_or((false, false));
    let mut estado = (aberto, quebra);
    Frame::new().fill(crate::tema::c_md().bloco_bg).corner_radius(raio::CONTROLE).stroke(Stroke::new(1.0_f32, c_line())).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            super::markdown_vista::rotulo_da_cerca(ui, &cerca);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if small_btn(ui, "Copiar").clicked() {
                    ui.ctx().copy_text(code.to_owned());
                }
                if small_btn(ui, if quebra { "Sem quebra" } else { "Quebrar linhas" }).clicked() {
                    estado.1 = !estado.1;
                }
                super::markdown_vista::botoes_da_cerca(ui, &cerca, code);
                super::recursos::html_button(ui, &lang, code);
            });
        });
        if super::markdown_vista::diagrama_aberto(ui, code) {
            super::markdown_vista::desenhar_diagrama(ui, code);
            ui.data_mut(|d| d.insert_temp(id, estado));
            return;
        }
        let linhas = realce::linhas(&lang, code.trim_end());
        let total = linhas.len();
        let mostrar = blocos::linhas_visiveis(total, aberto);
        let mut job = egui::text::LayoutJob::default();
        let fonte = FontId::monospace(tipo::MONO);
        for (n, linha) in linhas.iter().take(mostrar).enumerate() {
            for (tom, texto) in linha {
                let mut formato = egui::text::TextFormat::simple(fonte.clone(), cor_do_tom(*tom));
                formato.italics = *tom == realce::Tom::Comentario;
                job.append(texto, 0.0, formato);
            }
            if n + 1 < mostrar {
                job.append("
", 0.0, egui::text::TextFormat::simple(fonte.clone(), c_ink()));
            }
        }
        if quebra {
            job.wrap.max_width = ui.available_width();
            ui.add(egui::Label::new(job).selectable(true).wrap());
        } else {
            egui::ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
                ui.add(egui::Label::new(job).selectable(true).extend());
            });
        }
        if total > mostrar || (aberto && total > blocos::LINHAS_ANTES_DE_RECOLHER + 4) {
            let rotulo = if aberto { "Mostrar menos".to_owned() } else { format!("Mostrar mais {} linhas", total - mostrar) };
            if small_btn(ui, &rotulo).clicked() {
                estado.0 = !estado.0;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, estado));
}
