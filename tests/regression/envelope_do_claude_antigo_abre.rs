// Saída de comando: só o Claude anterior a 8/10/2026 abre o envelope cru de Bash.
use crate::contratos::comando_saida::command_item_output;

#[test]
fn envelope_antigo_vira_stdout_e_stderr() {
    let envelope = "{\"stdout\":\"line 1\\n行 2 🚀\",\"stderr\":\"é warning\",\"interrupted\":false,\"requestId\":\"keep-me\"}\n";
    assert_eq!(
        command_item_output("claudeAgent", Some("2026-10-03T12:00:00Z"), Some(envelope)).as_deref(),
        Some("line 1\n行 2 🚀\né warning")
    );
    assert_eq!(command_item_output("codex", Some("2026-10-03T12:00:00Z"), Some(envelope)).as_deref(), Some(envelope));
    assert_eq!(command_item_output("claudeAgent", Some("2026-11-01T12:00:00Z"), Some(envelope)).as_deref(), Some(envelope));
}
