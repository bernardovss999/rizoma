//! Visual › cartão que brilha no canto, título de cartão e divisor.

use super::*;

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
pub(super) fn malha_do_brilho(rect: Rect, raio: f32, intensidade: f32) -> Option<Mesh> {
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
pub(super) fn formas_do_cartao(rect: Rect, raio: u8) -> Vec<Shape> {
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

