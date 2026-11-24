// Prévia de TIFF: aceita a etiqueta de tipo 13 (SubIFDs, T3 #41228) e, em WhiteIsZero, preserva o alfa (T3 #41196).
use crate::t3::paineis::tiff::{decodificar, largura_do_tipo};

/// TIFF little-endian de uma faixa: `(etiqueta, tipo, quantos, valor)` em ordem, dados depois da IFD.
fn tiff(entradas: &[(u16, u16, u32, u32)], dados: &[u8]) -> Vec<u8> {
    let ifd = 8u32;
    let depois = ifd + 2 + entradas.len() as u32 * 12 + 4;
    let mut b = b"II*\0".to_vec();
    b.extend_from_slice(&ifd.to_le_bytes());
    b.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    for (tag, tipo, quantos, valor) in entradas {
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&tipo.to_le_bytes());
        b.extend_from_slice(&quantos.to_le_bytes());
        let valor = if *tag == 273 { depois } else { *valor };
        b.extend_from_slice(&valor.to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(dados);
    b
}

fn cinza_com_alfa(compressao: u32, dados: &[u8], contagem: u32) -> Vec<u8> {
    tiff(
        &[
            (256, 3, 1, 2),
            (257, 3, 1, 1),
            (258, 3, 2, 8 | (8 << 16)),
            (259, 3, 1, compressao),
            (262, 3, 1, 0), // WhiteIsZero
            (273, 4, 1, 0),
            (277, 3, 1, 2),
            (278, 3, 1, 1),
            (279, 4, 1, contagem),
            (330, 13, 1, 0), // SubIFDs, tipo 13
            (338, 3, 1, 2),
        ],
        dados,
    )
}

#[test]
fn tipo_13_e_um_metadado_de_4_bytes() {
    assert_eq!(largura_do_tipo(13), Some(4));
    assert_eq!(largura_do_tipo(14), None);
}

#[test]
fn whiteiszero_inverte_o_cinza_e_mantem_o_alfa() {
    let img = decodificar(&cinza_com_alfa(1, &[0, 255, 255, 128], 4)).expect("TIFF com SubIFDs abre");
    assert_eq!((img.largura, img.altura), (2, 1));
    assert_eq!(img.rgba, [255, 255, 255, 255, 0, 0, 0, 128], "branco opaco e preto com alfa 128");
}

#[test]
fn packbits_e_rgb() {
    // PackBits: literal de 4 bytes.
    let img = decodificar(&cinza_com_alfa(32773, &[3, 0, 255, 255, 128], 5)).expect("PackBits");
    assert_eq!(img.rgba[7], 128);
    assert_eq!(decodificar(b"nada de tiff"), Err("tiff-metadata-invalid"));
    assert_eq!(decodificar(&cinza_com_alfa(7, &[0, 0, 0, 0], 4)), Err("tiff-compression"), "JPEG dentro do TIFF não tem prévia");
}
