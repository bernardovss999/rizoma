//! v0.2.2: o compositor no desenho do vídeo (q_017–023): cartão escuro com brilho no canto, chip do agente com logo
//! cinza + nome + seta, chips discretos de contorno ("Acesso total", modelo, modo, conta), chip ligado branco
//! ("Várias IAs · 3"), microfone em botão redondo e enviar em círculo branco.
//!
//! As medidas vêm do HTML do vídeo divididas por 1,5 (`ops/DESIGN-v022.md`); o desenho usa os primitivos de
//! `visual.rs`. Aqui ficam só as peças próprias do compositor (os seletores que encolhem por etapas na janela
//! estreita, o enviar apagado) e atalhos usados pelo resto da conversa.

use super::*;
use crate::desktop::visual;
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

/// Superfície "elevada" (chip do agente, botão redondo): `#1c1c1c` no escuro.
pub(in crate::desktop) fn c_elevado() -> Color32 {
    visual::cores().elevado
}

/// Contorno fino dos chips, botões e cartões da conversa (`#2c2c2c` no escuro).
pub(in crate::desktop) fn c_contorno() -> Color32 {
    visual::cores().elevado_contorno
}

/// Placeholder do campo (`#6e6e6e` no escuro).
pub(in crate::desktop) fn c_placeholder() -> Color32 {
    visual::cores().placeholder
}

/// O texto do placeholder do compositor, como no vídeo.
pub(in crate::desktop) fn dica_do_compositor(rodando: Option<&str>, tem_destino: bool) -> String {
    match (rodando, tem_destino) {
        (Some(nome), _) => format!("{nome} está trabalhando… Enter põe na fila"),
        (None, true) => "Peça qualquer coisa aos seus agentes…".into(),
        (None, false) => "Escolha um agente abaixo…".into(),
    }
}

/// O brilho do canto de cima à direita dos cartões da conversa, na intensidade do tema (nenhum no claro).
pub(in crate::desktop) fn brilho_do_canto(painter: &egui::Painter, rect: Rect, raio: f32) {
    visual::brilho_no_canto(painter, rect, raio, visual::cores().brilho);
}

/// Moldura do cartão do compositor: fundo do cartão, contorno fino, raio 18.
pub(in crate::desktop) fn moldura_do_compositor(respiro: f32) -> Frame {
    let v = visual::cores();
    Frame::new()
        .fill(v.cartao)
        .stroke(Stroke::new(1.0_f32, mix(v.cartao_contorno, v.texto, 0.4 * respiro)))
        .corner_radius(RAIO_CARTAO)
        // Vídeo: texto a 36 px da borda e 32 do topo; controles a 26 dos lados e 24 do fundo.
        .inner_margin(Margin { left: 17, right: 17, top: 18, bottom: 15 })
}

/// O logo de um agente em cinza, no quadrado arredondado do vídeo (`.lg`: raio 9/34).
pub(in crate::desktop) fn ladrilho_do_logo(painter: &egui::Painter, logo: crate::ecosystem::Logo, rect: Rect) {
    visual::logo_cinza(painter, logo, rect, 1.0);
}

