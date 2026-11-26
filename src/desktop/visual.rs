//! v0.2.2: os primitivos visuais do vídeo promocional (`ops/DESIGN-v022.md`), o único lugar onde se desenha a
//! linguagem nova: cartão que brilha no canto, segmentado com a pílula branca que desliza em mola, interruptor que
//! estica, barra fina, chips, botões redondos e em pílula, selo, campo, tecla, giro/✓ de estado, aviso (toast), logo
//! de provedor em cinza, logo R e o wordmark "rizoma.".
//!
//! As medidas são as do HTML/CSS que gerou o vídeo (`video-apresentacao/v2/index.html` e `cena.js`) divididas por 1,5
//! (o corpo de 21 px do vídeo é o de 14 px do app). As cores vêm de `tema::c_visual()` (escuro do vídeo e o claro
//! invertido). As molas são as de `cena.js` (`S(t, ω, ζ)`), integradas por `movimento::animar_mola`.
//!
//! Regra para as telas: nada de pílula, chip ou botão desenhado à mão fora daqui. Faltou um primitivo, peça em
//! `ops/fundacao/PEDIDOS.md`.

#![allow(dead_code)]

use super::*;
use crate::ecosystem::Logo;
use crate::tema::{Visual, c_visual};
use eframe::egui::{Id, Mesh, Painter, Pos2, Response, Shape, TextureHandle, TextureOptions, epaint::Vertex};

/// As medidas do vídeo, em px do app.
pub(in crate::desktop) mod medida {
    /// Raio do cartão.
    pub const CARTAO_RAIO: u8 = 18;
    /// Recuo interno do cartão: lados e alto.
    pub const CARTAO_RECUO_X: f32 = 28.0;
    pub const CARTAO_RECUO_Y: f32 = 24.0;
    /// Segmentado normal e compacto (barra de página).
    pub const SEGMENTADO: f32 = 40.0;
    pub const SEGMENTADO_COMPACTO: f32 = 32.0;
    /// Folga entre o trilho e a pílula branca.
    pub const SEGMENTADO_FOLGA: f32 = 3.0;
    /// Interruptor.
    pub const INTERRUPTOR_L: f32 = 50.0;
    pub const INTERRUPTOR_A: f32 = 28.0;
    pub const INTERRUPTOR_BOTAO: f32 = 22.0;
    /// Barra fina.
    pub const BARRA: f32 = 4.0;
    /// Chip e chip do agente.
    pub const CHIP: f32 = 32.0;
    pub const CHIP_AGENTE: f32 = 34.0;
    /// Logo de provedor no chip do agente e nas listas.
    pub const LOGO: f32 = 22.0;
    pub const LOGO_RAIO: u8 = 6;
    /// Botão redondo (compositor) e o do ditado.
    pub const REDONDO: f32 = 32.0;
    pub const REDONDO_DITADO: f32 = 30.0;
    /// Botão principal em pílula.
    pub const BOTAO: f32 = 38.0;
    /// Selo.
    pub const SELO: f32 = 26.0;
    /// Campo.
    pub const CAMPO: f32 = 38.0;
    pub const CAMPO_RAIO: u8 = 10;
    /// Tecla (kbd).
    pub const TECLA: f32 = 22.0;
    pub const TECLA_RAIO: u8 = 6;
    /// Aviso (toast).
    pub const AVISO: f32 = 64.0;
    /// Linha de lista em cartão.
    pub const LINHA: f32 = 46.0;
    /// Velocidade do giro, em graus por segundo.
    pub const GIRO_GRAUS_S: f32 = 420.0;
}

/// As molas de `cena.js` (ω em rad/s, ζ amortecimento).
mod molas {
    /// A borda que vai na frente corre…
    pub const FRENTE: (f32, f32) = (30.0, 0.86);
    /// …e a de trás segue (segmentado).
    pub const TRAS: (f32, f32) = (15.0, 0.92);
    /// A borda de trás do botão do interruptor (estica no meio do caminho).
    pub const TRAS_INTERRUPTOR: (f32, f32) = (14.0, 0.88);
    /// Cor do interruptor.
    pub const COR: (f32, f32) = (24.0, 1.0);
    /// Largura de chip que aparece (Várias IAs).
    pub const LARGURA: (f32, f32) = (20.0, 0.86);
}

fn medio(tamanho: f32) -> FontId {
    font(tamanho, "medio")
}
fn negrito(tamanho: f32) -> FontId {
    font(tamanho, "dm-bold")
}
fn normal(tamanho: f32) -> FontId {
    font(tamanho, "dm")
}
/// A fonte mono do app (código, cron, ramos, caminhos).
pub(in crate::desktop) fn mono(tamanho: f32) -> FontId {
    FontId::monospace(tamanho)
}

/// Raio de pílula para uma altura.
fn pilula(altura: f32) -> u8 {
    (altura / 2.0).round().min(255.0) as u8
}

