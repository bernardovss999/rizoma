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
    icone_do_executavel(&raiz.join("assets").join("logos").join("rizoma.ico"));
}

/// v0.1.9: a logo como ícone do `.exe` (Explorer, atalhos, barra de tarefas antes da janela abrir). Sem `windres` nem
/// crate nova: o `.ico` vira um arquivo de recursos (`.res`: RT_ICON por tamanho + RT_GROUP_ICON 1) e vai direto ao
/// linker (o lld do Rust aceita `.res` como entrada). Só no Windows; a logo não muda, só é embutida.
fn icone_do_executavel(ico: &std::path::Path) {
    println!("cargo:rerun-if-changed={}", ico.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let bytes = fs::read(ico).unwrap_or_else(|e| panic!("ler {}: {e}", ico.display()));
    let res = res_do_ico(&bytes).expect("o ícone da logo não abriu");
    let destino = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("rizoma-icone.res");
    if fs::read(&destino).ok().as_deref() != Some(res.as_slice()) {
        fs::write(&destino, &res).unwrap_or_else(|e| panic!("gravar rizoma-icone.res: {e}"));
    }
    println!("cargo:rustc-link-arg={}", destino.display());
}

/// Um recurso do `.res` com tipo e nome numéricos (cabeçalho de 32 bytes, dados alinhados a 4).
fn recurso(saida: &mut Vec<u8>, tipo: u16, nome: u16, flags: u16, dados: &[u8]) {
    let u32_ = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    let u16_ = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    u32_(saida, dados.len() as u32);
    u32_(saida, 32);
    u16_(saida, 0xFFFF);
    u16_(saida, tipo);
    u16_(saida, 0xFFFF);
    u16_(saida, nome);
    u32_(saida, 0); // DataVersion
    u16_(saida, flags);
    u16_(saida, if tipo == 0 { 0 } else { 0x0416 }); // pt-BR
    u32_(saida, 0);
    u32_(saida, 0);
    saida.extend_from_slice(dados);
    while saida.len() % 4 != 0 {
        saida.push(0);
    }
}

fn res_do_ico(ico: &[u8]) -> Option<Vec<u8>> {
    let le16 = |i: usize| ico.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let le32 = |i: usize| ico.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if le16(0)? != 0 || le16(2)? != 1 {
        return None;
    }
    let n = le16(4)?;
    let mut res = Vec::new();
    recurso(&mut res, 0, 0, 0, &[]);
    let mut grupo = Vec::new();
    grupo.extend_from_slice(&[0, 0, 1, 0]);
    grupo.extend_from_slice(&n.to_le_bytes());
    for i in 0..n as usize {
        let e = 6 + 16 * i;
        let (tamanho, inicio) = (le32(e + 8)? as usize, le32(e + 12)? as usize);
        let imagem = ico.get(inicio..inicio + tamanho)?;
        recurso(&mut res, 3, (i + 1) as u16, 0x1010, imagem);
        grupo.extend_from_slice(ico.get(e..e + 4)?);
        grupo.extend_from_slice(&1u16.to_le_bytes());
        grupo.extend_from_slice(&le16(e + 6)?.max(32).to_le_bytes());
        grupo.extend_from_slice(&(tamanho as u32).to_le_bytes());
        grupo.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }
    recurso(&mut res, 14, 1, 0x1030, &grupo);
    Some(res)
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