/// Chip do agente do compositor (`visual::chip_agente`). No nível 2 de compactação da linha (janela estreita), só o
/// logo, num chip redondo da mesma família.
pub(in crate::desktop) fn chip_do_agente(ui: &mut Ui, lead: Lead, label: &str) -> egui::Response {
    let nivel = ui.data(|d| d.get_temp::<u8>(Id::new(NIVEL_COMPACTO))).unwrap_or(0);
    let compacto = nivel >= 2;
    if let (false, Lead::Logo(logo)) = (compacto, lead) {
        return visual::chip_agente(ui, logo, label);
    }
    // A mesma fonte do `visual::chip_agente` (Inter 500): medido com outra, a economia estimada não batia com o chip
    // desenhado e a linha alternava entre os níveis de compactação, descartando quadros (e cliques) a cada passada.
    let galley = ui.painter().layout_no_wrap(label.to_owned(), fonte_media(ui, 14.0), c_ink());
    let largura = largura_chip_do_agente(galley.size().x, compacto);
    if compacto {
        let economia = largura_chip_do_agente(galley.size().x, false) - largura;
        ui.data_mut(|d| *d.get_temp_mut_or_default::<f32>(Id::new(ECONOMIA).with(2u8)) += economia);
    }
    let v = visual::cores();
    let (rect, response) = ui.allocate_exact_size(vec2(largura, AGENTE_ALTURA), Sense::click());
    let rect = movimento::apertar(ui, &response, rect);
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    ui.painter().rect(rect, (AGENTE_ALTURA / 2.0) as u8, mix(v.elevado, v.elevado_contorno, 0.5 * hover), Stroke::new(1.0_f32, v.elevado_contorno), StrokeKind::Inside);
    let logo_rect = Rect::from_center_size(pos2(rect.left() + 6.0 + AGENTE_LOGO / 2.0, rect.center().y), Vec2::splat(AGENTE_LOGO));
    match lead {
        Lead::Logo(logo) => ladrilho_do_logo(ui.painter(), logo, logo_rect),
        Lead::Icon(which) => icon(ui.painter(), logo_rect.shrink(3.0), which, v.texto_2),
    }
    if !compacto {
        ui.painter().galley_with_override_text_color(pos2(logo_rect.right() + 8.0, rect.center().y - galley.size().y / 2.0), galley, v.texto);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 10.0 - CHIP_ICONE / 2.0, rect.center().y), Vec2::splat(CHIP_ICONE)), Icon::ChevronDown, v.texto_3);
    }
    let response = labeled(response, label);
    if compacto { response.on_hover_text(label) } else { response }
}

/// Inter 500 (família `medio`) quando instalada; a proporcional quando não (contextos de teste sem as fontes).
fn fonte_media(ui: &Ui, tamanho: f32) -> FontId {
    let medio = egui::FontFamily::Name("medio".into());
    if ui.ctx().fonts(|f| f.families().contains(&medio)) { FontId::new(tamanho, medio) } else { FontId::proportional(tamanho) }
}

/// Largura do chip do agente: 6 + logo 22 + 8 + nome + 6 + seta 13 + 10, a mesma conta do `visual::chip_agente`
/// (só o logo quando compacto).
pub(in crate::desktop) fn largura_chip_do_agente(texto: f32, compacto: bool) -> f32 {
    if compacto { 6.0 + AGENTE_LOGO + 6.0 } else { 6.0 + AGENTE_LOGO + 8.0 + texto + 6.0 + CHIP_ICONE + 10.0 }
}

/// Largura de um chip de contorno: 12 + ícone 13 + 6 + nome + 12 (só o ícone quando compacto).
pub(in crate::desktop) fn largura_chip(texto: f32, compacto: bool) -> f32 {
    if compacto { CHIP_ALTURA + 4.0 } else { 12.0 + CHIP_ICONE + 6.0 + texto + 12.0 }
}

