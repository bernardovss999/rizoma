// Saída de terminal das linhas de comando: barra de progresso com \r, Unicode por coluna, escape partido entre pedaços, cauda limitada, retomada, SGR com dois-pontos, spans com contraste e quadros de saída (porte de terminalOutput.test.ts e commandOutput.test.ts).
use crate::contratos::saida_terminal::*;

fn feed_units(chunks: &[&[u16]], max: usize) -> TerminalOutputState {
    chunks.iter().fold(TerminalOutputState::empty(), |s, c| append_terminal_output(&s, c, max))
}
fn feed(chunks: &[&str]) -> TerminalOutputState {
    feed_max(chunks, TERMINAL_OUTPUT_TAIL_CHARS)
}
fn feed_max(chunks: &[&str], max: usize) -> TerminalOutputState {
    let us: Vec<Units> = chunks.iter().map(|c| u(c)).collect();
    let refs: Vec<&[u16]> = us.iter().map(|v| v.as_slice()).collect();
    feed_units(&refs, max)
}
fn txt(s: &TerminalOutputState) -> String {
    s.text_string()
}
fn plain(s: &TerminalOutputState) -> String {
    terminal_output_plain_text(&s.text_string())
}
/// Todo corte em unidades UTF-16 (inclusive no meio de um par substituto) dá o mesmo texto.
fn every_cut(input: &str, max: usize, esperado: &str) {
    let iu = u(input);
    for cut in 1..iu.len() {
        let s = feed_units(&[&iu[..cut], &iu[cut..]], max);
        assert_eq!(txt(&s), esperado, "corte {cut} de {input:?}");
    }
}

#[test]
fn barra_de_progresso_guarda_so_o_ultimo_quadro() {
    assert_eq!(txt(&feed(&["[1/3]", "\r[2/3]", "\r[3/3] done\nnext"])), "[3/3] done\nnext");
}

#[test]
fn sobrescreve_unicode_por_coluna() {
    for (input, esperado) in [
        ("😀\u{1b}[1Gx", "x "),
        ("界a\u{1b}[3GZ", "界Z"),
        ("e\u{301}a\u{1b}[2GZ", "e\u{301}Z"),
        ("𐐀a\u{1b}[2GZ", "𐐀Z"),
        ("界a\u{8}Z", "界Z"),
        ("界a\u{1b}[2GZ", " Za"),
        ("a界b\rXY", "XY b"),
        ("e\u{301}a\rZ", "Za"),
        ("界a\u{1b}[2G\u{1b}[K", " "),
        ("界a\u{1b}[1G\u{1b}[1K", "  a"),
        ("\u{1b}[31m界\u{1b}[32ma\u{1b}[3GZ", "界Z"),
        ("e\u{1b}[31m\u{301}a\u{1b}[1GZ", "Za"),
    ] {
        assert_eq!(plain(&feed(&[input])), esperado, "{input:?}");
        let iu = u(input);
        for cut in 1..iu.len() {
            let source = feed_units(&[&iu[..cut]], TERMINAL_OUTPUT_TAIL_CHARS);
            let chunk = &iu[cut..];
            let a = append_terminal_output(&source, chunk, TERMINAL_OUTPUT_TAIL_CHARS);
            assert_eq!(plain(&a), esperado, "{input:?} corte {cut}");
            let resume = terminal_output_resume_text(&source);
            let b = feed_units(&[&resume, chunk], TERMINAL_OUTPUT_TAIL_CHARS);
            assert_eq!(plain(&b), esperado, "{input:?} retomada {cut}");
        }
    }
}

#[test]
fn redesenha_varias_linhas_com_cursor_subindo() {
    let frames = [
        "layer a: 10%\nlayer b: 10%\n",
        "\u{1b}[2A\u{1b}[2Klayer a: 60%\n\u{1b}[2Klayer b: 40%\n",
        "\u{1b}[2A\u{1b}[2Klayer a: done\n\u{1b}[2Klayer b: done\n",
    ];
    assert_eq!(txt(&feed(&frames)), "layer a: done\nlayer b: done\n");
}

#[test]
fn crlf_partido_e_uma_quebra() {
    let s = feed(&["one\r", "\ntwo\r\n"]);
    assert_eq!(txt(&s), "one\ntwo\n");
    assert!(s.pending.is_empty());
}

