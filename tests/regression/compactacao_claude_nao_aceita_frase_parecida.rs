// Só a frase exata de compactação devolve a idade da sessão.
use crate::contratos::compactacao_claude::{
    claude_resume_compaction_age, format_claude_resume_compaction_question, is_claude_resume_compaction_question, COMPACT_ANSWER,
};

#[test]
fn idade_so_quando_a_resposta_pede_compactar() {
    let question = format_claude_resume_compaction_question(90, 120_000);
    assert_eq!(question, "This session is 1h 30m old and uses 120,000 tokens. Compact it before continuing?");
    assert!(is_claude_resume_compaction_question(&question));
    assert!(!is_claude_resume_compaction_question("This session is old"));
    assert_eq!(
        claude_resume_compaction_age(&[], &[(&question, &[COMPACT_ANSWER])]).as_deref(),
        Some("1h 30m")
    );
    assert_eq!(claude_resume_compaction_age(&[], &[(&question, &["Don't ask again"])]), None);
    assert_eq!(format_claude_resume_compaction_question(12, 999), "This session is 12m old and uses 999 tokens. Compact it before continuing?");
}
