//! As curvas do movimento e os dois integradores: a transição (curva + duração, interrompível) e a mola física.
//!
//! As curvas vêm do campo de chat de referência (`referencias/ai-chat-input-21st.txt`): a mola com leve passada do alvo
//! (`cubic-bezier(0.175, 0.885, 0.32, 1.275)`) para largura e altura, o ease-out curto enquanto se digita e o
//! ease-in-out do CSS. A gaveta é a do t3code (`motion::ease_drawer`).

use crate::motion::{cubic_bezier, ease_drawer};

/// A mola do campo de chat: chega, passa ~9 % do alvo e volta (`cubic-bezier(0.175, 0.885, 0.32, 1.275)`).
pub fn mola(t: f32) -> f32 {
    cubic_bezier(0.175, 0.885, 0.32, 1.275, t)
}

/// Ease-out do CSS (`cubic-bezier(0, 0, 0.58, 1)`): sai rápido e assenta, sem passar do alvo.
pub fn sai(t: f32) -> f32 {
    cubic_bezier(0.0, 0.0, 0.58, 1.0, t)
}

/// Ease-in-out do CSS (`cubic-bezier(0.42, 0, 0.58, 1)`): começa e termina devagar.
pub fn entra_sai(t: f32) -> f32 {
    cubic_bezier(0.42, 0.0, 0.58, 1.0, t)
}

/// Qual curva uma transição usa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curva {
    Linear,
    /// Ease-out: digitação, aperto, entrada de texto.
    Sai,
    /// Ease-in-out: o que vai e volta (respiração).
    EntraSai,
    /// A mola com leve passada: largura e altura que mudam, botão que volta do aperto.
    Mola,
    /// A gaveta do t3code (`cubic-bezier(0.32, 0.72, 0, 1)`): painéis, sem passar do alvo.
    Gaveta,
}

impl Curva {
    /// O valor da curva na fração `t` (0 a 1; fora disso, presa nas pontas).
    pub fn em(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Curva::Linear => t,
            Curva::Sai => sai(t),
            Curva::EntraSai => entra_sai(t),
            Curva::Mola => mola(t),
            Curva::Gaveta => ease_drawer(t),
        }
    }
}

/// Uma transição de um valor a outro numa curva, com duração. Trocar o alvo no meio não dá salto: a nova transição
/// parte do valor daquele instante (como a `transition` do CSS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transicao {
    de: f32,
    para: f32,
    inicio: f64,
    duracao: f32,
    curva: Curva,
}

impl Transicao {
    /// Parada em `valor`.
    pub fn parada(valor: f32) -> Self {
        Self { de: valor, para: valor, inicio: 0.0, duracao: 0.0, curva: Curva::Linear }
    }

    /// A fração do tempo já andada (1 = chegou).
    pub fn fracao(&self, agora: f64) -> f32 {
        if self.duracao <= 0.0 {
            return 1.0;
        }
        (((agora - self.inicio) as f32) / self.duracao).clamp(0.0, 1.0)
    }

    pub fn valor(&self, agora: f64) -> f32 {
        let t = self.fracao(agora);
        if t >= 1.0 {
            return self.para;
        }
        self.de + (self.para - self.de) * self.curva.em(t)
    }

    pub fn terminou(&self, agora: f64) -> bool {
        self.fracao(agora) >= 1.0
    }

    /// Muda o alvo. O mesmo alvo não reinicia nada; um alvo novo parte do valor de agora.
    pub fn mirar(&mut self, alvo: f32, agora: f64, duracao: f32, curva: Curva) {
        if (alvo - self.para).abs() <= f32::EPSILON * alvo.abs().max(1.0) {
            return;
        }
        let atual = self.valor(agora);
        *self = Self { de: atual, para: alvo, inicio: agora, duracao: duracao.max(0.0), curva };
    }
}

/// Mola física de massa 1: `x'' = -ω²·(x - alvo) - 2ζω·x'`. Cada passo usa a solução exata da equação, então a
/// posição depois de um tempo não depende de em quantos quadros esse tempo foi dividido (60, 144 ou 30 fps chegam ao
/// mesmo lugar) e trocar o alvo no meio guarda a velocidade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mola {
    pub x: f32,
    pub v: f32,
    pub alvo: f32,
    /// Frequência natural, em rad/s (rigidez).
    pub omega: f32,
    /// Amortecimento: < 1 balança, 1 chega sem passar, > 1 chega devagar.
    pub zeta: f32,
}

/// Abaixo disto (posição e velocidade), a mola está parada.
const PARADA_X: f32 = 1e-3;
const PARADA_V: f32 = 1e-2;

impl Mola {
    pub fn nova(valor: f32, omega: f32, zeta: f32) -> Self {
        Self { x: valor, v: 0.0, alvo: valor, omega, zeta }
    }

    pub fn parada(&self) -> bool {
        (self.x - self.alvo).abs() < PARADA_X && self.v.abs() < PARADA_V
    }

    /// Anda `dt` segundos pela solução exata.
    pub fn avancar(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let (w, z) = (self.omega.max(1e-3), self.zeta.max(0.0));
        let (x0, v0) = (self.x - self.alvo, self.v);
        let (x, v) = if z < 0.9999 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            let (a, b) = (x0, (v0 + z * w * x0) / wd);
            (e * (a * c + b * s), e * ((b * wd - z * w * a) * c - (a * wd + z * w * b) * s))
        } else if z > 1.0001 {
            let raiz = (z * z - 1.0).sqrt();
            let (r1, r2) = (-w * (z - raiz), -w * (z + raiz));
            let c1 = (v0 - r2 * x0) / (r1 - r2);
            let c2 = x0 - c1;
            let (e1, e2) = ((r1 * dt).exp(), (r2 * dt).exp());
            (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
        } else {
            let e = (-w * dt).exp();
            let b = v0 + w * x0;
            ((x0 + b * dt) * e, (v0 - w * b * dt) * e)
        };
        self.x = self.alvo + x;
        self.v = v;
        if self.parada() {
            self.x = self.alvo;
            self.v = 0.0;
        }
    }
}
