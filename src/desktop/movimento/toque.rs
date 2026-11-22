//! O toque: o aperto de botões e pílulas, o orbe vivo do agente trabalhando, o brilho que pulsa sem quina, a pílula do
//! Início que respira ao assentar e o olhar que segue o ponteiro. Os sinais vivos (orbe, brilho, respiração) só pedem
//! quadro enquanto estão na tela, a 30 fps; com movimento reduzido ficam parados e não pedem nada.

use super::animador::{animar, animar_mola, empurrar};
use super::curvas::Curva;
use super::reduzido;
use eframe::egui::{Color32, Context, Id, Pos2, Rect, Response, Stroke, Ui, Vec2, vec2};
use std::f32::consts::{PI, TAU};
use std::time::Duration;

/// Escala de um botão ou pílula apertado (o `active:scale-[0.98]` da referência).
pub const APERTO: f32 = 0.98;
/// Desce ao apertar (ease-out) e volta na mola ao soltar.
const DESCE: f32 = 0.08;
const VOLTA: f32 = 0.4;
/// Os sinais vivos redesenham a 30 fps: liso para um movimento lento e metade do custo de 60 fps num turno longo.
pub const QUADRO_VIVO: Duration = Duration::from_millis(33);

/// O retângulo de desenho do controle, já escalado em volta do centro pelo aperto (`APERTO`): desce em 0,08 s enquanto
/// o botão está apertado e volta na mola (0,4 s, com a passada leve) ao soltar. A área de clique não muda.
pub fn apertar(ui: &Ui, resposta: &Response, rect: Rect) -> Rect {
    apertar_ate(ui, resposta, rect, APERTO)
}

/// `apertar` com outra escala (o botão redondo de enviar desce até 0,94, como antes).
pub fn apertar_ate(ui: &Ui, resposta: &Response, rect: Rect, escala: f32) -> Rect {
    escalar(rect, aperto(ui, resposta, escala))
}

/// O fator do aperto agora (1 solto, `escala` apertado), para quem desenha o controle por conta própria.
pub fn aperto(ui: &Ui, resposta: &Response, escala: f32) -> f32 {
    let apertado = resposta.sense.senses_click() && resposta.is_pointer_button_down_on();
    let (alvo, duracao, curva) = if apertado { (escala, DESCE, Curva::Sai) } else { (1.0, VOLTA, Curva::Mola) };
    animar(ui.ctx(), resposta.id.with("aperto"), alvo, duracao, curva)
}

/// `rect` escalado `k` vezes em volta do centro.
pub fn escalar(rect: Rect, k: f32) -> Rect {
    if (k - 1.0).abs() < 1e-4 { rect } else { Rect::from_center_size(rect.center(), rect.size() * k) }
}

/// Uma onda lisa de 0 a 1 e de volta, com `periodo` segundos (0 no instante 0).
pub fn onda(t: f64, periodo: f32) -> f32 {
    let fase = (t / periodo.max(1e-3) as f64).fract() as f32;
    0.5 - 0.5 * (TAU * fase).cos()
}

/// Brilho de rótulo vivo, de `minimo` a 1, num cosseno. O `0.55 + 0.45·|sin|` de antes tinha uma quina a cada meio
/// período: a luz batia no fundo e voltava de repente.
pub fn brilho(t: f64, periodo: f32, minimo: f32) -> f32 {
    minimo + (1.0 - minimo) * onda(t, periodo)
}

/// `brilho` no relógio do app, pedindo o próximo quadro vivo; com movimento reduzido, aceso e parado.
pub fn brilho_vivo(ctx: &Context, periodo: f32, minimo: f32) -> f32 {
    if reduzido(ctx) {
        return 1.0;
    }
    ctx.request_repaint_after(QUADRO_VIVO);
    brilho(ctx.input(|i| i.time), periodo, minimo)
}

/// Período da respiração do orbe (s).
const RESPIRACAO: f32 = 1.8;