/// Opacidade de controle desabilitado (`estado::DESABILITADO`) quando o `ui` está desabilitado.
fn alfa_do_ui(ui: &Ui) -> f32 {
    if ui.is_enabled() { 1.0 } else { estado::DESABILITADO }
}

fn galeria(ui: &Ui, texto: &str, fonte: FontId, cor: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(texto.to_owned(), fonte, cor)
}

// ------------------------------------------------------------------------------------------------------------------
// Cartão
// ------------------------------------------------------------------------------------------------------------------

/// O brilho radial do canto de cima à direita: `radial-gradient(120% 90% at 100% 0%, branco 9 %, 0 em 42 %)`. Um
/// mesh em grade sobre a região do brilho, com os vértices do canto puxados para dentro do arredondado (o brilho não
/// vaza do cartão).
pub(in crate::desktop) fn brilho_no_canto(painter: &Painter, rect: Rect, raio: f32, intensidade: f32) {
    if let Some(m) = malha_do_brilho(rect, raio, intensidade) {
        painter.add(Shape::mesh(m));
    }
}

/// O brilho do canto como forma, para pôr num lugar guardado (`Shape::Noop` sem brilho).
pub(in crate::desktop) fn forma_do_brilho(rect: Rect, raio: f32, intensidade: f32) -> Shape {
    malha_do_brilho(rect, raio, intensidade).map(Shape::mesh).unwrap_or(Shape::Noop)
}

/// O mesh do brilho do canto (`None` sem brilho, como no claro).
fn malha_do_brilho(rect: Rect, raio: f32, intensidade: f32) -> Option<Mesh> {
    if intensidade <= 0.001 || rect.width() < 4.0 || rect.height() < 4.0 {
        return None;
    }
    let (rx, ry) = (1.2 * rect.width(), 0.9 * rect.height());
    // Até onde o brilho chega (42 % da elipse), preso ao cartão.
    let regiao = Rect::from_min_max(pos2((rect.right() - 0.42 * rx).max(rect.left()), rect.top()), pos2(rect.right(), (rect.top() + 0.42 * ry).min(rect.bottom())));
    let (nx, ny) = (((regiao.width() / 10.0).ceil() as usize).clamp(4, 48), ((regiao.height() / 10.0).ceil() as usize).clamp(4, 32));
    let r = raio.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let centro_do_canto = pos2(rect.right() - r, rect.top() + r);
    let dentro = |p: Pos2| -> Pos2 {
        if p.x > centro_do_canto.x && p.y < centro_do_canto.y {
            let d = p - centro_do_canto;
            if d.length() > r && r > 0.0 {
                return centro_do_canto + d.normalized() * r;
            }
        }
        p
    };
    let mut mesh = Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let p = pos2(regiao.left() + regiao.width() * i as f32 / nx as f32, regiao.top() + regiao.height() * j as f32 / ny as f32);
            let p = dentro(p);
            let d = (((p.x - rect.right()) / rx).powi(2) + ((p.y - rect.top()) / ry).powi(2)).sqrt();
            let a = intensidade * (1.0 - d / 0.42).clamp(0.0, 1.0);
            mesh.vertices.push(Vertex { pos: p, uv: egui::epaint::WHITE_UV, color: Color32::WHITE.gamma_multiply(a) });
        }
    }
    let linha = (nx + 1) as u32;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = j * linha + i;
            mesh.add_triangle(a, a + 1, a + linha);
            mesh.add_triangle(a + 1, a + linha + 1, a + linha);
        }
    }
    Some(mesh)
}

/// As formas da superfície de um cartão (fundo, brilho, contorno), para pôr num lugar guardado atrás do conteúdo.
fn formas_do_cartao(rect: Rect, raio: u8) -> Vec<Shape> {
    let v = c_visual();
    let mut formas = vec![Shape::rect_filled(rect, raio, v.cartao)];
    if let Some(m) = malha_do_brilho(rect, raio as f32, v.brilho) {
        formas.push(Shape::mesh(m));
    }
    formas.push(Shape::rect_stroke(rect, raio, Stroke::new(1.0_f32, v.cartao_contorno), StrokeKind::Inside));
    formas
}

/// Pinta a superfície de um cartão em `rect`: fundo, brilho no canto e contorno finíssimo. Para superfícies que se
/// desenham à mão (a casca do compositor, uma janela) no mesmo desenho do `cartao`.
pub(in crate::desktop) fn pintar_cartao(painter: &Painter, rect: Rect, raio: u8) {
    painter.add(Shape::Vec(formas_do_cartao(rect, raio)));
}

/// O cartão do vídeo: raio 18, recuo 28 × 24, brilho no canto. Ocupa a largura disponível; a altura é a do conteúdo.
pub(in crate::desktop) fn cartao<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    cartao_com(ui, vec2(medida::CARTAO_RECUO_X, medida::CARTAO_RECUO_Y), add)
}

