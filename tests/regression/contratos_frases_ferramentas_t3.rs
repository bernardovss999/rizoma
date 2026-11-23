// Frases das ferramentas MCP do T3 no log de trabalho: uma por ferramenta, cada estado (em curso, feito, falhou, recusado, parado) e a frase com o pedido e o número (porte de t3ToolSentences.ts).
use crate::contratos::ferramentas_mcp_t3::{resolve_t3_mcp_tool_definition, t3_mcp_tool_names};
use crate::contratos::frases_ferramentas_t3::*;

#[test]
fn frase_de_cada_estado() {
    let l = ["Link", "Linking", "Linked", "a pull request"];
    assert_eq!(frase_do_item(&l, "inProgress", None).as_deref(), Some("Linking a pull request"));
    assert_eq!(frase_do_item(&l, "completed", None).as_deref(), Some("Linked a pull request"));
    assert_eq!(frase_do_item(&l, "failed", None).as_deref(), Some("Failed to link a pull request"));
    assert_eq!(frase_do_item(&l, "declined", None).as_deref(), Some("Declined to link a pull request"));
    assert_eq!(frase_do_item(&l, "stopped", None).as_deref(), Some("Stopped linking a pull request"));
    assert_eq!(frase_do_item(&l, "estranho", None).as_deref(), Some("Linking a pull request"));
}

#[test]
fn frase_com_o_pedido_e_o_numero() {
    let l = ["Link", "Linking", "Linked", "a pull request"];
    assert_eq!(frase_do_item(&l, "completed", Some(("MR", 12))).as_deref(), Some("Linked MR #12"));
    assert_eq!(frase_do_item(&l, "failed", Some(("PR", 3))).as_deref(), Some("Failed to link PR #3"));
    // Ferramenta sem frase de pedido usa a frase do item.
    let clone = ["Clone", "Cloning", "Cloned", "a repository"];
    assert_eq!(frase_do_item(&clone, "completed", Some(("PR", 1))).as_deref(), Some("Cloned a repository"));
    assert_eq!(t3_tool_sentence(&["Nada", "a", "b", "c"]), None);
}

#[test]
fn toda_ferramenta_do_t3_tem_frase() {
    let mut sem = vec![];
    let mut total = 0;
    for nome in t3_mcp_tool_names() {
        if let Some(def) = resolve_t3_mcp_tool_definition(Some(nome), None) {
            total += 1;
            if t3_tool_sentence(&def.labels).is_none() {
                sem.push(def.labels.join("|"));
            }
        }
    }
    assert!(total > 50, "{total}");
    // Como no T3: as ferramentas de pedido de mudança lidas pelo host não estão na tabela de frases.
    sem.sort();
    let mut esperado = vec![
        "Read|Reading|Read|a pull request", "List|Listing|Listed|pull requests", "Open|Opening|Opened|a pull request",
        "Update|Updating|Updated|a pull request", "Respond|Responding|Responded|on a pull request", "Review|Reviewing|Reviewed|a pull request",
        "Read|Reading|Read|CI logs", "Re-run|Re-running|Re-ran|CI", "Merge|Merging|Merged|a pull request",
    ];
    esperado.sort();
    assert_eq!(sem, esperado);
}

#[test]
fn resolvedor_icu_escolhe_o_caso_e_troca_os_marcadores() {
    let m = "{status, select, inProgress {Doing {thing}} other {Done {thing}}}";
    assert_eq!(resolve_icu(m, "inProgress", &[("thing", "x")]), "Doing x");
    assert_eq!(resolve_icu(m, "completed", &[("thing", "y")]), "Done y");
    assert_eq!(resolve_icu("Plain {a}", "x", &[("a", "b")]), "Plain b");
}
