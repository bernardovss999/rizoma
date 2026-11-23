//! Componentes visuais comuns das janelas agênticas.

use super::*;

#[cfg(test)]
#[path = "../../../tests/regression/compositor-barra-de-contexto-fina.rs"]
mod compositor_barra_de_contexto;

#[cfg(test)]
#[path = "../../../tests/regression/compositor-glifo-de-esforco-do-t3.rs"]
mod compositor_glifo_de_esforco;

/// Título de um bloco dentro de cartão ou gaveta (Contas do Claude, Limites…): o título de item da biblioteca, 14 px em
/// negrito. Com 16 px ele empatava com o título de seção da página logo acima do cartão.
pub(in crate::desktop) fn section_title(ui: &mut Ui, text: &str) {
    ui.label(bold(text, tipo::CORPO, c_ink()));
    ui.add_space(espaco::XS);
}

pub(in crate::desktop) fn ago(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else {
        format!("{} h", s / 3600)
    }
}

pub(in crate::desktop) fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    if parts.len() <= 3 { path.to_owned() } else { format!("…/{}", parts[parts.len() - 2..].join("/")) }
}

/// Linha de limite: o desenho vive em `extras::limit_row` (padrão do Claude: mostra o usado).
pub(in crate::desktop) fn limit_line(ui: &mut Ui, w: &Window, now: i64, tone: Color32) {
    super::extras::limit_row(ui, w, now, tone);
}

/// Cartão com uma linha por janela de limite.
pub(in crate::desktop) fn limits_card(ui: &mut Ui, windows: &[Window], now: i64, tone: Color32) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 6)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        for w in windows {
            limit_line(ui, w, now, tone);
        }
    });
}

/// Barra do contexto da thread, com o tom de aviso do t3code (80% e 90%).
pub(in crate::desktop) fn context_bar(ui: &mut Ui, used: u64, window: u64, model: &str) {
    let Some((pct, tone)) = limits::context_level(used, window) else {
        ui.label(RichText::new(format!("{} tokens em uso", limits::tokens_short(used))).size(12.5).color(c_muted()));
        return;
    };
    let width = ui.available_width();
    let (row, response) = ui.allocate_exact_size(vec2(width, altura::PEQUENO), Sense::hover());
    let text = format!("{} de {} tokens", limits::tokens_short(used), limits::tokens_short(window));
    let label = ui.painter().layout_no_wrap(text.clone(), FontId::proportional(tipo::CONTROLE), c_ink());
    // Linha de uso do t3code (`ThreadDetailsUsage`): barra de 3 px, trilho `muted-foreground/30`, preenchimento na
    // tinta a 80% (aviso e erro nas cores deles) e nunca menor que 6 px.
    let bar = Rect::from_min_max(pos2(row.left(), row.center().y - 1.5), pos2(row.right() - label.size().x - 14.0, row.center().y + 1.5));
    let color = match tone {
        2 => c_perigo(),
        1 => c_aviso(),
        _ => c_ink().gamma_multiply(0.8),
    };
    let shown = ui.ctx().animate_value_with_time(ui.id().with("contexto"), pct as f32 / 100.0, if motion::get(ui.ctx()).on { 0.6 } else { 0.0 });
    ui.painter().rect_filled(bar, 2, c_muted().gamma_multiply(0.3));
    if shown > 0.0 {
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * shown).max(6.0).min(bar.width()), bar.height())), 2, color);
    }
    ui.painter().galley(pos2(row.right() - label.size().x, row.center().y - label.size().y / 2.0), label, c_ink());
    response.on_hover_text(format!("{pct:.0}% da janela de contexto · {model}"));
}

/// Resultado de busca em duas linhas: ícone, título e onde fica.
pub(in crate::desktop) fn result_row(ui: &mut Ui, which: Icon, title: &str, place: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
    ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 9, c_destaque_hover().gamma_multiply(0.45 * hover));
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(18.0)), which, c_ink());
    let room = rect.width() - 56.0;
    let title = fit_text(ui, title, font(14.5, "dm-bold"), room);
    ui.painter().text(pos2(rect.left() + 44.0, rect.center().y - 9.0), Align2::LEFT_CENTER, title, font(14.5, "dm-bold"), c_ink());
    let place = fit_text(ui, place, FontId::proportional(12.5), room);
    ui.painter().text(pos2(rect.left() + 44.0, rect.center().y + 10.0), Align2::LEFT_CENTER, place, FontId::proportional(12.5), c_muted());
    ui.painter().line_segment([pos2(rect.left() + 8.0, rect.bottom()), pos2(rect.right() - 8.0, rect.bottom())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.6)));
    response
}

