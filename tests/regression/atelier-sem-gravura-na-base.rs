//! Regressão v0.1.6: as telas terminavam direto no rodapé, sem a gravura da página assentada; toda folha tem a faixa da
//! oficina (a gravura da base da abertura) de ponta a ponta, entre a página e o rodapé, na cor de gravura do tema (a
//! raiz cresce dentro dela com o uso: `atelier-raiz-nao-cresce-com-o-uso.rs`).

use super::testes::*;
use egui_kittest::kittest::Queryable;
use super::*;

// v0.1.7, mudança de propósito (pedido do Bernardo: "as gravuras estão minúsculas e cortadas"): a tira recortada da
// oficina saiu da base de todas as telas; no Início vazio a oficina aparece inteira, na proporção da imagem, na largura
// da coluna. O teste antigo exigia a tira de ponta a ponta em toda folha; agora exige que nenhuma oficina seja cortada.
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
            let [w, hh] = h.ctx.tex_manager().read().meta(oficina).map(|m| m.size).unwrap_or([1, 1]);
            let proporcao = w as f32 / hh as f32;
            let malhas: Vec<_> = formas(&h.output().shapes).into_iter().filter_map(|f| match f {
                Shape::Mesh(m) if m.texture_id == oficina => Some(m.clone()),
                _ => None,
            }).collect();
            for malha in &malhas {
                let r = malha.calc_bounds();
                if r.height() < 1.0 {
                    continue;
                }
                if ((r.width() / r.height()) - proporcao).abs() > 0.05 * proporcao {
                    falhas.push(format!("{nome}: oficina cortada ou deformada: {r:?} (proporção {proporcao:.2})"));
                }
                if r.width() < OFICINA_MIN - 0.5 {
                    falhas.push(format!("{nome}: oficina pequena demais: {r:?}"));
                }
                let cor = cores().gravura;
                if let Some(v) = malha.vertices.iter().find(|v| !e_da_cor(v.color, cor)) {
                    falhas.push(format!("{nome}: a gravura sai em {:?}, não na cor de gravura {cor:?}", v.color));
                }
            }
        }
    }
    assert!(falhas.is_empty(), "{}", falhas.join("
"));
    // A caixa da oficina inteira: a largura da coluna até o teto, a altura da proporção, nada em coluna estreita.
    let img = vec2(1983.0, 793.0);
    assert_eq!(caixa_da_oficina(1000.0, img), Some(vec2(OFICINA_MAX, OFICINA_MAX * 793.0 / 1983.0)));
    assert_eq!(caixa_da_oficina(500.0, img), Some(vec2(500.0, 500.0 * 793.0 / 1983.0)), "responsiva à largura");
    assert_eq!(caixa_da_oficina(200.0, img), None);
    // Cabe no que resta da janela: encolhe inteira até a altura visível, sem corte; janela baixa demais rola.
    let natural = caixa_da_oficina(1000.0, img).unwrap();
    assert_eq!(caixa_da_oficina_visivel(1000.0, img, 2000.0), Some(natural));
    let cabe = caixa_da_oficina_visivel(1000.0, img, 200.0).unwrap();
    assert!((cabe.y - 200.0).abs() < 0.01 && (cabe.x / cabe.y - 1983.0 / 793.0).abs() < 0.01, "{cabe:?}");
    assert_eq!(caixa_da_oficina_visivel(1000.0, img, OFICINA_ALTURA_MIN - 1.0), Some(natural));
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
    // v0.1.7: sem a tira recortada, a faixa da base não ocupa altura em janela nenhuma.
    for janela in [200.0, 620.0, 850.0, 4000.0] {
        assert_eq!(altura_da_faixa(janela), 0.0);
    }
}
