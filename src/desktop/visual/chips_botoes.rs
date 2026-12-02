//! Visual › chips, botões redondos e botões em pílula.

use super::*;

// ------------------------------------------------------------------------------------------------------------------
// Chips
// ------------------------------------------------------------------------------------------------------------------

/// Desenha um chip (`ligado` de 0 a 1 mistura do contornado para a pílula branca).
pub(super) fn chip_em(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, ligado: f32, altura: f32) -> Response {
    let v = c_visual();
    let fonte = if ligado > 0.5 { medio(14.0) } else { normal(14.0) };
    let g = galeria(ui, rotulo, fonte.clone(), v.texto);
    let lead = if icone.is_some() { 14.0 + 6.0 } else { 0.0 };
    let (rect, resposta) = ui.allocate_exact_size(vec2(12.0 + lead + g.size().x + 12.0, altura), Sense::click());
    let desenho = movimento::apertar(ui, &resposta, rect);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let alfa = alfa_do_ui(ui);
    let fundo = mix(v.elevado.gamma_multiply(hover * 0.7), v.principal, ligado);
    let p = ui.painter();
    p.rect_filled(desenho, pilula(altura), fundo.gamma_multiply(alfa));
    if ligado < 0.99 {
        p.rect_stroke(desenho, pilula(altura), Stroke::new(1.0_f32, v.campo_contorno.gamma_multiply((1.0 - ligado) * alfa)), StrokeKind::Inside);
    }
    let tinta = mix(mix(v.texto_2, v.texto, hover * 0.6), v.sobre_principal, ligado).gamma_multiply(alfa);
    let mut x = desenho.left() + 12.0;
    if let Some(i) = icone {
        icon(p, Rect::from_center_size(pos2(x + 7.0, desenho.center().y), Vec2::splat(14.0)), i, tinta);
        x += lead;
    }
    p.text(pos2(x, desenho.center().y), Align2::LEFT_CENTER, rotulo, fonte, tinta);
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    labeled(resposta, rotulo)
}

/// O chip do vídeo ("Acesso total"): 32 px, pílula com contorno `#2a2a2a`, rótulo 14 em texto 2, ícone de 14.
pub(in crate::desktop) fn chip(ui: &mut Ui, icone: Option<Icon>, rotulo: &str) -> Response {
    chip_em(ui, icone, rotulo, 0.0, medida::CHIP)
}

/// O chip ligado ("Várias IAs · 3"): pílula branca, texto preto 14/500.
pub(in crate::desktop) fn chip_ligado(ui: &mut Ui, icone: Option<Icon>, rotulo: &str) -> Response {
    chip_em(ui, icone, rotulo, 1.0, medida::CHIP)
}

/// Chip que liga e desliga, passando do contornado para a pílula branca com transição.
pub(in crate::desktop) fn chip_alternavel(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, ligado: bool) -> Response {
    let id = ui.next_auto_id().with("chip-alternavel");
    let t = motion::toggle(ui.ctx(), id, ligado, 0.22);
    let r = chip_em(ui, icone, rotulo, t, medida::CHIP);
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, ligado, rotulo));
    r
}

/// O chip do agente do compositor: 34 px, fundo `#1a1a1a` + contorno `#2c2c2c`, logo cinza de 22 com raio 6, nome
/// 14/500 e a seta.
pub(in crate::desktop) fn chip_agente(ui: &mut Ui, logo: Logo, nome: &str) -> Response {
    let v = c_visual();
    let fonte = medio(14.0);
    let g = galeria(ui, nome, fonte.clone(), v.texto);
    let altura = medida::CHIP_AGENTE;
    let (rect, resposta) = ui.allocate_exact_size(vec2(6.0 + medida::LOGO + 8.0 + g.size().x + 6.0 + 13.0 + 10.0, altura), Sense::click());
    let desenho = movimento::apertar(ui, &resposta, rect);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let alfa = alfa_do_ui(ui);
    let p = ui.painter();
    p.rect_filled(desenho, pilula(altura), mix(v.elevado, v.elevado_contorno, hover * 0.5).gamma_multiply(alfa));
    p.rect_stroke(desenho, pilula(altura), Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(alfa)), StrokeKind::Inside);
    let logo_rect = Rect::from_min_size(pos2(desenho.left() + 6.0, desenho.center().y - medida::LOGO / 2.0), Vec2::splat(medida::LOGO));
    logo_cinza(p, logo, logo_rect, alfa);
    let x = logo_rect.right() + 8.0;
    p.text(pos2(x, desenho.center().y), Align2::LEFT_CENTER, nome, fonte, v.texto.gamma_multiply(alfa));
    icon(p, Rect::from_center_size(pos2(desenho.right() - 10.0 - 6.5, desenho.center().y), Vec2::splat(13.0)), Icon::ChevronDown, v.texto_3.gamma_multiply(alfa));
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    labeled(resposta, nome)
}

// ------------------------------------------------------------------------------------------------------------------
// Botões
// ------------------------------------------------------------------------------------------------------------------

/// O botão redondo do vídeo: `tamanho` (32 no compositor, 30 no ditado), `#1c1c1c` + contorno `#2c2c2c`; `principal`
/// = círculo branco com ícone preto (enviar, ✓ do ditado). `dica` é o nome e a dica do mouse.
pub(in crate::desktop) fn botao_redondo(ui: &mut Ui, icone: Icon, dica: &str, tamanho: f32, principal: bool) -> Response {
    let v = c_visual();
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(tamanho), Sense::click());
    pintar_botao_redondo(ui, &resposta, rect, icone, principal);
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    let _ = v;
    labeled(resposta.on_hover_text(dica), dica)
}

