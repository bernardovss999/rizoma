// Bug (v0.1.6): a logo nova não chegava a todo lugar: a janela e a barra de tarefas mostravam o ícone padrão do egui
// (sem `with_icon`), e `assets/logos/rizoma.{ico,png}` e `assets/entrada/logo.png` ainda eram a logo antiga.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// FNV-1a de 64 bits: basta para reconhecer um arquivo conhecido, sem dependência nova.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// As logos antigas, tiradas dos arquivos que a v0.1.6 trocou.
const ANTIGAS: [(&str, u64); 3] = [
    ("assets/logos/rizoma.ico", 0x15d6_957e_e04e_5001),
    ("assets/logos/rizoma.png", 0x014c_07f4_fec0_a176),
    ("assets/entrada/logo.png", 0xa75b_3c1e_4aff_8de6),
];

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Lados dos quadros do `.ico` (o byte 0 na largura ou na altura quer dizer 256).
fn quadros_do_ico(ico: &[u8]) -> Vec<(u32, u32)> {
    assert!(ico.len() >= 6 && ico[0..4] == [0, 0, 1, 0], "não é um .ico");
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let lado = |b: u8| if b == 0 { 256 } else { b as u32 };
    (0..n).map(|i| &ico[6 + 16 * i..6 + 16 * (i + 1)]).map(|e| (lado(e[0]), lado(e[1]))).collect()
}

fn arquivos(pasta: &Path, extensao: Option<&str>, saida: &mut Vec<PathBuf>) {
    for item in std::fs::read_dir(pasta).unwrap().flatten() {
        let caminho = item.path();
        if caminho.is_dir() {
            arquivos(&caminho, extensao, saida);
        } else if extensao.is_none_or(|e| caminho.extension().is_some_and(|x| x == e)) {
            saida.push(caminho);
        }
    }
}

#[test]
fn ico_tem_os_tamanhos_esperados() {
    let quadros = quadros_do_ico(crate::marca::ICO);
    assert!(quadros.iter().all(|(w, h)| w == h), "quadro não quadrado: {quadros:?}");
    let lados: BTreeSet<u32> = quadros.iter().map(|q| q.0).collect();
    assert_eq!(lados, BTreeSet::from([16, 32, 48, 64, 128, 256]));
}

#[test]
fn png_derivado_e_o_maior_quadro_e_e_quadrado() {
    let png = image::load_from_memory(crate::marca::PNG).expect("PNG da logo abre");
    let maior = quadros_do_ico(crate::marca::ICO).into_iter().max().unwrap();
    assert_eq!((png.width(), png.height()), maior, "o PNG é o maior quadro do .ico");
    assert_eq!(png.width(), png.height(), "1:1");
    // A cópia da abertura é o mesmo arquivo, byte a byte.
    assert_eq!(include_bytes!("../../assets/entrada/logo.png").as_slice(), crate::marca::PNG);
}

#[test]
fn janela_usa_a_logo_como_icone() {
    let icone = super::janela(1280.0, 850.0).icon.expect("sem ícone, o eframe põe o do egui");
    let png = image::load_from_memory(crate::marca::PNG).unwrap().into_rgba8();
    assert_eq!((icone.width, icone.height), png.dimensions());
    assert_eq!(icone.rgba, png.into_raw());
}

#[test]
fn nenhum_caminho_aponta_para_logo_que_nao_existe() {
    let raiz = raiz();
    let mut fontes = vec![raiz.join("build.rs")];
    arquivos(&raiz.join("src"), Some("rs"), &mut fontes);
    arquivos(&raiz.join("tests").join("regression"), Some("rs"), &mut fontes);
    let mut vistos = 0;
    for fonte in fontes {
        let texto = std::fs::read_to_string(&fonte).unwrap_or_default();
        let pasta = fonte.parent().unwrap();
        // O caminho do `include_bytes!` resolve a partir do arquivo; os literais de `assets/logos/` a partir da raiz.
        for pedaco in texto.split("include_bytes!(\"").skip(1) {
            let alvo = pedaco.split('"').next().unwrap();
            assert!(pasta.join(alvo).is_file(), "{} embute {alvo}, que não existe", fonte.display());
            vistos += 1;
        }
        for pedaco in texto.split("\"assets/logos/").skip(1) {
            let nome = pedaco.split('"').next().unwrap();
            // O próprio padrão de busca aparece neste arquivo seguido de aspas; só conta nome de arquivo.
            if !nome.contains('.') {
                continue;
            }
            let alvo = format!("assets/logos/{nome}");
            assert!(raiz.join(&alvo).is_file(), "{} aponta para {alvo}, que não existe", fonte.display());
        }
    }
    assert!(vistos > 10, "a varredura não achou os include_bytes! ({vistos})");
    assert!(std::fs::read_to_string(raiz.join("src/marca.rs")).unwrap().contains("include_bytes!(\"../assets/logos/rizoma.png\")"));
}

#[test]
fn nao_sobra_a_logo_antiga() {
    let antigas: Vec<u64> = ANTIGAS.iter().map(|a| a.1).collect();
    for (nome, bytes) in [("marca::ICO", crate::marca::ICO), ("marca::PNG", crate::marca::PNG)] {
        assert!(!antigas.contains(&fnv(bytes)), "{nome} ainda é a logo antiga");
    }
    let mut todos = Vec::new();
    arquivos(&raiz().join("assets"), None, &mut todos);
    for arquivo in todos {
        let hash = fnv(&std::fs::read(&arquivo).unwrap());
        assert!(!antigas.contains(&hash), "{} é a logo antiga", arquivo.display());
    }
}