/// `cartao` com outro recuo interno (lista que encosta nas bordas, cartão compacto).
pub(in crate::desktop) fn cartao_com<R>(ui: &mut Ui, recuo: Vec2, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let fundo = ui.painter().add(Shape::Noop);
    let dentro = Frame::new().inner_margin(margem(recuo.x, recuo.y)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    });
    // A superfície vai no lugar guardado antes do conteúdo: fica atrás do texto.
    ui.painter().set(fundo, Shape::Vec(formas_do_cartao(dentro.response.rect, medida::CARTAO_RAIO)));
    egui::InnerResponse::new(dentro.inner, dentro.response)
}

/// O título de um cartão: ícone de 20 à esquerda (opcional), título 20/600 e subtítulo 14 em texto 2, 6 px abaixo.
pub(in crate::desktop) fn titulo_de_cartao(ui: &mut Ui, icone: Option<Icon>, titulo: &str, subtitulo: Option<&str>) {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if let Some(i) = icone {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            icon(ui.painter(), r, i, v.texto);
        }
        ui.label(RichText::new(titulo).font(negrito(20.0)).color(v.texto));
    });
    if let Some(s) = subtitulo {
        ui.add_space(6.0 - ui.spacing().item_spacing.y);
        ui.label(RichText::new(s).font(normal(14.0)).color(v.texto_2));
    }
}

/// O divisor das listas em cartão (`#262626`, 1 px), de ponta a ponta do `ui`.
pub(in crate::desktop) fn divisor(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)], Stroke::new(1.0_f32, c_visual().divisor));
}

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
fn bordas_da_pilula(ctx: &egui::Context, id: Id, atual: usize) -> (f32, f32) {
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

// ------------------------------------------------------------------------------------------------------------------
// Chips
// ------------------------------------------------------------------------------------------------------------------

/// Desenha um chip (`ligado` de 0 a 1 mistura do contornado para a pílula branca).
fn chip_em(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, ligado: f32, altura: f32) -> Response {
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
fn botao_pilula(ui: &mut Ui, icone: Option<Icon>, rotulo: &str, altura: f32, principal: bool) -> Response {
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

// ------------------------------------------------------------------------------------------------------------------
// Aviso (toast)
// ------------------------------------------------------------------------------------------------------------------

/// O conteúdo de um aviso: "**Rotina concluída** · 412 testes passaram — agora".
#[derive(Clone, Debug, PartialEq)]
pub(in crate::desktop) struct Aviso {
    pub icone: Icon,
    pub titulo: String,
    /// O complemento depois do " · " (vazio = sem).
    pub complemento: String,
    /// "agora", "há 2 min"… (vazio = sem).
    pub quando: String,
}

impl Aviso {
    pub fn novo(icone: Icon, titulo: impl Into<String>, complemento: impl Into<String>) -> Self {
        Aviso { icone, titulo: titulo.into(), complemento: complemento.into(), quando: "agora".into() }
    }
}

/// A largura que o aviso pede (até `max`).
pub(in crate::desktop) fn largura_do_aviso(ctx: &egui::Context, aviso: &Aviso, max: f32) -> f32 {
    let medir = |t: &str, f: FontId| ctx.fonts(|fo| fo.layout_no_wrap(t.to_owned(), f, Color32::WHITE).size().x);
    let mut w = 17.0 + 28.0 + 12.0 + medir(&aviso.titulo, negrito(16.0));
    if !aviso.complemento.is_empty() {
        w += 7.0 + medir(&format!("· {}", aviso.complemento), normal(16.0));
    }
    if !aviso.quando.is_empty() {
        w += 28.0 + medir(&aviso.quando, normal(13.0));
    }
    (w + 23.0).min(max)
}

/// Uma linha só, cortada com "…" em `largura`.
pub(in crate::desktop) fn uma_linha(painter: &Painter, texto: &str, fonte: FontId, cor: Color32, largura: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(texto.to_owned(), fonte, cor);
    job.wrap = egui::text::TextWrapping::truncate_at_width(largura.max(10.0));
    painter.layout_job(job)
}

/// Pinta o aviso do vídeo em `rect` (pílula branca de 64, círculo preto de 28 com o ícone branco, título 16/600 preto,
/// complemento `#5a5a5a`, "agora" à direita em `#8f8f8f`). `alfa` para a entrada e a saída.
pub(in crate::desktop) fn pintar_aviso(p: &Painter, rect: Rect, aviso: &Aviso, alfa: f32) {
    let v = c_visual();
    let raio = pilula(rect.height());
    // Sombra suave para o aviso se soltar do fundo.
    p.add(Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha((90.0 * alfa) as u8) }.as_shape(rect, raio));
    p.rect_filled(rect, raio, v.principal.gamma_multiply(alfa));
    let c = pos2(rect.left() + 17.0 + 14.0, rect.center().y);
    p.circle_filled(c, 14.0, v.sobre_principal.gamma_multiply(alfa));
    icon(p, Rect::from_center_size(c, Vec2::splat(15.0)), aviso.icone, v.principal.gamma_multiply(alfa));
    let mut x = c.x + 14.0 + 12.0;
    let limite = rect.right() - 23.0;
    let mut direita = limite;
    if !aviso.quando.is_empty() {
        let g = p.layout_no_wrap(aviso.quando.clone(), normal(13.0), v.texto_3.gamma_multiply(alfa));
        direita = limite - g.size().x - 28.0;
        p.galley(pos2(limite - g.size().x, rect.center().y - g.size().y / 2.0), g, v.texto_3);
    }
    let gt = uma_linha(p, &aviso.titulo, negrito(16.0), v.sobre_principal.gamma_multiply(alfa), direita - x);
    let alto = gt.size().y;
    p.galley(pos2(x, rect.center().y - alto / 2.0), gt.clone(), v.sobre_principal);
    x += gt.size().x + 7.0;
    if !aviso.complemento.is_empty() && x < direita - 20.0 {
        let gc = p.layout_no_wrap(format!("· {}", aviso.complemento), normal(16.0), v.aviso_complemento.gamma_multiply(alfa));
        let clip = Rect::from_min_max(pos2(x, rect.top()), pos2(direita, rect.bottom()));
        p.with_clip_rect(clip.intersect(p.clip_rect())).galley(pos2(x, rect.center().y - gc.size().y / 2.0), gc, v.aviso_complemento);
    }
}

/// O aviso numa linha do `ui` (para quem o põe no fluxo).
pub(in crate::desktop) fn aviso(ui: &mut Ui, aviso: &Aviso) -> Response {
    let largura = largura_do_aviso(ui.ctx(), aviso, ui.available_width());
    let (rect, resposta) = ui.allocate_exact_size(vec2(largura, medida::AVISO), Sense::click());
    pintar_aviso(ui.painter(), rect, aviso, 1.0);
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, rotulo_do_aviso(aviso)));
    resposta
}