/// Pinta um botão redondo num retângulo já alocado (para quem posiciona o botão à mão).
pub(in crate::desktop) fn pintar_botao_redondo(ui: &Ui, resposta: &Response, rect: Rect, icone: Icon, principal: bool) {
    let v = c_visual();
    let desenho = movimento::apertar_ate(ui, resposta, rect, 0.94);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let alfa = alfa_do_ui(ui);
    let p = ui.painter();
    let centro = desenho.center();
    let raio = desenho.width().min(desenho.height()) / 2.0;
    let (fundo, tinta) = if principal {
        (mix(v.principal, v.texto_2, hover * 0.12), v.sobre_principal)
    } else {
        (mix(v.elevado, v.elevado_contorno, hover * 0.6), mix(v.texto_2, v.texto, 0.6 + 0.4 * hover))
    };
    p.circle_filled(centro, raio, fundo.gamma_multiply(alfa));
    if !principal {
        p.circle_stroke(centro, raio - 0.5, Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(alfa)));
    }
    let lado = (raio * 1.0).clamp(12.0, 16.0);
    icon(p, Rect::from_center_size(centro, Vec2::splat(lado)), icone, tinta.gamma_multiply(alfa));
}

/// O botão redondo fantasma (sem fundo; o hover acende o círculo elevado), para setas e ações discretas de uma barra
/// ("‹ mês anterior", "›"). `tamanho` 28 numa barra de cartão.
pub(in crate::desktop) fn botao_redondo_fantasma(ui: &mut Ui, icone: Icon, dica: &str, tamanho: f32) -> Response {
    let v = c_visual();
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(tamanho), Sense::click());
    let desenho = movimento::apertar_ate(ui, &resposta, rect, 0.94);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let alfa = alfa_do_ui(ui);
    let p = ui.painter();
    p.circle_filled(desenho.center(), desenho.width() / 2.0, v.elevado.gamma_multiply(hover * alfa));
    if hover > 0.0 {
        p.circle_stroke(desenho.center(), desenho.width() / 2.0 - 0.5, Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(hover * alfa)));
    }
    let lado = (tamanho * 0.5).clamp(12.0, 16.0);
    icon(p, Rect::from_center_size(desenho.center(), Vec2::splat(lado)), icone, mix(v.texto_2, v.texto, hover).gamma_multiply(alfa));
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    labeled(resposta.on_hover_text(dica), dica)
}

/// Desenha um botão em pílula (principal branco ou contornado).
pub(super) fn botao_pilula(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, altura: f32, principal: bool) -> Response {
    let v = c_visual();
    let fonte = if principal { negrito(14.0) } else { medio(14.0) };
    let g = galeria(ui, rotulo, fonte.clone(), v.texto);
    let lead = if icone.is_some() { 14.0 + 8.0 } else { 0.0 };
    let folga = if altura >= 36.0 { 18.0 } else { 14.0 };
    let (rect, resposta) = ui.allocate_exact_size(vec2(folga + lead + g.size().x + folga, altura), Sense::click());
    let desenho = movimento::apertar(ui, &resposta, rect);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let alfa = alfa_do_ui(ui);
    let p = ui.painter();
    let tinta = if principal {
        p.rect_filled(desenho, pilula(altura), mix(v.principal, v.texto_2, hover * 0.12).gamma_multiply(alfa));
        v.sobre_principal
    } else {
        p.rect_filled(desenho, pilula(altura), v.elevado.gamma_multiply(hover * alfa));
        p.rect_stroke(desenho, pilula(altura), Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(alfa)), StrokeKind::Inside);
        v.texto
    };
    let largura = lead + g.size().x;
    let mut x = desenho.center().x - largura / 2.0;
    if let Some(i) = icone {
        icon(p, Rect::from_center_size(pos2(x + 7.0, desenho.center().y), Vec2::splat(14.0)), i, tinta.gamma_multiply(alfa));
        x += lead;
    }
    p.text(pos2(x, desenho.center().y), Align2::LEFT_CENTER, rotulo, fonte, tinta.gamma_multiply(alfa));
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    labeled(resposta, rotulo)
}

/// O botão principal do vídeo ("Mesclar", "Nova rotina"): 38 px, pílula branca, 14/600 preto, ícone de 14.
pub(in crate::desktop) fn botao_principal(ui: &mut Ui, icone: Option<Icon>, rotulo: &str) -> Response {
    botao_pilula(ui, icone, rotulo, medida::BOTAO, true)
}

/// O botão principal em outra altura (32 numa barra de página).
pub(in crate::desktop) fn botao_principal_em(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, altura: f32) -> Response {
    botao_pilula(ui, icone, rotulo, altura, true)
}

/// O botão secundário na mesma pílula, contornado (`#2c2c2c`), texto 14/500.
pub(in crate::desktop) fn botao_secundario(ui: &mut Ui, icone: Option<Icon>, rotulo: &str) -> Response {
    botao_pilula(ui, icone, rotulo, medida::BOTAO, false)
}

/// O secundário em outra altura.
pub(in crate::desktop) fn botao_secundario_em(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, altura: f32) -> Response {
    botao_pilula(ui, icone, rotulo, altura, false)
}

