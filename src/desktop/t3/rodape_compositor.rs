//! v0.2.2: o compositor no desenho do vídeo (q_017–023): cartão escuro com brilho no canto, chip do agente com logo
//! cinza + nome + seta, chips discretos de contorno ("Acesso total", modelo, modo, conta), chip ligado branco
//! ("Várias IAs · 3"), microfone em botão redondo e enviar em círculo branco.
//!
//! As medidas vêm do HTML do vídeo divididas por 1,5 (`ops/DESIGN-v022.md`). Os auxiliares genéricos daqui (brilho,
//! chip, botão redondo) são provisórios até os primitivos de `visual.rs` existirem.

use super::*;
use eframe::egui::Pos2;

/// Altura da linha de controles do compositor (56 px de vídeo).
pub(in crate::desktop) const LINHA: f32 = 36.0;
/// Chip do agente: 52 px de vídeo.
const AGENTE_ALTURA: f32 = 34.0;
/// Logo do agente no chip: 34 px de vídeo, raio 9.
const AGENTE_LOGO: f32 = 22.0;
/// Chip de contorno: 48 px de vídeo.
pub(in crate::desktop) const CHIP_ALTURA: f32 = 32.0;
/// Ícone dentro do chip: 20 px de vídeo.
const CHIP_ICONE: f32 = 13.0;
/// Botão redondo do compositor (microfone, anexo, enviar): 48 px de vídeo.
pub(in crate::desktop) const REDONDO: f32 = 32.0;
/// Raio do cartão do compositor.
pub(in crate::desktop) const RAIO_CARTAO: u8 = 18;

/// Superfície "elevada" (chip do agente, botão redondo): `#1a1a1a`/`#1c1c1c` no escuro.
pub(in crate::desktop) fn c_elevado() -> Color32 {
    mix(c_card(), c_ink(), 0.065)
}

/// Contorno fino dos chips e botões (`#2a2a2a`/`#2c2c2c` no escuro).
pub(in crate::desktop) fn c_contorno() -> Color32 {
    mix(c_card(), c_ink(), 0.12)
}

/// Placeholder do campo (`#6e6e6e` no escuro).
pub(in crate::desktop) fn c_placeholder() -> Color32 {
    mix(c_muted(), c_card(), 0.28)
}

/// O texto do placeholder do compositor, como no vídeo.
pub(in crate::desktop) fn dica_do_compositor(rodando: Option<&str>, tem_destino: bool) -> String {
    match (rodando, tem_destino) {
        (Some(nome), _) => format!("{nome} está trabalhando… Enter põe na fila"),
        (None, true) => "Peça qualquer coisa aos seus agentes…".into(),
        (None, false) => "Escolha um agente abaixo…".into(),
    }
}

/// TODO v022: trocar pelo primitivo (`visual::cartao`, brilho no canto). Brilho radial a partir do canto superior
/// direito (`radial-gradient(120% 90% at 100% 0%, branco 9 %, 0 em 42 %)` do vídeo): uma malha com a cor em cada
/// vértice, que o egui interpola sem degraus; fora do canto arredondado de `raio`, transparente.
pub(in crate::desktop) fn brilho_do_canto(painter: &egui::Painter, rect: Rect, raio: f32) {
    let forca = if crate::tema::escuro() { 0.09 } else { 0.0 };
    if forca <= 0.0 || rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let (rx, ry) = (rect.width() * 1.2 * 0.42, rect.height() * 0.9 * 0.42);
    let area = Rect::from_min_max(pos2((rect.right() - rx).max(rect.left()), rect.top()), pos2(rect.right(), (rect.top() + ry).min(rect.bottom())));
    let (nx, ny) = (36usize, 20usize);
    let canto = pos2(rect.right() - raio, rect.top() + raio);
    let alfa_em = |p: Pos2| -> f32 {
        let (dx, dy) = ((rect.right() - p.x) / rx, (p.y - rect.top()) / ry);
        let d = (dx * dx + dy * dy).sqrt();
        let mut a = forca * (1.0 - d).max(0.0);
        // Fora do arco do canto (e colado na borda), nada: o brilho fica dentro do cartão.
        if p.x > canto.x && p.y < canto.y && (p - canto).length() > raio - 1.0 {
            a = 0.0;
        }
        if p.y < rect.top() + 1.0 || p.x > rect.right() - 1.0 {
            a = 0.0;
        }
        a
    };
    let mut mesh = egui::Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            // Mais pontos perto do canto, onde o arco e o brilho mudam depressa.
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let p = pos2(area.right() - area.width() * u * u, area.top() + area.height() * v * v);
            let a = alfa_em(p);
            mesh.colored_vertex(p, Color32::from_white_alpha((a * 255.0).round() as u8));
        }
    }
    let largura = (nx + 1) as u32;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let (a, b, c, d) = (j * largura + i, j * largura + i + 1, (j + 1) * largura + i, (j + 1) * largura + i + 1);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Moldura do cartão do compositor: fundo do cartão, contorno fino, raio 18.
