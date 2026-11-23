//! Bug (v0.1.8): o `.exe` saía sem o ícone da logo (Explorer e atalhos com o ícone genérico) e nada travava a marca.

/// Todo `.rs` de `src/` (para procurar caminhos que trocariam o ícone em tempo de execução).
fn fontes(pasta: &std::path::Path, saida: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(pasta).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            fontes(&p, saida);
        } else if p.extension().is_some_and(|x| x == "rs") {
            saida.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap_or_default()));
        }
    }
}

#[test]
fn bytes_embutidos_batem_com_os_arquivos_da_logo() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(crate::marca::PNG, std::fs::read(raiz.join("assets/logos/rizoma.png")).unwrap().as_slice());
    assert_eq!(crate::marca::ICO, std::fs::read(raiz.join("assets/logos/rizoma.ico")).unwrap().as_slice());
    let icone = crate::marca::icone_janela().expect("a logo abre como ícone da janela");
    assert_eq!((icone.width, icone.height), (256, 256));
    // R branco no quadrado preto: o canto é quase preto, cinza e opaco.
    let c = &icone.rgba[0..4];
    assert!(c[0] == c[1] && c[1] == c[2] && c[0] < 40 && c[3] == 255, "canto {c:?}");
}

#[test]
fn nenhum_caminho_troca_o_icone_em_tempo_de_execucao() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut todos = Vec::new();
    fontes(&raiz.join("src"), &mut todos);
    for (arquivo, texto) in &todos {
        assert!(!texto.contains(&["ViewportCommand", "::Icon("].concat()), "{arquivo} troca o ícone da janela em tempo de execução");
        if texto.contains(&[".with_", "icon("].concat()) {
            assert!(arquivo.ends_with("desktop.rs"), "{arquivo} monta outro ícone de janela");
            assert!(texto.contains("crate::marca::icone_janela()"), "o ícone da janela não vem de crate::marca");
        }
        if !arquivo.ends_with("marca.rs") {
            for alvo in ["rizoma.png", "rizoma.ico"] {
                assert!(!texto.contains(&format!("logos/{alvo}\")")), "{arquivo} carrega a logo por fora de crate::marca");
            }
        }
    }
    // A marca não aceita configuração: nenhuma função recebe caminho, bytes ou tema.
    let marca = include_str!("../../src/marca.rs");
    for assinatura in ["pub fn icone_janela() ->", "pub fn textura(ctx: &egui::Context) ->"] {
        assert!(marca.contains(assinatura), "a API da marca mudou: {assinatura}");
    }
    assert!(!marca.contains("pub static mut") && !marca.contains("pub fn definir") && !marca.contains("pub fn trocar"));
}

#[test]
fn executavel_leva_a_logo_como_icone_do_windows() {
    if !cfg!(windows) {
        return;
    }
    // O build.rs liga o `.res` da logo em todo binário do pacote, inclusive neste de teste.
    let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    assert!(exe.windows(5).any(|w| w == b".rsrc"), "o executável não tem seção de recursos");
    let ico = crate::marca::ICO;
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    for i in 0..n {
        let e = 6 + 16 * i;
        let tamanho = u32::from_le_bytes(ico[e + 8..e + 12].try_into().unwrap()) as usize;
        let inicio = u32::from_le_bytes(ico[e + 12..e + 16].try_into().unwrap()) as usize;
        let imagem = &ico[inicio..inicio + tamanho];
        assert!(exe.windows(imagem.len()).any(|w| w == imagem), "o quadro {i} do .ico não está no executável");
    }
}
