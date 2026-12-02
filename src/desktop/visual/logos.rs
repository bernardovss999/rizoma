//! Visual › imagens arredondadas, logos de provedor em cinza, logo R e wordmark.

use super::*;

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
pub(super) fn logo_invertido(logo: Logo) -> bool {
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

pub(super) fn textura_cinza(ctx: &egui::Context, logo: Logo, escuro: bool) -> Option<TextureHandle> {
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

