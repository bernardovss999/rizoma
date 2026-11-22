// Bug (v0.1.5): o carregador da abertura só reduzia imagem acima de 4096 px; a oficina e as nuvens (2172 px) estouravam numa GPU que aceita 2048.

use crate::desktop::entrada::imagens::{decodificar, decodificar_ate, Encaixe};

fn png(largura: u32, altura: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(largura, altura, |x, y| if (x / 8 + y / 8) % 2 == 0 { image::Rgba([0, 0, 0, 255]) } else { image::Rgba([255, 255, 255, 255]) });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

#[test]
fn imagem_acima_do_limite_da_gpu_e_reduzida_mantendo_a_proporcao() {
    let bytes = png(2172, 724);
    let d = decodificar_ate(Encaixe::Oficina, Some(&bytes), 2048).expect("abre");
    assert!(d.imagem.size[0].max(d.imagem.size[1]) <= 2048, "o lado maior passa de 2048: {:?}", d.imagem.size);
    let (w, h) = (d.imagem.size[0] as f32, d.imagem.size[1] as f32);
    assert!((w / h - 2172.0 / 724.0).abs() < 0.01, "a proporção mudou: {w}x{h}");
}

#[test]
fn imagem_dentro_do_limite_sai_no_tamanho_original() {
    let bytes = png(2172, 724);
    let d = decodificar(Encaixe::Oficina, Some(&bytes)).expect("abre");
    assert_eq!(d.imagem.size, [2172, 724]);
}