#[test]
fn escape_partido_espera_terminar() {
    let first = append_terminal_output_str(&TerminalOutputState::empty(), "red: \u{1b}[3");
    assert_eq!(txt(&first), "red: ");
    assert_eq!(txt(&feed(&["red: \u{1b}[3", "1mR\u{1b}[0m"])), "red: \u{1b}[0;31mR\u{1b}[0m");
    let spans = terminal_output_spans(&txt(&feed(&["\u{1b}[38:2::12:", "34:56mR"])), &TERMINAL_PALETTE_DARK, 2000);
    assert_eq!(spans, vec![TerminalSpan { text: "R".into(), style: Some(TerminalSpanStyle { color: Some("rgb(12,34,56)".into()), ..Default::default() }) }]);
}

#[test]
fn cauda_limitada_comeca_em_linha_nova() {
    let lines: Vec<String> = (0..2000).map(|i| format!("line {i}")).collect();
    let s = feed_max(&[&lines.join("\n")], 1000);
    assert!(s.truncated);
    assert!(s.text.len() <= 1000);
    assert!(txt(&s).starts_with("line "));
    assert!(txt(&s).ends_with("line 1999"));
    assert_eq!(txt(&feed_max(&["abcdefgh\nij\nklmnop"], 8)), "klmnop");
    assert_eq!(txt(&feed_max(&["abcdefgh\nijk\nlmnop"], 8)), "jk\nlmnop");
}

#[test]
fn cauda_unicode_sem_deslocar_cursor_salvo() {
    let source = feed_max(&["界界e\u{301}\u{1b}7ab"], 4);
    assert_eq!(txt(&source), "e\u{301}ab");
    assert_eq!(source.screen.col, 3);
    assert_eq!(source.screen.saved.map(|s| s.1), Some(1));
    assert_eq!(txt(&append_terminal_output(&source, &u("\u{1b}8Z"), 4)), "e\u{301}Zb");
    let resume = terminal_output_resume_text(&source);
    assert_eq!(txt(&feed_units(&[&resume, &u("\u{1b}8Z")], 4)), "e\u{301}Zb");
    assert_eq!(txt(&feed_max(&["𐐀a"], 2)), "a");
    assert_eq!(txt(&feed_max(&["e\u{301}ab"], 3)), "ab");
    let wide = feed(&[&"界".repeat(40_000), "\u{1b}7"]);
    let r = terminal_output_resume_text(&wide);
    assert_eq!(feed_units(&[&r], TERMINAL_OUTPUT_TAIL_CHARS).screen.col, wide.screen.col);
}

#[test]
fn saida_enorme_continua_limitada() {
    for character in [".", "界", "😀", "\u{1b}[31m界\u{1b}[0m"] {
        let mut s = TerminalOutputState::empty();
        let bloco = u(&"y\n".repeat(200));
        for _ in 0..5000 {
            s = append_terminal_output(&s, &bloco, 4096);
        }
        assert!(s.text.len() <= 4096);
        assert!(s.truncated);
        let rep = u(&character.repeat(100));
        for _ in 0..1000 {
            s = append_terminal_output(&s, &rep, 4096);
        }
        let p = plain(&s);
        assert!(p.encode_utf16().count() <= 4096, "{character:?}");
        assert!(p.ends_with(&terminal_output_plain_text(character)), "{character:?}");
    }
}

#[test]
fn sequencia_de_string_longa_fica_oculta() {
    let t = "t".repeat(100);
    assert_eq!(txt(&feed(&[&format!("a\u{1b}]0;{t}\u{7}b")])), "ab");
    assert_eq!(txt(&feed(&["a\u{1b}]0;", &t, "\u{7}b"])), "ab");
    assert_eq!(txt(&feed(&[&format!("a\u{1b}]0;{}", "t".repeat(80)), "\u{1b}", "\\b"])), "ab");
}

#[test]
fn escape_sem_fim_e_largado() {
    assert_eq!(txt(&feed(&["ok\u{1b}]", &"x".repeat(200), "\nafter"])), "ok\nafter");
    assert_eq!(txt(&feed(&["ok\u{1b}]0;title\u{1b}", "\u{1b}[31mred"])), "ok\u{1b}[0;31mred\u{1b}[0m");
}

fn estilo(color: Option<&str>, bold: bool) -> TerminalSpanStyle {
    TerminalSpanStyle { color: color.map(String::from), bold, ..Default::default() }
}

