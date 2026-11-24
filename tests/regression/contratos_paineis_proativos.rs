// Painel direito proativo: abre o PR ligado ou o diff do turno concluído, segue o PR trocado e respeita a escolha posterior do usuário (lógica de useProactivePanels do T3).
use crate::contratos::paineis_proativos::*;

fn arquivos(n: usize, linhas: u64) -> Vec<ArquivoCheckpoint> {
    (0..n).map(|i| ArquivoCheckpoint { path: format!("f{i}"), kind: "modified".into(), additions: linhas, deletions: 0 }).collect()
}

fn diff(run: &str, n: usize, linhas: u64) -> ResumoDiffTurno {
    ResumoDiffTurno { run_id: run.into(), status: "ready".into(), files: arquivos(n, linhas), files_total: None }
}

#[test]
fn totais_do_checkpoint_usam_o_total_guardado_ou_somam() {
    let a = arquivos(2, 7);
    assert_eq!(checkpoint_file_totals(&a, None), TotaisCheckpoint { count: 2, additions: 14, deletions: 0 });
    let t = TotaisCheckpoint { count: 40, additions: 1, deletions: 2 };
    assert_eq!(checkpoint_file_totals(&a, Some(t)), t);
}

#[test]
fn acao_do_diff_adia_ignora_ou_abre_pelos_limiares() {
    assert_eq!(resolve_proactive_turn_diff_action(None, Some(true)), "defer");
    let mut faltando = diff("r", 3, 1);
    faltando.status = "missing".into();
    assert_eq!(resolve_proactive_turn_diff_action(Some(&faltando), Some(true)), "defer");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 3, 1)), None), "defer");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 3, 1)), Some(false)), "ignore");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 0, 1)), Some(true)), "ignore");
    let mut erro = diff("r", 3, 1);
    erro.status = "error".into();
    assert_eq!(resolve_proactive_turn_diff_action(Some(&erro), Some(true)), "ignore");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 3, 1)), Some(true)), "open");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 2, 24)), Some(true)), "ignore");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 2, 25)), Some(true)), "open");
    let mut prefixo = diff("r", 1, 1);
    prefixo.files_total = Some(TotaisCheckpoint { count: 9, additions: 0, deletions: 0 });
    assert_eq!(resolve_proactive_turn_diff_action(Some(&prefixo), Some(true)), "open");
}

