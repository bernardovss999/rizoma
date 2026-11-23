// Ferramentas MCP do T3: nome reconhecido com o prefixo de cada provedor e sufixo "completed", servidor por conversa do OpenCode 2, ferramentas de ação, ação de resumo e nome em pt-BR (porte de t3McpToolPresentation.test.ts).
use crate::contratos::ferramentas_mcp_t3::*;
use serde_json::json;

#[test]
fn reconhece_toda_ferramenta_com_prefixos_e_sufixo() {
    let nomes: Vec<&str> = t3_mcp_tool_names().collect();
    assert_eq!(nomes.len(), 114);
    for tool in nomes {
        let presentation = resolve_t3_mcp_tool_presentation(Some(tool), None);
        assert!(presentation.is_some(), "{tool}");
        for prefix in [
            "mcp__t3-code__",
            "mcp__t3_code__",
            "mcp__t3code__",
            "T3-code.",
            "t3code.",
            "t3-code-direct.",
            "mcp__t3_code_direct__",
            "t3_code/",
            "t3code:",
            "mcp_t3-code_",
            "T3 Code ",
            "t3-code · ",
        ] {
            let nome = format!("{prefix}{tool} completed");
            assert_eq!(resolve_t3_mcp_tool_presentation(Some(&nome), None), presentation, "{nome}");
        }
        assert_eq!(resolve_t3_mcp_tool_presentation(Some(&format!("mcp__another-server__{tool}")), None), None, "{tool}");
    }
}

#[test]
fn servidor_por_conversa_do_opencode2() {
    assert_eq!(
        resolve_t3_mcp_tool_presentation(Some("t3-code-thread_opencode2-adapter_delegate_task"), None).map(|p| p.display_name),
        Some("Delegate a child task".to_string())
    );
    assert_eq!(resolve_t3_mcp_tool_presentation(Some("t3-code-thread_opencode2-adapter_not_a_tool"), None), None);
    assert_eq!(resolve_t3_mcp_tool_id(Some("t3-code-thread_x_delegate_task")), Some("delegate_task".to_string()));
    assert_eq!(resolve_t3_mcp_tool_id(None), None);
    assert_eq!(resolve_t3_mcp_tool_id(Some("bash")), None);
}

#[test]
fn ferramenta_de_acao_ganha_os_rotulos_da_acao() {
    assert_eq!(
        resolve_t3_mcp_tool_definition(Some("mcp__t3-code__preview_act"), Some(&json!({"action": "type"}))).map(|d| d.labels),
        resolve_t3_mcp_tool_definition(Some("preview_type"), None).map(|d| d.labels)
    );
    assert_eq!(
        resolve_t3_mcp_tool_definition(Some("t3_thread_transfer"), Some(&json!({"action": "fork"}))).map(|d| d.display_name),
        resolve_t3_mcp_tool_definition(Some("t3_thread_fork"), None).map(|d| d.display_name)
    );
    assert_eq!(resolve_t3_mcp_tool_definition(Some("preview_act"), Some(&json!({"action": "unknown"}))).unwrap().labels[2], "Used");
    let snap = resolve_t3_mcp_tool_definition(Some("preview_snapshot"), None).unwrap();
    assert_eq!(snap.display_name, "Snapshot the preview page");
    assert_eq!(snap.icon, "browser");
    assert_eq!(resolve_t3_mcp_tool_definition(Some("ci_rerun"), None).unwrap().icon, "pull-request");
}

#[test]
fn acao_de_resumo_pela_acao_e_pelos_campos() {
    assert_eq!(resolve_t3_mcp_summary_action(Some("mcp__t3-code__t3_queue"), Some(&json!({"action": "list"}))), Some("queue-list"));
    assert_eq!(resolve_t3_mcp_summary_action(Some("t3_queue"), Some(&json!({"action": "edit"}))), Some("queue-edit"));
    assert_eq!(resolve_t3_mcp_summary_action(Some("t3_thread_transfer"), Some(&json!({"action": "status"}))), Some("thread-transfers"));
    assert_eq!(resolve_t3_mcp_summary_action(Some("t3_thread_configure"), Some(&json!({}))), Some("thread-configuration"));
    assert_eq!(resolve_t3_mcp_summary_action(Some("schedule_task"), Some(&json!({"scheduledTaskId": "task-1"}))), Some("schedule-update"));
    assert_eq!(resolve_t3_mcp_summary_action(Some("delegate_task"), Some(&json!({"task": "x"}))), Some("delegate"));
}

#[test]
fn nome_de_exibicao_em_pt_br() {
    let p = resolve_t3_mcp_tool_presentation_pt_br(Some("mcp__t3-code__delegate_task"), None).unwrap();
    assert_eq!(p.display_name, "Delegar uma tarefa filha");
    assert_eq!(p.logo, "t3-code");
    for tool in t3_mcp_tool_names() {
        let en = resolve_t3_mcp_tool_presentation(Some(tool), None).unwrap().display_name;
        let pt = resolve_t3_mcp_tool_presentation_pt_br(Some(tool), None).unwrap().display_name;
        assert_ne!(en, pt, "{tool} sem tradução");
    }
}