#[test]
fn sgr_com_dois_pontos_sem_perturbar_os_outros_atributos() {
    let red = TERMINAL_PALETTE_DARK[1];
    let casos: Vec<(&str, Option<TerminalSpanStyle>)> = vec![
        ("\u{1b}[1;31m\u{1b}[4:3mX", Some(TerminalSpanStyle { text_decoration_line: Some("underline"), ..estilo(Some(red), true) })),
        ("\u{1b}[1;31m\u{1b}[4:0mX", Some(estilo(Some(red), true))),
        ("\u{1b}[1;31m\u{1b}[58;2;255;0;0mX", Some(estilo(Some(red), true))),
        ("\u{1b}[58;5;31mX", None),
        ("\u{1b}[4m\u{1b}[58:2::255:0:0mX", Some(TerminalSpanStyle { text_decoration_line: Some("underline"), ..Default::default() })),
        ("\u{1b}[58:5:0:32mX", None),
        ("\u{1b}[38:5:1:4mX", Some(estilo(Some(red), false))),
        ("\u{1b}[38;2:255:0:0;1mX", Some(estilo(Some("rgb(255,0,0)"), true))),
        ("\u{1b}[38;5:1;4mX", Some(TerminalSpanStyle { text_decoration_line: Some("underline"), ..estilo(Some(red), false) })),
        ("\u{1b}[38;5;38;2:1:2:3mX", Some(TerminalSpanStyle { opacity: Some(0.65), ..estilo(Some("rgb(0,175,215)"), false) })),
    ];
    for (input, style) in casos {
        let (text, _) = normalize_terminal_output(input, TERMINAL_OUTPUT_TAIL_CHARS);
        assert_eq!(terminal_output_spans(&text, &TERMINAL_PALETTE_DARK, 2000), vec![TerminalSpan { text: "X".into(), style }], "{input:?}");
        every_cut(input, TERMINAL_OUTPUT_TAIL_CHARS, &text);
    }
}

#[test]
fn modos_de_apagar_desconhecidos_nao_mexem() {
    for seq in ["3K", "4J", "99K", "99J"] {
        let input = format!("a\nb\nc\u{1b}[{seq}X");
        assert_eq!(txt(&feed(&[&input])), "a\nb\ncX");
        every_cut(&input, TERMINAL_OUTPUT_TAIL_CHARS, "a\nb\ncX");
    }
}

#[test]
fn esc_3j_limpa_so_o_historico() {
    let lines: Vec<String> = (0..70).map(|i| format!("line {i}")).collect();
    let s = feed(&[&lines.join("\n"), "\u{1b}[3J"]);
    assert!(txt(&s).starts_with("line 6\n"));
    assert!(txt(&s).ends_with("line 69"));
    assert!(s.truncated);
}

#[test]
fn janela_inteira_dentro_da_cauda_com_linhas_longas() {
    let long = format!("{}\n", "x".repeat(900));
    let s = feed_max(&[&long.repeat(64)], 4096);
    let window: usize = s.screen.lines.iter().map(|l| l.iter().map(|r| r.text.len()).sum::<usize>()).sum();
    assert!(window <= 4096);
    assert!(s.text.len() <= 4096);
    for prefix in ["😀", "e\u{301}"] {
        assert_eq!(txt(&feed_max(&[&format!("a\n{prefix}bx\nZ\u{1b}[2A")], 4)), "bx\nZ");
    }
}

#[test]
fn parametros_de_cursor_desconhecidos_sao_ignorados() {
    for seq in ["1.5A", "1.5G", "1$K", "1$J", ">1A", "?25l", "1:2A", "1:2K", "1:2J"] {
        let input = format!("a\nb\nc\u{1b}[{seq}X");
        assert_eq!(txt(&feed(&[&input])), "a\nb\ncX", "{seq}");
        every_cut(&input, TERMINAL_OUTPUT_TAIL_CHARS, "a\nb\ncX");
    }
}

#[test]
fn escape_com_bytes_intermediarios_some_sem_imprimir_o_final() {
    for seq in ["#8", "#6", "%G", " F", "-A", ".A", "(%5", "(B"] {
        let input = format!("a\u{1b}{seq}b");
        assert_eq!(txt(&feed(&[&input])), "ab", "{seq:?}");
        every_cut(&input, TERMINAL_OUTPUT_TAIL_CHARS, "ab");
    }
    let vermelho = txt(&feed(&["a\u{1b}[31mb"]));
    for (interrompido, esperado) in [("a\u{1b}#\u{1b}[31mb", vermelho.as_str()), ("a\u{1b}#\n8b", "a\n8b")] {
        let iu = u(interrompido);
        for cut in 0..iu.len() {
            assert_eq!(txt(&feed_units(&[&iu[..cut], &iu[cut..]], TERMINAL_OUTPUT_TAIL_CHARS)), esperado);
        }
    }
}

