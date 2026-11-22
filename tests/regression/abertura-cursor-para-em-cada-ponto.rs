//! Bug (v0.1.5): cada cursor da abertura parava em todo ponto do caminho, porque cada trecho era um ease-in-out
//! separado: o claude entrava na tela, parava, e só então ia até a pílula; o grok parava entre o busto, a oficina e a
//! mão. Andava aos trancos. Agora a velocidade é contínua nos pontos de passagem e o cursor só para onde segura uma
//! peça (os mesmos pontos e tempos da decupagem: a coreografia não mudou).

use super::*;
use super::super::composicao::{Medidas, compor};

fn comp() -> Composicao {
    compor(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 850.0)), Medidas::estimadas())
}

/// A ponta do cursor `nome` (a primeira aparição dele nesse instante) no tempo `t` do vídeo.
fn ponta(nome: &str, t: f32, c: &Composicao) -> Pos2 {
    cena(t * RITMO, c).cursores.iter().find(|k| k.nome == nome).map(|k| k.ponta).unwrap_or_else(|| panic!("{nome} fora da tela em {t}"))
}

/// Velocidade (px por segundo do vídeo) no instante `t`.
fn velocidade(nome: &str, t: f32, c: &Composicao) -> f32 {
    let h = 0.004;
    (ponta(nome, t + h, c) - ponta(nome, t - h, c)).length() / (2.0 * h)
}

#[test]
fn cursor_passa_pelos_pontos_sem_parar() {
    let c = comp();
    // (cursor, ponto de passagem, ponto anterior, ponto seguinte), nos tempos do vídeo.
    for (nome, t, antes, depois) in [("claude", 0.45, 0.40, 0.58), ("codex", 0.47, 0.42, 0.62), ("grok", 0.47, 0.42, 0.62), ("grok", 1.82, 1.72, 1.97), ("hermes", 1.28, 1.22, 1.42)] {
        let media = (ponta(nome, depois, &c) - ponta(nome, antes + 0.002, &c)).length() / (depois - antes);
        let v = velocidade(nome, t, &c);
        assert!(v > 0.3 * media, "{nome} para em {t} s: {v:.0} px/s (média do trecho {media:.0} px/s)");
    }
}

#[test]
fn cursor_ainda_para_onde_segura_a_peca_e_nao_sai_do_caminho() {
    let c = comp();
    // Segurando a pílula (0,58–0,88), o claude anda com ela; no começo do arrasto, parado em relação a ela.
    for t in [0.60, 0.75, 0.86] {
        let cena = cena(t * RITMO, &c);
        let claude = cena.cursores.iter().find(|k| k.nome == "claude").unwrap();
        assert!((claude.ponta - cena.caixa(Peca::PilulaIa).ponto(-0.12, 0.2)).length() < 0.5, "em {t} o claude segura a pílula");
    }
    // Entre a entrada e a pílula, o caminho não passa longe da reta que liga os pontos (sem laço nem balanço).
    let (a, b) = (ponta("claude", 0.45, &c), ponta("claude", 0.58, &c));
    for i in 0..=26 {
        let t = 0.45 + 0.13 * i as f32 / 26.0;
        let p = ponta("claude", t, &c);
        let ab = b - a;
        let fora = ((p - a).x * ab.y - (p - a).y * ab.x).abs() / ab.length().max(1.0);
        assert!(fora < 0.25 * ab.length() + 12.0, "em {t} o claude saiu {fora:.0} px do caminho");
    }
}
