// Escrita maior que o contrato parte em UTF-16 e não corta o emoji; chave de env inválida sai.
use crate::contratos::terminal::{chunk_terminal_write, decode_terminal_env, terminal_env_message, DEFAULT_TERMINAL_ID, TERMINAL_WRITE_MAX_LENGTH};
use serde_json::json;

#[test]
fn escrita_do_terminal_parte_o_emoji() {
    assert_eq!(DEFAULT_TERMINAL_ID, "term-1");
    let message = terminal_env_message("codex_work");
    assert_eq!(message, "Could not prepare the terminal environment for provider instance: codex_work");
    assert!(!message.contains("secret"));

    let env = decode_terminal_env(&json!({"bad-key": "1", "GOOD_KEY": "2"})).unwrap();
    assert_eq!(env.get("GOOD_KEY").and_then(|value| value.as_str()), Some("2"));
    assert!(!env.contains_key("bad-key"));

    let big = "y".repeat(TERMINAL_WRITE_MAX_LENGTH * 2 + 5);
    let chunks = chunk_terminal_write(&big);
    assert_eq!(chunks.iter().map(|chunk| chunk.encode_utf16().count()).collect::<Vec<_>>(), vec![TERMINAL_WRITE_MAX_LENGTH, TERMINAL_WRITE_MAX_LENGTH, 5]);
    assert_eq!(chunks.concat(), big);

    let data = format!("{}😀tail", "z".repeat(TERMINAL_WRITE_MAX_LENGTH - 1));
    let chunks = chunk_terminal_write(&data);
    assert_eq!(chunks[0].encode_utf16().count(), TERMINAL_WRITE_MAX_LENGTH - 1);
    assert_eq!(chunks[1], "😀tail");
    assert_eq!(chunks.concat(), data);
}
