//! Visual › segmentado com a pílula branca que desliza em mola.

use super::*;

// ------------------------------------------------------------------------------------------------------------------
// Segmentado
// ------------------------------------------------------------------------------------------------------------------

/// Tamanho de um segmentado.
#[derive(Clone, Copy, Debug)]
pub(in crate::desktop) struct Segmentos {
    pub altura: f32,
    pub fonte: f32,
    /// Folga de cada lado do rótulo mais largo.
    pub folga: f32,
    /// Largura fixa do trilho (os itens dividem igual); `None` = a do rótulo mais largo vezes o número de itens.
    pub largura: Option<f32>,
}

impl Segmentos {
    pub const NORMAL: Segmentos = Segmentos { altura: medida::SEGMENTADO, fonte: 14.0, folga: 18.0, largura: None };
    pub const COMPACTO: Segmentos = Segmentos { altura: medida::SEGMENTADO_COMPACTO, fonte: 13.0, folga: 14.0, largura: None };
}

/// O segmentado do vídeo (40 px): trilho `#171717`, itens de largura igual e a pílula branca que desliza em mola — a
/// borda da frente corre, a de trás segue. Devolve o índice clicado (diferente do atual).
pub(in crate::desktop) fn segmentado(ui: &mut Ui, id: impl std::hash::Hash, opcoes: &[&str], atual: usize) -> Option<usize> {
    segmentado_em(ui, id, opcoes, atual, Segmentos::NORMAL)
}

/// O segmentado da barra de página (32 px, rótulo 13): mesma aparência.
pub(in crate::desktop) fn segmentado_compacto(ui: &mut Ui, id: impl std::hash::Hash, opcoes: &[&str], atual: usize) -> Option<usize> {
    segmentado_em(ui, id, opcoes, atual, Segmentos::COMPACTO)
}

/// As bordas de uma pílula que desliza (`esq`, `dir`, em qualquer unidade), depois da mola deste quadro: a borda que
/// vai na frente corre (ω 30) e a de trás segue (ω 15), como `segIdx` de `cena.js`. Serve ao segmentado e à navegação
/// da barra de cima.
pub(in crate::desktop) fn bordas_em_mola(ctx: &egui::Context, id: Id, esq: f32, dir: f32) -> (f32, f32) {
    let anterior: f32 = ctx.data(|d| d.get_temp(id.with("alvo"))).unwrap_or(esq);
    ctx.data_mut(|d| d.insert_temp(id.with("alvo"), esq));
    // Indo para a direita, a borda direita vai na frente; para a esquerda, a esquerda.
    let direita = esq >= anterior;
    let (we, ze) = if direita { molas::TRAS } else { molas::FRENTE };
    let (wd, zd) = if direita { molas::FRENTE } else { molas::TRAS };
    let a = movimento::animar_mola(ctx, id.with("esq"), esq, we, ze);
    let b = movimento::animar_mola(ctx, id.with("dir"), dir, wd, zd);
    (a, b.max(a + (dir - esq).abs() * 0.05))
}

/// Põe a pílula de `bordas_em_mola` direto no lugar, sem deslizar.
pub(in crate::desktop) fn pular_bordas(ctx: &egui::Context, id: Id, esq: f32, dir: f32) {
    ctx.data_mut(|d| d.insert_temp(id.with("alvo"), esq));
    movimento::pular_mola(ctx, id.with("esq"), esq);
    movimento::pular_mola(ctx, id.with("dir"), dir);
}

/// As bordas da pílula do segmentado, em unidades de item (0 = começo do 1º item).
pub(super) fn bordas_da_pilula(ctx: &egui::Context, id: Id, atual: usize) -> (f32, f32) {
    bordas_em_mola(ctx, id, atual as f32, atual as f32 + 1.0)
}

/// O segmentado em qualquer tamanho.
pub(in crate::desktop) fn segmentado_em(ui: &mut Ui, id: impl std::hash::Hash, opcoes: &[&str], atual: usize, tam: Segmentos) -> Option<usize> {
    let v = c_visual();
    let n = opcoes.len().max(1);
    let fonte = medio(tam.fonte);
    let maior = opcoes.iter().map(|o| galeria(ui, o, fonte.clone(), v.texto).size().x).fold(0.0_f32, f32::max);
    let folga = medida::SEGMENTADO_FOLGA;
    let largura = tam.largura.unwrap_or((maior + 2.0 * tam.folga) * n as f32 + 2.0 * folga);
    let (trilho, _) = ui.allocate_exact_size(vec2(largura, tam.altura), Sense::hover());
    let base = ui.id().with(("visual-segmentado", id));
    let alfa = alfa_do_ui(ui);
    let p = ui.painter();
    p.rect_filled(trilho, pilula(tam.altura), v.trilho.gamma_multiply(alfa));
    p.rect_stroke(trilho, pilula(tam.altura), Stroke::new(1.0_f32, v.trilho_contorno.gamma_multiply(alfa)), StrokeKind::Inside);
    let dentro = trilho.shrink(folga);
    let item = dentro.width() / n as f32;
    let atual = atual.min(n - 1);
    let (a, b) = bordas_da_pilula(ui.ctx(), base, atual);
    let ind = Rect::from_min_max(pos2(dentro.left() + a * item, dentro.top()), pos2(dentro.left() + b * item, dentro.bottom()));
    ui.painter().rect_filled(ind, pilula(dentro.height()), v.principal.gamma_multiply(alfa));
    let mut escolhido = None;
    for (i, opcao) in opcoes.iter().enumerate() {
        let r = Rect::from_min_size(pos2(dentro.left() + i as f32 * item, dentro.top()), vec2(item, dentro.height()));
        let resposta = ui.interact(r, base.with(i), Sense::click());
        // Quanto da pílula cobre este item (o rótulo troca de cor enquanto ela passa por cima).
        let cobre = ((b.min(i as f32 + 1.0) - a.max(i as f32)) / 1.0).clamp(0.0, 1.0);
        let hover = motion::toggle(ui.ctx(), base.with(("h", i)), resposta.hovered() && i != atual, estado::TRANSICAO);
        let cor = mix(mix(v.texto_2, v.texto, hover * 0.8), v.sobre_principal, cobre).gamma_multiply(alfa);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *opcao, fonte.clone(), cor);
        let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
        resposta.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), i == atual, *opcao));
        if resposta.clicked() && i != atual {
            escolhido = Some(i);
        }
    }
    escolhido
}