/// O nome do aviso para leitores de tela: o título e o complemento.
fn rotulo_do_aviso(aviso: &Aviso) -> String {
    if aviso.complemento.is_empty() { aviso.titulo.clone() } else { format!("{} · {}", aviso.titulo, aviso.complemento) }
}

/// Quanto tempo o aviso do app fica (s): mais para erro, que a pessoa precisa ler.
pub(in crate::desktop) const AVISO_DURACAO: f64 = 4.0;
pub(in crate::desktop) const AVISO_DURACAO_ERRO: f64 = 6.0;

fn id_do_aviso_do_app() -> Id {
    Id::new("visual-aviso-do-app")
}

/// O aviso do app: o retorno de uma ação (`Desktop::notice`) vira a pílula branca do vídeo no pé da janela. Erro leva o
/// ícone de alerta e fica mais tempo. Texto vazio não avisa.
pub(in crate::desktop) fn avisar(ctx: &egui::Context, texto: &str, erro: bool, agora: f64) {
    let texto = texto.trim();
    if texto.is_empty() {
        return;
    }
    let aviso = Aviso { icone: if erro { Icon::Alert } else { Icon::Check }, titulo: texto.to_owned(), complemento: String::new(), quando: "agora".into() };
    let duracao = if erro { AVISO_DURACAO_ERRO } else { AVISO_DURACAO };
    ctx.data_mut(|d| d.insert_temp(id_do_aviso_do_app(), (aviso, agora, duracao)));
}

/// Desenha o aviso do app enquanto ele vale (chamar uma vez por quadro).
pub(in crate::desktop) fn mostrar_aviso_do_app(ctx: &egui::Context) {
    let Some((aviso, desde, duracao)) = ctx.data(|d| d.get_temp::<(Aviso, f64, f64)>(id_do_aviso_do_app())) else { return };
    if !mostrar_aviso(ctx, "app", &aviso, desde, duracao) {
        ctx.data_mut(|d| d.remove::<(Aviso, f64, f64)>(id_do_aviso_do_app()));
    }
}

/// O aviso do app está na tela?
pub(in crate::desktop) fn aviso_do_app_na_tela(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<(Aviso, f64, f64)>(id_do_aviso_do_app())).is_some()
}

/// Quanto o aviso aparece em `agora` (0 a 1): entra em 0,28 s, fica `duracao` s e sai em 0,22 s.
pub(in crate::desktop) fn presenca_do_aviso(agora: f64, desde: f64, duracao: f64) -> f32 {
    let dt = agora - desde;
    if dt < 0.0 || dt > duracao + 0.22 {
        return 0.0;
    }
    let entra = movimento::sai((dt / 0.28).clamp(0.0, 1.0) as f32);
    let sai = 1.0 - movimento::sai(((dt - duracao) / 0.22).clamp(0.0, 1.0) as f32);
    entra.min(sai)
}

