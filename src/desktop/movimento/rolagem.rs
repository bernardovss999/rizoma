//! Rolagem inercial no estilo do Lenis (`lenis/react`): a roda do mouse move um alvo e a posição persegue o alvo com a
//! fração `1 - exp(-k·dt)` por quadro (≈ 0,1 por quadro a 60 fps, o `lerp` do Lenis). Como a fração depende do tempo e
//! não do quadro, o caminho é o mesmo a 30, 60 ou 144 fps.
//!
//! Na chamada, só uma linha muda: `egui::ScrollArea::vertical()….suave(ui, sal).show(ui, …)` (o mesmo `sal` do
//! `id_salt`). O egui continua dono da área: a barra, o arrastar, `stick_to_bottom` e `scroll_to_*` funcionam como
//! sempre. O que muda é o salto da roda: o egui aplica a roda no fim do quadro; no começo do quadro seguinte o salto
//! vira alvo e a área desliza até lá. Numa área grudada no fim (a conversa enquanto a resposta chega), o salto de cada
//! linha nova também vira deslize, mais rápido (`K_SEGUIR`). Arrastar a barra, rolar por código ou qualquer mudança
//! que não seja a roda devolve o controle ao egui na hora. Com movimento reduzido, nada disso roda.

use super::reduzido;
use eframe::egui::scroll_area::{ScrollAreaOutput, State};
use eframe::egui::{Context, Id, Rect, ScrollArea, Ui};
use std::hash::Hash;

/// O `lerp` de 0,1 por quadro do Lenis a 60 fps, em tempo: `-ln(0,9)·60`.
pub const K_RODA: f32 = 6.32;
/// Seguindo o fim enquanto a resposta chega: rápido, para a última linha nunca ficar escondida.
pub const K_SEGUIR: f32 = 18.0;
/// A esta distância do alvo (px), o deslize termina no alvo.
const CHEGOU: f32 = 0.5;
/// Quanto um quadro pode andar de uma vez (janela que ficou parada).
const PASSO_MAXIMO: f32 = 0.1;

/// A posição perseguindo o alvo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inercia {
    pub atual: f32,
    pub alvo: f32,
}

impl Inercia {
    /// Anda `dt` segundos com a constante `k`; devolve `false` quando chegou (e aí `atual == alvo`).
    pub fn avancar(&mut self, dt: f32, k: f32) -> bool {
        let fracao = 1.0 - (-k * dt.max(0.0)).exp();
        self.atual += (self.alvo - self.atual) * fracao;
        if (self.alvo - self.atual).abs() < CHEGOU {
            self.atual = self.alvo;
            return false;
        }
        true
    }
}

/// O deslize contínuo do botão do meio (`nova_conversa::note_glide`), em px por quadro: 1080 px/s, os 18 px por quadro
/// de antes a 60 fps, agora iguais em qualquer taxa de quadros.
pub fn deslize_do_meio(dt: f32) -> f32 {
    -1080.0 * dt.clamp(0.0, PASSO_MAXIMO)
}

#[derive(Clone, Copy, Debug, Default)]
struct Estado {
    /// O deslocamento que o último quadro desenhou (o forçado aqui ou o que o egui tinha).
    visto: Option<f32>,
    /// A roda (`smooth_scroll_delta.y`) do último quadro, antes de a área usá-la.
    roda: f32,
    inercia: Option<Inercia>,
    /// Deslizando atrás do fim de uma área grudada no fim.
    seguindo: bool,
    /// O deslocamento máximo (conteúdo − janela) medido no último quadro e no anterior (só com `Suave::show*`).
    maximo: Option<f32>,
    maximo_anterior: Option<f32>,
    quando: f64,
}

/// `ScrollArea` com rolagem inercial.
pub trait RolagemSuave {
    /// Liga a rolagem inercial nesta área. `sal` é o mesmo do `id_salt` (pode ficar dos dois jeitos).
    fn suave(self, ui: &Ui, sal: impl Hash) -> Suave;
}

impl RolagemSuave for ScrollArea {
    fn suave(self, ui: &Ui, sal: impl Hash) -> Suave {
        // O mesmo id que o egui dá à área (`ScrollArea::begin`: `ui.make_persistent_id(Id::new(sal))`).
        let id = ui.make_persistent_id(Id::new(&sal));
        let area = self.id_salt(sal);
        let ctx = ui.ctx();
        if reduzido(ctx) {
            ctx.data_mut(|d| d.remove::<Estado>(id));
            return Suave { area, id };
        }
        match preparar(ctx, id) {
            Some(y) => Suave { area: area.vertical_scroll_offset(y), id },
            None => Suave { area, id },
        }
    }
}

