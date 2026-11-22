//! Gavetas que deslizam com o conteúdo à vista e regiões que crescem em altura.
//!
//! O `show_animated_inside` do egui desenha um painel **vazio** enquanto anima e o conteúdo só aparece no fim (ao
//! fechar, some no primeiro quadro). Aqui o painel cresce na curva da gaveta do t3code e o conteúdo, já na largura
//! final, entra deslizando junto com a borda: a barra lateral vem da esquerda, o diff da direita, o terminal de baixo.
//! A largura que a pessoa escolheu (arrastando a borda) continua guardada: no meio da animação o painel usa uma
//! largura exata e, no fim do quadro, a guardada volta.
//!
//! O conteúdo sempre roda num filho do painel (parado ou animando), para os ids de dentro (rolagem, hover) serem os
//! mesmos nos dois estados.

use super::animador::animar;
use super::curvas::Curva;
use super::reduzido;
use eframe::egui::containers::panel::PanelState;
use eframe::egui::{self, Id, Rect, Response, Ui, UiBuilder, vec2};
use std::ops::RangeInclusive;

/// Abrir e fechar (s): a gaveta do t3code sai rápido e assenta devagar.
const ABRE: f32 = 0.30;
const FECHA: f32 = 0.24;

/// De que lado a gaveta lateral fica.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lado {
    Esquerda,
    Direita,
}

/// Quanto da gaveta `id` está aberto agora (0 a 1).
fn abertura(ui: &Ui, id: Id, aberta: bool) -> f32 {
    animar(ui.ctx(), id.with("gaveta"), if aberta { 1.0 } else { 0.0 }, if aberta { ABRE } else { FECHA }, Curva::Gaveta)
}

/// O conteúdo num filho do painel com `extra` px a mais de largura (ou altura) e deslocado `dx` (a parte que ainda não
/// entrou fica fora do recorte do painel). O painel ocupa o retângulo dele inteiro: o egui mede a largura do painel
/// pelo que o conteúdo ocupa, e o filho não conta; sem isso a barra encolheria para a largura mínima.
fn no_filho<R>(ui: &mut Ui, dx: f32, extra: egui::Vec2, conteudo: impl FnOnce(&mut Ui) -> R) -> R {
    let r = ui.max_rect();
    ui.expand_to_include_rect(r);
    let rect = Rect::from_min_size(r.min + vec2(dx, 0.0), r.size() + extra);
    let mut filho = ui.new_child(UiBuilder::new().max_rect(rect).layout(*ui.layout()));
    conteudo(&mut filho)
}

/// Painel lateral que abre e fecha deslizando. `id` é o mesmo do `SidePanel::left/right`; `padrao` e `faixa`, os do
/// painel (a largura antes de a pessoa mexer e os limites). Fechada e parada, não desenha nada e devolve `None`.
#[allow(clippy::too_many_arguments)]
pub fn gaveta_lateral<R>(
    ui: &mut Ui,
    painel: egui::SidePanel,
    id: Id,
    lado: Lado,
    aberta: bool,
    padrao: f32,
    faixa: RangeInclusive<f32>,
    conteudo: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let k = abertura(ui, id, aberta);
    if k <= 0.001 {
        return None;
    }
    if k >= 0.999 {
        return Some(painel.show_inside(ui, |ui| no_filho(ui, 0.0, egui::Vec2::ZERO, conteudo)).inner);
    }
    let ctx = ui.ctx().clone();
    let guardada = PanelState::load(&ctx, id);
    let (minimo, maximo) = (*faixa.start(), *faixa.end());
    let cheia = guardada.map_or(padrao, |s| s.rect.width()).clamp(minimo.min(maximo), maximo).min(ui.available_width()).max(1.0);
    let largura = (cheia * k).max(1.0);
    let falta = cheia - largura;
    // À esquerda o conteúdo encosta na borda que anda (vem da esquerda); à direita, também (vem da direita).
    let dx = if lado == Lado::Esquerda { -falta } else { 0.0 };
    let resposta = painel.resizable(false).exact_width(largura).show_inside(ui, |ui| no_filho(ui, dx, vec2(falta, 0.0), conteudo));
    devolver_tamanho(&ctx, id, guardada);
    Some(resposta.inner)
}

/// Painel de baixo (o terminal) que sobe e desce deslizando, com `altura` cheia.
pub fn gaveta_de_baixo<R>(ui: &mut Ui, painel: egui::TopBottomPanel, id: Id, altura: f32, aberta: bool, conteudo: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let k = abertura(ui, id, aberta);
    if k <= 0.001 {
        return None;
    }
    if k >= 0.999 {
        return Some(painel.show_inside(ui, |ui| no_filho(ui, 0.0, egui::Vec2::ZERO, conteudo)).inner);
    }
    let ctx = ui.ctx().clone();
    let guardada = PanelState::load(&ctx, id);
    let atual = (altura * k).max(1.0);
    let falta = altura - atual;
    let resposta = painel.resizable(false).exact_height(atual).show_inside(ui, |ui| no_filho(ui, 0.0, vec2(0.0, falta), conteudo));
    devolver_tamanho(&ctx, id, guardada);
    Some(resposta.inner)
}

/// O egui guardou o tamanho do meio da animação: volta o de repouso.
fn devolver_tamanho(ctx: &egui::Context, id: Id, guardada: Option<PanelState>) {
    ctx.data_mut(|d| match guardada {
        Some(estado) => d.insert_persisted(id, estado),
        None => d.remove::<PanelState>(id),
    });
}

/// Altura livre do filho onde o conteúdo se mede (o recorte mostra só a altura animada).
const ALTURA_LIVRE: f32 = 100_000.0;

/// Região que cresce e encolhe em altura animada, como o campo de chat de referência: enquanto se digita, ease-out
/// curto (0,15 s); nas outras mudanças (enviar e limpar, abrir), a mola (0,4 s). O conteúdo é medido num filho de
/// altura livre e mostrado recortado na altura de agora; a altura nova vale a partir do quadro seguinte.
pub fn altura_animada(ui: &mut Ui, id: Id, conteudo: impl FnOnce(&mut Ui) -> Response) -> Response {
    let ctx = ui.ctx().clone();
    if reduzido(&ctx) {
        ctx.data_mut(|d| d.remove::<(f32, bool)>(id));
        return conteudo(ui);
    }
    let guardada: Option<(f32, bool)> = ctx.data(|d| d.get_temp(id));
    let mostrada = guardada.map(|(natural, digitando)| {
        let (duracao, curva) = if digitando { (0.15, Curva::Sai) } else { (0.4, Curva::Mola) };
        animar(&ctx, id.with("altura"), natural, duracao, curva).max(0.0)
    });
    let largura = ui.available_width();
    let livre = Rect::from_min_size(ui.cursor().min, vec2(largura, ALTURA_LIVRE));
    let mut filho = ui.new_child(UiBuilder::new().max_rect(livre).layout(*ui.layout()));
    if let Some(h) = mostrada {
        filho.set_clip_rect(Rect::from_min_size(livre.min, vec2(largura, h)).intersect(ui.clip_rect()));
    }
    let resposta = conteudo(&mut filho);
    let natural = filho.min_rect().height();
    let h = mostrada.unwrap_or(natural);
    ui.advance_cursor_after_rect(Rect::from_min_size(livre.min, vec2(filho.min_rect().width().max(0.0), h)));
    if guardada.is_none_or(|(antes, _)| (antes - natural).abs() > 0.5) {
        ctx.data_mut(|d| d.insert_temp(id, (natural, resposta.changed())));
        ctx.request_repaint();
    }
    resposta
}
