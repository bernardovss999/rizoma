// Largura de painel guardada fora dos limites, ou arrasto sem movimento, gravava largura errada.
use crate::contratos::largura_redimensionavel::{Edge, ResizableWidth, ResizeDrag};

const W: ResizableWidth = ResizableWidth { default_width: 300.0, min_width: 200.0, max_width: 500.0 };

#[test]
fn clamp_usa_padrao_para_nao_finito_e_limites_para_o_resto() {
    assert_eq!(W.clamp(f32::NAN), 300.0);
    assert_eq!(W.clamp(f32::INFINITY), 300.0);
    assert_eq!(W.clamp(100.0), 200.0);
    assert_eq!(W.clamp(900.0), 500.0);
    assert_eq!(W.clamp(350.0), 350.0);
}

#[test]
fn largura_guardada_passa_pelos_limites_atuais() {
    assert_eq!(W.resolve(None), 300.0);
    assert_eq!(W.resolve(Some(800.0)), 500.0);
}

#[test]
fn arrasto_pela_borda_esquerda_inverte_o_sentido() {
    let mut d = ResizeDrag::begin(100.0, 300.0, Edge::Left, 200.0, 500.0);
    assert_eq!(d.move_to(50.0), 350.0);
    assert!(d.moved);
    assert_eq!(d.finish(), Ok(350.0));
}

#[test]
fn clique_sem_mover_restaura_a_largura_de_partida() {
    let mut d = ResizeDrag::begin(100.0, 300.0, Edge::Right, 200.0, 500.0);
    d.move_to(102.0);
    assert!(!d.moved);
    assert_eq!(d.finish(), Err(300.0));
}

#[test]
fn limites_que_mudam_no_meio_do_arrasto_reaplicam_a_posicao() {
    let mut d = ResizeDrag::begin(0.0, 300.0, Edge::Right, 200.0, 500.0);
    assert_eq!(d.move_to(150.0), 450.0);
    assert_eq!(d.refresh(150.0, 200.0, 400.0), 400.0);
}
