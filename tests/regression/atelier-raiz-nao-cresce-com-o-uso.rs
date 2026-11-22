//! Regressão v0.1.6: a raiz da abertura não acompanhava o uso; na faixa da base ela nasce no miolo da mesa e se abre
//! para as pontas conforme as conversas se acumulam, sem nunca recuar e sem sair da faixa.

use super::testes::*;
use super::*;

#[test]
fn regressao_v016_raiz_cresce_com_as_conversas_e_nunca_recua() {
    assert_eq!(alcance(0), ALCANCE_INICIAL);
    let mut antes = alcance(0);
    for n in 1..=400 {
        let agora = alcance(n);
        assert!(agora >= antes && agora <= 1.0, "{n} conversas: {antes} → {agora}");
        antes = agora;
    }
    assert!(alcance(1) > ALCANCE_INICIAL + 0.05, "a primeira conversa já se vê na raiz");
    assert_eq!(alcance(PLENO), 1.0);
    assert_eq!(alcance(10_000), 1.0);
}

#[test]
fn faixa_esfuma_na_ponta_da_raiz_e_fica_cheia_no_pleno() {
    // O miolo sempre cheio; a ponta da raiz esfuma até o papel.
    for a in [ALCANCE_INICIAL, 0.7, 1.0] {
        assert_eq!(opacidade_da_coluna(0.5, a), 1.0, "miolo com alcance {a}");
    }
    assert_eq!(opacidade_da_coluna(0.0, ALCANCE_INICIAL), 0.0);
    assert_eq!(opacidade_da_coluna(1.0, ALCANCE_INICIAL), 0.0);
    assert_eq!(opacidade_da_coluna(0.4, ALCANCE_INICIAL), 1.0, "o mestre e a raiz no meio da mesa");
    assert_eq!(opacidade_da_coluna(0.0, 1.0), 1.0);
    assert_eq!(opacidade_da_coluna(1.0, 1.0), 1.0);
    for i in 0..=50 {
        let u = i as f32 / 100.0;
        assert!(opacidade_da_coluna(u, ALCANCE_INICIAL) <= opacidade_da_coluna(u + 0.01, ALCANCE_INICIAL) + 1e-6, "esfuma sem degrau em {u}");
    }
    // A malha vai de ponta a ponta nos dois casos; só a tinta das pontas muda.
    let rect = Rect::from_min_size(egui::pos2(0.0, 700.0), vec2(1280.0, 51.0));
    let cor = Color32::from_rgb(23, 123, 105);
    let pontas = |alcance: f32| {
        let m = malha_da_faixa(egui::TextureId::default(), rect, 0.5, 0.1, cor, alcance);
        assert!(m.calc_bounds().left() <= 0.5 && m.calc_bounds().right() >= 1279.5);
        let borda = m.vertices.iter().filter(|v| v.pos.x <= 0.5 || v.pos.x >= 1279.5).map(|v| v.color.a()).max().unwrap_or(0);
        let miolo = m.vertices.iter().filter(|v| (v.pos.x - 640.0).abs() < 0.5).map(|v| v.color.a()).max().unwrap_or(0);
        (borda, miolo)
    };
    let (borda_nova, miolo_novo) = pontas(ALCANCE_INICIAL);
    let (borda_plena, miolo_pleno) = pontas(1.0);
    assert_eq!(borda_nova, 0, "sem uso, as pontas da faixa ficam no papel");
    assert!(borda_plena > 100, "no pleno, a gravura chega às pontas ({borda_plena})");
    assert_eq!(miolo_novo, miolo_pleno, "o miolo é o mesmo desde o começo");
}

#[test]
fn casco_passa_as_conversas_guardadas_para_a_raiz() {
    let tinta_nas_pontas = |conversas: usize| {
        let h = folha_do_app_com(Page::Settings, vec2(1280.0, 850.0), move |app| {
            app.threads = (0..conversas).map(|i| conversa(&format!("c{i}"))).collect();
        });
        let oficina = id_da_textura(&h.ctx, Imagem::Oficina).expect("a oficina está embutida em assets/entrada");
        let malha = formas(&h.output().shapes)
            .into_iter()
            .find_map(|f| match f {
                Shape::Mesh(m) if m.texture_id == oficina => Some(m),
                _ => None,
            })
            .expect("a faixa de gravura");
        malha.vertices.iter().filter(|v| v.pos.x <= 0.5).map(|v| v.color.a()).max().unwrap_or(0)
    };
    assert_eq!(tinta_nas_pontas(0), 0, "sem conversa guardada a raiz ainda não chegou às pontas");
    assert!(tinta_nas_pontas(PLENO) > 40, "com {PLENO} conversas a raiz chega às pontas");
}