/// A área já preparada; `show` e `show_viewport` são os do egui, mais a medida do conteúdo para o quadro seguinte.
pub struct Suave {
    area: ScrollArea,
    id: Id,
}

impl Suave {
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
        let saida = self.area.show(ui, add_contents);
        depois(ui.ctx(), self.id, &saida);
        saida
    }

    pub fn show_viewport<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui, Rect) -> R) -> ScrollAreaOutput<R> {
        let saida = self.area.show_viewport(ui, add_contents);
        depois(ui.ctx(), self.id, &saida);
        saida
    }
}

fn limitar(y: f32, maximo: Option<f32>) -> f32 {
    y.min(maximo.unwrap_or(f32::INFINITY)).max(0.0)
}

/// Antes da área: lê o que o egui fez no fim do quadro anterior, decide se há deslize e devolve o deslocamento a
/// forçar neste quadro (`None` = o egui decide).
fn preparar(ctx: &Context, id: Id) -> Option<f32> {
    let (agora, roda_agora, apertado) = ctx.input(|i| (i.time, i.smooth_scroll_delta.y, i.pointer.any_down()));
    let egui = State::load(ctx, id).map(|s| s.offset.y);
    let mut e: Estado = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let dt = if e.quando > 0.0 { ((agora - e.quando) as f32).clamp(0.0, PASSO_MAXIMO) } else { 0.0 };
    e.quando = agora;
    if let (Some(visto), Some(agora_egui)) = (e.visto, egui) {
        let mudou = agora_egui - visto;
        if mudou.abs() > 0.01 {
            let pela_roda = e.roda != 0.0 && mudou * -e.roda > 0.0 && mudou.abs() <= e.roda.abs() + 0.5;
            let cresceu_no_fim = !pela_roda && e.roda == 0.0 && mudou > 0.0 && e.maximo_anterior.is_some_and(|m| visto >= m - 1.0);
            if pela_roda {
                // A roda moveu esta área no fim do quadro anterior: o salto vira alvo e a posição desliza até lá.
                let base = e.inercia.map_or(visto, |i| i.alvo);
                e.inercia = Some(Inercia { atual: visto, alvo: limitar(base + mudou, e.maximo) });
                e.seguindo = false;
            } else if cresceu_no_fim {
                // Grudada no fim e o conteúdo cresceu (a resposta chegando): desliza até o fim novo.
                e.inercia = Some(Inercia { atual: visto, alvo: agora_egui });
                e.seguindo = true;
            } else {
                // Barra, arrastar, rolagem por código ou corte no fim: o egui manda e o deslize para.
                e.inercia = None;
                e.seguindo = false;
            }
        }
    }
    if apertado {
        // Com o botão apertado (barra, seleção de texto), nada de deslize.
        e.inercia = None;
        e.seguindo = false;
    }
    let mut forcar = None;
    if let Some(mut inercia) = e.inercia {
        if e.seguindo
            && let Some(maximo) = e.maximo
        {
            // O fim continua andando enquanto a resposta chega.
            inercia.alvo = inercia.alvo.max(maximo);
        }
        let k = if e.seguindo { K_SEGUIR } else { K_RODA };
        if inercia.avancar(dt, k) {
            e.inercia = Some(inercia);
            forcar = Some(inercia.atual);
        } else {
            e.inercia = None;
            // Chegou e devolve ao egui. Seguindo o fim, não força nada: a área continua grudada (`stick_to_bottom`) e o
            // egui mesmo vai ao fim exato. Nunca `f32::INFINITY` (como era): o egui desenharia o quadro com o topo do
            // conteúdo em -inf, os retângulos virariam NaN e o `hit_test` dele panicaria (hit_test.rs:365).
            forcar = if e.seguindo { None } else { Some(inercia.atual) };
            e.seguindo = false;
        }
        ctx.request_repaint();
    }
    // Rede de segurança: deslocamento não finito nunca chega ao egui.
    let forcar = forcar.filter(|y| y.is_finite());
    e.visto = match forcar {
        Some(y) => Some(y),
        None => egui,
    };
    e.roda = roda_agora;
    ctx.data_mut(|d| d.insert_temp(id, e));
    forcar
}

/// Depois da área: guarda o deslocamento máximo (para o alvo não passar do fim e para seguir o fim).
fn depois<R>(ctx: &Context, id: Id, saida: &ScrollAreaOutput<R>) {
    debug_assert_eq!(saida.id, id, "o id da rolagem suave tem de ser o da área do egui");
    let maximo = (saida.content_size.y - saida.inner_rect.height()).max(0.0);
    ctx.data_mut(|d| {
        if let Some(mut e) = d.get_temp::<Estado>(id) {
            e.maximo_anterior = e.maximo;
            e.maximo = Some(maximo);
            d.insert_temp(id, e);
        }
    });
}
