//! Botões e pílulas da conversa (`ui/button.tsx`, seletores em pílula do compositor).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ui/button.tsx, chat/ChatComposer.tsx).

use super::*;

/// Botão em pílula com ícone e rótulo (cabeçalho da conversa).
pub(in crate::desktop) fn pill_button(ui: &mut Ui, which: Icon, label: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(PILL_FONT, "dm-bold"), c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, PILL_HEIGHT), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    // `Button variant="outline" size="sm"` do t3code; ligado = fundo neutro (`data-pressed:bg-accent`), não menta.
    let fill = if active { mix(c_card(), c_ink(), 0.08) } else { mix(c_card(), c_bright(), hover) };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, hover_line(hover.max(if active { 1.0 } else { 0.0 }))), StrokeKind::Inside);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), Vec2::splat(14.0)), which, c_ink());
    ui.painter().galley(pos2(rect.left() + 30.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    labeled(response, label)
}

/// Pílula que abre um menu (controles do compositor): logo ou ícone, rótulo e seta.
pub(in crate::desktop) fn dropdown_pill(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, which: Option<Icon>, label: &str, enabled: bool) -> egui::Response {
    // Com pouco espaço (painel de diff aberto), a pílula mostra só o ícone e o rótulo vai para a dica.
    let compact = ui.data(|d| d.get_temp::<bool>(Id::new("t3-compacto"))).unwrap_or(false) && (logo.is_some() || which.is_some());
    let galley = ui.painter().layout_no_wrap(if compact { String::new() } else { label.to_owned() }, font(PILL_FONT, "dm-bold"), c_ink());
    let lead = if logo.is_some() || which.is_some() { 22.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + lead + 34.0, PILL_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, 0.12);
    // Controles do compositor do t3code: botão fantasma, o hover só acende um fundo neutro.
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_ink().gamma_multiply(0.06 * hover));
    let mut x = rect.left() + 9.0;
    if let Some(logo) = logo {
        crate::ecosystem::draw_logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)), 1.0);
        x += lead;
    } else if let Some(which) = which {
        icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(13.0)), which, c_muted());
        x += lead;
    }
    let text = if enabled { mix(c_muted(), c_ink(), 0.6 + 0.4 * hover) } else { c_muted() };
    ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, text);
    if enabled {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(10.0)), Icon::ChevronDown, c_muted());
    }
    let response = labeled(response, label);
    if compact { response.on_hover_text(label) } else { response }
}

/// Botão redondo só com ícone.
pub(in crate::desktop) fn round_button(ui: &mut Ui, which: Icon, size: f32, fill: Color32, color: Color32, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, 0.12);
    let press = if response.is_pointer_button_down_on() { 0.94 } else { 1.0 + 0.05 * hover };
    ui.painter().circle_filled(rect.center(), size / 2.0 * press, if enabled { mix(fill, Color32::WHITE, hover * 0.18) } else { c_line().gamma_multiply(0.7) });
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(size * 0.44)), which, if enabled { color } else { c_muted() });
    labeled(response, which.name())
}

/// Botão pequeno sem moldura, com ícone e texto (ações de uma mensagem).
pub(in crate::desktop) fn ghost_button(ui: &mut Ui, which: Icon, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(12.5), c_muted());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 30.0, 24.0), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, c_ink().gamma_multiply(0.07 * hover));
    let color = mix(c_muted(), c_ink(), hover);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(12.0)), which, color);
    ui.painter().galley(pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, color);
    labeled(response, label)
}

/// `+N −N` em verde e vermelho.
pub(in crate::desktop) fn stat_text(ui: &mut Ui, adds: u32, dels: u32, size: f32) {
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.label(RichText::new(format!("+{adds}")).monospace().size(size).color(crate::tema::c_add_fg()));
    ui.label(RichText::new(format!("−{dels}")).monospace().size(size).color(crate::tema::c_del_fg()));
}
