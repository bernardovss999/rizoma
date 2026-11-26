//! Animadores guardados no `egui::Context`, um por id: cada quadro devolve o valor suavizado de agora e só pedem
//! quadro novo enquanto se mexem. Parados, não custam nada (o app volta a ~0 % de CPU). Com movimento reduzido,
//! devolvem o alvo na hora e não pedem quadro.
//!
//! Cada chamada trava o contexto uma vez só (lê o `Motion` do quadro e mexe no estado no mesmo acesso) e o quadro
//! seguinte é pedido uma vez por quadro, não uma vez por animador.

use super::curvas::{Curva, Mola, Transicao};
use super::reduzido;
use crate::motion::Motion;
use eframe::egui::util::IdTypeMap;
use eframe::egui::{Context, Id};

/// O `Motion` deste quadro (ligado e relógio), lido dentro do mesmo acesso aos dados.
fn quadro(d: &IdTypeMap) -> Motion {
    d.get_temp::<Motion>(crate::motion::key()).unwrap_or_default()
}

/// `true` só no primeiro pedido de quadro do quadro `agora`: os outros animadores não pedem de novo.
fn primeiro_pedido(d: &mut IdTypeMap, agora: f64) -> bool {
    let marca = d.get_temp_mut_or_insert_with(Id::new("rizoma-movimento-pedido"), || f64::NEG_INFINITY);
    if *marca == agora {
        return false;
    }
    *marca = agora;
    true
}

/// Leva o valor guardado em `id` até `alvo` na `curva`, em `duracao` segundos. Trocar o alvo no meio não dá salto.
pub fn animar(ctx: &Context, id: Id, alvo: f32, duracao: f32, curva: Curva) -> f32 {
    let (valor, pedir) = ctx.data_mut(|d| {
        let m = quadro(d);
        if !m.on {
            d.insert_temp(id, Transicao::parada(alvo));
            return (alvo, false);
        }
        let t = d.get_temp_mut_or_insert_with(id, || Transicao::parada(alvo));
        t.mirar(alvo, m.now, duracao, curva);
        let (valor, mexendo) = (t.valor(m.now), !t.terminou(m.now));
        (valor, mexendo && primeiro_pedido(d, m.now))
    });
    if pedir {
        ctx.request_repaint();
    }
    valor
}

/// Põe o valor de `id` direto em `valor`, sem animar (troca de modo que não deve deslizar).
pub fn pular_para(ctx: &Context, id: Id, valor: f32) {
    ctx.data_mut(|d| d.insert_temp(id, Transicao::parada(valor)));
}

/// O valor de agora, sem mudar o alvo (`None` se o id nunca animou).
pub fn valor_de(ctx: &Context, id: Id) -> Option<f32> {
    let agora = ctx.input(|i| i.time);
    ctx.data(|d| d.get_temp::<Transicao>(id)).map(|t| t.valor(agora))
}

/// A transição de `id` ainda está andando?
pub fn em_movimento(ctx: &Context, id: Id) -> bool {
    let agora = ctx.input(|i| i.time);
    ctx.data(|d| d.get_temp::<Transicao>(id)).is_some_and(|t| !t.terminou(agora))
}

#[derive(Clone, Copy, Debug)]
struct MolaNoTempo {
    mola: Mola,
    quando: f64,
}

/// Quanto um quadro pode andar a mola de uma vez (janela minimizada no meio de um movimento).
const PASSO_MAXIMO: f32 = 0.25;

/// Mola física guardada em `id`: persegue `alvo` guardando a velocidade (reage a trocas de alvo sem quina). `omega`
/// é a rigidez (rad/s) e `zeta` o amortecimento.
pub fn animar_mola(ctx: &Context, id: Id, alvo: f32, omega: f32, zeta: f32) -> f32 {
    let (x, pedir) = ctx.data_mut(|d| {
        let q = quadro(d);
        if !q.on {
            d.insert_temp(id, MolaNoTempo { mola: Mola::nova(alvo, omega, zeta), quando: 0.0 });
            return (alvo, false);
        }
        let m = d.get_temp_mut_or_insert_with(id, || MolaNoTempo { mola: Mola::nova(alvo, omega, zeta), quando: q.now });
        if !m.mola.parada() {
            m.mola.avancar(((q.now - m.quando) as f32).clamp(0.0, PASSO_MAXIMO));
        }
        m.quando = q.now;
        m.mola.alvo = alvo;
        m.mola.omega = omega;
        m.mola.zeta = zeta;
        let (x, mexendo) = (m.mola.x, !m.mola.parada());
        (x, mexendo && primeiro_pedido(d, q.now))
    });
    if pedir {
        ctx.request_repaint();
    }
    x
}

/// v0.2.2: põe a mola de `id` parada em `valor` (a pílula que reaparece já no lugar, sem deslizar de onde sumiu).
pub fn pular_mola(ctx: &Context, id: Id, valor: f32) {
    let agora = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let (omega, zeta) = d.get_temp::<MolaNoTempo>(id).map(|m| (m.mola.omega, m.mola.zeta)).unwrap_or((20.0, 1.0));
        d.insert_temp(id, MolaNoTempo { mola: Mola::nova(valor, omega, zeta), quando: agora });
    });
}

/// Dá um empurrão (velocidade) na mola de `id`: o pulo curto do orbe quando chega novidade.
pub fn empurrar(ctx: &Context, id: Id, velocidade: f32) {
    if reduzido(ctx) {
        return;
    }
    let agora = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        if let Some(mut m) = d.get_temp::<MolaNoTempo>(id) {
            m.mola.v += velocidade;
            m.quando = agora;
            d.insert_temp(id, m);
        }
    });
    ctx.request_repaint();
}
