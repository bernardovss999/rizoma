// Bug: caminho em código inline, link http, thread, <br>/<kbd>, h4–h6, título da cerca,
// mermaid, quadro HTML, vídeo, zoom e o +1.2k do cartão não existiam na conversa.
use crate::t3::markdown::{parse, Block};
use crate::t3::markdown_conversa::{self as conv, Fatia, LinkNaConversa};

#[test]
fn codigo_inline_de_caminho_vira_chip_com_linha_coluna_e_pontuacao_fora() {
    let chip = conv::chip_de_codigo("src/main.rs:10:2").expect("chip");
    assert_eq!(chip.nome_curto, "main.rs:10:2");
    assert_eq!((chip.linha, chip.coluna), (Some(10), Some(2)));
    let colado = conv::chip_de_codigo("src/a.rs.").unwrap();
    assert_eq!(colado.pontuacao, ".");
    assert!(conv::chip_de_codigo("origin/main").is_none());
    assert_eq!(conv::chip_de_codigo("./bin/run:12").unwrap().nome_curto, "run:12");
    assert!(conv::chip_de_codigo("/usr/local/bin/node server.js").is_none());
    assert_eq!(conv::pontuacao_inicial(", ok").unwrap().0, ",");
}

#[test]
fn link_https_mostra_host_e_thread_abre_pelo_esquema() {
    assert_eq!(conv::host_https("https://exemplo.com/docs"), Some("exemplo.com".into()));
    assert!(matches!(conv::classificar_link("docs", "https://exemplo.com/a"), LinkNaConversa::Web { host, .. } if host == "exemplo.com"));
    let thread = conv::link_de_thread("t3-thread://v2/maquina/thr-9").unwrap();
    assert_eq!(thread.thread, "thr-9");
    assert!(matches!(conv::classificar_link("outra", "t3-thread://v1/abc"), LinkNaConversa::Thread { id, .. } if id == "abc"));
}

#[test]
fn br_kbd_titulos_distintos_e_titulo_da_cerca() {
    assert_eq!(
        conv::fatias_html("linha<br/>seguinte <kbd>Esc</kbd>"),
        vec![Fatia::Texto("linha".into()), Fatia::Quebra, Fatia::Texto("seguinte ".into()), Fatia::Tecla("Esc".into())]
    );
    let mut usados = std::collections::HashSet::new();
    assert_eq!(conv::id_de_titulo("Olá Mundo!", &mut usados), "user-content-olá-mundo");
    assert_eq!(conv::id_de_titulo("Olá Mundo!", &mut usados), "user-content-olá-mundo-1");
    assert!(conv::tamanho_titulo(4) > conv::tamanho_titulo(5) && conv::tamanho_titulo(5) > conv::tamanho_titulo(6));
    let blocos = parse("```ts title=\"notas.ts\"\nlet x = 1\n```");
    let Block::CodeBlock { lang, .. } = &blocos[0] else { panic!("cerca") };
    let cerca = conv::cerca(lang);
    assert_eq!(cerca.linguagem, "ts");
    assert_eq!(cerca.titulo.as_deref(), Some("notas.ts"));
    assert_eq!(cerca.selo, "TS");
}

#[test]
fn mermaid_html_video_zoom_copia_e_rotulo_compacto() {
    assert_eq!(conv::rotulo_diff(1200, 40), ("+1.2k".into(), "−40".into()));
    let diagrama = conv::diagrama_mermaid("flowchart LR\n  A[Um] --> B[Dois]\n").unwrap();
    assert_eq!(diagrama.arestas, vec![(0, 1)]);
    assert!(diagrama.horizontal);
    let quadro = conv::quadro_html("<html><head><title>Gráfico</title></head><body><p>Olá</p><script>alert(1)</script></body></html>");
    assert_eq!(quadro.titulo, "Gráfico");
    assert!(quadro.texto.contains("Olá") && !quadro.texto.contains("alert"));
    assert!(conv::eh_video("clip.mp4"));
    assert!((conv::zoom_depois(1.0, 200.0) - 1.0).abs() > 0.0);
    assert_eq!(conv::indice_vizinho(3, 0, -1), 2);
    assert_eq!(conv::selecao_como_markdown("veja **oi** agora", "oi").as_deref(), Some("**oi**"));
}