/// Corta o texto com reticências para caber em `max` pixels.
pub(in crate::desktop) fn fit_text(ui: &Ui, text: &str, font_id: FontId, max: f32) -> String {
    let mut out = text.to_owned();
    while out.chars().count() > 4 && ui.painter().layout_no_wrap(out.clone(), font_id.clone(), c_ink()).size().x > max {
        let keep = out.chars().count().saturating_sub(3);
        out = format!("{}…", out.chars().take(keep).collect::<String>().trim_end_matches('…').trim_end());
    }
    out
}

/// Colunas da tabela de rotinas dado o espaço: (x da próxima execução, x do estado, largura do nome, largura da
/// próxima execução). Nada passa para debaixo das ações da direita, que ocupam `actions_w`.
pub(in crate::desktop) fn routine_columns(width: f32, actions_w: f32) -> (f32, f32, f32, f32) {
    let state_w = 100.0;
    let right = actions_w + 12.0;
    let state_x = width - right - state_w - 8.0;
    let next_room = ((state_x - 16.0) * 0.38).clamp(96.0, 156.0);
    let next_x = state_x - 12.0 - next_room;
    let name_room = (next_x - 16.0 - 26.0 - 12.0).max(40.0);
    (next_x, state_x, name_room, next_room)
}

/// Separador fino entre as seções das janelas.
pub(in crate::desktop) fn divider(ui: &mut Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
    ui.add_space(8.0);
}

/// Contorno de botão em pílula (desenho), com ícone e rótulo, ou só um ícone no centro.
pub(in crate::desktop) fn draw_outline(ui: &Ui, rect: Rect, hovered: bool, lead: Option<Icon>, label: &str, center: Option<Icon>) {
    let h = motion::toggle(ui.ctx(), ui.id().with(("contorno", rect.min.x as i32, rect.min.y as i32)), hovered, 0.12);
    // `Button variant="outline"` do t3code: raio de 8 px, branco, borda neutra que escurece no hover.
    ui.painter().rect_filled(rect, CONTROL_RADIUS as f32, mix(c_bright(), mix(c_card(), c_ink(), 0.04), h));
    ui.painter().rect_stroke(rect, CONTROL_RADIUS as f32, Stroke::new(1.0_f32, hover_line(h)), StrokeKind::Inside);
    if let Some(which) = center {
        icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(14.0)), which, c_ink());
        return;
    }
    let mut x = rect.left() + 14.0;
    if let Some(which) = lead {
        icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(13.0)), which, c_ink());
        x += 20.0;
    }
    ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, font(13.0, "dm-bold"), c_ink());
}

/// Botão em pílula branca com contorno (Atualizar agora, Adicionar conta, Abrir a aba inteira).
pub(in crate::desktop) fn outline_button(ui: &mut Ui, lead: Option<Icon>, label: &str, active: bool) -> egui::Response {
    let w = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + if lead.is_some() { 44.0 } else { 24.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    draw_outline(ui, rect, response.hovered() || active, lead, label, None);
    labeled(response, label)
}

/// Botão menta em pílula (Nova rotina, Escolher imagem).
pub(in crate::desktop) fn mint_button(ui: &mut Ui, lead: Icon, label: &str) -> egui::Response {
    let w = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + 46.0;
    let (rect, response) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    let press = if response.is_pointer_button_down_on() { 0.97 } else { 1.0 };
    let r = Rect::from_center_size(rect.center(), rect.size() * press);
    ui.painter().rect_filled(r, CONTROL_RADIUS, mix(c_destaque(), c_destaque_hover(), h));
    icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(13.0)), lead, DEEP);
    ui.painter().text(pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, label, font(13.0, "dm-bold"), DEEP);
    labeled(response, label)
}

/// Caixa de seleção com logo, rótulo e seta (abre um menu).
pub(in crate::desktop) fn select_box(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, label: &str, min_width: f32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink());
    let lead = if logo.is_some() { 28.0 } else { 0.0 };
    let w = (galley.size().x + lead + 44.0).max(min_width);
    let (rect, response) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_bright());
    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, hover_line(h)), StrokeKind::Inside);
    if let Some(logo) = logo {
        crate::desktop::icones::logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(18.0)), 1.0);
    }
    ui.painter().galley(pos2(rect.left() + 14.0 + lead, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(11.0)), Icon::ChevronDown, c_muted());
    labeled(response, label)
}

/// Linha de menu com logo opcional e o visto no item escolhido.
pub(in crate::desktop) fn menu_row(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, label: &str, selected: bool) -> egui::Response {
    // Item de menu do t3code: 30 px, destaque neutro (`bg-accent`) no hover e no escolhido, que ainda leva o visto.
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(200.0), 30.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
    let fill = c_ink().gamma_multiply(if selected { 0.07 } else { 0.05 * h });
    ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, fill);
    let mut x = rect.left() + 10.0;
    if let Some(logo) = logo {
        crate::desktop::icones::logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(x + 9.0, rect.center().y), Vec2::splat(18.0)), 1.0);
        x += 26.0;
    }
    ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.5), c_ink());
    if selected {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(13.0)), Icon::Check, c_ink());
    }
    labeled(response, label)
}

