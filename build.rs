//! Encaixes de imagem da abertura (`src/desktop/entrada/imagens.rs`). Cada PNG de `assets/entrada/` que existir entra
//! no executável com `include_bytes!`; o que faltar vira `None`, e a abertura desenha um substituto neutro. Assim o
//! código compila com e sem as imagens, e basta pôr o arquivo na pasta e recompilar para ele aparecer. A logo não passa
//! por aqui: ela vem de `src/marca.rs`, o único ponto de carga da marca.
//!
//! As placas da interface (`src/desktop/gravuras.rs`) seguem a mesma regra em `assets/interface/`. As que reusam uma
//! gravura da abertura (moldura, mão, busto, textura) não entram de novo: usam os bytes de `assets/entrada/`, para o
//! executável não levar a mesma imagem duas vezes. Oficina e nuvens têm versão própria da interface
//! (`oficina-gravura.png`, `nuvens-gravura.png`); sem ela, a interface cai na da abertura.

use std::{env, fs, path::PathBuf};

/// Constante gerada e arquivo esperado em `assets/entrada/` (a lista completa e o papel de cada um ficam em
/// `src/desktop/entrada/imagens.rs`).
const ENCAIXES: [(&str, &str); 6] = [
    ("OFICINA", "oficina.png"),
    ("NUVENS", "nuvens.png"),
    ("MOLDURA", "moldura.png"),
    ("BUSTO", "busto.png"),
    ("MAO", "mao.png"),
    ("TEXTURA", "textura.png"),
];

/// Placas novas da interface em `assets/interface/` (a lista completa e o papel de cada uma ficam em
/// `src/desktop/gravuras.rs`).
const PLACAS: [(&str, &str); 7] = [
    ("REDE", "rede.png"),
    ("OLHOS", "olhos.png"),
    ("MAOS", "maos.png"),
    ("PORTAL", "portal.png"),
    ("ESCADA", "escada.png"),
    ("OFICINA_GRAVURA", "oficina-gravura.png"),
    ("NUVENS_GRAVURA", "nuvens-gravura.png"),
];

fn main() {
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    // A pasta `assets` sempre existe; o Cargo percorre a pasta inteira, então pôr ou tirar uma imagem refaz a lista.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets");
    gerar(&raiz.join("assets").join("entrada"), &ENCAIXES, "entrada_imagens.rs", "encaixes de imagem da abertura presentes em assets/entrada");
    gerar(&raiz.join("assets").join("interface"), &PLACAS, "interface_imagens.rs", "placas da interface presentes em assets/interface");
}

fn gerar(pasta: &std::path::Path, lista: &[(&str, &str)], saida: &str, descricao: &str) {
    let mut codigo = format!("// Gerado pelo build.rs: {descricao}.\n");
    for &(constante, arquivo) in lista {
        let caminho = pasta.join(arquivo);
        if caminho.is_file() {
            let literal = format!("{:?}", caminho.to_string_lossy().replace('\\', "/"));
            codigo.push_str(&format!("pub const {constante}: Option<&[u8]> = Some(include_bytes!({literal}));\n"));
        } else {
            codigo.push_str(&format!("pub const {constante}: Option<&[u8]> = None;\n"));
        }
    }
    let destino = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join(saida);
    // Só regrava quando muda, para não recompilar o app inteiro à toa.
    if fs::read_to_string(&destino).ok().as_deref() != Some(codigo.as_str()) {
        fs::write(&destino, codigo).unwrap_or_else(|e| panic!("gravar {saida}: {e}"));
    }
}
