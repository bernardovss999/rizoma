//! O mapa de esteiras organizado e o painel de configuração do bot escolhido.
//!
//! O mapa é um diagrama de fluxo em duas colunas (ver `crate::esteiras::flow_map`): à esquerda quem entrega, à
//! direita quem recebe, com uma fita por esteira. Clicar num bot destaca só as fitas dele e abre o painel ao lado,
//! onde dá para configurar o bot (modelo e esforço, chat novo), criar e editar rotinas e ligar a outro bot.

use super::esteiras_view::{Confirm, Creator};
use super::*;
use crate::esteiras::flow_map;
use crate::fontes::{BotInfo, describe_schedule};

/// O que está sendo editado no painel do bot.
pub(super) struct BotCfg {
    pub id: String,
    pub model: String,
    pub effort: String,
}

/// Os esforços mais comuns; o OpenBot recusa (com aviso) o que o modelo escolhido não aceitar.
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn effort_pt(effort: &str) -> &str {
    match effort {
        "minimal" => "mínimo",
        "low" => "baixo",
        "medium" => "médio",
        "high" => "alto",
        "xhigh" => "muito alto",
        "max" => "máximo",
        "" => "padrão",
        other => other,
    }
}

/// Uma fita entre as duas colunas: uma curva cúbica, sem a malha de triângulos que serrilhava a borda.
fn ribbon_curve(x0: f32, x1: f32, left: (f32, f32), right: (f32, f32), color: Color32, focused: bool) -> egui::Shape {
    let mid = |(a, b): (f32, f32)| (a + b) * 0.5;
    let span = |(a, b): (f32, f32)| (b - a).abs();
    let width = ((span(left) + span(right)) * 0.5).clamp(1.6, if focused { 10.0 } else { 2.2 });
    let (y0, y1) = (mid(left), mid(right));
    let dx = (x1 - x0) * 0.45;
    let points = [pos2(x0, y0), pos2(x0 + dx, y0), pos2(x1 - dx, y1), pos2(x1, y1)];
    egui::Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        Stroke::new(width, color),
    ))
}

impl Desktop {
    fn pick_bot(&mut self, fontes: &Fontes, id: &str) {
        if self.map_pick.as_deref() == Some(id) {
            self.map_pick = None;
            self.bot_cfg = None;
            return;
        }
        self.map_pick = Some(id.to_owned());
        self.bot_cfg = fontes.bots.iter().find(|b| b.id == id).map(|b| BotCfg {
            id: b.id.clone(),
            model: b.model.clone(),
            effort: b.effort.clone(),
        });
    }

