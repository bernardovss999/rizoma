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
        crate::desktop::icones::logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)), 1.0);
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

/// Chave do nível de compactação da linha do compositor (0 = tudo com nome; 1 = modo, acesso e conta só com ícone;
/// 2 = todos só com ícone).
pub(in crate::desktop) const NIVEL_COMPACTO: &str = "t3-compacto-nivel";
/// Soma, por prioridade, da largura que os seletores compactos deixaram de usar no quadro atual.
pub(in crate::desktop) const ECONOMIA: &str = "t3-seletor-economia";
const SELETOR_ALTURA: f32 = 32.0;
const SELETOR_FONTE: f32 = 13.0;

/// O que vai à esquerda do nome num seletor do compositor.
#[derive(Clone, Copy)]
pub(in crate::desktop) enum Lead {
    Logo(crate::ecosystem::Logo),
    Icon(Icon),
}

/// Largura de um seletor com o nome visível ou só com o ícone (a mesma conta do desenho; usada nos testes).
pub(in crate::desktop) fn seletor_largura(texto: f32, compacto: bool) -> f32 {
    if compacto { 8.0 + 18.0 + 4.0 + 10.0 + 6.0 } else { 8.0 + 18.0 + 6.0 + texto + 4.0 + 10.0 + 6.0 }
}

/// Seletor do compositor, como os do `ChatComposer`/`ProviderModelPicker` do t3code: botão fantasma com ícone, nome
/// legível e seta. Em janela estreita encolhe por etapas: primeiro os de `prioridade` 1 (modo, acesso, conta) viram só
/// ícone, depois os de prioridade 2 (agente e modelo); o nome vai para a dica.
pub(in crate::desktop) fn seletor(ui: &mut Ui, logos: &Logos, lead: Lead, label: &str, prioridade: u8) -> egui::Response {
    let nivel = ui.data(|d| d.get_temp::<u8>(Id::new(NIVEL_COMPACTO))).unwrap_or(0);
    let compacto = nivel >= prioridade;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(SELETOR_FONTE, "dm-bold"), c_ink());
    let largura = seletor_largura(galley.size().x, compacto);
    if compacto {
        // Quanto este seletor economizou sem o nome: a linha re-estima a largura cheia sem ficar presa numa medida velha.
        let id = Id::new(ECONOMIA).with(prioridade);
        let economia = seletor_largura(galley.size().x, false) - largura;
        ui.data_mut(|d| *d.get_temp_mut_or_default::<f32>(id) += economia);
    }
    let (rect, response) = ui.allocate_exact_size(vec2(largura, SELETOR_ALTURA), Sense::click());
    let aberto = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() || aberto, 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_ink().gamma_multiply(0.07 * hover));
    let centro = pos2(rect.left() + 8.0 + 9.0, rect.center().y);
    match lead {
        Lead::Logo(logo) => crate::desktop::icones::logo(ui.painter(), logos, logo, Rect::from_center_size(centro, Vec2::splat(18.0)), 1.0),
        Lead::Icon(which) => icon(ui.painter(), Rect::from_center_size(centro, Vec2::splat(16.0)), which, mix(c_muted(), c_ink(), 0.35 + 0.5 * hover)),
    }
    let texto = mix(c_muted(), c_ink(), 0.75 + 0.25 * hover);
    let mut seta = rect.left() + 8.0 + 18.0 + 4.0 + 5.0;
    if !compacto {
        let x = rect.left() + 8.0 + 18.0 + 6.0;
        seta = x + galley.size().x + 4.0 + 5.0;
        ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, texto);
    }
    icon(ui.painter(), Rect::from_center_size(pos2(seta, rect.center().y + 0.5), Vec2::splat(11.0)), Icon::ChevronDown, c_muted());
    let response = labeled(response, label);
    if compacto { response.on_hover_text(label) } else { response }
}

/// Título de um grupo num menu do compositor (`MenuGroupLabel` do t3code).
pub(in crate::desktop) fn grupo_menu(ui: &mut Ui, titulo: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(titulo).size(11.5).color(c_muted()));
    ui.add_space(1.0);
}

/// Item de menu com ícone, nome, descrição curta em cinza e o visto quando escolhido (`MenuRadioItem` do t3code).
pub(in crate::desktop) fn item_menu(ui: &mut Ui, logos: &Logos, lead: Option<Lead>, nome: &str, detalhe: &str, marcado: bool, ativo: bool) -> egui::Response {
    let largura = ui.available_width().max(220.0);
    let altura = if detalhe.is_empty() { 32.0 } else { 44.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(largura, altura), if ativo { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && ativo, 0.1);
    ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, c_ink().gamma_multiply(0.08 * hover));
    let cor = if ativo { c_ink() } else { c_muted() };
    let mut x = rect.left() + 10.0;
    if let Some(lead) = lead {
        let centro = pos2(x + 8.0, rect.top() + 16.0);
        match lead {
            Lead::Logo(logo) => crate::desktop::icones::logo(ui.painter(), logos, logo, Rect::from_center_size(centro, Vec2::splat(17.0)), if ativo { 1.0 } else { 0.5 }),
            Lead::Icon(which) => icon(ui.painter(), Rect::from_center_size(centro, Vec2::splat(15.0)), which, if marcado { c_ink() } else { c_muted() }),
        }
        x += 26.0;
    }
    let fim = rect.right() - 30.0;
    let nome_g = ui.painter().layout(nome.to_owned(), FontId::proportional(13.5), cor, fim - x);
    ui.painter().galley(pos2(x, rect.top() + 16.0 - nome_g.size().y / 2.0), nome_g, cor);
    if !detalhe.is_empty() {
        let mut d = detalhe.to_owned();
        while d.chars().count() > 8 && ui.painter().layout_no_wrap(d.clone(), FontId::proportional(12.0), c_muted()).size().x > fim - x {
            d = format!("{}…", d.chars().take(d.chars().count().saturating_sub(4)).collect::<String>().trim_end_matches('…'));
        }
        ui.painter().text(pos2(x, rect.top() + 32.0), Align2::LEFT_CENTER, d, FontId::proportional(12.0), c_muted());
    }
    if marcado {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 15.0, rect.top() + 16.0), Vec2::splat(14.0)), Icon::Check, c_ink());
    }
    labeled(response, nome)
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
