//! Visual › selo, campo, tecla e o estado de etapa (giro e ✓).

use super::*;

// ------------------------------------------------------------------------------------------------------------------
// Selo, campo, tecla
// ------------------------------------------------------------------------------------------------------------------

/// O selo do vídeo (26 px, pílula): neutro = contorno `#3a3a3a` e texto 2 (13, "Aberto"); `final_` = pílula branca
/// com preto 13/600 ("Mesclado", "Em uso").
pub(in crate::desktop) fn selo(ui: &mut Ui, texto: &str, final_: bool) -> Response {
    let v = c_visual();
    let fonte = if final_ { negrito(13.0) } else { normal(13.0) };
    let g = galeria(ui, texto, fonte.clone(), v.texto);
    let (rect, resposta) = ui.allocate_exact_size(vec2(g.size().x + 24.0, medida::SELO), Sense::hover());
    pintar_selo(ui.painter(), rect, texto, final_);
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, texto));
    resposta
}

/// Pinta um selo em `rect` (para a pílula "Em uso" que desliza entre linhas).
pub(in crate::desktop) fn pintar_selo(p: &Painter, rect: Rect, texto: &str, final_: bool) {
    let v = c_visual();
    let raio = pilula(rect.height());
    if final_ {
        p.rect_filled(rect, raio, v.principal);
        p.text(rect.center(), Align2::CENTER_CENTER, texto, negrito(13.0), v.sobre_principal);
    } else {
        p.rect_stroke(rect, raio, Stroke::new(1.0_f32, v.selo_contorno), StrokeKind::Inside);
        p.text(rect.center(), Align2::CENTER_CENTER, texto, normal(13.0), v.texto_2);
    }
}

/// O campo do vídeo: 38 px, raio 10, `#151515` + contorno `#2a2a2a` (claro no foco); `mono` = mono 16 para
/// expressões (cron). `largura` = `f32::INFINITY` ocupa o que sobra. Devolve a resposta do `TextEdit`.
pub(in crate::desktop) fn campo(ui: &mut Ui, texto: &mut String, dica: &str, largura: f32, mono_: bool) -> Response {
    let v = c_visual();
    let largura = if largura.is_finite() { largura } else { ui.available_width() };
    let (rect, _) = ui.allocate_exact_size(vec2(largura, medida::CAMPO), Sense::hover());
    let fundo = ui.painter().add(Shape::Noop);
    let fonte = if mono_ { mono(15.0) } else { normal(14.0) };
    let dentro = Rect::from_min_max(pos2(rect.left() + 13.0, rect.top()), pos2(rect.right() - 13.0, rect.bottom()));
    let edit = egui::TextEdit::singleline(texto)
        .frame(false)
        .font(fonte.clone())
        .text_color(v.texto)
        .hint_text(RichText::new(dica).font(fonte).color(v.placeholder))
        .vertical_align(Align::Center)
        .margin(Margin::ZERO)
        .desired_width(dentro.width());
    let resposta = ui.put(dentro, edit);
    // O `put` deixa o cursor no fim do retângulo recuado: devolve-o ao fim do campo inteiro (o vizinho não encosta).
    ui.advance_cursor_after_rect(rect);
    let foco = motion::toggle(ui.ctx(), resposta.id.with("foco"), resposta.has_focus(), estado::TRANSICAO);
    let contorno = mix(v.campo_contorno, v.texto_3, foco);
    ui.painter().set(
        fundo,
        Shape::Vec(vec![
            Shape::rect_filled(rect, medida::CAMPO_RAIO, v.campo),
            Shape::rect_stroke(rect, medida::CAMPO_RAIO, Stroke::new(1.0_f32, contorno), StrokeKind::Inside),
        ]),
    );
    resposta
}

/// A tecla (kbd) do vídeo: 22 px, raio 6, contorno 1 px `#3a3a3a`, 12 em texto 2 ("Esc", "Ctrl K").
pub(in crate::desktop) fn tecla(ui: &mut Ui, texto: &str) -> Response {
    let v = c_visual();
    let fonte = normal(12.0);
    let g = galeria(ui, texto, fonte.clone(), v.texto_2);
    let (rect, resposta) = ui.allocate_exact_size(vec2(g.size().x + 14.0, medida::TECLA), Sense::hover());
    pintar_tecla(ui.painter(), rect, texto);
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, texto));
    resposta
}

/// Pinta uma tecla em `rect`.
pub(in crate::desktop) fn pintar_tecla(p: &Painter, rect: Rect, texto: &str) {
    let v = c_visual();
    p.rect_stroke(rect, medida::TECLA_RAIO, Stroke::new(1.0_f32, v.selo_contorno), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, texto, normal(12.0), v.texto_2);
}

// ------------------------------------------------------------------------------------------------------------------
// Estado: giro e ✓
// ------------------------------------------------------------------------------------------------------------------

/// O giro do vídeo: círculo com trilho a 22 % e um arco de 90° girando a 420°/s. Pede o próximo quadro vivo; com
/// movimento reduzido fica parado.
pub(in crate::desktop) fn giro(painter: &Painter, centro: Pos2, raio: f32, cor: Color32) {
    let ctx = painter.ctx();
    let parado = movimento::reduzido(ctx);
    let t = if parado { 0.0 } else { ctx.input(|i| i.time) as f32 };
    let traco = (raio * 2.0 / 9.0).clamp(1.2, 2.4);
    painter.circle_stroke(centro, raio, Stroke::new(traco, cor.gamma_multiply(0.22)));
    let inicio = (t * medida::GIRO_GRAUS_S).to_radians() - std::f32::consts::FRAC_PI_2;
    let pontos: Vec<Pos2> = (0..=16).map(|k| inicio + k as f32 / 16.0 * std::f32::consts::FRAC_PI_2).map(|a| centro + vec2(a.cos(), a.sin()) * raio).collect();
    painter.add(Shape::line(pontos, Stroke::new(traco, cor)));
    if !parado {
        ctx.request_repaint_after(movimento::QUADRO_VIVO);
    }
}

/// O ✓ (Lucide `check`) dentro de um quadrado de `lado` em volta de `centro`.
pub(in crate::desktop) fn check(painter: &Painter, centro: Pos2, lado: f32, cor: Color32) {
    icon(painter, Rect::from_center_size(centro, Vec2::splat(lado)), Icon::Check, cor);
}

/// O estado de uma etapa: giro enquanto roda, ✓ quando termina (troca em fade com um leve crescer do ✓). `lado` é o
/// quadrado do ícone (16 padrão).
pub(in crate::desktop) fn estado_de_etapa(ui: &mut Ui, concluido: bool, lado: f32) -> Response {
    let v = c_visual();
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
    let t = motion::toggle(ui.ctx(), resposta.id.with("feito"), concluido, 0.22);
    if t < 1.0 {
        giro(ui.painter(), rect.center(), lado * 0.375, v.texto_2.gamma_multiply(1.0 - t));
    }
    if t > 0.0 {
        check(ui.painter(), rect.center(), lado * (0.8 + 0.2 * t), v.texto.gamma_multiply(t));
    }
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, if concluido { "Concluído" } else { "Rodando" }));
    resposta
}