/// Mostra o aviso flutuando no alto da janela, centrado logo abaixo da barra de cima, por `duracao` segundos desde
/// `desde` (relógio do egui). Entra descendo 12 px com fade e sai em fade. Devolve `false` quando já sumiu (quem chamou
/// pode esquecê-lo). Fica no alto, e não no pé como no vídeo, para nunca cobrir o compositor; é só desenho (não segura
/// cliques nem cria rótulo de acessibilidade: quem avisa deixa o texto também num lugar fixo, como o rodapé).
pub(in crate::desktop) fn mostrar_aviso(ctx: &egui::Context, id: impl std::hash::Hash, aviso: &Aviso, desde: f64, duracao: f64) -> bool {
    let agora = ctx.input(|i| i.time);
    let reduzido = movimento::reduzido(ctx);
    let alfa = if reduzido { if agora - desde <= duracao { 1.0 } else { 0.0 } } else { presenca_do_aviso(agora, desde, duracao) };
    if alfa <= 0.0 {
        return agora - desde < 0.0;
    }
    let tela = ctx.screen_rect();
    let largura = largura_do_aviso(ctx, aviso, (tela.width() - 48.0).max(200.0));
    let dy = -12.0 * (1.0 - alfa);
    let rect = Rect::from_center_size(pos2(tela.center().x, tela.top() + altura::BARRA + 14.0 + medida::AVISO / 2.0 + dy), vec2(largura, medida::AVISO));
    // Só pintado, numa camada por cima de tudo: não registra controle nenhum (cliques e rótulos ficam com o que está
    // embaixo). O texto continua no rodapé, para leitores de tela.
    let dispensado = false;
    let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new(("visual-aviso", id))));
    pintar_aviso(&pintor, rect, aviso, alfa);
    // Só pede quadros seguidos enquanto entra ou sai; parado na tela, acorda só na hora de sair (o app parado não gasta
    // CPU por causa do aviso).
    let dt = agora - desde;
    if !reduzido && (dt < 0.3 || dt >= duracao) {
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((duracao - dt).max(0.016)));
    }
    !dispensado
}

// ------------------------------------------------------------------------------------------------------------------
// Logos
// ------------------------------------------------------------------------------------------------------------------