pub(in crate::desktop) fn moldura_do_compositor(respiro: f32) -> Frame {
    Frame::new()
        .fill(c_card())
        .stroke(Stroke::new(1.0_f32, mix(mix(c_card(), c_ink(), 0.13), c_ink(), 0.4 * respiro)))
        .corner_radius(RAIO_CARTAO)
        // Vídeo: texto a 36 px da borda e 32 do topo; controles a 26 dos lados e 24 do fundo.
        .inner_margin(Margin { left: 17, right: 17, top: 18, bottom: 15 })
}

fn pressionar(ui: &Ui, response: &egui::Response, rect: Rect) -> Rect {
    movimento::apertar(ui, response, rect)
}

/// O logo de um agente num ladrilho arredondado (o `.lg` do vídeo: 34 px, raio 9, cinza).
pub(in crate::desktop) fn ladrilho_do_logo(painter: &egui::Painter, logos: &Logos, logo: crate::ecosystem::Logo, rect: Rect) {
    painter.rect_filled(rect, (rect.width() * 0.27) as u8, mix(c_card(), c_ink(), 0.09));
    // TODO v022: trocar pelo primitivo (logo de provedor em cinza).
    crate::desktop::icones::logo(painter, logos, logo, rect.shrink(rect.width() * 0.2), 1.0);
}

/// Chip do agente do compositor: fundo elevado + contorno, logo de 22 px, nome 14/500 e seta.
/// No nível 2 de compactação da linha (janela estreita), só o logo.
pub(in crate::desktop) fn chip_do_agente(ui: &mut Ui, logos: &Logos, lead: Lead, label: &str) -> egui::Response {
    let nivel = ui.data(|d| d.get_temp::<u8>(Id::new(NIVEL_COMPACTO))).unwrap_or(0);
    let compacto = nivel >= 2;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(14.0, egui::FontFamily::Name("medio".into())).fallback_prop(ui), c_ink());
    let largura = largura_chip_do_agente(galley.size().x, compacto);
    if compacto {
        let economia = largura_chip_do_agente(galley.size().x, false) - largura;
        ui.data_mut(|d| *d.get_temp_mut_or_default::<f32>(Id::new(ECONOMIA).with(2u8)) += economia);
    }
    let (rect, response) = ui.allocate_exact_size(vec2(largura, AGENTE_ALTURA), Sense::click());
    let rect = pressionar(ui, &response, rect);
    let aberto = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() || aberto, estado::TRANSICAO);
    let fundo = mix(c_elevado(), c_ink(), 0.04 * hover);
    ui.painter().rect(rect, (AGENTE_ALTURA / 2.0) as u8, fundo, Stroke::new(1.0_f32, mix(c_contorno(), c_ink(), 0.08 * hover)), StrokeKind::Inside);
    let logo_rect = Rect::from_center_size(pos2(rect.left() + 6.0 + AGENTE_LOGO / 2.0, rect.center().y), Vec2::splat(AGENTE_LOGO));
    match lead {
        Lead::Logo(logo) => ladrilho_do_logo(ui.painter(), logos, logo, logo_rect),
        Lead::Icon(which) => icon(ui.painter(), logo_rect.shrink(3.0), which, c_muted()),
    }
    if !compacto {
        ui.painter().galley_with_override_text_color(pos2(logo_rect.right() + 7.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 11.0 - CHIP_ICONE / 2.0, rect.center().y), Vec2::splat(CHIP_ICONE)), Icon::ChevronDown, mix(c_muted(), c_ink(), 0.4 * hover));
    }
    let response = labeled(response, label);
    if compacto { response.on_hover_text(label) } else { response }
}