#[test]
fn mesmo_resultado_qualquer_que_seja_o_corte() {
    let input = "abcdef\rX\u{1b}[31mred\u{1b}[0m\nnext line\r\u{1b}[2Kdone\n\u{1b}[1;31mbold red\u{1b}[mplain\u{1b}[38:2::12:34:56mrgb\u{1b}[0m\n\u{1b}[1;31mbold red again\u{1b}[mplain again\u{1b}[38:2::12:34:56mrgb again\u{1b}[0m";
    for max in [3, 1024] {
        let whole = txt(&feed_max(&[input], max));
        every_cut(input, max, &whole);
    }
    assert_eq!(txt(&feed_max(&["abcdef", "\rX"], 3)), txt(&feed_max(&["abcdef\rX"], 3)));
}

#[test]
fn retomada_aplica_os_pedacos_seguintes_igual_a_fonte() {
    let chunks = ["a: 1%\nb: 1%\n", "\u{1b}[2A\u{1b}[2K\u{1b}[33ma: 5", "0%\u{1b}[0", "m\n\u{1b}[2Kb: 50%\n"];
    let source = feed(&chunks[..3]);
    let viewer = append_terminal_output(&append_terminal_output(&TerminalOutputState::empty(), &terminal_output_resume_text(&source), TERMINAL_OUTPUT_TAIL_CHARS), &u(chunks[3]), TERMINAL_OUTPUT_TAIL_CHARS);
    assert_eq!(txt(&viewer), txt(&feed(&chunks)));
    assert_eq!(plain(&viewer), "a: 50%\nb: 50%\n");
}

#[test]
fn retomada_com_cursor_salvo_e_saida_cortada() {
    let source = feed(&["界e\u{301}\u{1b}7def"]);
    let viewer = append_terminal_output(&append_terminal_output(&TerminalOutputState::empty(), &terminal_output_resume_text(&source), TERMINAL_OUTPUT_TAIL_CHARS), &u("\u{1b}8X"), TERMINAL_OUTPUT_TAIL_CHARS);
    assert_eq!(txt(&viewer), "界e\u{301}Xef");
    let lines: Vec<String> = (0..40).map(|i| format!("line {i}")).collect();
    let source = feed_max(&[&lines.join("\n"), "\u{1b}[1A\rLINE"], 120);
    let viewer = append_terminal_output(&append_terminal_output(&TerminalOutputState::empty(), &terminal_output_resume_text(&source), 120), &u(" edited"), 120);
    assert_eq!(txt(&viewer), txt(&append_terminal_output(&source, &u(" edited"), 120)));
}

#[test]
fn cauda_nunca_comeca_em_surrogate_baixo() {
    let text = u(&format!("{}😀{}", "a".repeat(10), "b".repeat(4)));
    let (tail, truncated) = terminal_output_tail(&text, 5);
    assert_eq!(String::from_utf16_lossy(&tail), "bbbb");
    assert!(truncated);
}

#[test]
fn spans_colapsam_alem_do_limite_e_selos_tem_contraste() {
    let (text, _) = normalize_terminal_output(&"\u{1b}[31mx\u{1b}[32my".repeat(50), TERMINAL_OUTPUT_TAIL_CHARS);
    let spans = terminal_output_spans(&text, &TERMINAL_PALETTE_LIGHT, 10);
    assert_eq!(spans.len(), 11);
    assert_eq!(spans.last().unwrap().style, None);
    assert_eq!(spans.iter().map(|s| s.text.as_str()).collect::<String>(), "xy".repeat(50));
    let (text, _) = normalize_terminal_output("\u{1b}[42m PASS \u{1b}[1;37;41m FAIL ", TERMINAL_OUTPUT_TAIL_CHARS);
    let spans = terminal_output_spans(&text, &TERMINAL_PALETTE_DARK, 2000);
    assert_eq!(spans.iter().map(|s| s.style.as_ref().and_then(|x| x.color.clone())).collect::<Vec<_>>(), vec![Some("#1f2328".to_string()), Some("#1f2328".to_string())]);
}

#[test]
fn quadro_de_saida_continua_escape_e_redesenho_partidos() {
    let view = apply_command_output_frame(&CommandOutputView::empty(), &CommandOutputFrame { replace: true, text: "install\n12%\u{1b}[3".into(), truncated: false, running: true });
    assert_eq!(view.output.text_string(), "install\n12%");
    let view = apply_command_output_frame(&view, &CommandOutputFrame { replace: false, text: "2m\r100%\u{1b}[0m\n".into(), truncated: false, running: true });
    // A cor aberta antes do redesenho sobrevive a ele.
    assert_eq!(view.output.text_string(), "install\n\u{1b}[0;32m100%\u{1b}[0m\n");
    assert!(view.running);
    let fim = apply_command_output_frame(&view, &CommandOutputFrame { replace: true, text: "ok".into(), truncated: true, running: false });
    assert_eq!(fim.output.text_string(), "ok");
    assert!(fim.output.truncated);
    assert!(!fim.running);
}
