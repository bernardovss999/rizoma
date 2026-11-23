// Setas, inclinações e arcos Powerline do terminal encostam nas bordas da célula, sem fresta (T3 #24888).
use crate::desktop::terminal_abas::powerline::{forma, formas, Forma};
use eframe::egui::{pos2, vec2, Color32, Rect, Shape};

fn pontos(s: &Shape) -> Vec<(f32, f32)> {
    match s {
        Shape::Path(p) => p.points.iter().map(|p| (p.x, p.y)).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn todos_os_dezesseis_separadores_tem_forma() {
    for c in 0xe0b0..=0xe0bf_u32 {
        let texto = char::from_u32(c).unwrap().to_string();
        assert!(forma(&texto).is_some(), "U+{c:X} sem forma");
    }
    assert!(forma("a").is_none());
    assert!(forma("\u{e0a0}").is_none());
    assert!(forma("\u{e0b0}x").is_none());
}

#[test]
fn seta_cheia_vai_de_borda_a_borda() {
    let celula = Rect::from_min_size(pos2(10.0, 20.0), vec2(8.0, 16.0));
    let s = formas(celula, forma("\u{e0b0}").unwrap(), Color32::WHITE, 1.0);
    assert_eq!(pontos(&s[0]), vec![(10.0, 20.0), (18.0, 28.0), (10.0, 36.0)]);
    let inclinada = formas(celula, forma("\u{e0bc}").unwrap(), Color32::WHITE, 1.0);
    assert_eq!(pontos(&inclinada[0]), vec![(10.0, 20.0), (18.0, 20.0), (10.0, 36.0)]);
}

#[test]
fn arco_cheio_toca_a_borda_oposta_e_cobre_a_emenda() {
    let celula = Rect::from_min_size(pos2(0.0, 0.0), vec2(8.0, 16.0));
    let f = forma("\u{e0b4}").unwrap();
    assert_eq!(f, Forma::Arco { plano_a_esquerda: true, cheio: true });
    let s = formas(celula, f, Color32::WHITE, 1.0);
    let p = pontos(&s[0]);
    let direita = p.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    assert!((direita - 8.0).abs() < 0.01, "o arco chega à borda direita: {direita}");
    assert!((p.first().unwrap().1 - 0.0).abs() < 0.01 && (p.last().unwrap().1 - 16.0).abs() < 0.01);
    assert!(matches!(&s[1], Shape::Rect(r) if r.rect.left() == -1.0 && r.rect.right() == 0.0), "a emenda passa da borda reta");
    let vazio = formas(celula, forma("\u{e0b7}").unwrap(), Color32::WHITE, 1.0);
    assert_eq!(vazio.len(), 1, "o arco fino é só traço");
}