/// Desenha `tex` em `rect` com os cantos arredondados (`raio`), por um mesh em leque com as coordenadas da textura:
/// o egui não recorta imagem em canto redondo.
pub(in crate::desktop) fn imagem_arredondada(painter: &Painter, tex: egui::TextureId, rect: Rect, raio: f32, tinta: Color32) {
    let r = raio.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let mut contorno: Vec<Pos2> = Vec::new();
    let cantos = [
        (pos2(rect.right() - r, rect.top() + r), -90.0_f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    for (c, a0) in cantos {
        for k in 0..=6 {
            let a = (a0 + 90.0 * k as f32 / 6.0).to_radians();
            contorno.push(c + vec2(a.cos(), a.sin()) * r);
        }
    }
    let uv = |p: Pos2| pos2((p.x - rect.left()) / rect.width(), (p.y - rect.top()) / rect.height());
    let mut mesh = Mesh::with_texture(tex);
    mesh.vertices.push(Vertex { pos: rect.center(), uv: pos2(0.5, 0.5), color: tinta });
    for p in &contorno {
        mesh.vertices.push(Vertex { pos: *p, uv: uv(*p), color: tinta });
    }
    let n = contorno.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// O logo vem preto em fundo transparente (OpenAI, xAI): no vídeo, `filter: invert(1)` (vira branco).
fn logo_invertido(logo: Logo) -> bool {
    matches!(logo, Logo::OpenAi | Logo::Xai)
}

/// Pixels do logo em escala de cinza (`filter: grayscale(1)`), ou invertidos para os logos pretos; no tema claro, os
/// invertidos voltam ao preto.
pub(in crate::desktop) fn pixels_em_cinza(rgba: &mut [u8], inverter: bool) {
    for px in rgba.chunks_exact_mut(4) {
        let (r, g, b) = (px[0] as f32, px[1] as f32, px[2] as f32);
        let l = if inverter { 255.0 - (0.2126 * r + 0.7152 * g + 0.0722 * b) } else { 0.2126 * r + 0.7152 * g + 0.0722 * b };
        let l = l.round().clamp(0.0, 255.0) as u8;
        px[0] = l;
        px[1] = l;
        px[2] = l;
    }
}

fn textura_cinza(ctx: &egui::Context, logo: Logo, escuro: bool) -> Option<TextureHandle> {
    let id = Id::new(("visual-logo-cinza", format!("{logo:?}"), escuro));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let bytes = crate::ecosystem::bytes_do_logo(logo)?;
    let mut rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
    pixels_em_cinza(rgba.as_mut(), logo_invertido(logo) && escuro);
    let tamanho = [rgba.width() as usize, rgba.height() as usize];
    let tex = ctx.load_texture(format!("logo-cinza-{logo:?}-{escuro}"), egui::ColorImage::from_rgba_unmultiplied(tamanho, rgba.as_raw()), TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR });
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

/// O logo de um provedor em cinza, com o raio do vídeo (9/34 do lado). Sem arquivo (inicial), um quadrado elevado com
/// a letra.
pub(in crate::desktop) fn logo_cinza(painter: &Painter, logo: Logo, rect: Rect, alfa: f32) {
    let v = c_visual();
    let lado = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(lado));
    let raio = lado * 9.0 / 34.0;
    let escuro = crate::tema::escuro();
    match textura_cinza(painter.ctx(), logo, escuro) {
        Some(tex) => {
            // Os invertidos são `object-fit: contain` com 3 px de folga (de 34) no vídeo.
            let alvo = if logo_invertido(logo) { rect.shrink(lado * 3.0 / 34.0) } else { rect };
            imagem_arredondada(painter, tex.id(), alvo, raio, Color32::WHITE.gamma_multiply(alfa));
        }
        None => {
            painter.rect_filled(rect, raio, v.elevado.gamma_multiply(alfa));
            painter.rect_stroke(rect, raio, Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(alfa)), StrokeKind::Inside);
            let letra = if let Logo::Initial(c) = logo { c.to_string() } else { "?".into() };
            painter.text(rect.center(), Align2::CENTER_CENTER, letra, negrito(lado * 0.5), v.texto_2.gamma_multiply(alfa));
        }
    }
}

/// O logo de provedor como item de layout (`lado` px).
pub(in crate::desktop) fn logo_provedor(ui: &mut Ui, logo: Logo, lado: f32) -> Response {
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
    logo_cinza(ui.painter(), logo, rect, alfa_do_ui(ui));
    resposta
}

/// A estrela de 4 pontas da marca (`i-star` do vídeo), cheia, em `rect`.
pub(in crate::desktop) fn estrela(painter: &Painter, centro: Pos2, raio: f32, cor: Color32) {
    // Curvas do SVG (`M12 0C12.6 7.2 16.8 11.4 24 12 …`): cada ponta é uma curva côncava; aproximadas em 8 passos.
    let mut pontos = Vec::new();
    let pontas = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)];
    for k in 0..4 {
        let (a, b) = (pontas[k], pontas[(k + 1) % 4]);
        for s in 0..8 {
            let t = s as f32 / 8.0;
            // Bezier quadrática com o controle perto do centro (0,1 do raio): pontas finas, como a estrela do vídeo.
            let c = (a + b) * 0.1;
            let p = a * (1.0 - t) * (1.0 - t) + c * 2.0 * t * (1.0 - t) + b * t * t;
            pontos.push(centro + p * raio);
        }
    }
    // Não é convexa: desenha em leque a partir do centro.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centro, cor);
    for p in &pontos {
        mesh.colored_vertex(*p, cor);
    }
    let n = pontos.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// A logo R do vídeo: o `rizoma.png` (R branco, estrela no canto) num quadrado arredondado com raio de 23 % do lado e
/// contorno finíssimo.
pub(in crate::desktop) fn logo_r(painter: &Painter, rect: Rect, alfa: f32) {
    let lado = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(lado));
    let raio = lado * 0.23;
    if let Some(tex) = crate::marca::textura(painter.ctx()) {
        imagem_arredondada(painter, tex.id(), rect, raio, Color32::WHITE.gamma_multiply(alfa));
    } else {
        painter.rect_filled(rect, raio, Color32::from_gray(14).gamma_multiply(alfa));
        painter.text(rect.center(), Align2::CENTER_CENTER, "R", negrito(lado * 0.6), Color32::WHITE.gamma_multiply(alfa));
        estrela(painter, pos2(rect.left() + lado * 0.78, rect.top() + lado * 0.22), lado * 0.08, Color32::WHITE.gamma_multiply(alfa));
    }
    painter.rect_stroke(rect, raio, Stroke::new(1.0_f32, Color32::WHITE.gamma_multiply(0.13 * alfa)), StrokeKind::Inside);
}

/// O wordmark "rizoma." do vídeo: Space Grotesk 700 e o ponto redondo (não o ponto da fonte), na cor do texto. `pos`
/// é o começo da palavra na altura do meio. Devolve o retângulo ocupado.
pub(in crate::desktop) fn wordmark(painter: &Painter, pos: Pos2, tamanho: f32, cor: Color32) -> Rect {
    let g = painter.layout_no_wrap("rizoma".into(), font(tamanho, "space"), cor);
    let topo = pos.y - g.size().y / 2.0;
    let largura = g.size().x;
    let altura = g.size().y;
    painter.galley(pos2(pos.x, topo), g, cor);
    // O ponto fica na linha de base, como um ponto final redondo (raio ~ 0,1 do tamanho).
    let raio = (tamanho * 0.1).max(2.0);
    let centro = pos2(pos.x + largura + raio * 0.9 + tamanho * 0.04, topo + altura * 0.78 - raio * 0.3);
    painter.circle_filled(centro, raio, cor);
    Rect::from_min_max(pos2(pos.x, topo), pos2(centro.x + raio, topo + altura))
}

