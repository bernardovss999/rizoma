//! Texto em escala sem trocar o tamanho da fonte, e o rótulo que troca (o `MorphingText` do campo de chat).
//!
//! Animar o `FontId::size` quadro a quadro pede ao egui um tamanho de fonte novo por quadro: cada um rasteriza os
//! glifos de novo no atlas (que cresce e é reenviado inteiro à placa de vídeo, um engasgo) e o texto anda aos degraus
//! de 1 px. Aqui o texto é diagramado uma vez, num tamanho fixo, e só as posições dos vértices dos glifos são
//! multiplicadas: o mesmo atlas, as mesmas quebras de linha e um crescimento contínuo. O egui continua normalizando as
//! coordenadas de textura no fim do quadro, então o atlas pode crescer no meio do quadro sem estragar nada.

use super::animador::{animar, pular_para};
use super::curvas::Curva;
use super::reduzido;
use eframe::egui::epaint::TextShape;
use eframe::egui::{Color32, Galley, Id, Pos2, Rect, Ui, pos2};
use std::sync::Arc;

/// `rect` multiplicado por `k` a partir da origem da galeria.
fn vezes(r: Rect, k: f32) -> Rect {
    Rect::from_min_max((r.min.to_vec2() * k).to_pos2(), (r.max.to_vec2() * k).to_pos2())
}

/// Copia a geometria de `base` em `destino` multiplicada por `k` (em volta da origem da galeria). `destino` tem de ser
/// uma cópia de `base`; as linhas que ainda forem compartilhadas com `base` são copiadas uma vez (depois, no lugar).
pub fn escalar_galeria(base: &Galley, k: f32, destino: &mut Galley) {
    if destino.rows.len() != base.rows.len() {
        destino.rows.clone_from(&base.rows);
    }
    destino.rect = vezes(base.rect, k);
    destino.mesh_bounds = vezes(base.mesh_bounds, k);
    for (linha, original) in destino.rows.iter_mut().zip(&base.rows) {
        linha.pos = (original.pos.to_vec2() * k).to_pos2();
        let linha = Arc::make_mut(&mut linha.row);
        let original = &original.row;
        linha.size = original.size * k;
        linha.visuals.mesh_bounds = vezes(original.visuals.mesh_bounds, k);
        for (v, v0) in linha.visuals.mesh.vertices.iter_mut().zip(&original.visuals.mesh.vertices) {
            v.pos = (v0.pos.to_vec2() * k).to_pos2();
        }
        for (g, g0) in linha.glyphs.iter_mut().zip(&original.glyphs) {
            g.pos = (g0.pos.to_vec2() * k).to_pos2();
            g.advance_width = g0.advance_width * k;
        }
    }
}

/// Uma galeria e a cópia dela na última escala pedida. A cópia é refeita no lugar quando a escala muda (sem alocar,
/// porque o quadro anterior já soltou a forma que a usava).
#[derive(Clone)]
pub struct GaleriaEscalavel {
    base: Arc<Galley>,
    escalada: Arc<Galley>,
    k: f32,
}

impl GaleriaEscalavel {
    pub fn nova(base: Arc<Galley>) -> Self {
        Self { escalada: base.clone(), base, k: 1.0 }
    }

    /// É a mesma diagramação? (o egui devolve o mesmo `Arc` enquanto texto, fonte e cor não mudam)
    pub fn de(&self, base: &Arc<Galley>) -> bool {
        Arc::ptr_eq(&self.base, base)
    }

    /// A galeria em escala `k` (em `k == 1`, a própria base, nítida como sempre).
    pub fn em(&mut self, k: f32) -> Arc<Galley> {
        if (k - 1.0).abs() < 1e-4 {
            return self.base.clone();
        }
        if Arc::ptr_eq(&self.escalada, &self.base) || (k - self.k).abs() > 1e-6 {
            let destino = Arc::make_mut(&mut self.escalada);
            escalar_galeria(&self.base, k, destino);
            self.k = k;
        }
        self.escalada.clone()
    }
}

/// Largura de um rótulo que troca: anda na mola (0,4 s) quando o texto muda; com `pular`, vai direto (troca de modo,
/// como o seletor que vira só ícone, não desliza).
pub fn largura_que_troca(ui: &Ui, id: Id, alvo: f32, pular: bool) -> f32 {
    if pular {
        pular_para(ui.ctx(), id, alvo);
        return alvo;
    }
    animar(ui.ctx(), id, alvo, 0.4, Curva::Mola)
}

/// Duração da entrada do texto novo (s).
const TROCA: f32 = 0.3;

#[derive(Clone)]
struct Troca {
    atual: Arc<Galley>,
    anterior: Option<Arc<Galley>>,
    desde: f64,
    zoom: GaleriaEscalavel,
}

/// Pinta `galeria` com a ponta esquerda em `esquerda_meio.x` e o meio na altura `esquerda_meio.y`. Quando o texto
/// muda, o novo entra com fade e zoom de 95 % a 100 % em 0,3 s e o antigo sai em fade (o `MorphingText`).
pub fn texto_que_troca(ui: &Ui, id: Id, galeria: Arc<Galley>, esquerda_meio: Pos2, cor: Color32) {
    let painter = ui.painter();
    let centro = |g: &Galley| pos2(esquerda_meio.x + g.size().x / 2.0, esquerda_meio.y);
    let pintar = |g: Arc<Galley>, meio: Pos2, alfa: f32| {
        if alfa > 0.002 {
            let pos = meio - g.rect.center().to_vec2();
            painter.add(TextShape::new(pos, g, cor).with_override_text_color(cor).with_opacity_factor(alfa));
        }
    };
    let ctx = ui.ctx();
    if reduzido(ctx) {
        pintar(galeria.clone(), centro(&galeria), 1.0);
        return;
    }
    let agora = ctx.input(|i| i.time);
    let (nova, antiga, p) = ctx.data_mut(|d| {
        let t = d.get_temp_mut_or_insert_with(id, || Troca { atual: galeria.clone(), anterior: None, desde: f64::NEG_INFINITY, zoom: GaleriaEscalavel::nova(galeria.clone()) });
        if t.atual.job.text != galeria.job.text {
            t.anterior = Some(std::mem::replace(&mut t.atual, galeria.clone()));
            t.desde = agora;
            t.zoom = GaleriaEscalavel::nova(galeria.clone());
        } else if !Arc::ptr_eq(&t.atual, &galeria) {
            // O mesmo texto diagramado de novo (tema, cor): segue sem animar.
            t.atual = galeria.clone();
            t.zoom = GaleriaEscalavel::nova(galeria.clone());
        }
        let p = (((agora - t.desde) as f32) / TROCA).clamp(0.0, 1.0);
        if p >= 1.0 {
            t.anterior = None;
        }
        let k = super::curvas::sai(p);
        (t.zoom.em(0.95 + 0.05 * k), t.anterior.clone(), p)
    });
    if let Some(antiga) = antiga {
        let meio = centro(&antiga);
        pintar(antiga, meio, 1.0 - super::curvas::sai((p * 2.0).min(1.0)));
    }
    pintar(nova, centro(&galeria), if p >= 1.0 { 1.0 } else { super::curvas::sai(p) });
    if p < 1.0 {
        ctx.request_repaint();
    }
}
