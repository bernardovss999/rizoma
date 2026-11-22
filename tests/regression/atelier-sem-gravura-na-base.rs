//! Regressão v0.1.6: as telas terminavam direto no rodapé, sem a gravura da página assentada; toda folha tem a faixa da
//! oficina (a gravura da base da abertura) de ponta a ponta, entre a página e o rodapé, na cor de gravura do tema (a
//! raiz cresce dentro dela com o uso: `atelier-raiz-nao-cresce-com-o-uso.rs`).

use super::testes::*;
use egui_kittest::kittest::Queryable;
use super::*;

#[test]
fn regressao_v016_toda_folha_tem_a_faixa_de_gravura_na_base() {
    // O app abre no tema salvo (o escuro); a trava segura o tema global enquanto as cores são conferidas.
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut falhas = Vec::new();
    for tamanho in [vec2(860.0, 620.0), vec2(1280.0, 850.0)] {
        for page in PAGINAS {
            let h = folha_do_app(page, tamanho);
            let nome = format!("página {} em {tamanho:?}", page as u8);
            let oficina = id_da_textura(&h.ctx, Imagem::Oficina).expect("a oficina está embutida em assets/entrada");
            let todas = formas(&h.output().shapes);
            let Some(malha) = todas.iter().find_map(|f| match f {
                Shape::Mesh(m) if m.texture_id == oficina => Some(m.clone()),
                _ => None,
            }) else {
                falhas.push(format!("{nome}: sem a faixa de gravura"));
                continue;
            };
            let faixa = malha.calc_bounds();
            let rodape = h.get_by_label("Vault a verificar").rect();
            if faixa.left() > 0.5 || faixa.right() < tamanho.x - 0.5 {
                falhas.push(format!("{nome}: a faixa não vai de ponta a ponta: {faixa:?}"));
            }
            if (faixa.height() - altura_da_faixa(tamanho.y)).abs() > 1.0 {
                falhas.push(format!("{nome}: faixa com {} px, esperado {}", faixa.height(), altura_da_faixa(tamanho.y)));
            }
            // Na base: logo acima do rodapé, nunca por cima dele.
            if faixa.bottom() > rodape.top() + 0.5 || rodape.top() - faixa.bottom() > 12.0 || faixa.bottom() < tamanho.y - 48.0 {
                falhas.push(format!("{nome}: a faixa não está na base, acima do rodapé: {faixa:?} x rodapé {rodape:?}"));
            }
            let cor = cores().gravura;
            if let Some(v) = malha.vertices.iter().find(|v| !e_da_cor(v.color, cor)) {
                falhas.push(format!("{nome}: a gravura sai em {:?}, não na cor de gravura {cor:?}", v.color));
            }
            if !malha.vertices.iter().any(|v| v.color.a() > 40) {
                falhas.push(format!("{nome}: a gravura ficou invisível"));
            }
        }
    }
    assert!(falhas.is_empty(), "{}", falhas.join("\n"));
}

#[test]
fn respiracao_fica_entre_1_e_2_px_e_so_no_repouso_animado() {
    let repouso = |phase: f32| Motion { on: true, ambient: true, now: 0.0, enter: 1.0, phase };
    let maior = (0..600).map(|i| respiro(&repouso(i as f32 * 0.01)).abs()).fold(0.0_f32, f32::max);
    assert!((1.0..=2.0).contains(&maior), "a respiração vai a {maior} px");
    for parado in [Motion { ambient: false, ..repouso(1.5) }, Motion { on: false, ..repouso(1.5) }, Motion::default()] {
        assert_eq!(respiro(&parado), 0.0, "fora do repouso animado a faixa fica parada: {parado:?}");
    }
    // A respiração mexe o recorte, nunca a faixa: o deslocamento na tela não passa de RESPIRO.
    let (faixa, imagem) = (vec2(1280.0, 51.0), vec2(2172.0, 724.0));
    let escala = faixa.x / imagem.x;
    let (parado, _) = recorte(faixa, imagem, 0.0);
    for r in [-RESPIRO, RESPIRO, 9.0] {
        let (topo, _) = recorte(faixa, imagem, r);
        assert!(((topo - parado) * imagem.y * escala).abs() <= RESPIRO + 0.01, "deslocou {} px", (topo - parado) * imagem.y * escala);
    }
}

#[test]
fn recorte_da_oficina_nao_deforma_nem_sai_da_imagem() {
    let imagem = vec2(2172.0, 724.0);
    for largura in [860.0_f32, 1280.0, 1920.0, 3840.0] {
        for altura in [altura_da_faixa(620.0), altura_da_faixa(850.0), 56.0] {
            let (topo, fatia) = recorte(vec2(largura, altura), imagem, 0.0);
            assert!(topo >= 0.0 && topo + fatia <= 1.0 + 1e-6, "{largura}×{altura}: {topo} + {fatia}");
            // Mesma escala nos dois eixos: a fatia em px da imagem, levada à tela, dá a altura da faixa.
            assert!((fatia * imagem.y * largura / imagem.x - altura).abs() < 0.01, "{largura}×{altura} deformou");
        }
    }
    assert_eq!(altura_da_faixa(620.0).round(), 37.0);
    assert_eq!(altura_da_faixa(4000.0), 56.0);
    assert_eq!(altura_da_faixa(200.0), altura::CONTROLE);
}