/// Largura do chip do agente: 6 + logo 22 + 7 + nome + 6 + seta 13 + 11 (só o logo quando compacto).
pub(in crate::desktop) fn largura_chip_do_agente(texto: f32, compacto: bool) -> f32 {
    if compacto { 6.0 + AGENTE_LOGO + 6.0 } else { 6.0 + AGENTE_LOGO + 7.0 + texto + 6.0 + CHIP_ICONE + 11.0 }
}

/// Largura de um chip de contorno: 12 + ícone 13 + 6 + nome + 12 (só o ícone quando compacto).
pub(in crate::desktop) fn largura_chip(texto: f32, compacto: bool) -> f32 {
    if compacto { CHIP_ALTURA + 4.0 } else { 12.0 + CHIP_ICONE + 6.0 + texto + 12.0 }
}

/// TODO v022: trocar pelo primitivo (`visual::chip`/`visual::chip_ligado`). Chip de contorno do compositor (altura
/// 32, pílula, contorno `#2a2a2a`, rótulo 14 em texto 2, ícone 13); `ligado` vira a pílula branca com texto preto.
/// Encolhe por etapas como os seletores antigos: com o nível de compactação ≥ `prioridade`, só o ícone.
pub(in crate::desktop) fn chip_seletor(ui: &mut Ui, logos: &Logos, lead: Lead, label: &str, prioridade: u8, ligado: bool) -> egui::Response {
    let nivel = ui.data(|d| d.get_temp::<u8>(Id::new(NIVEL_COMPACTO))).unwrap_or(0);
    let compacto = prioridade > 0 && nivel >= prioridade;
    let fonte = if ligado { FontId::new(14.0, egui::FontFamily::Name("medio".into())).fallback_prop(ui) } else { FontId::proportional(14.0) };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), fonte, c_ink());
    let largura = largura_chip(galley.size().x, compacto);
    if compacto {
        let id = Id::new(ECONOMIA).with(prioridade);
        let economia = largura_chip(galley.size().x, false) - largura;
        ui.data_mut(|d| *d.get_temp_mut_or_default::<f32>(id) += economia);
    }
    let id_largura = ui.next_auto_id().with("largura");
    let era_compacto = ui.data(|d| d.get_temp::<bool>(id_largura.with("compacto")));
    ui.data_mut(|d| d.insert_temp(id_largura.with("compacto"), compacto));
    let largura = movimento::largura_que_troca(ui, id_largura, largura, era_compacto != Some(compacto));
    let (rect, response) = ui.allocate_exact_size(vec2(largura, CHIP_ALTURA), Sense::click());
    let rect = pressionar(ui, &response, rect);
    let aberto = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() || aberto, estado::TRANSICAO);
    let liga = motion::toggle(ui.ctx(), response.id.with("ligado"), ligado, 0.18);
    let raio = (CHIP_ALTURA / 2.0) as u8;
    let fundo = mix(mix(c_card(), c_ink(), 0.05 * hover), c_ink(), liga);
    let contorno = mix(mix(c_contorno(), c_ink(), 0.1 * hover), c_ink(), liga);
    ui.painter().rect(rect, raio, fundo, Stroke::new(1.0_f32, contorno), StrokeKind::Inside);
    let tinta = mix(mix(c_muted(), c_ink(), 0.45 * hover), c_paper(), liga);
    let x_icone = if compacto { rect.center().x } else { rect.left() + 12.0 + CHIP_ICONE / 2.0 };
    let alvo = Rect::from_center_size(pos2(x_icone, rect.center().y), Vec2::splat(CHIP_ICONE + 1.0));
    match lead {
        Lead::Logo(logo) => crate::desktop::icones::logo(ui.painter(), logos, logo, alvo, 1.0),
        Lead::Icon(which) => icon(ui.painter(), alvo, which, tinta),
    }
    if !compacto {
        let x = rect.left() + 12.0 + CHIP_ICONE + 6.0;
        movimento::texto_que_troca(ui, response.id.with("nome"), galley, pos2(x, rect.center().y), tinta);
    }
    let response = labeled(response, label);
    if compacto { response.on_hover_text(label) } else { response }
}