/// Seletor do compositor com a cara do `visual::chip` (32, pílula, contorno `#2a2a2a`, rótulo 14 em texto 2), mas
/// que encolhe por etapas como os seletores de antes: com o nível de compactação ≥ `prioridade`, só o ícone, e a
/// largura troca na mola. Por isso não é o primitivo direto.
pub(in crate::desktop) fn chip_seletor(ui: &mut Ui, lead: Lead, label: &str, prioridade: u8) -> egui::Response {
    let v = visual::cores();
    let nivel = ui.data(|d| d.get_temp::<u8>(Id::new(NIVEL_COMPACTO))).unwrap_or(0);
    let compacto = prioridade > 0 && nivel >= prioridade;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(14.0), v.texto);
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
    let rect = movimento::apertar(ui, &response, rect);
    let aberto = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() || aberto, estado::TRANSICAO);
    ui.painter().rect(rect, (CHIP_ALTURA / 2.0) as u8, mix(v.cartao, v.elevado, hover), Stroke::new(1.0_f32, v.campo_contorno), StrokeKind::Inside);
    let tinta = mix(v.texto_2, v.texto, hover);
    let x_icone = if compacto { rect.center().x } else { rect.left() + 12.0 + CHIP_ICONE / 2.0 };
    let alvo = Rect::from_center_size(pos2(x_icone, rect.center().y), Vec2::splat(CHIP_ICONE + 1.0));
    match lead {
        Lead::Logo(logo) => visual::logo_cinza(ui.painter(), logo, alvo, 1.0),
        Lead::Icon(which) => icon(ui.painter(), alvo, which, tinta),
    }
    if !compacto {
        let x = rect.left() + 12.0 + CHIP_ICONE + 6.0;
        movimento::texto_que_troca(ui, response.id.with("nome"), galley, pos2(x, rect.center().y), tinta);
    }
    let response = labeled(response, label);
    if compacto { response.on_hover_text(label) } else { response }
}

/// Botão redondo do compositor (`visual::pintar_botao_redondo`): `principal` = círculo branco (enviar, parar);
/// `ligado` também enche (a janela de anexos aberta). Desabilitado, o mesmo desenho apagado e sem clique: o enviar do
/// vídeo é branco mesmo com o campo vazio.
pub(in crate::desktop) fn botao_redondo(ui: &mut Ui, which: Icon, tamanho: f32, principal: bool, ligado: bool, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(tamanho), if enabled { Sense::click() } else { Sense::hover() });
    visual::pintar_botao_redondo(ui, &response, rect, which, principal || ligado);
    if !enabled {
        ui.painter().circle_filled(rect.center(), tamanho / 2.0 + 0.5, visual::cores().cartao.gamma_multiply(0.45));
    }
    let response = if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
    labeled(response, which.name())
}

/// Chip "Várias IAs" (`visual::chip_alternavel`): contorno quando desligado, pílula branca com "Várias IAs · N" quando
/// há agentes escolhidos.
pub(in crate::desktop) fn chip_varias(ui: &mut Ui, label: &str, ligado: bool) -> egui::Response {
    visual::chip_alternavel(ui, Some(Icon::Layers), label, ligado)
}

/// O giro de "rodando" (`visual::giro`) num quadrado de `lado` (16 padrão).
pub(in crate::desktop) fn giro(ui: &Ui, centro: Pos2, lado: f32, cor: Color32) {
    visual::giro(ui.painter(), centro, lado * 0.375, cor);
}

/// "Ver diff ›" do rodapé de arquivos alterados (q_035): texto 2 com a seta, que acende no hover.
pub(in crate::desktop) fn link_ver_diff(ui: &mut Ui) -> egui::Response {
    let galley = ui.painter().layout_no_wrap("Ver diff".to_owned(), FontId::proportional(tipo::CORPO), c_muted());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 4.0 + CHIP_ICONE + 8.0, altura::CONTROLE), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
    let tinta = mix(visual::cores().texto_2, visual::cores().texto, hover);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0), galley, tinta);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 4.0 - CHIP_ICONE / 2.0, rect.center().y), Vec2::splat(CHIP_ICONE)), Icon::ChevronRight, tinta);
    // O nome acessível continua "Abrir diff" (o que o botão faz; os testes de regressão o procuram).
    labeled(response, "Abrir diff")
}

/// Fundo e texto de um chip: desligado, o cartão com texto 2; ligado, a pílula principal (branca no escuro).
pub(in crate::desktop) fn cores_do_chip(ligado: bool) -> (Color32, Color32) {
    let v = visual::cores();
    if ligado { (v.principal, v.sobre_principal) } else { (v.cartao, v.texto_2) }
}

#[cfg(test)]
#[path = "../../../tests/regression/compositor-v022-desenho-do-video.rs"]
mod compositor_v022_desenho_do_video;
