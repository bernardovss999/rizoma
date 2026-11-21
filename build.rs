//! Encaixes de imagem da abertura (`src/desktop/entrada/imagens.rs`). Cada PNG de `assets/entrada/` que existir entra
//! no executável com `include_bytes!`; o que faltar vira `None`, e a abertura desenha um substituto neutro. Assim o
//! código compila com e sem as imagens, e basta pôr o arquivo na pasta e recompilar para ele aparecer.

use std::{env, fs, path::PathBuf};

/// Constante gerada e arquivo esperado em `assets/entrada/` (a lista completa e o papel de cada um ficam em
/// `src/desktop/entrada/imagens.rs`).
const ENCAIXES: [(&str, &str); 7] = [
    ("LOGO", "logo.png"),
    ("OFICINA", "oficina.png"),
    ("NUVENS", "nuvens.png"),
    ("MOLDURA", "moldura.png"),
    ("BUSTO", "busto.png"),
    ("MAO", "mao.png"),
    ("TEXTURA", "textura.png"),
];

fn main() {
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let pasta = raiz.join("assets").join("entrada");
    // A pasta `assets` sempre existe; o Cargo percorre a pasta inteira, então pôr ou tirar uma imagem refaz a lista.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets");
    let mut codigo = String::from("// Gerado pelo build.rs: encaixes de imagem da abertura presentes em assets/entrada.\n");
    for (constante, arquivo) in ENCAIXES {
        let caminho = pasta.join(arquivo);
        if caminho.is_file() {
            let literal = format!("{:?}", caminho.to_string_lossy().replace('\\', "/"));
            codigo.push_str(&format!("pub const {constante}: Option<&[u8]> = Some(include_bytes!({literal}));\n"));
        } else {
            codigo.push_str(&format!("pub const {constante}: Option<&[u8]> = None;\n"));
        }
    }
    let destino = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("entrada_imagens.rs");
    // Só regrava quando muda, para não recompilar o app inteiro à toa.
    if fs::read_to_string(&destino).ok().as_deref() != Some(codigo.as_str()) {
        fs::write(&destino, codigo).expect("gravar entrada_imagens.rs");
    }
}