/// TODO v022: trocar pelo primitivo (`visual::botao_redondo`). Botão redondo do compositor: `#1c1c1c` + contorno
/// `#2c2c2c`; `principal` = círculo branco com ícone preto (o enviar). Desabilitado, o principal fica na camada
/// neutra.
pub(in crate::desktop) fn botao_redondo(ui: &mut Ui, which: Icon, tamanho: f32, principal: bool, ligado: bool, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(tamanho), if enabled { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, estado::TRANSICAO);
    let press = movimento::aperto(ui, &response, 0.94);
    let raio = tamanho / 2.0 * press;
    let cheio = motion::toggle(ui.ctx(), response.id.with("cheio"), principal || ligado, 0.18);
    // O principal do vídeo é branco mesmo com o campo vazio; desabilitado, só apaga um pouco.
    let apagado = if principal && !enabled { 0.42 } else { 0.0 };
    let fundo = mix(mix(c_elevado(), c_ink(), 0.06 * hover), mix(mix(c_ink(), c_card(), 0.1 * hover), c_card(), apagado), cheio);
    ui.painter().circle_filled(rect.center(), raio, fundo);
    if cheio < 1.0 {
        ui.painter().circle_stroke(rect.center(), raio - 0.5, Stroke::new(1.0_f32, c_contorno().gamma_multiply(1.0 - cheio)));
    }
    let tinta = if !enabled && !principal { c_muted().gamma_multiply(0.8) } else { mix(c_ink(), c_paper(), cheio) };
    if which == Icon::Stop {
        ui.painter().rect_filled(Rect::from_center_size(rect.center(), Vec2::splat(icone::MINI * press)), 2.0, tinta);
    } else {
        let lado = if tamanho >= 30.0 { icone::PADRAO } else { tamanho * 0.5 };
        icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(lado * press)), which, tinta);
    }
    labeled(response, which.name())
}

/// TODO v022: trocar pelo primitivo (ícone `layers` do Lucide; pedido em `ops/fundacao/PEDIDOS.md`). Três losangos
/// empilhados, como o `i-layers` do vídeo.
pub(in crate::desktop) fn icone_camadas(painter: &egui::Painter, rect: Rect, cor: Color32) {
    let s = rect.width() / 24.0;
    let p = |x: f32, y: f32| pos2(rect.left() + x * s, rect.top() + y * s);
    let traco = Stroke::new((2.0 * s).max(1.2), cor);
    painter.add(egui::Shape::closed_line(vec![p(12.0, 2.0), p(22.0, 7.0), p(12.0, 12.0), p(2.0, 7.0)], traco));
    painter.add(egui::Shape::line(vec![p(2.0, 12.0), p(12.0, 17.0), p(22.0, 12.0)], traco));
    painter.add(egui::Shape::line(vec![p(2.0, 17.0), p(12.0, 22.0), p(22.0, 17.0)], traco));
}