// ------------------------------------------------------------------------------------------------------------------
// Número grande e linha de lista
// ------------------------------------------------------------------------------------------------------------------

/// O número grande do vídeo ("3,2 bi"): 40/600 com a explicação ao lado em 14 texto 2, na linha de base. (O vídeo
/// usa 56; 40 cabe nas telas de dados sem dominar.)
pub(in crate::desktop) fn numero_grande(ui: &mut Ui, numero: &str, explicacao: &str) {
    numero_grande_em(ui, numero, explicacao, 40.0)
}

/// O número grande em outro tamanho (56 = o "enorme" do Uso no vídeo), com o espaçamento de −3 % do vídeo.
pub(in crate::desktop) fn numero_grande_em(ui: &mut Ui, numero: &str, explicacao: &str, tamanho: f32) {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let mut job = egui::text::LayoutJob::default();
        job.append(numero, 0.0, egui::TextFormat { font_id: negrito(tamanho), color: v.texto, extra_letter_spacing: -0.03 * tamanho, ..Default::default() });
        let n = ui.label(job);
        if !explicacao.is_empty() {
            let g = galeria(ui, explicacao, normal(14.0), v.texto_2);
            let (r, _) = ui.allocate_exact_size(vec2(g.size().x, n.rect.height()), Sense::hover());
            // Alinha pela linha de base do número (o número grande desce ~22 % da altura abaixo da base).
            let base = n.rect.bottom() - n.rect.height() * 0.2;
            ui.painter().galley(pos2(r.left(), base - g.size().y * 0.78), g, v.texto_2);
        }
    });
}

/// Uma linha de lista em cartão (46 px): ícone/logo opcional pintado por `antes`, rótulo 15/500 e meta 12,5 em texto 2
/// abaixo, e o que vier à direita por `direita`. Devolve a resposta da linha (hover/clique).
pub(in crate::desktop) fn linha_de_lista(ui: &mut Ui, rotulo: &str, meta: &str, antes: impl FnOnce(&mut Ui), direita: impl FnOnce(&mut Ui)) -> Response {
    let v = c_visual();
    let altura = if meta.is_empty() { 40.0 } else { medida::LINHA + 8.0 };
    let (rect, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), altura), Sense::hover());
    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
    filho.spacing_mut().item_spacing.x = 12.0;
    antes(&mut filho);
    filho.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(rotulo).font(medio(15.0)).color(v.texto));
        if !meta.is_empty() {
            ui.label(RichText::new(meta).font(normal(12.5)).color(v.texto_2));
        }
    });
    filho.with_layout(Layout::right_to_left(Align::Center), direita);
    resposta
}

/// A cor de uma página: as cores do vídeo do tema atual (atalho para as telas).
pub(in crate::desktop) fn cores() -> Visual {
    c_visual()
}

