//! A linha do tempo da abertura, sem desenho: para um instante `t` (em segundos, de 0 a `DURACAO`) e uma composição,
//! diz onde está cada peça, que cursores aparecem, que caixas e medidas estão na tela. A pintura (`pintura.rs`) só
//! desenha o que esta cena diz.
//!
//! As tabelas guardam os tempos da decupagem do vídeo de referência (`referencia/decupagem.md`, 7,5 s), e todos os
//! comentários de tempo daqui são do vídeo. A abertura toca o vídeo `RITMO` vezes mais devagar: `cena` converte o
//! instante uma vez, então tudo (trechos, cursores, seleções, a respiração da colagem) estica junto e o ritmo relativo
//! fica o do vídeo.
//!
//! Cada peça começa na colagem (`pose_inicial`) e muda por trechos: um trecho leva um campo (centro, escala, ângulo ou
//! opacidade) de onde estava até um alvo, entre dois tempos, numa curva. Trechos do mesmo campo de uma peça não se
//! atropelam (há teste), então a cena em `t` é a aplicação dos trechos em ordem.

use super::composicao::{Composicao, FONTE_TITULO_INICIAL, FONTE_TITULO_PEQUENO};
use crate::motion::{cubic_bezier, ease_out_cubic};
use eframe::egui::{Pos2, Rect, Vec2, emath::Rot2, vec2};

/// Quantas vezes a abertura é mais lenta que o vídeo (v0.1.5, pedido do Bernardo: "mais lenta, uns 10–11 s"). Com 1,4
/// os 7,5 s do vídeo viram 10,5 s, o meio da faixa pedida, e mesmo com a espera das imagens (até 0,4 s) o Início abre
/// antes de 11 s; o lance mais curto (a troca tipográfica, 0,06 s no vídeo) continua um estalo, com 0,08 s.
pub const RITMO: f32 = 1.4;
/// O vídeo inteiro, a composição parada e o começo da saída, no tempo do vídeo (o das tabelas).
const DURACAO_NO_VIDEO: f32 = 7.5;
const FIM_DO_MOVIMENTO_NO_VIDEO: f32 = 4.9;
const INICIO_DA_SAIDA_NO_VIDEO: f32 = 7.0;
/// A abertura inteira: 10,5 s.
pub const DURACAO: f32 = DURACAO_NO_VIDEO * RITMO;
/// Depois daqui (6,86 s) nada se mexe: é a composição final parada (os testes conferem).
#[cfg_attr(not(test), allow(dead_code))]
pub const FIM_DO_MOVIMENTO: f32 = FIM_DO_MOVIMENTO_NO_VIDEO * RITMO;
/// O desfazer que revela o Início ocupa os últimos 0,7 s (de 9,8 s ao fim).
pub const INICIO_DA_SAIDA: f32 = INICIO_DA_SAIDA_NO_VIDEO * RITMO;
/// A troca do título sem serifa para o serifado.
const TROCA_TIPOGRAFICA: (f32, f32) = (1.56, 1.62);

/// As peças, na ordem de empilhamento (de trás para a frente). Não há mais chamada (pílula "Entrar" e link "Não mostrar
/// de novo"): a abertura não espera clique e abre o Início sozinha no fim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Peca {
    Nuvens,
    PilulaIa,
    Titulo,
    Subtitulo,
    Moldura,
    Busto,
    Oficina,
    Mao,
}

/// Quantas peças há.
pub const PECAS: usize = 8;

impl Peca {
    pub const TODAS: [Peca; PECAS] =
        [Peca::Nuvens, Peca::PilulaIa, Peca::Titulo, Peca::Subtitulo, Peca::Moldura, Peca::Busto, Peca::Oficina, Peca::Mao];

    pub fn indice(self) -> usize {
        self as usize
    }

    /// O enfeite que os cursores tiram da tela.
    #[cfg(test)]
    pub fn sai_de_cena(self) -> bool {
        matches!(self, Peca::PilulaIa | Peca::Moldura | Peca::Busto | Peca::Mao)
    }
}

/// Um retângulo girado em volta do centro (ângulo em radianos, positivo = horário, como no egui).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caixa {
    pub centro: Pos2,
    pub tamanho: Vec2,
    pub angulo: f32,
}

impl Caixa {
    /// Ponto da caixa por fração do tamanho, de −0,5 a 0,5 em cada eixo, já girado.
    pub fn ponto(&self, u: f32, v: f32) -> Pos2 {
        self.centro + Rot2::from_angle(self.angulo) * vec2(u * self.tamanho.x, v * self.tamanho.y)
    }

    pub fn cantos(&self) -> [Pos2; 4] {
        [self.ponto(-0.5, -0.5), self.ponto(0.5, -0.5), self.ponto(0.5, 0.5), self.ponto(-0.5, 0.5)]
    }

    /// O retângulo reto que envolve a caixa girada.
    pub fn envoltorio(&self) -> Rect {
        Rect::from_points(&self.cantos())
    }

    pub fn crescida(&self, margem: f32) -> Caixa {
        Caixa { tamanho: self.tamanho + Vec2::splat(2.0 * margem), ..*self }
    }
}

/// Onde a peça está: centro, escala sobre o tamanho final, ângulo (radianos) e opacidade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub centro: Pos2,
    pub escala: f32,
    pub angulo: f32,
    pub alfa: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curva {
    Linear,
    /// Arrasto: começa devagar e freia no destino (`cubic-bezier(0.65, 0, 0.35, 1)`).
    EntraSai,
    /// Saída para fora da tela: acelera.
    Acelera,
    /// Chegada: rápida e assentando, sem passar do alvo. Desde a v0.1.6 começa sem tranco (velocidade zero no início,
    /// `cubic-bezier(0.25, 0, 0.2, 1)`): o `ease_out_cubic` de antes saltava do repouso para 3× a velocidade média.
    Freia,
}

