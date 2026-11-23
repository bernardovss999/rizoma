// Histórico do terminal: estado do analisador de sequências, cauda retida fora de sequência cortada, pedaços por orçamento, limpar mantendo os modos, repetição e leitura incremental por cursor (state/terminalOutput.ts e contracts/terminal.ts).
use crate::contratos::historico_terminal::*;
use crate::contratos::saida_terminal::u;

#[test]
fn estado_do_analisador_e_fim_da_sequencia() {
    let t = u("\u{1b}[31mok");
    assert_eq!(terminal_sequence_state_after(TERMINAL_SEQUENCE_GROUND, &t, 0, 3), 3);
    assert_eq!(terminal_sequence_end(3, &u("1mok")), 2);
    assert_eq!(terminal_sequence_end(TERMINAL_SEQUENCE_GROUND, &u("abc")), 0);
    // OSC termina em BEL; ESC recomeça de qualquer estado.
    assert_eq!(terminal_sequence_state_after(0, &u("\u{1b}]0;title"), 0, 9), 6);
    assert_eq!(terminal_sequence_end(6, &u("title\u{7}rest")), 6);
    assert_eq!(terminal_sequence_state_after(6, &u("x\u{1b}"), 0, 2), 1);
}

#[test]
fn cauda_retida_comeca_fora_da_sequencia() {
    assert_eq!(retained_terminal_history("abc", 10), "abc");
    assert_eq!(retained_terminal_history("abc", 0), "");
    // O corte cai dentro de ESC[31m: o resto da sequência é pulado.
    assert_eq!(retained_terminal_history("xx\u{1b}[31mred", 6), "red");
    // Nunca começa no meio de um ponto de código.
    assert_eq!(retained_terminal_history("aé", 1), "");
    assert_eq!(retained_terminal_history("aéb", 2), "b");
}

#[test]
fn acrescentar_corta_o_comeco_e_guarda_o_estado() {
    let h = TerminalHistory::default();
    let h = append_output(&h, "hello \u{1b}[3", 100);
    let h = append_output(&h, "1mred", 100);
    assert_eq!(terminal_output_replay(&h), "hello \u{1b}[31mred");
    let curto = append_output(&h, "", 100);
    assert_eq!(curto, h);
    // Orçamento de 6 bytes: sobra "1mred" mais nada... o estado faz a repetição pular o "1m".
    let h2 = append_output(&TerminalHistory::default(), "hello \u{1b}[31mred", 6);
    assert_eq!(h2.retained_bytes, 6);
    assert_eq!(terminal_output_replay(&h2), "red");
    let zero = append_output(&h, "x", 0);
    assert!(zero.chunks.is_empty());
    assert_eq!(zero.reset_version, h.reset_version + 1);
    assert_eq!(zero.next_offset, h.next_offset + 1);
}

#[test]
fn pedacos_respeitam_o_orcamento_e_compactam() {
    let grande = "a".repeat(40_000);
    let h = append_output(&TerminalHistory::default(), &grande, 1_000_000);
    assert_eq!(h.chunks.len(), 3);
    assert!(h.chunks.iter().all(|c| c.byte_length <= DEFAULT_TERMINAL_CHUNK_BYTES));
    assert_eq!(h.next_offset, 40_000);
    let mut h = TerminalHistory::default();
    for _ in 0..1100 {
        h = append_output(&h, "x", 10_000_000);
    }
    assert!(h.chunks.len() <= MAX_TERMINAL_OUTPUT_CHUNKS);
    assert_eq!(terminal_output_replay(&h).len(), 1100);
}

#[test]
fn limpar_mantem_a_saida_e_esconde_o_texto() {
    let h = append_output(&TerminalHistory::default(), "\u{1b}[?1049hprograma", 1000);
    let c = clear_output(&h, 10);
    assert!(terminal_output_replay(&c).starts_with("\u{1b}[?1049hprograma"));
    assert!(terminal_output_replay(&c).ends_with(CLEAR_TERMINAL_TEXT));
    assert_eq!(terminal_output_text(&c), "");
    let c = append_output(&c, "novo", 1000);
    assert_eq!(terminal_output_text(&c), "novo");
}

#[test]
fn reset_e_leitura_incremental() {
    let h = reset_output(&TerminalHistory::default(), "xx\u{1b}[31mred", 6);
    assert_eq!(h.reset_version, 1);
    assert_eq!(terminal_output_replay(&h), "red");
    let Update::Reset(dados, cursor) = read_terminal_output_update(&h, &initial_cursor()) else { panic!("esperava reset") };
    assert_eq!(dados, "red");
    let h = append_output(&h, "\u{1b}[0", 1000);
    // O pedaço de escape vai cru: quem emula termina a sequência no próximo acréscimo.
    let Update::Append(dados, cursor) = read_terminal_output_update(&h, &cursor) else { panic!("esperava acréscimo") };
    assert_eq!(dados, "\u{1b}[0");
    let h = append_output(&h, "mfim", 1000);
    let Update::Append(dados, cursor) = read_terminal_output_update(&h, &cursor) else { panic!("esperava acréscimo") };
    assert_eq!(dados, "mfim");
    assert_eq!(cursor.offset, h.next_offset);
    assert!(matches!(read_terminal_output_update(&h, &cursor), Update::None(_)));
}
