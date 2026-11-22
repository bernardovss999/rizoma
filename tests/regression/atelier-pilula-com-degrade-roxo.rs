//! Regressão v0.1.6: a pílula de clichê "de IA" da abertura (degradê roxo-rosa, brilho e estrela) não pode virar a ação
//! principal das telas; a pílula do quadro é cheia, no destaque do tema, sem degradê, sem brilho e sem roxo.

use super::testes::*;
use egui_kittest::kittest::{NodeT, Queryable};
use super::*;

/// As formas que caem dentro de `rect` (com folga para o anel de foco).
fn dentro(formas: &[Shape], rect: Rect) -> Vec<Shape> {
    formas.iter().filter(|f| rect.expand(4.0).contains_rect(f.visual_bounding_rect())).cloned().collect()
}

/// Confere uma pílula desenhada: um fundo cheio de meia altura num tom do destaque, nenhuma malha com mais de uma cor
/// (degradê), nenhum desfoque (brilho) e nenhuma cor roxa, rosa ou azul royal.
fn conferir(formas: &[Shape], rect: Rect, c: &Cores, onde: &str) {
    assert!(!formas.is_empty(), "{onde}: nada desenhado na pílula");
    let fundo = formas.iter().find_map(|f| match f {
        Shape::Rect(r) if r.rect.width() >= rect.width() - 0.5 && r.fill.a() == 255 => Some(r.clone()),
        _ => None,
    });
    let fundo = fundo.unwrap_or_else(|| panic!("{onde}: a pílula não tem fundo cheio: {formas:?}"));
    let meia = rect.height() / 2.0;
    assert!(fundo.corner_radius.nw as f32 >= meia - 0.5 && fundo.corner_radius.se as f32 >= meia - 0.5, "{onde}: pontas não são semicírculos: {:?}", fundo.corner_radius);
    assert!(fundo.blur_width == 0.0, "{onde}: a pílula tem brilho desfocado");
    // O fundo é o destaque, no máximo escurecido pelo próprio texto (hover e clique), nunca outra cor.
    let no_tom = (0..=20).any(|i| {
        let t = i as f32 / 100.0;
        let esperado = mix(c.pilula, c.sobre_pilula, t);
        [(fundo.fill.r(), esperado.r()), (fundo.fill.g(), esperado.g()), (fundo.fill.b(), esperado.b())].iter().all(|(a, b)| a.abs_diff(*b) <= 2)
    });
    assert!(no_tom, "{onde}: fundo {:?} fora do destaque do tema {:?}", fundo.fill, c.pilula);
    for forma in formas {
        if let Shape::Mesh(m) = forma {
            let mut distintas: Vec<Color32> = m.vertices.iter().map(|v| v.color).collect();
            distintas.dedup();
            assert!(m.texture_id != egui::TextureId::default() || distintas.len() <= 1, "{onde}: malha em degradê: {distintas:?}");
        }
        for cor in cores_da_forma(forma) {
            assert!(!roxo_ou_rosa(cor), "{onde}: cor roxa ou rosa na pílula: {cor:?}");
            assert!(!azul_royal(cor), "{onde}: azul royal na pílula: {cor:?}");
        }
    }
    let textos = trechos(formas);
    assert!(!textos.is_empty() && textos.iter().all(|t| t.cor == c.sobre_pilula), "{onde}: texto fora do sobre-destaque: {textos:?}");
}

#[test]
fn regressao_v016_pilula_principal_e_cheia_no_destaque_sem_degrade_roxo() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    for escuro in [false, true] {
        crate::tema::definir_escuro(escuro);
        let c = cores();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut rect = Rect::NOTHING;
        // Parada e com o ponteiro em cima (hover).
        for passo in 0..3 {
            let mut entrada = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 200.0))), ..Default::default() };
            if passo > 0 && rect.is_positive() {
                entrada.events.push(egui::Event::PointerMoved(rect.center()));
            }
            let saida = ctx.run(entrada, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    // `primary` é a ação principal de todas as telas: tem de ser a pílula do quadro.
                    rect = primary(ui, "Buscar").rect;
                });
            });
            assert!((rect.height() - altura::CONTROLE).abs() < 0.5, "a pílula tem a altura dos controles: {rect:?}");
            let todas = formas(&saida.shapes);
            conferir(&dentro(&todas, rect), rect, &c, &format!("escuro={escuro}, passo {passo}"));
        }
    }
    crate::tema::definir_escuro(false);
}

#[test]
fn pilula_da_tela_de_memoria_e_a_do_quadro() {
    // O app abre no tema salvo (o escuro); a trava segura o tema global enquanto as cores são conferidas.
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let h = folha_do_app(Page::Memory, vec2(1280.0, 850.0));
    let botoes: Vec<Rect> = h.get_all_by_label("Buscar").filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Button).map(|n| n.rect()).collect();
    assert_eq!(botoes.len(), 1, "a busca da Memória tem uma ação principal: {botoes:?}");
    let todas = formas(&h.output().shapes);
    conferir(&dentro(&todas, botoes[0]), botoes[0], &cores(), "Memória › Buscar");
}