/// O glifo de barras do esforço (`EffortGlyph` do t3code), em verde-água.
pub(in crate::desktop) fn effort_bars(ui: &mut Ui, levels: &[String], current: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(vec2(30.0, 22.0), Sense::hover());
    let Some(glyph) = crate::t3::models::effort_glyph(levels, current, &[]) else { return };
    // `EffortGlyph` do t3code: caixa de 14 px de altura e `4 * barras - 2` de largura, barras de 2 px a cada 4 px,
    // a mais alta com 12 px (assentadas a 2 px do fundo); cheias na tinta do texto, as outras a 40%.
    let (largura, altura_caixa, maior) = (4.0 * glyph.count as f32 - 2.0, 14.0, 12u32);
    let caixa = Rect::from_center_size(rect.center(), vec2(largura, altura_caixa));
    for (i, h) in crate::t3::models::effort_bar_heights(glyph.count, maior).iter().enumerate() {
        let x = caixa.left() + i as f32 * 4.0;
        let base = caixa.top() + maior as f32;
        let r = Rect::from_min_max(pos2(x, base - *h as f32), pos2(x + 2.0, base));
        ui.painter().rect_filled(r, 0.0, if i < glyph.filled { c_ink() } else { c_ink().gamma_multiply(0.4) });
    }
}

/// `18/11/2026 08:30` vira `hoje, 08:30`, `amanhã, 10:00`, `sexta, 08:30` (até 6 dias) ou `25/11, 09:00`.
pub(in crate::desktop) fn friendly_next(next_run: &str, now_stamp: &str) -> String {
    let Some(stamp) = br_to_stamp(next_run) else { return if next_run.is_empty() { "—".into() } else { next_run.to_owned() } };
    let day = |s: &str| super::t3::stamp_ms(&format!("{} 00:00:00", s.get(0..10).unwrap_or(""))) / 86_400_000;
    let (target, today) = (day(&stamp), day(now_stamp));
    let time = stamp.get(11..16).unwrap_or("");
    if target < today {
        return next_run.to_owned();
    }
    match target - today {
        0 => format!("hoje, {time}"),
        1 => format!("amanhã, {time}"),
        2..=6 => {
            // 1/1/1970 foi uma quinta-feira.
            const DIAS: [&str; 7] = ["quinta", "sexta", "sábado", "domingo", "segunda", "terça", "quarta"];
            format!("{}, {time}", DIAS[(target % 7) as usize])
        }
        _ => format!("{}/{}, {time}", stamp.get(8..10).unwrap_or(""), stamp.get(5..7).unwrap_or("")),
    }
}

/// Ficha com ícone, nome e um x. Devolve verdadeiro quando o x é clicado.
pub(in crate::desktop) fn removable_chip(ui: &mut Ui, which: Icon, label: &str, hover: &str) -> bool {
    let text = if label.chars().count() > 28 { format!("{}…", label.chars().take(27).collect::<String>()) } else { label.to_owned() };
    let galley = ui.painter().layout_no_wrap(text, font(tipo::SECUNDARIO, "dm-bold"), c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 52.0, altura::PEQUENO), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    // Ficha de contexto do t3code (`ContextChip`): 24 px, raio de 6, superfície neutra, borda fina.
    ui.painter().rect_filled(rect, raio::LINHA, mix(mix(c_card(), c_ink(), 0.05), mix(c_card(), c_ink(), 0.09), h));
    ui.painter().rect_stroke(rect, raio::LINHA, Stroke::new(1.0_f32, c_line().gamma_multiply(0.7)), StrokeKind::Inside);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(12.0)), which, c_ink());
    ui.painter().galley(pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    let x = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(10.0));
    icon(ui.painter(), x, Icon::Close, mix(c_muted(), c_perigo(), h));
    let clicked_x = response.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x > rect.right() - 24.0);
    // ENCAIXE paridade-b (T3 #40252): a ficha focada sai com Backspace ou Delete (vale também durante o ditado).
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let pelo_teclado = response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Backspace) || i.key_pressed(egui::Key::Delete));
    response.on_hover_text(hover);
    clicked_x || pelo_teclado
}

pub(in crate::desktop) fn close_button(ui: &mut Ui) -> egui::Response {
    // `Button variant="ghost" size="icon-sm"` do t3code: quadrado de 28 px, fundo só no hover.
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_ink().gamma_multiply(0.07 * h));
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(12.0)), Icon::Close, mix(c_muted(), c_ink(), h));
    response
}