#[cfg(test)]
#[path = "../../tests/regression/campo-do-visual-sobrepoe-o-vizinho.rs"]
mod campo_do_visual_sobrepoe_o_vizinho;

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    /// Contexto com as fontes do app (as famílias `medio`, `dm-bold`, `space`).
    fn contexto() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx
    }

    fn quadro(f: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let ctx = contexto();
        let mut f = f;
        ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| f(ui));
        })
    }

    #[test]
    fn medidas_do_video_divididas_por_um_e_meio() {
        // `.seg` 60 → 40; `.tog` 76 × 42 → 50 × 28; `.chip` 48 → 32; `.btn-c` 48 → 32; `.kbd` 34 → 22; toast 96 → 64.
        assert_eq!(medida::SEGMENTADO, 40.0);
        assert_eq!((medida::INTERRUPTOR_L, medida::INTERRUPTOR_A), (50.0, 28.0));
        assert_eq!((medida::CHIP, medida::REDONDO, medida::TECLA, medida::AVISO), (32.0, 32.0, 22.0, 64.0));
        assert_eq!(medida::CARTAO_RAIO, 18);
        assert_eq!(pilula(40.0), 20, "pílula: raio = metade da altura");
    }

    #[test]
    fn segmentado_tem_itens_de_largura_igual_e_a_pilula_no_escolhido() {
        let mut trilho = Rect::NOTHING;
        let _ = quadro(|ui| {
            let antes = ui.cursor().min;
            segmentado(ui, "t", &["Manual", "Ao abrir o app", "Cron"], 2);
            trilho = Rect::from_min_max(antes, pos2(ui.min_rect().right(), antes.y + medida::SEGMENTADO));
        });
        assert!(trilho.width() > 3.0 * 80.0, "três itens com o rótulo mais largo: {}", trilho.width());
        // Sem movimento (contexto de teste), a pílula já está no alvo.
        let ctx = egui::Context::default();
        let (a, b) = bordas_da_pilula(&ctx, Id::new("x"), 2);
        assert_eq!((a, b), (2.0, 3.0));
    }

    #[test]
    fn interruptor_troca_e_avisa_mudanca() {
        let mut ligado = false;
        let ctx = contexto();
        let mut rect = Rect::NOTHING;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| rect = interruptor(ui, &mut ligado, "Modo rápido").rect);
        });
        assert_eq!(rect.size(), vec2(50.0, 28.0));
        let clique = |pressed| egui::Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let entrada = egui::RawInput { events: vec![egui::Event::PointerMoved(rect.center()), clique(true), clique(false)], ..Default::default() };
        let mut mudou = false;
        let _ = ctx.run(entrada, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| mudou = interruptor(ui, &mut ligado, "Modo rápido").changed());
        });
        assert!(ligado && mudou, "o clique liga e marca a mudança");
    }

    #[test]
    fn logos_em_cinza_e_pretos_invertidos() {
        let mut px = vec![232, 115, 76, 255, 0, 0, 0, 255];
        pixels_em_cinza(&mut px, false);
        assert!(px[0] == px[1] && px[1] == px[2], "laranja do Claude vira cinza");
        let mut preto = vec![0, 0, 0, 255];
        pixels_em_cinza(&mut preto, true);
        assert_eq!(&preto[..3], &[255, 255, 255], "logo preto (OpenAI) fica branco no escuro");
        for logo in [Logo::Claude, Logo::OpenAi, Logo::Xai, Logo::Hermes, Logo::OpenCode] {
            assert!(crate::ecosystem::bytes_do_logo(logo).is_some(), "{logo:?} tem arquivo");
        }
        assert!(crate::ecosystem::bytes_do_logo(Logo::Initial('Z')).is_none());
    }

    #[test]
    fn aviso_aparece_fica_e_some() {
        assert_eq!(presenca_do_aviso(0.0, 1.0, 4.0), 0.0, "antes de começar");
        assert!(presenca_do_aviso(1.1, 1.0, 4.0) > 0.0 && presenca_do_aviso(1.1, 1.0, 4.0) < 1.0, "entrando");
        assert_eq!(presenca_do_aviso(3.0, 1.0, 4.0), 1.0, "inteiro");
        assert_eq!(presenca_do_aviso(5.5, 1.0, 4.0), 0.0, "sumiu");
    }

    #[test]
    fn primitivos_desenham_sem_panico_nos_dois_temas() {
        for escuro in [true, false] {
            crate::tema::definir_escuro(escuro);
            let mut texto = String::new();
            let mut ligado = true;
            let saida = quadro(|ui| {
                cartao(ui, |ui| {
                    titulo_de_cartao(ui, Some(Icon::Calendar), "Execuções · novembro", Some("18 concluídas"));
                    segmentado_compacto(ui, "c", &["Custo", "Tokens", "Limites"], 1);
                    interruptor_com_estado(ui, &mut ligado, "Rotina", "Ativa", "Pausada");
                    barra_fina_com_porcentagem(ui, "b", 0.96, 300.0);
                    ui.horizontal(|ui| {
                        chip(ui, Some(Icon::Shield), "Acesso total");
                        chip_ligado(ui, None, "Várias IAs · 3");
                        chip_agente(ui, Logo::Claude, "Claude Code");
                        botao_redondo(ui, Icon::Mic, "Ditar", medida::REDONDO, false);
                        botao_redondo(ui, Icon::ArrowUp, "Enviar", medida::REDONDO, true);
                        botao_redondo_fantasma(ui, Icon::ChevronLeft, "Mês anterior", 28.0);
                    });
                    ui.horizontal(|ui| {
                        botao_principal(ui, Some(Icon::PullRequest), "Mesclar");
                        selo(ui, "Aberto", false);
                        selo(ui, "Mesclado", true);
                        tecla(ui, "Esc");
                        estado_de_etapa(ui, false, 16.0);
                        estado_de_etapa(ui, true, 16.0);
                    });
                    campo(ui, &mut texto, "0 9 * * 1-5", 200.0, true);
                    aviso(ui, &Aviso::novo(Icon::Check, "Rotina concluída", "412 testes passaram"));
                    numero_grande(ui, "3,2 bi", "tokens em 30 dias");
                    let r = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(40.0));
                    logo_r(ui.painter(), r, 1.0);
                    wordmark(ui.painter(), pos2(60.0, 30.0), 20.0, cores().texto);
                    logo_cinza(ui.painter(), Logo::Initial('Z'), r, 1.0);
                });
            });
            assert!(!saida.shapes.is_empty());
        }
        crate::tema::definir_escuro(false);
    }
}