/// O orbe vivo do agente pensando (a ideia do "live orb" do 21st.dev, em tinta e sem cor): um ponto que respira (raio
/// e tinta num cosseno lento) com um anel que se abre e some a cada respiração. Quando `novidade` muda (chegou passo
/// ou texto), dá um pulo curto em mola.
pub fn orbe(ui: &Ui, id: Id, centro: Pos2, raio: f32, cor: Color32, novidade: u64) {
    let ctx = ui.ctx();
    let painter = ui.painter();
    if reduzido(ctx) {
        painter.circle_filled(centro, raio, cor);
        return;
    }
    let chave = id.with("novidade");
    let antes: Option<u64> = ctx.data(|d| d.get_temp(chave));
    if antes != Some(novidade) {
        ctx.data_mut(|d| d.insert_temp(chave, novidade));
        if antes.is_some() {
            empurrar(ctx, id.with("pulo"), 7.0);
        }
    }
    let pulo = animar_mola(ctx, id.with("pulo"), 0.0, 24.0, 0.32).clamp(-0.6, 0.6);
    let t = ctx.input(|i| i.time);
    let respiro = onda(t, RESPIRACAO);
    let fase = (t / RESPIRACAO as f64).fract() as f32;
    // O anel nasce e some transparente (sem estalo quando a fase recomeça).
    let anel = (PI * fase).sin().powi(2) * 0.3;
    if anel > 0.004 {
        painter.circle_stroke(centro, raio * (1.15 + 1.35 * fase), Stroke::new(1.0_f32, cor.gamma_multiply(anel)));
    }
    painter.circle_filled(centro, raio * (0.8 + 0.2 * respiro) * (1.0 + 0.35 * pulo), cor.gamma_multiply(0.62 + 0.38 * respiro));
    ctx.request_repaint_after(QUADRO_VIVO);
}

/// Espera depois que a página assenta e quantas respirações a pílula dá (capítulo I: "a página assenta, a pílula
/// respira"). Depois, para: nada de enfeite permanente.
const RESPIRO_ESPERA: f64 = 0.7;
const RESPIRO_PERIODO: f32 = 2.6;
const RESPIRO_VEZES: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
struct Respiro {
    visita: f64,
    inicio: f64,
    parado: bool,
}

/// A respiração da pílula do Início (0 a 1; 0 parada): duas respirações lentas por visita (`visita` muda quando a
/// página é aberta de novo), começando depois de a página assentar. Se a pessoa começa a escrever (`ativa` falso),
/// para nessa visita.
pub fn respiro(ctx: &Context, id: Id, visita: f64, ativa: bool) -> f32 {
    if reduzido(ctx) {
        return 0.0;
    }
    let agora = ctx.input(|i| i.time);
    let mut r = ctx.data(|d| d.get_temp::<Respiro>(id)).filter(|r| r.visita == visita).unwrap_or(Respiro { visita, inicio: agora, parado: false });
    if !ativa {
        r.parado = true;
    }
    ctx.data_mut(|d| d.insert_temp(id, r));
    if r.parado {
        return 0.0;
    }
    let t = agora - r.inicio - RESPIRO_ESPERA;
    if t < 0.0 {
        ctx.request_repaint_after(Duration::from_secs_f64(-t));
        return 0.0;
    }
    if t >= RESPIRO_VEZES * RESPIRO_PERIODO as f64 {
        return 0.0;
    }
    ctx.request_repaint_after(QUADRO_VIVO);
    onda(t, RESPIRO_PERIODO)
}

/// O olhar que segue o ponteiro (a gravura de olhos do capítulo II, o busto da abertura): até `alcance` px na direção
/// do ponteiro, mais perto do máximo quanto mais longe ele está, numa mola sem balanço. Sem ponteiro, volta ao meio.
pub fn olhar(ctx: &Context, id: Id, centro: Pos2, alcance: f32) -> Vec2 {
    let alvo = ctx.input(|i| i.pointer.hover_pos()).map_or(Vec2::ZERO, |p| {
        let d = p - centro;
        let n = d.length();
        if n < 1.0 { Vec2::ZERO } else { d / n * alcance * (n / (n + 240.0)) }
    });
    vec2(animar_mola(ctx, id.with("olhar-x"), alvo.x, 9.0, 1.0), animar_mola(ctx, id.with("olhar-y"), alvo.y, 9.0, 1.0))
}