pub fn curva(c: Curva, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    match c {
        Curva::Linear => x,
        Curva::EntraSai => cubic_bezier(0.65, 0.0, 0.35, 1.0, x),
        Curva::Acelera => x * x * x,
        Curva::Freia => cubic_bezier(0.25, 0.0, 0.2, 1.0, x),
    }
}

/// Fração de `de` a `ate` em que `t` está, de 0 a 1.
pub fn fracao(t: f32, de: f32, ate: f32) -> f32 {
    if ate <= de {
        return if t >= ate { 1.0 } else { 0.0 };
    }
    ((t - de) / (ate - de)).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Onde {
    /// O lugar da composição final.
    Final,
    /// Fração da largura e da altura da janela (pode passar de 0–1: fora da tela).
    Tela(f32, f32),
    /// Deslocado do lugar final, em px de desenho (multiplicado por `s`).
    PertoDoFinal(f32, f32),
    /// O subtítulo logo abaixo do título ainda pequeno (1,75 s).
    SobOTituloPequeno,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Escala {
    Um,
    /// O título endireitado, ainda com 60 px.
    TituloPequeno,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Campo {
    Centro(Onde),
    Escala(Escala),
    /// Graus.
    Angulo(f32),
    Alfa(f32),
}

impl Campo {
    #[cfg(test)]
    fn tipo(&self) -> u8 {
        match self {
            Campo::Centro(_) => 0,
            Campo::Escala(_) => 1,
            Campo::Angulo(_) => 2,
            Campo::Alfa(_) => 3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Trecho {
    peca: Peca,
    de: f32,
    ate: f32,
    curva: Curva,
    campo: Campo,
}

const fn trecho(peca: Peca, de: f32, ate: f32, curva: Curva, campo: Campo) -> Trecho {
    Trecho { peca, de, ate, curva, campo }
}

use Campo::{Alfa, Angulo, Centro};
use Curva::{Acelera, EntraSai, Freia, Linear};
use Peca::*;

/// Os movimentos das peças, na ordem da decupagem (tempos do vídeo).
const TRECHOS: &[Trecho] = &[
    // 0,62–0,92: a pílula de clichê desce por trás do busto e some (claude).
    trecho(PilulaIa, 0.62, 0.88, EntraSai, Centro(Onde::Tela(0.19, 0.86))),
    trecho(PilulaIa, 0.84, 0.92, Linear, Alfa(0.0)),
    // 0,65–1,05: o título endireita e sobe, um pouco maior (codex).
    trecho(Titulo, 0.65, 1.05, EntraSai, Centro(Onde::PertoDoFinal(0.0, -46.0))),
    trecho(Titulo, 0.65, 1.05, EntraSai, Campo::Escala(Escala::TituloPequeno)),
    trecho(Titulo, 0.65, 1.05, EntraSai, Angulo(0.0)),
    // 0,80–1,10: o quadro sai por baixo, à direita (grok).
    trecho(Moldura, 0.80, 1.10, Acelera, Centro(Onde::Tela(0.93, 1.32))),
    trecho(Moldura, 0.80, 1.10, Acelera, Angulo(14.0)),
    // 1,45–1,72: o busto sai por baixo da oficina (grok).
    trecho(Busto, 1.45, 1.72, Acelera, Centro(Onde::Tela(0.17, 1.28))),
    // 1,48–1,75: o subtítulo endireita e fica sob o título (hermes).
    trecho(Subtitulo, 1.48, 1.75, EntraSai, Centro(Onde::SobOTituloPequeno)),
    trecho(Subtitulo, 1.48, 1.75, EntraSai, Angulo(0.0)),
    // 1,92–2,10: o título cresce até o tamanho final; o subtítulo acompanha.
    trecho(Titulo, 1.92, 2.06, Freia, Centro(Onde::Final)),
    trecho(Titulo, 1.92, 2.06, Freia, Campo::Escala(Escala::Um)),
    trecho(Subtitulo, 1.92, 2.10, Freia, Centro(Onde::Final)),
    trecho(Subtitulo, 1.92, 2.10, Freia, Campo::Escala(Escala::Um)),
    // 2,00–2,32: a mão sai por baixo, à direita (grok).
    trecho(Mao, 2.00, 2.32, Acelera, Centro(Onde::Tela(0.86, 1.3))),
    trecho(Mao, 2.00, 2.32, Acelera, Angulo(15.0)),
    // 2,55–3,00: a oficina endireita e cresce até a largura toda (grok).
    trecho(Oficina, 2.55, 3.00, EntraSai, Centro(Onde::Final)),
    trecho(Oficina, 2.55, 3.00, EntraSai, Campo::Escala(Escala::Um)),
    trecho(Oficina, 2.55, 3.00, EntraSai, Angulo(0.0)),
    // 3,65–4,30: a nuvem nasce à esquerda, atrás do título (acabamento).
    trecho(Nuvens, 3.65, 4.30, Freia, Centro(Onde::Final)),
    trecho(Nuvens, 3.65, 4.30, Freia, Campo::Escala(Escala::Um)),
    trecho(Nuvens, 3.65, 4.10, Freia, Alfa(1.0)),
];

/// Onde cada peça está no quadro 0: a colagem torta (frações e ângulos lidos do vídeo).
pub fn pose_inicial(peca: Peca, c: &Composicao) -> Pose {
    let pose = |centro: Pos2, escala: f32, graus: f32, alfa: f32| Pose { centro, escala, angulo: graus.to_radians(), alfa };
    match peca {
        Nuvens => pose(c.nuvens.center() + vec2(-50.0, 6.0) * c.s, 0.82, 0.0, 0.0),
        PilulaIa => pose(c.fracao(0.19, 0.18), 1.0, -8.0, 1.0),
        Titulo => pose(c.fracao(0.37, 0.27), FONTE_TITULO_INICIAL * c.s / c.fonte_titulo, -4.0, 1.0),
        Subtitulo => pose(c.fracao(0.745, 0.555), 0.9, 6.0, 1.0),
        Moldura => pose(c.fracao(0.815, 0.26), 1.0, 6.0, 1.0),
        Busto => pose(c.fracao(0.168, 0.53), 1.0, 0.0, 1.0),
        Oficina => pose(c.fracao(0.31, 0.70), 0.62 * c.tela.width() / c.oficina.width().max(1.0), -10.0, 1.0),
        Mao => pose(c.fracao(0.65, 0.62), 1.0, 0.0, 1.0),
    }
}

fn resolver_centro(onde: Onde, peca: Peca, c: &Composicao) -> Pos2 {
    match onde {
        Onde::Final => c.centro_final(peca),
        Onde::Tela(x, y) => c.fracao(x, y),
        Onde::PertoDoFinal(dx, dy) => c.centro_final(peca) + vec2(dx, dy) * c.s,
        Onde::SobOTituloPequeno => {
            let titulo = c.centro_final(Titulo) + vec2(0.0, -46.0) * c.s;
            let altura_titulo = c.tamanho_titulo(FONTE_TITULO_PEQUENO * c.s, 1.0).y;
            let altura_sub = c.tamanho_final(Subtitulo).y * 0.9;
            titulo + vec2(0.0, altura_titulo / 2.0 + 22.0 * c.s + altura_sub / 2.0)
        }
    }
}

fn resolver_escala(escala: Escala, c: &Composicao) -> f32 {
    match escala {
        Escala::Um => 1.0,
        Escala::TituloPequeno => FONTE_TITULO_PEQUENO * c.s / c.fonte_titulo,
    }
}

/// A pose da peça em `t`, sem a respiração da colagem.
pub fn pose(peca: Peca, t: f32, c: &Composicao) -> Pose {
    let mut p = pose_inicial(peca, c);
    for tr in TRECHOS.iter().filter(|tr| tr.peca == peca && t > tr.de) {
        let k = curva(tr.curva, fracao(t, tr.de, tr.ate));
        match tr.campo {
            Centro(onde) => {
                let alvo = resolver_centro(onde, peca, c);
                p.centro = p.centro + (alvo - p.centro) * k;
            }
            Campo::Escala(e) => p.escala += (resolver_escala(e, c) - p.escala) * k,
            Angulo(graus) => p.angulo += (graus.to_radians() - p.angulo) * k,
            Alfa(a) => p.alfa += (a - p.alfa) * k,
        }
    }
    p
}

/// Quando a peça começa a ser mexida (a respiração para aí).
fn primeiro_trecho(peca: Peca) -> f32 {
    TRECHOS.iter().filter(|tr| tr.peca == peca).map(|tr| tr.de).fold(f32::INFINITY, f32::min)
}

/// A colagem "respira" enquanto ninguém mexe na peça: 2 px e 0,6° num seno lento, parando em 0,15 s.
fn respiracao(peca: Peca, t: f32, s: f32) -> (Vec2, f32) {
    if peca == Nuvens {
        return (Vec2::ZERO, 0.0);
    }
    let calma = 1.0 - fracao(t, primeiro_trecho(peca) - 0.15, primeiro_trecho(peca));
    if calma <= 0.0 {
        return (Vec2::ZERO, 0.0);
    }
    let k = peca.indice() as f32 * 1.7;
    let desvio = vec2((t * 1.9 + k).sin() * 2.0, (t * 1.4 + k * 0.6).cos() * 1.6) * s * calma;
    (desvio, (t * 1.2 + k).sin() * 0.6_f32.to_radians() * calma)
}

/// Quanto do título já é serifado (0 → 1 na troca tipográfica).
pub fn serifa(t: f32) -> f32 {
    fracao(t, TROCA_TIPOGRAFICA.0, TROCA_TIPOGRAFICA.1)
}

// ── cursores ──────────────────────────────────────────────────────────────────────────────────────────────────────
// No vídeo cada cursor tem uma cor; aqui todos são neutros (a pintura usa a tinta do tema) e o rótulo diz quem é.

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ponto {
    Tela(f32, f32),
    /// Ponto da peça, em fração do tamanho (−0,5 a 0,5), girado com ela: o cursor acompanha o que arrasta.
    Na(Peca, f32, f32),
}

#[derive(Clone, Copy, Debug)]
struct Passo {
    t: f32,
    onde: Ponto,
    alfa: f32,
}

const fn passo(t: f32, onde: Ponto, alfa: f32) -> Passo {
    Passo { t, onde, alfa }
}

/// Um cursor com rótulo: um agente do Rizoma arrumando a tela.
struct Cursor {
    nome: &'static str,
    passos: &'static [Passo],
}

use Ponto::{Na, Tela};

const CURSORES: [Cursor; 8] = [
    // diagnóstico → claude: tira a pílula de clichê.
    Cursor { nome: "claude", passos: &[
        passo(0.40, Tela(-0.03, 0.34), 0.0),
        passo(0.45, Tela(0.03, 0.33), 1.0),
        passo(0.58, Na(PilulaIa, -0.12, 0.2), 1.0),
        passo(0.88, Na(PilulaIa, -0.12, 0.2), 1.0),
        passo(1.00, Tela(0.17, 0.30), 1.0),
        passo(1.28, Tela(0.16, 0.30), 1.0),
        passo(1.45, Tela(-0.04, 0.27), 0.0),
    ] },
    // esqueleto → codex: endireita o título.
    Cursor { nome: "codex", passos: &[
        passo(0.42, Tela(-0.03, 0.36), 0.0),
        passo(0.47, Tela(0.03, 0.35), 1.0),
        passo(0.62, Na(Titulo, -0.12, 0.18), 1.0),
        passo(1.30, Na(Titulo, -0.12, 0.18), 1.0),
        passo(1.45, Tela(-0.04, 0.22), 0.0),
    ] },
    // referência → grok: tira o quadro, o busto e a mão e endireita a oficina.
    Cursor { nome: "grok", passos: &[
        passo(0.42, Tela(1.03, 0.30), 0.0),
        passo(0.47, Tela(0.97, 0.31), 1.0),
        passo(0.62, Na(Moldura, 0.05, 0.15), 1.0),
        passo(1.08, Na(Moldura, 0.05, 0.15), 1.0),
        passo(1.16, Tela(0.84, 0.38), 1.0),
        passo(1.32, Na(Busto, 0.0, 0.1), 1.0),
        passo(1.72, Na(Busto, 0.0, 0.1), 1.0),
        passo(1.82, Na(Oficina, -0.33, -0.15), 1.0),
        passo(1.97, Na(Mao, 0.15, 0.1), 1.0),
        passo(2.32, Na(Mao, 0.15, 0.1), 1.0),
        passo(2.42, Tela(0.62, 0.74), 1.0),
        passo(2.53, Na(Oficina, -0.1, -0.1), 1.0),
        passo(3.25, Na(Oficina, -0.1, -0.1), 1.0),
        passo(3.45, Na(Oficina, -0.08, -0.08), 0.0),
    ] },
    // tipografia → opencode: troca a fonte e puxa o canto do título até o tamanho final (sai quando a chamada saía).
    Cursor { nome: "opencode", passos: &[
        passo(1.22, Tela(0.56, -0.03), 0.0),
        passo(1.28, Tela(0.56, 0.04), 1.0),
        passo(1.42, Na(Titulo, 0.42, 0.12), 1.0),
        passo(2.48, Na(Titulo, 0.42, 0.12), 1.0),
        passo(2.64, Tela(0.62, -0.04), 0.0),
    ] },
    // auditoria → hermes: põe o subtítulo no lugar, acompanha-o sob o título crescido e confere a distância.
    Cursor { nome: "hermes", passos: &[
        passo(1.22, Tela(1.03, 0.40), 0.0),
        passo(1.28, Tela(0.97, 0.41), 1.0),
        passo(1.42, Na(Subtitulo, 0.2, 0.2), 1.0),
        passo(2.10, Na(Subtitulo, 0.2, 0.2), 1.0),
        passo(2.22, Na(Subtitulo, 0.36, 0.3), 1.0),
        passo(3.30, Na(Subtitulo, 0.36, 0.3), 1.0),
        passo(3.46, Na(Subtitulo, 0.36, 0.3), 0.0),
    ] },
    // acabamento: três agentes voltam para os últimos toques.
    Cursor { nome: "codex", passos: &[
        passo(3.32, Tela(-0.03, 0.42), 0.0),
        passo(3.37, Tela(0.02, 0.42), 1.0),
        passo(3.52, Tela(0.12, 0.41), 1.0),
        passo(3.70, Tela(0.135, 0.33), 1.0),
        passo(4.72, Tela(0.135, 0.33), 1.0),
        passo(4.88, Tela(0.135, 0.33), 0.0),
    ] },
    Cursor { nome: "grok", passos: &[
        passo(3.42, Tela(1.03, 0.14), 0.0),
        passo(3.47, Tela(0.98, 0.15), 1.0),
        passo(3.62, Tela(0.885, 0.16), 1.0),
        passo(3.90, Tela(0.86, 0.15), 1.0),
        passo(4.72, Tela(0.86, 0.15), 1.0),
        passo(4.88, Tela(0.86, 0.15), 0.0),
    ] },
    Cursor { nome: "opencode", passos: &[
        passo(3.46, Tela(0.5, 1.03), 0.0),
        passo(3.51, Tela(0.5, 0.99), 1.0),
        passo(3.64, Tela(0.5, 0.965), 1.0),
        passo(4.72, Tela(0.5, 0.965), 1.0),
        passo(4.88, Tela(0.5, 0.965), 0.0),
    ] },
];

/// Caixas de seleção com alças: (peça, cursor que seleciona, de, até, tracejada). O cursor só documenta a coreografia:
/// a cor é a mesma para todos.
const SELECOES: &[(Peca, usize, f32, f32, bool)] = &[
    (PilulaIa, 0, 0.56, 0.86, false),
    (Oficina, 0, 0.60, 0.80, true),
    (Titulo, 1, 0.60, 1.30, false),
    (Moldura, 2, 0.60, 1.08, false),
    (Subtitulo, 2, 0.68, 1.12, true),
    (Busto, 2, 1.30, 1.70, false),
    (Subtitulo, 4, 1.36, 2.58, false),
    (Titulo, 3, 1.42, 2.10, false),
    (Mao, 2, 1.95, 2.30, false),
    (Oficina, 2, 2.50, 3.10, false),
    (Subtitulo, 2, 2.50, 3.10, true),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eixo {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alvo {
    Peca(Peca),
    /// A base da janela.
    Base,
}

/// Medidas entre peças: (de, até, eixo, cursor que mede, início, fim, tracejar o alvo).
const MEDIDAS: &[(Peca, Alvo, Eixo, usize, f32, f32, bool)] = &[
    (PilulaIa, Alvo::Peca(Oficina), Eixo::Vertical, 0, 0.60, 0.80, true),
    (PilulaIa, Alvo::Peca(Moldura), Eixo::Horizontal, 0, 0.60, 0.72, false),
    (Titulo, Alvo::Peca(Moldura), Eixo::Horizontal, 2, 0.70, 0.98, false),
    (Moldura, Alvo::Peca(Subtitulo), Eixo::Vertical, 2, 0.70, 0.98, false),
    (Subtitulo, Alvo::Base, Eixo::Vertical, 2, 1.05, 1.30, false),
    (Titulo, Alvo::Peca(Subtitulo), Eixo::Vertical, 4, 1.50, 1.88, false),
    (Subtitulo, Alvo::Peca(Oficina), Eixo::Vertical, 4, 1.62, 1.88, true),
    (Subtitulo, Alvo::Peca(Mao), Eixo::Vertical, 2, 1.98, 2.25, false),
    // hermes confere o título crescido até o subtítulo (no vídeo, media o subtítulo até a chamada).
    (Titulo, Alvo::Peca(Subtitulo), Eixo::Vertical, 4, 2.20, 2.60, false),
    (Subtitulo, Alvo::Peca(Oficina), Eixo::Vertical, 2, 2.55, 3.10, false),
];

/// Cliques de acabamento (cursor, instante): um anel que se abre.
const CLIQUES: &[(usize, f32)] = &[(5, 3.72), (6, 3.92), (7, 4.08)];

// ── a cena ────────────────────────────────────────────────────────────────────────────────────────────────────────

// A cena não carrega cor: cursores, seleções, medidas e cliques saem todos na tinta do tema (`pintura.rs`).

#[derive(Clone, Debug, PartialEq)]
pub struct CursorNaTela {
    pub nome: &'static str,
    pub ponta: Pos2,
    pub alfa: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Selecao {
    pub caixa: Caixa,
    pub alfa: f32,
    pub tracejada: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Medida {
    pub de: Pos2,
    pub ate: Pos2,
    pub eixo: Eixo,
    /// A distância em px de desenho (dividida por `s`), como a etiqueta mostra.
    pub valor: i32,
    pub alfa: f32,
    /// A caixa tracejada do alvo, quando a medida a mostra.
    pub alvo: Option<Caixa>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clique {
    pub centro: Pos2,
    pub raio: f32,
    pub alfa: f32,
}

/// Tudo o que está na tela num instante.
#[derive(Clone, Debug, PartialEq)]
pub struct Cena {
    pub poses: [Pose; PECAS],
    pub caixas: [Caixa; PECAS],
    pub serifa: f32,
    pub cursores: Vec<CursorNaTela>,
    pub selecoes: Vec<Selecao>,
    pub medidas: Vec<Medida>,
    pub cliques: Vec<Clique>,
    /// Vinheta nas bordas (0 → 1 entre 2,6 e 3,2 s do vídeo).
    pub vinheta: f32,
}

impl Cena {
    /// Uma cena vazia, para reaproveitar quadro a quadro em `cena_em` (as listas guardam a capacidade).
    pub fn vazia() -> Self {
        let pose = Pose { centro: Pos2::ZERO, escala: 1.0, angulo: 0.0, alfa: 0.0 };
        let caixa = Caixa { centro: Pos2::ZERO, tamanho: Vec2::ZERO, angulo: 0.0 };
        Cena {
            poses: [pose; PECAS],
            caixas: [caixa; PECAS],
            serifa: 0.0,
            cursores: Vec::with_capacity(CURSORES.len()),
            selecoes: Vec::with_capacity(SELECOES.len()),
            medidas: Vec::with_capacity(MEDIDAS.len()),
            cliques: Vec::with_capacity(CLIQUES.len()),
            vinheta: 0.0,
        }
    }

    pub fn pose(&self, peca: Peca) -> Pose {
        self.poses[peca.indice()]
    }

    pub fn caixa(&self, peca: Peca) -> Caixa {
        self.caixas[peca.indice()]
    }

    /// A peça aparece? (Opacidade acima de zero e alguma parte dentro da janela.)
    #[cfg(test)]
    pub fn visivel(&self, peca: Peca, tela: Rect) -> bool {
        self.pose(peca).alfa > 0.001 && self.caixa(peca).envoltorio().intersects(tela)
    }
}

/// Tamanho da peça numa pose (o título muda com a fonte e a troca tipográfica).
pub fn tamanho(peca: Peca, pose: &Pose, serifa: f32, c: &Composicao) -> Vec2 {
    match peca {
        Titulo => c.tamanho_titulo(c.fonte_titulo * pose.escala, serifa),
        _ => c.tamanho_final(peca) * pose.escala,
    }
}

fn resolver_ponto(ponto: Ponto, cena_caixas: &[Caixa; PECAS], c: &Composicao) -> Pos2 {
    match ponto {
        Tela(x, y) => c.fracao(x, y),
        Na(peca, u, v) => cena_caixas[peca.indice()].ponto(u, v),
    }
}

/// O passo `i` é uma parada? O primeiro, o último e os que começam ou terminam um trecho segurando a mesma peça (o mesmo
/// ponto dos dois lados): ali a velocidade é zero. Nos outros pontos o cursor passa sem parar (v0.1.6: antes cada trecho
/// era um ease-in-out separado e o cursor parava em todo ponto, até logo depois de entrar na tela).
fn e_parada(passos: &[Passo], i: usize) -> bool {
    i == 0 || i + 1 >= passos.len() || passos[i - 1].onde == passos[i].onde || passos[i + 1].onde == passos[i].onde
}

/// A velocidade (px por segundo do vídeo) com que o cursor passa pelo ponto `i`: a do Catmull-Rom (do ponto anterior
/// ao seguinte), limitada a 1,5× a velocidade média do trecho mais lento dos dois lados, para a curva não fazer laço nem
/// passar longe dos pontos; zero nas paradas.
fn tangente(passos: &[Passo], i: usize, caixas: &[Caixa; PECAS], c: &Composicao) -> Vec2 {
    if e_parada(passos, i) {
        return Vec2::ZERO;
    }
    let ponto = |j: usize| resolver_ponto(passos[j].onde, caixas, c);
    let (a, p, b) = (ponto(i - 1), ponto(i), ponto(i + 1));
    let (ta, tb) = ((passos[i].t - passos[i - 1].t).max(1e-4), (passos[i + 1].t - passos[i].t).max(1e-4));
    let m = (b - a) / (ta + tb);
    let limite = 1.5 * ((p - a).length() / ta).min((b - p).length() / tb);
    let n = m.length();
    if n > limite && n > 0.0 { m * (limite / n) } else { m }
}

/// Curva de Hermite de `a` a `b` com as velocidades `va` e `vb` (já multiplicadas pela duração do trecho).
fn hermite(a: Pos2, b: Pos2, va: Vec2, vb: Vec2, s: f32) -> Pos2 {
    let (s2, s3) = (s * s, s * s * s);
    let (h00, h10, h01, h11) = (2.0 * s3 - 3.0 * s2 + 1.0, s3 - 2.0 * s2 + s, 3.0 * s2 - 2.0 * s3, s3 - s2);
    (a.to_vec2() * h00 + va * h10 + b.to_vec2() * h01 + vb * h11).to_pos2()
}

fn cursor_em(cursor: &Cursor, t: f32, caixas: &[Caixa; PECAS], c: &Composicao) -> Option<CursorNaTela> {
    let passos = cursor.passos;
    let primeiro = passos.first()?;
    if t < primeiro.t {
        return None;
    }
    let i = passos.iter().rposition(|p| p.t <= t)?;
    let (ponta, alfa) = match passos.get(i + 1) {
        Some(proximo) => {
            let k = fracao(t, passos[i].t, proximo.t);
            let (a, b) = (resolver_ponto(passos[i].onde, caixas, c), resolver_ponto(proximo.onde, caixas, c));
            let ponta = if e_parada(passos, i) && e_parada(passos, i + 1) {
                // Entre duas paradas: o arrasto de sempre.
                a + (b - a) * curva(EntraSai, k)
            } else {
                let dt = proximo.t - passos[i].t;
                hermite(a, b, tangente(passos, i, caixas, c) * dt, tangente(passos, i + 1, caixas, c) * dt, k)
            };
            // A opacidade entra e sai sem quina (smoothstep), não em linha reta.
            (ponta, passos[i].alfa + (proximo.alfa - passos[i].alfa) * k * k * (3.0 - 2.0 * k))
        }
        None => (resolver_ponto(passos[i].onde, caixas, c), passos[i].alfa),
    };
    (alfa > 0.001).then_some(CursorNaTela { nome: cursor.nome, ponta, alfa })
}

/// Aparece em 0,1 s e some em 0,15 s.
fn janela(t: f32, de: f32, ate: f32) -> f32 {
    if t < de || t > ate + 0.15 {
        return 0.0;
    }
    fracao(t, de, de + 0.1).min(1.0 - fracao(t, ate, ate + 0.15))
}

/// A cena inteira em `t`, o instante da abertura (0 a `DURACAO`).
#[cfg(test)]
pub fn cena(t: f32, c: &Composicao) -> Cena {
    let mut cena = Cena::vazia();
    cena_em(t, c, &mut cena);
    cena
}

/// `cena` escrita em `saida`, reaproveitando as listas do quadro anterior (a abertura não aloca por quadro).
pub fn cena_em(t: f32, c: &Composicao, saida: &mut Cena) {
    // Do relógio da abertura para o tempo do vídeo, em que as tabelas estão escritas: tudo estica por igual.
    let t = (t / RITMO).clamp(0.0, DURACAO_NO_VIDEO);
    let serifa = serifa(t);
    let mut poses = Peca::TODAS.map(|p| pose(p, t, c));
    for peca in Peca::TODAS {
        let (desvio, giro) = respiracao(peca, t, c.s);
        let p = &mut poses[peca.indice()];
        p.centro += desvio;
        p.angulo += giro;
    }
    let caixas = Peca::TODAS.map(|p| {
        let pose = poses[p.indice()];
        Caixa { centro: pose.centro, tamanho: tamanho(p, &pose, serifa, c), angulo: pose.angulo }
    });
    saida.cursores.clear();
    saida.cursores.extend(CURSORES.iter().filter_map(|cur| cursor_em(cur, t, &caixas, c)));
    saida.selecoes.clear();
    saida.selecoes.extend(SELECOES.iter().filter_map(|&(peca, _cursor, de, ate, tracejada)| {
        let alfa = janela(t, de, ate) * poses[peca.indice()].alfa;
        (alfa > 0.001).then(|| Selecao { caixa: caixas[peca.indice()].crescida(6.0 * c.s), alfa, tracejada })
    }));
    saida.medidas.clear();
    saida.medidas.extend(MEDIDAS
        .iter()
        .filter_map(|&(de_peca, alvo, eixo, _cursor, de, ate, tracejar)| {
            let alfa = janela(t, de, ate);
            if alfa <= 0.001 {
                return None;
            }
            let a = caixas[de_peca.indice()].envoltorio();
            let (b, caixa_alvo) = match alvo {
                Alvo::Peca(p) => (caixas[p.indice()].envoltorio(), Some(caixas[p.indice()])),
                Alvo::Base => (Rect::from_min_max(c.tela.left_bottom(), c.tela.right_bottom()), None),
            };
            let (de_ponto, ate_ponto) = match eixo {
                Eixo::Vertical => {
                    let x = a.center().x.clamp(c.tela.left() + 4.0, c.tela.right() - 4.0);
                    (Pos2::new(x, a.bottom()), Pos2::new(x, b.top().min(c.tela.bottom())))
                }
                Eixo::Horizontal => {
                    let y = a.center().y;
                    (Pos2::new(a.right(), y), Pos2::new(b.left().min(c.tela.right()), y))
                }
            };
            let distancia = match eixo {
                Eixo::Vertical => ate_ponto.y - de_ponto.y,
                Eixo::Horizontal => ate_ponto.x - de_ponto.x,
            };
            (distancia > 4.0 * c.s).then(|| Medida {
                de: de_ponto,
                ate: ate_ponto,
                eixo,
                valor: (distancia / c.s).round() as i32,
                alfa,
                alvo: if tracejar { caixa_alvo } else { None },
            })
        }));
    saida.cliques.clear();
    saida.cliques.extend(CLIQUES.iter().filter_map(|&(cursor, instante)| {
        let k = fracao(t, instante, instante + 0.4);
        if t < instante || k >= 1.0 {
            return None;
        }
        let ponta = cursor_em(&CURSORES[cursor], t, &caixas, c)?.ponta;
        Some(Clique { centro: ponta, raio: (4.0 + 20.0 * ease_out_cubic(k)) * c.s, alfa: 1.0 - k })
    }));
    saida.poses = poses;
    saida.caixas = caixas;
    saida.serifa = serifa;
    saida.vinheta = curva(EntraSai, fracao(t, 2.6, 3.2));
}

#[cfg(test)]
#[path = "../../../tests/regression/abertura-cursor-para-em-cada-ponto.rs"]
mod abertura_cursor_para_em_cada_ponto;

#[cfg(test)]
mod tests {
    use super::super::composicao::{Medidas, compor};
    use super::*;

    fn comp() -> Composicao {
        compor(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 850.0)), Medidas::estimadas())
    }

    fn perto(a: Pos2, b: Pos2) -> bool {
        (a - b).length() < 0.5
    }

    /// A cena no instante `t` do vídeo (o da decupagem e das tabelas), que na abertura cai em `t × RITMO`.
    fn no_video(t: f32, c: &Composicao) -> Cena {
        cena(t * RITMO, c)
    }

    #[test]
    fn abertura_dura_10_5_s_e_estica_o_video_por_igual() {
        // v0.1.5: o Bernardo pediu a abertura mais lenta que os 7,5 s do vídeo, uns 10–11 s, com o mesmo ritmo relativo.
        assert!((DURACAO - 10.5).abs() < 1e-4, "{DURACAO}");
        assert!((10.0..=11.0).contains(&DURACAO));
        assert!((DURACAO + 0.4) <= 11.0, "mesmo esperando as imagens (0,4 s), o Início abre antes de 11 s");
        assert!((FIM_DO_MOVIMENTO - 6.86).abs() < 1e-4 && (INICIO_DA_SAIDA - 9.8).abs() < 1e-4);
        // Cada marco cai na mesma fração da abertura em que caía no vídeo.
        for (video, agora) in [(FIM_DO_MOVIMENTO_NO_VIDEO, FIM_DO_MOVIMENTO), (INICIO_DA_SAIDA_NO_VIDEO, INICIO_DA_SAIDA)] {
            assert!((agora / DURACAO - video / DURACAO_NO_VIDEO).abs() < 1e-5);
        }
        // E os quadros também: os três primeiros cursores, que entravam aos 0,55 s do vídeo, entram aos 0,77 s.
        let c = comp();
        assert!(cena(0.55, &c).cursores.is_empty(), "aos 0,55 s ainda é cedo");
        assert_eq!(cena(0.77, &c).cursores.len(), 3);
        // A oficina endireitava de 2,55 a 3,0 s; agora, de 3,57 a 4,2 s: no meio do caminho no meio do trecho novo.
        let (antes, meio, depois) = (cena(3.56, &c).pose(Oficina), cena(3.885, &c).pose(Oficina), cena(4.21, &c).pose(Oficina));
        assert!(antes.angulo < -0.15 && depois.angulo.abs() < 1e-4, "{antes:?} {depois:?}");
        assert!(meio.angulo > antes.angulo * 0.7 && meio.angulo < antes.angulo * 0.3, "no meio: {meio:?}");
    }

    #[test]
    fn linha_do_tempo_comeca_na_colagem_e_termina_na_composicao_final() {
        let c = comp();
        let inicio = cena(0.0, &c);
        for peca in Peca::TODAS {
            let p = inicio.pose(peca);
            let esperado = pose_inicial(peca, &c);
            assert!((p.centro - esperado.centro).length() < 3.0 * c.s, "{peca:?} começa na colagem");
        }
        assert!(inicio.pose(Titulo).angulo < 0.0 && inicio.pose(Oficina).angulo < 0.0, "colagem torta");
        assert_eq!(inicio.serifa, 0.0, "o título começa sem serifa");
        assert!(inicio.cursores.is_empty() && inicio.selecoes.is_empty(), "no quadro 0 ainda não há cursor");
        let fim = cena(FIM_DO_MOVIMENTO, &c);
        for peca in [Nuvens, Titulo, Subtitulo, Oficina] {
            let p = fim.pose(peca);
            assert!(perto(p.centro, c.centro_final(peca)), "{peca:?} no lugar final");
            assert!((p.escala - 1.0).abs() < 1e-3 && p.angulo.abs() < 1e-4 && (p.alfa - 1.0).abs() < 1e-3, "{peca:?}: {p:?}");
        }
        for peca in Peca::TODAS.into_iter().filter(|p| p.sai_de_cena()) {
            assert!(!fim.visivel(peca, c.tela), "{peca:?} saiu de cena");
        }
        assert_eq!(fim.serifa, 1.0);
        assert!(fim.cursores.is_empty() && fim.selecoes.is_empty() && fim.medidas.is_empty() && fim.cliques.is_empty());
        assert_eq!(fim.vinheta, 1.0);
    }

    #[test]
    fn depois_do_movimento_a_composicao_fica_parada_ate_a_saida() {
        let c = comp();
        let a = cena(FIM_DO_MOVIMENTO, &c);
        // 7,5 s era o fim antigo: agora a composição ainda está parada, inteira.
        for t in [7.5, 8.5, INICIO_DA_SAIDA, DURACAO] {
            let b = cena(t, &c);
            assert_eq!(a.caixas, b.caixas, "nada se mexe em {t}");
            assert!(b.cursores.is_empty());
        }
    }

    #[test]
    fn quadros_chave_da_decupagem() {
        // Tempos do vídeo (a abertura os toca `RITMO` vezes mais devagar).
        let c = comp();
        let cena = |t: f32, c: &Composicao| no_video(t, c);
        // 0,4 s: ainda só a colagem respirando; 0,5 s: os primeiros cursores entram.
        assert!(cena(0.40, &c).cursores.is_empty());
        let nomes: Vec<_> = cena(0.55, &c).cursores.iter().map(|k| k.nome).collect();
        assert_eq!(nomes, ["claude", "codex", "grok"]);
        // 0,95 s: a pílula de clichê sumiu.
        assert_eq!(cena(0.95, &c).pose(PilulaIa).alfa, 0.0);
        // 1,05 s: título reto no alto, ainda sem serifa; 1,7 s: serifado.
        let t = cena(1.10, &c);
        assert!(t.pose(Titulo).angulo.abs() < 1e-4 && t.serifa == 0.0);
        assert!(t.caixa(Titulo).centro.y < c.titulo.y, "o título pequeno fica acima do lugar final");
        assert_eq!(cena(1.70, &c).serifa, 1.0);
        // 1,9 → 2,06 s: o título cresce até o tamanho final, com o opencode puxando o canto.
        let (antes, depois) = (cena(1.90, &c).caixa(Titulo).tamanho.x, cena(2.06, &c).caixa(Titulo).tamanho.x);
        assert!(depois > 1.6 * antes, "cresce: {antes} → {depois}");
        let crescendo = cena(2.0, &c);
        let opencode = crescendo.cursores.iter().find(|k| k.nome == "opencode").expect("opencode no título");
        assert!(perto(opencode.ponta, crescendo.caixa(Titulo).ponto(0.42, 0.12)));
        // 1,72 s: o busto já saiu; 2,32 s: a mão também; 1,1 s: o quadro.
        assert!(!cena(1.10, &c).visivel(Moldura, c.tela));
        assert!(!cena(1.73, &c).visivel(Busto, c.tela));
        assert!(!cena(2.33, &c).visivel(Mao, c.tela));
        // 2,55 → 3,0 s: a oficina endireita e cresce sem voltar atrás.
        let mut ultima = (f32::MIN, f32::MIN);
        for i in 0..=9 {
            let p = cena(2.55 + i as f32 * 0.05, &c).pose(Oficina);
            assert!(p.escala >= ultima.0 - 1e-4 && p.angulo >= ultima.1 - 1e-4, "oficina em {i}: {p:?}");
            ultima = (p.escala, p.angulo);
        }
        // A nuvem só nasce no acabamento.
        assert_eq!(cena(3.60, &c).pose(Nuvens).alfa, 0.0);
        assert!(cena(3.90, &c).pose(Nuvens).alfa > 0.3);
        // 3,7 s: o anel do clique de acabamento.
        assert_eq!(cena(3.80, &c).cliques.len(), 1);
        // 4,9 s: os cursores somem.
        assert_eq!(cena(4.60, &c).cursores.len(), 3);
        assert!(cena(4.90, &c).cursores.is_empty());
    }

    #[test]
    fn trechos_e_passos_nao_se_atropelam() {
        for (i, a) in TRECHOS.iter().enumerate() {
            assert!(a.ate > a.de, "trecho {i} com duração");
            for b in &TRECHOS[i + 1..] {
                if a.peca == b.peca && a.campo.tipo() == b.campo.tipo() {
                    assert!(b.de >= a.ate - 1e-4, "{:?}: trechos do mesmo campo se cruzam ({} e {})", a.peca, a.ate, b.de);
                }
            }
        }
        for cursor in &CURSORES {
            assert!(cursor.passos.windows(2).all(|w| w[1].t > w[0].t), "passos de {} em ordem", cursor.nome);
            assert_eq!(cursor.passos.last().map(|p| p.alfa), Some(0.0), "{} sai de cena", cursor.nome);
            assert!(cursor.passos.last().unwrap().t <= FIM_DO_MOVIMENTO_NO_VIDEO);
        }
        assert!(TRECHOS.iter().all(|tr| tr.ate <= FIM_DO_MOVIMENTO_NO_VIDEO));
        assert!(
            SELECOES.iter().all(|s| s.3 + 0.15 <= FIM_DO_MOVIMENTO_NO_VIDEO) && MEDIDAS.iter().all(|m| m.5 + 0.15 <= FIM_DO_MOVIMENTO_NO_VIDEO)
        );
        assert!(SELECOES.iter().all(|s| s.1 < CURSORES.len()) && MEDIDAS.iter().all(|m| m.3 < CURSORES.len()));
    }

    #[test]
    fn ordem_de_empilhamento_e_o_indice_de_cada_peca() {
        for (i, peca) in Peca::TODAS.into_iter().enumerate() {
            assert_eq!(peca.indice(), i, "{peca:?}");
        }
        // Como no vídeo: a pílula de clichê some por trás do busto, o busto sai por trás da oficina, e a mão fica na
        // frente dela. (A chamada, que passava por cima do título e do quadro, saiu na v0.1.5.)
        assert!(PilulaIa.indice() < Busto.indice() && Busto.indice() < Oficina.indice() && Oficina.indice() < Mao.indice());
    }

    #[test]
    fn cursor_acompanha_a_peca_que_arrasta() {
        let c = comp();
        for t in [0.65, 0.75, 0.85] {
            let cena = no_video(t, &c);
            let claude = cena.cursores.iter().find(|k| k.nome == "claude").expect("claude na tela");
            assert!(perto(claude.ponta, cena.caixa(PilulaIa).ponto(-0.12, 0.2)), "em {t} o cursor segue a pílula");
        }
    }

    #[test]
    fn medidas_mostram_a_distancia_real_na_escala_do_desenho() {
        let c = comp();
        // 1,70 s do vídeo: o hermes mede do título ao subtítulo e do subtítulo à oficina.
        let cena = no_video(1.70, &c);
        let verticais: Vec<_> = cena.medidas.iter().filter(|m| m.eixo == Eixo::Vertical).collect();
        assert!(!verticais.is_empty(), "medida do título ao subtítulo");
        for m in verticais {
            assert_eq!(m.valor, ((m.ate.y - m.de.y) / c.s).round() as i32);
            assert!(m.valor > 0);
        }
    }
}
