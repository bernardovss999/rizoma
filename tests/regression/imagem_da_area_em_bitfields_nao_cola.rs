// Bug: a captura de tela que chega como bitmap BI_BITFIELDS (ou 32 bits com alfa zerado) sumia ou colava transparente.
use super::dib_para_png;

/// Um DIB 2x1 de 32 bits: vermelho e azul, alfa 0 como o Windows entrega nas capturas.
fn dib(compressao: u32) -> Vec<u8> {
    let mut d = vec![0u8; 40];
    d[0..4].copy_from_slice(&40u32.to_le_bytes());
    d[4..8].copy_from_slice(&2i32.to_le_bytes());
    d[8..12].copy_from_slice(&1i32.to_le_bytes());
    d[12..14].copy_from_slice(&1u16.to_le_bytes());
    d[14..16].copy_from_slice(&32u16.to_le_bytes());
    d[16..20].copy_from_slice(&compressao.to_le_bytes());
    if compressao == 3 {
        for mascara in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF] {
            d.extend_from_slice(&mascara.to_le_bytes());
        }
    }
    d.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]);
    d
}

#[test]
fn captura_em_bitfields_e_com_alfa_zerado_vira_png_opaco() {
    for compressao in [0, 3] {
        let png = dib_para_png(&dib(compressao)).unwrap_or_else(|| panic!("compressão {compressao} recusada"));
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.into_raw(), vec![255, 0, 0, 255, 0, 0, 255, 255], "compressão {compressao}");
    }
}
