//! Visual › interruptor que estica e barra fina.

use super::*;

// ------------------------------------------------------------------------------------------------------------------
// Interruptor
// ------------------------------------------------------------------------------------------------------------------

/// O interruptor do vídeo (50 × 28): desligado, trilho `#262626` e botão cinza; ligado, trilho branco e botão preto. O
/// botão estica no meio do caminho (a borda da frente corre, a de trás segue). `rotulo` é o nome para leitores de
/// tela e testes (não aparece). Clicar troca `ligado` e marca a resposta como mudada.
pub(in crate::desktop) fn interruptor(ui: &mut Ui, ligado: &mut bool, rotulo: &str) -> Response {
    let v = c_visual();
    let (rect, mut resposta) = ui.allocate_exact_size(vec2(medida::INTERRUPTOR_L, medida::INTERRUPTOR_A), Sense::click());
    if resposta.clicked() {
        *ligado = !*ligado;
        resposta.mark_changed();
    }
    let alvo = if *ligado { 1.0 } else { 0.0 };
    let ctx = ui.ctx().clone();
    let id = resposta.id;
    let f = movimento::animar_mola(&ctx, id.with("cor"), alvo, molas::COR.0, molas::COR.1).clamp(0.0, 1.0);
    let (wl, zl) = if *ligado { molas::TRAS_INTERRUPTOR } else { molas::FRENTE };
    let (wr, zr) = if *ligado { molas::FRENTE } else { molas::TRAS_INTERRUPTOR };
    let l = movimento::animar_mola(&ctx, id.with("esq"), alvo, wl, zl);
    let r = movimento::animar_mola(&ctx, id.with("dir"), alvo, wr, zr);
    let alfa = alfa_do_ui(ui);
    let hover = motion::toggle(&ctx, id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let trilho = mix(mix(v.interruptor_trilho, v.selo_contorno, hover * 0.5), v.principal, f);
    let p = ui.painter();
    p.rect_filled(rect, pilula(rect.height()), trilho.gamma_multiply(alfa));
    let folga = (medida::INTERRUPTOR_A - medida::INTERRUPTOR_BOTAO) / 2.0;
    let curso = medida::INTERRUPTOR_L - 2.0 * folga - medida::INTERRUPTOR_BOTAO;
    let x0 = rect.left() + folga + curso * l;
    let x1 = (rect.left() + folga + medida::INTERRUPTOR_BOTAO + curso * r).max(x0 + medida::INTERRUPTOR_BOTAO * 0.6);
    let botao = Rect::from_min_max(pos2(x0, rect.top() + folga), pos2(x1, rect.bottom() - folga));
    p.rect_filled(botao, pilula(botao.height()), mix(v.interruptor_botao, v.sobre_principal, f).gamma_multiply(alfa));
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    let marcado = *ligado;
    resposta.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, alfa > 0.99, marcado, rotulo));
    resposta
}

/// O interruptor com o estado escrito ao lado, como a rotina do vídeo ("Ativa" / "Pausada", 14/500 à esquerda).
pub(in crate::desktop) fn interruptor_com_estado(ui: &mut Ui, ligado: &mut bool, rotulo: &str, texto_ligado: &str, texto_desligado: &str) -> Response {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let texto = if *ligado { texto_ligado } else { texto_desligado };
        let cor = if *ligado { v.texto } else { v.texto_3 };
        ui.label(RichText::new(texto).font(medio(14.0)).color(cor));
        interruptor(ui, ligado, rotulo)
    })
    .inner
}

// ------------------------------------------------------------------------------------------------------------------
// Barra fina
// ------------------------------------------------------------------------------------------------------------------

/// Pinta a barra fina em `rect`: trilho `#262626` e preenchimento branco até `fracao` (0 a 1).
pub(in crate::desktop) fn pintar_barra_fina(painter: &Painter, rect: Rect, fracao: f32) {
    let v = c_visual();
    let raio = pilula(rect.height());
    painter.rect_filled(rect, raio, v.divisor);
    let f = fracao.clamp(0.0, 1.0);
    if f > 0.0 {
        let cheio = Rect::from_min_size(rect.min, vec2((rect.width() * f).max(rect.height()), rect.height()));
        painter.rect_filled(cheio, raio, v.principal);
    }
}

/// A barra fina do vídeo (4 px, raio 2), de `largura` px (`f32::INFINITY` = o que sobra). O preenchimento cresce até
/// o valor com ease-out quando o valor muda.
pub(in crate::desktop) fn barra_fina(ui: &mut Ui, id: impl std::hash::Hash, fracao: f32, largura: f32) -> Response {
    let largura = if largura.is_finite() { largura } else { ui.available_width() };
    let (rect, resposta) = ui.allocate_exact_size(vec2(largura, medida::BARRA.max(8.0)), Sense::hover());
    let id = ui.id().with(("barra-fina", id));
    let f = movimento::animar(ui.ctx(), id, fracao.clamp(0.0, 1.0), 0.6, movimento::Curva::Sai);
    let barra = Rect::from_center_size(rect.center(), vec2(rect.width(), medida::BARRA));
    pintar_barra_fina(ui.painter(), barra, f);
    resposta
}

/// A barra fina com a porcentagem à direita (16/600, números tabulares), como os limites do Uso.
pub(in crate::desktop) fn barra_fina_com_porcentagem(ui: &mut Ui, id: impl std::hash::Hash, fracao: f32, largura: f32) -> Response {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let texto = format!("{:.0} %", (fracao.clamp(0.0, 1.0) * 100.0).round());
        let g = galeria(ui, &texto, negrito(16.0), v.texto);
        let largura = if largura.is_finite() { largura } else { ui.available_width() - g.size().x - 14.0 };
        let r = barra_fina(ui, id, fracao, largura.max(20.0));
        ui.label(RichText::new(texto).font(negrito(16.0)).color(v.texto));
        r
    })
    .inner
}