/// Chip "Várias IAs" no desenho do vídeo: contorno quando desligado, pílula branca com "Várias IAs · N" quando há
/// agentes escolhidos.
pub(in crate::desktop) fn chip_varias(ui: &mut Ui, label: &str, ligado: bool) -> egui::Response {
    let fonte = FontId::new(14.0, egui::FontFamily::Name("medio".into())).fallback_prop(ui);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), fonte, c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(largura_chip(galley.size().x, false), CHIP_ALTURA), Sense::click());
    let rect = pressionar(ui, &response, rect);
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    let liga = motion::toggle(ui.ctx(), response.id.with("ligado"), ligado, 0.18);
    let ((fundo_off, tinta_off), (fundo_on, tinta_on)) = (cores_do_chip(false), cores_do_chip(true));
    let fundo = mix(mix(fundo_off, c_ink(), 0.05 * hover), fundo_on, liga);
    let contorno = mix(mix(c_contorno(), c_ink(), 0.1 * hover), fundo_on, liga);
    ui.painter().rect(rect, (CHIP_ALTURA / 2.0) as u8, fundo, Stroke::new(1.0_f32, contorno), StrokeKind::Inside);
    let tinta = mix(mix(tinta_off, c_ink(), 0.45 * hover), tinta_on, liga);
    icone_camadas(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0 + CHIP_ICONE / 2.0, rect.center().y), Vec2::splat(CHIP_ICONE + 1.0)), tinta);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 12.0 + CHIP_ICONE + 6.0, rect.center().y - galley.size().y / 2.0), galley, tinta);
    labeled(response, label)
}

/// TODO v022: trocar pelo primitivo (`visual::giro`). O giro do vídeo (`i-spin`): círculo com trilho a 22 % e um arco
/// de 90° girando a 420°/s; com movimento reduzido, o arco fica parado.
pub(in crate::desktop) fn giro(ui: &Ui, centro: Pos2, lado: f32, cor: Color32) {
    let r = lado * 9.0 / 24.0;
    let traco = Stroke::new((lado / 12.0).max(1.4), cor);
    ui.painter().circle_stroke(centro, r, Stroke::new(traco.width, cor.gamma_multiply(0.22)));
    let ligado = motion::get(ui.ctx()).on;
    let t = if ligado { ui.input(|i| i.time) as f32 } else { 0.0 };
    let inicio = (t * 420.0).to_radians() - std::f32::consts::FRAC_PI_2;
    let pontos: Vec<Pos2> = (0..=12).map(|k| {
        let a = inicio + k as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
        pos2(centro.x + a.cos() * r, centro.y + a.sin() * r)
    }).collect();
    ui.painter().add(egui::Shape::line(pontos, traco));
    if ligado {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// "Ver diff ›" do rodapé de arquivos alterados (q_035): texto 2 com a seta, que acende no hover.
pub(in crate::desktop) fn link_ver_diff(ui: &mut Ui) -> egui::Response {
    let galley = ui.painter().layout_no_wrap("Ver diff".to_owned(), FontId::proportional(tipo::CORPO), c_muted());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 4.0 + CHIP_ICONE + 8.0, altura::CONTROLE), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
    let tinta = mix(c_muted(), c_ink(), hover);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0), galley, tinta);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 4.0 - CHIP_ICONE / 2.0, rect.center().y), Vec2::splat(CHIP_ICONE)), Icon::ChevronRight, tinta);
    // O nome acessível continua "Abrir diff" (o que o botão faz; os testes de regressão o procuram).
    labeled(response, "Abrir diff")
}

/// Fundo e texto de um chip: desligado, o cartão com texto 2; ligado, a pílula principal (branca no escuro).
pub(in crate::desktop) fn cores_do_chip(ligado: bool) -> (Color32, Color32) {
    if ligado { (c_ink(), c_paper()) } else { (c_card(), c_muted()) }
}

/// Fonte com recuo para a proporcional quando a família pedida não existe (o contexto de teste não carrega a Inter).
trait Recuo {
    fn fallback_prop(self, ui: &Ui) -> FontId;
}

impl Recuo for FontId {
    fn fallback_prop(self, ui: &Ui) -> FontId {
        let existe = ui.ctx().fonts(|f| f.families().contains(&self.family));
        if existe { self } else { FontId::proportional(self.size) }
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/compositor-v022-desenho-do-video.rs"]
mod compositor_v022_desenho_do_video;