    /// O mapa e, com um bot escolhido, o painel dele ao lado.
    pub(super) fn flow_section(&mut self, ui: &mut Ui, fontes: &Fontes) {
        let width = ui.available_width();
        let side = if self.map_pick.is_some() { (width * 0.36).clamp(350.0, 460.0) } else { 0.0 };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width - side - if side > 0.0 { 14.0 } else { 0.0 });
                self.flow_canvas(ui, fontes);
                let quiet: Vec<BotInfo> = fontes
                    .bots
                    .iter()
                    .filter(|b| !fontes.chains.iter().any(|c| c.from == b.id || c.to == b.id))
                    .cloned()
                    .collect();
                if !quiet.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Sem esteira em 30 dias:").size(12.5).color(c_muted()));
                        for bot in quiet {
                            if chip(ui, &bot.name, self.map_pick.as_deref() == Some(bot.id.as_str())).clicked() {
                                self.pick_bot(fontes, &bot.id);
                            }
                        }
                    });
                }
            });
            if side > 0.0 {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.bot_panel(ui, fontes);
                });
            }
        });
    }

    fn flow_canvas(&mut self, ui: &mut Ui, fontes: &Fontes) {
        let chains: Vec<(String, String, u32)> = fontes.chains.iter().map(|c| (c.from.clone(), c.to.clone(), c.count)).collect();
        if chains.is_empty() {
            card(ui, |ui| {
                gravuras::vazio(ui, gravuras::Placa::Rede, RichText::new("Nenhuma mensagem entre bots nos últimos 30 dias. Escolha um bot abaixo para configurar.").color(c_muted()));
            });
            return;
        }
        let count = {
            let mut ids: Vec<&str> = chains.iter().flat_map(|c| [c.0.as_str(), c.1.as_str()]).collect();
            ids.sort_unstable();
            ids.dedup();
            ids.len()
        };
        let top_pad = 52.0;
        let height = (count as f32 * 46.0).max(360.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height + top_pad + 38.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 16, NAVY);
        let (lanes, ribbons) = flow_map(&chains, rect.top() + top_pad, height, 8.0, 34.0);
        let label_w = (rect.width() * 0.24).clamp(150.0, 230.0);
        let bar_w = 7.0;
        let left_bar = rect.left() + 18.0 + label_w;
        let right_bar = rect.right() - 18.0 - label_w - bar_w;
        painter.text(pos2(rect.left() + 18.0, rect.top() + 26.0), Align2::LEFT_CENTER, "Quem entrega", font(17.0, "space"), PAPER);
        painter.text(pos2(rect.right() - 18.0, rect.top() + 26.0), Align2::RIGHT_CENTER, "Quem recebe", font(17.0, "space"), crate::tema::papeis_lateral().destaque);
        painter.text(
            pos2(rect.center().x, rect.top() + 26.0),
            Align2::CENTER_CENTER,
            "mensagens de um bot para outro · 30 dias",
            FontId::proportional(12.5),
            PALE.gamma_multiply(0.8),
        );
        // Interações antes do desenho, para saber o bot sob o ponteiro.
        let mut hovered = None;
        let mut clicked = None;
        let mut hits = Vec::new();
        for (index, lane) in lanes.iter().enumerate() {
            let left = Rect::from_min_max(pos2(rect.left() + 10.0, lane.y0), pos2(left_bar + bar_w, lane.y1));
            let right = Rect::from_min_max(pos2(right_bar, lane.y0), pos2(rect.right() - 10.0, lane.y1));
            for (side, area) in [(0, left), (1, right)] {
                let response = ui.interact(area, ui.id().with(("faixa", index, side)), Sense::click());
                if response.hovered() {
                    hovered = Some(index);
                }
                if response.clicked() {
                    clicked = Some(lane.id.clone());
                }
                hits.push((index, response));
            }
        }
        let picked = self.map_pick.as_ref().and_then(|id| lanes.iter().position(|l| &l.id == id));
        let focus = hovered.or(picked);
        let mut shown: Vec<_> = ribbons.clone();
        if let Some(f) = focus {
            shown.retain(|ribbon| ribbon.from == f || ribbon.to == f);
        }
        shown.sort_by(|a, b| b.count.cmp(&a.count));
        let cap = if focus.is_some() { 8 } else { 12 };
        let hidden = shown.len().saturating_sub(cap);
        shown.truncate(cap);
        for ribbon in &shown {
            let outgoing = focus == Some(ribbon.from);
            let color = if focus.is_none() {
                crate::tema::papeis_lateral().destaque.gamma_multiply(0.22)
            } else if outgoing {
                crate::tema::papeis_lateral().destaque.gamma_multiply(0.78)
            } else {
                crate::tema::papeis_lateral().aviso.gamma_multiply(0.72)
            };
            painter.add(ribbon_curve(left_bar + bar_w, right_bar, ribbon.left, ribbon.right, color, focus.is_some()));
        }
        if hidden > 0 {
            painter.text(
                pos2(rect.center().x, rect.bottom() - 18.0),
                Align2::CENTER_CENTER,
                format!("+{hidden} outras"),
                FontId::proportional(12.0),
                PALE,
            );
        }
        // Os números só nas fitas desenhadas do bot em foco.
        if let Some(f) = focus {
            for ribbon in shown.iter().filter(|r| r.from == f || r.to == f) {
                let outgoing = ribbon.from == f;
                let (x, span) = if outgoing { (right_bar - 22.0, ribbon.right) } else { (left_bar + bar_w + 22.0, ribbon.left) };
                let galley = painter.layout_no_wrap(ribbon.count.to_string(), font(11.5, "dm-bold"), c_sobre_destaque());
                let pill = Rect::from_center_size(pos2(x, (span.0 + span.1) / 2.0), galley.size() + vec2(10.0, 4.0));
                painter.rect_filled(pill, 8, if outgoing { crate::tema::papeis_lateral().destaque } else { crate::tema::papeis_lateral().aviso });
                painter.galley(pill.center() - galley.size() / 2.0, galley, c_sobre_destaque());
            }
        }
        for (index, lane) in lanes.iter().enumerate() {
            let related = focus.is_none_or(|f| f == index || ribbons.iter().any(|r| (r.from == f && r.to == index) || (r.to == f && r.from == index)));
            let alpha = if related { 1.0 } else { 0.35 };
            let bot = fontes.bots.iter().find(|b| b.id == lane.id);
            let name = fontes.bot_label(&lane.id);
            let logo = bot.map(|b| crate::ecosystem::vendor(&b.model).1).unwrap_or(crate::ecosystem::Logo::Initial('?'));
            let mid = (lane.y0 + lane.y1) / 2.0;
            let selected = picked == Some(index);
            if selected || hovered == Some(index) {
                let band = Rect::from_min_max(pos2(rect.left() + 8.0, lane.y0 - 2.0), pos2(rect.right() - 8.0, lane.y1 + 2.0));
                painter.rect_filled(band, 8, PAPER.gamma_multiply(if selected { 0.08 } else { 0.04 }));
            }
            let name_font = font(13.5, "dm-bold");
            let fit = |text: &str, max: f32| -> String {
                let mut text = text.to_owned();
                while text.chars().count() > 4 && painter.layout_no_wrap(text.clone(), name_font.clone(), PAPER).size().x > max {
                    text = format!("{}…", text.chars().take(text.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                }
                text
            };
            // Esquerda: logo, nome, quanto entregou, barra.
            let tile = Rect::from_center_size(pos2(rect.left() + 18.0 + 13.0, mid), Vec2::splat(26.0));
            crate::ecosystem::draw_logo(&painter, &self.logos, logo, tile, alpha);
            painter.text(pos2(tile.right() + 9.0, mid), Align2::LEFT_CENTER, fit(&name, label_w - 80.0), name_font.clone(), PAPER.gamma_multiply(alpha));
            if lane.sent > 0 {
                painter.text(pos2(left_bar - 8.0, mid), Align2::RIGHT_CENTER, lane.sent.to_string(), FontId::proportional(12.5), PALE.gamma_multiply(alpha));
                painter.rect_filled(Rect::from_min_max(pos2(left_bar, lane.y0), pos2(left_bar + bar_w, lane.y1)), 3, crate::tema::papeis_lateral().destaque.gamma_multiply(alpha));
            } else {
                painter.rect_filled(Rect::from_min_max(pos2(left_bar, lane.y0), pos2(left_bar + bar_w, lane.y1)), 3, PALE.gamma_multiply(0.12));
            }
            // Direita: barra, quanto recebeu, nome, logo.
            if lane.received > 0 {
                painter.rect_filled(Rect::from_min_max(pos2(right_bar, lane.y0), pos2(right_bar + bar_w, lane.y1)), 3, crate::tema::papeis_lateral().destaque.gamma_multiply(alpha));
                painter.text(pos2(right_bar + bar_w + 8.0, mid), Align2::LEFT_CENTER, lane.received.to_string(), FontId::proportional(12.5), PALE.gamma_multiply(alpha));
            } else {
                painter.rect_filled(Rect::from_min_max(pos2(right_bar, lane.y0), pos2(right_bar + bar_w, lane.y1)), 3, PALE.gamma_multiply(0.12));
            }
            let tile = Rect::from_center_size(pos2(rect.right() - 18.0 - 13.0, mid), Vec2::splat(26.0));
            crate::ecosystem::draw_logo(&painter, &self.logos, logo, tile, alpha);
            painter.text(pos2(tile.left() - 9.0, mid), Align2::RIGHT_CENTER, fit(&name, label_w - 80.0), name_font, PAPER.gamma_multiply(alpha));
        }
        for (index, response) in hits {
            let lane = &lanes[index];
            response.on_hover_text(format!(
                "{} entregou {} e recebeu {} mensagens. Clique para configurar.",
                fontes.bot_label(&lane.id),
                lane.sent,
                lane.received
            ));
        }
        painter.text(
            rect.left_bottom() + vec2(18.0, -10.0),
            Align2::LEFT_BOTTOM,
            "Clique num bot: em menta o que ele entrega, em laranja o que ele recebe.",
            FontId::proportional(12.0),
            PALE.gamma_multiply(0.8),
        );
        if let Some(id) = clicked {
            if fontes.bots.iter().any(|b| b.id == id) {
                self.pick_bot(fontes, &id);
            } else {
                self.notice("Este bot foi removido do OpenBot; só o histórico dele aparece no mapa.", false);
            }
        }
    }

    /// Configurar o bot escolhido: modelo, esforço, chat novo, rotinas e ligações.
    fn bot_panel(&mut self, ui: &mut Ui, fontes: &Fontes) {
        let Some(id) = self.map_pick.clone() else {
            return;
        };
        let Some(bot) = fontes.bots.iter().find(|b| b.id == id).cloned() else {
            self.map_pick = None;
            return;
        };
        let mut close = false;
        Frame::new()
            .fill(c_card())
            .stroke(Stroke::new(1.0_f32, c_destaque_texto().gamma_multiply(0.7)))
            .corner_radius(CONTROL_RADIUS)
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                    crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::vendor(&bot.model).1, tile, 1.0);
                    ui.vertical(|ui| {
                        ui.label(display(&bot.name, 23.0, c_ink()));
                        if !bot.title.is_empty() {
                            ui.label(RichText::new(&bot.title).size(12.5).color(c_muted()));
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, "Conversar no Início").clicked() {
                        self.target = Some(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
                        self.current = None;
                        self.page = Page::Home;
                    }
                    if secondary(ui, "Fechar").clicked() {
                        close = true;
                    }
                });
                ui.separator();
                ui.label(bold("Configuração", 16.0, c_ink()));
                ui.label(
                    RichText::new(format!(
                        "Agora: {} · esforço {} · runtime {}",
                        crate::ecosystem::pretty(&bot.model),
                        effort_pt(&bot.effort),
                        if bot.provider.is_empty() { "sem dado" } else { &bot.provider }
                    ))
                    .size(13.0)
                    .color(c_muted()),
                );
                if let Some(cfg) = self.bot_cfg.as_mut().filter(|c| c.id == bot.id) {
                    let mut models: Vec<String> = fontes
                        .bots
                        .iter()
                        .filter(|b| b.provider == bot.provider)
                        .map(|b| b.model.clone())
                        .chain(fontes.usage.iter().filter(|u| u.provider == bot.provider).map(|u| u.model.clone()))
                        .chain(std::iter::once(bot.model.clone()))
                        .filter(|m| !m.is_empty())
                        .collect();
                    models.sort();
                    models.dedup();
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Modelo");
                        egui::ComboBox::from_id_salt(("cfg-modelo", &bot.id))
                            .selected_text(crate::ecosystem::pretty(&cfg.model))
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for model in &models {
                                    ui.selectable_value(&mut cfg.model, model.clone(), crate::ecosystem::pretty(model));
                                }
                            });
                        ui.add(egui::TextEdit::singleline(&mut cfg.model).margin(Margin::symmetric(10, 7)).hint_text("id do modelo").desired_width(150.0))
                            .on_hover_text("Ou escreva o identificador de outro modelo deste runtime.");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Esforço");
                        let mut efforts: Vec<&str> = EFFORTS.to_vec();
                        let seen: Vec<String> = fontes.bots.iter().filter(|b| b.provider == bot.provider).map(|b| b.effort.clone()).collect();
                        for effort in &seen {
                            if !effort.is_empty() && !efforts.contains(&effort.as_str()) {
                                efforts.push(effort);
                            }
                        }
                        for effort in efforts {
                            if chip(ui, effort_pt(effort), cfg.effort == effort).clicked() {
                                cfg.effort = effort.to_owned();
                            }
                        }
                    });
                    let changed = cfg.model.trim() != bot.model || cfg.effort != bot.effort;
                    let (model, effort) = (cfg.model.trim().to_owned(), cfg.effort.clone());
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled_ui(changed && !model.is_empty(), |ui| primary(ui, "Aplicar")).inner.clicked() {
                            self.confirm = Some(Confirm::Settings { bot: bot.clone(), model, effort });
                        }
                        if secondary(ui, "Chat novo")
                            .on_hover_text("O bot esquece a conversa atual. A configuração, as rotinas e as memórias ficam.")
                            .clicked()
                        {
                            self.confirm = Some(Confirm::NewChat(bot.clone()));
                        }
                    });
                }
                ui.label(RichText::new("Aplicar e Chat novo usam direto a API local do OpenBot, com confirmação.").size(12.0).color(c_muted()));
                ui.separator();
                let routines: Vec<_> = fontes.routines_of(&bot.id).into_iter().cloned().collect();
                ui.horizontal(|ui| {
                    ui.label(bold(format!("Rotinas · {}", routines.len()), 16.0, c_ink()));
                    if small_btn(ui, "+ Nova rotina").clicked() {
                        self.creator = Some(Creator::new(bot.clone(), false));
                    }
                });
                if routines.is_empty() {
                    ui.label(RichText::new("Este bot ainda não tem rotina.").size(13.0).color(c_muted()));
                }
                egui::ScrollArea::vertical().id_salt(("cfg-rotinas", &bot.id)).max_height(300.0).show(ui, |ui| {
                    for routine in &routines {
                        ui.horizontal_wrapped(|ui| {
                            if routine.active {
                                tag(ui, "ativa", c_destaque().gamma_multiply(0.3), DEEP);
                            } else {
                                tag(ui, "pausada", c_line().gamma_multiply(0.7), c_muted());
                            }
                            ui.label(bold(&routine.name, 13.5, c_ink()));
                        });
                        ui.label(RichText::new(describe_schedule(&routine.schedule)).size(12.5).color(c_muted()));
                        self.routine_actions(ui, fontes, routine);
                        ui.add_space(4.0);
                    }
                });
                ui.separator();
                ui.label(bold("Esteiras deste bot · 30 dias", 16.0, c_ink()));
                let out: Vec<_> = fontes.chains.iter().filter(|c| c.from == bot.id).collect();
                let inc: Vec<_> = fontes.chains.iter().filter(|c| c.to == bot.id).collect();
                if out.is_empty() && inc.is_empty() {
                    ui.label(RichText::new("Nenhuma mensagem trocada com outros bots.").size(13.0).color(c_muted()));
                }
                for chain in out {
                    ui.label(RichText::new(format!("Entrega para {} · {} mensagens", fontes.bot_label(&chain.to), chain.count)).size(13.0))
                        .on_hover_text(&chain.sample);
                }
                for chain in inc {
                    ui.label(RichText::new(format!("Recebe de {} · {} mensagens", fontes.bot_label(&chain.from), chain.count)).size(13.0))
                        .on_hover_text(&chain.sample);
                }
                ui.label(
                    RichText::new("Para fixar uma passagem automática, use “Ligar a outro bot” numa rotina acima.")
                        .size(12.0)
                        .color(c_muted()),
                );
            });
        if close {
            self.map_pick = None;
            self.bot_cfg = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esforco_em_portugues() {
        assert_eq!(effort_pt("high"), "alto");
        assert_eq!(effort_pt(""), "padrão");
        assert_eq!(effort_pt("ultra"), "ultra");
    }

    #[test]
    fn fita_fina_ainda_aparece() {
        let egui::Shape::CubicBezier(curve) = ribbon_curve(0.0, 100.0, (10.0, 10.2), (50.0, 50.1), crate::tema::SETT_CYAN, true) else {
            panic!("a fita é uma curva");
        };
        assert!(curve.stroke.width >= 1.6, "espessura mínima visível");
        assert!((curve.points[0].y - 10.1).abs() < 0.01);
        let quiet = ribbon_curve(0.0, 100.0, (0.0, 40.0), (0.0, 40.0), crate::tema::SETT_CYAN, false);
        let egui::Shape::CubicBezier(quiet) = quiet else { panic!("curva") };
        assert!(quiet.stroke.width <= 2.2, "sem foco a fita fica fina");
    }
}
