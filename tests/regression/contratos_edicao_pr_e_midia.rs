// Edição de PR (permissões, rascunho de descrição até a leitura do host), referência de mídia e log seguro de erro.
// Porte de pullRequestEditing.test.ts, mediaReference.test.ts e errors/safeLog.test.ts.
use crate::contratos::edicao_pr_e_midia::*;
use serde_json::json;

fn sujeito() -> SujeitoEdicao {
    SujeitoEdicao {
        autor: Some("octocat".into()),
        viewer: Some("octocat".into()),
        cap_editar_pr: true,
        cap_editar_comentario: true,
        cap_maintainer_edits: true,
        perm_editar_pr: None,
        perm_maintainer_edits: true,
        perm_resolver: true,
        acoes: vec![],
        aberto: true,
        maintainer_can_modify: Some(true),
    }
}

#[test]
fn quem_pode_editar_o_pr() {
    assert!(can_edit_pull_request_change_request(&SujeitoEdicao { viewer: Some("OctoCat".into()), ..sujeito() }));
    let outro = SujeitoEdicao { viewer: Some("ada".into()), ..sujeito() };
    assert!(!can_edit_pull_request_change_request(&outro));
    assert!(can_edit_pull_request_change_request(&SujeitoEdicao { acoes: vec!["merge".into()], ..outro.clone() }));
    assert!(can_edit_pull_request_change_request(&SujeitoEdicao { perm_editar_pr: Some(true), ..outro.clone() }));
    assert!(!can_edit_pull_request_change_request(&SujeitoEdicao { perm_editar_pr: Some(false), ..sujeito() }));
    assert!(!can_edit_pull_request_change_request(&SujeitoEdicao { cap_editar_pr: false, ..sujeito() }));
    assert!(can_edit_pull_request_change_request(&SujeitoEdicao { autor: None, viewer: None, acoes: vec!["merge".into()], ..sujeito() }));
    assert!(can_edit_pull_request_maintainer_edits(&sujeito()));
    assert!(!can_edit_pull_request_maintainer_edits(&SujeitoEdicao { aberto: false, ..sujeito() }));
    assert!(!can_edit_pull_request_maintainer_edits(&SujeitoEdicao { maintainer_can_modify: None, ..sujeito() }));
}

#[test]
fn comentarios_e_conversas() {
    let s = sujeito();
    assert!(can_edit_pull_request_comment(&s, "review-comment", Some("octocat"), None));
    assert!(can_edit_pull_request_comment(&s, "issue-comment", Some("OCTOCAT"), None));
    assert!(!can_edit_pull_request_comment(&s, "issue-comment", Some("someone-else"), None));
    assert!(!can_edit_pull_request_comment(&s, "issue-comment", Some("octocat"), Some(false)));
    assert!(can_edit_pull_request_comment(&s, "issue-comment", Some("x"), Some(true)));
    assert!(!can_edit_pull_request_comment(&s, "review", Some("octocat"), None));
    assert!(can_resolve_pull_request_thread(&s, None));
    assert!(!can_resolve_pull_request_thread(&s, Some(false)));
    assert!(!can_resolve_pull_request_thread(&SujeitoEdicao { perm_resolver: false, ..s }, Some(true)));
}

#[test]
fn rascunho_da_descricao_ate_a_leitura_do_host() {
    let url = "https://github.com/a/b/pull/1";
    let r = start_description_save(None, url, Some(1), "- [ ] item");
    let r = start_description_save(Some(&r), url, Some(1), "- [x] item");
    assert_eq!(r.salvamentos, 2);
    // Leituras feitas durante os salvamentos ficam escondidas.
    assert_eq!(description_draft_in_force(Some(&r), url, Some(2)).unwrap().corpo.as_deref(), Some("- [x] item"));
    let r = settle_description_save(Some(&r), url, true).unwrap();
    let r = description_draft_in_force(Some(&r), url, Some(2)).unwrap();
    let r = settle_description_save(Some(&r), url, true).unwrap();
    assert_eq!(description_draft_in_force(Some(&r), url, Some(2)).unwrap().corpo.as_deref(), Some("- [x] item"));
    assert_eq!(description_draft_in_force(Some(&r), url, Some(3)), None, "termina na primeira leitura depois");
    // Falha com outro salvamento rodando não perde o corpo; a última falha perde.
    let r = start_description_save(None, url, Some(5), "a");
    let r = start_description_save(Some(&r), url, Some(5), "b");
    let r = settle_description_save(Some(&r), url, false).unwrap();
    assert_eq!((r.corpo.as_deref(), r.salvamentos), (Some("b"), 1));
    let r = settle_description_save(Some(&r), url, false).unwrap();
    assert_eq!((r.corpo.as_deref(), r.salvamentos), (None, 0));
    assert_eq!(description_draft_in_force(Some(&r), "outra", Some(5)), None);
    let e = EscolhaMantenedor { chave: url.into(), observado: Some(1), valor: true };
    assert_eq!(escolha_mantenedor_em_vigor(Some(&e), url, Some(2), true).unwrap().observado, Some(2));
    assert_eq!(escolha_mantenedor_em_vigor(Some(&e), url, Some(2), false), None);
    assert_eq!(escolha_mantenedor_em_vigor(Some(&e), url, Some(1), false), Some(e.clone()));
    assert_eq!(escolha_mantenedor_em_vigor(Some(&e), url, None, false), None);
}

#[test]
fn referencia_de_midia() {
    assert_eq!(media_file_reference("C:\\Repo\\img\\a.png", Some("c:/repo")), RefMidia::Arquivo { caminho: "C:\\Repo\\img\\a.png".into(), relativo: Some("img/a.png".into()) });
    assert_eq!(media_file_reference("/home/u/repo/../repo/x.mp4", Some("/home/u/repo")), RefMidia::Arquivo { caminho: "/home/u/repo/../repo/x.mp4".into(), relativo: Some("x.mp4".into()) });
    assert_eq!(media_file_reference("/home/u/Repo/x.mp4", Some("/home/u/repo")), RefMidia::Arquivo { caminho: "/home/u/Repo/x.mp4".into(), relativo: None }, "POSIX diferencia caixa");
    assert_eq!(media_file_reference("/home/u/repo", Some("/home/u/repo")), RefMidia::Arquivo { caminho: "/home/u/repo".into(), relativo: None });
    assert_eq!(media_file_reference("//srv/share/a/b.png", Some("\\\\SRV\\share")), RefMidia::Arquivo { caminho: "//srv/share/a/b.png".into(), relativo: Some("a/b.png".into()) });
    assert_eq!(media_url_reference("https://x.com/v.mp4"), Some(RefMidia::Url("https://x.com/v.mp4".into())));
    assert_eq!(media_url_reference("//cdn.x.com/a.png"), Some(RefMidia::Url("//cdn.x.com/a.png".into())));
    assert_eq!(media_url_reference("data:image/png;base64,AA"), None);
    assert_eq!(media_url_reference("ftp://x/a"), None);
    assert_eq!(media_reference_file_name(&RefMidia::Url("https://x.com/p/meu%20video.mp4?x=1".into())).as_deref(), Some("meu video.mp4"));
    assert_eq!(media_reference_file_name(&RefMidia::Arquivo { caminho: "C:\\a\\b%20c.png".into(), relativo: None }).as_deref(), Some("b%20c.png"));
    assert_eq!(media_reference_file_name(&RefMidia::Url("https://x.com/".into())), None);
}

#[test]
fn log_seguro_de_erro() {
    let e = json!({
        "name": "TypeError",
        "_tag": "ProviderFailure",
        "stack": "TypeError: segredo do usuário\n    at f (https://user:pw@app.local/a.js?token=1#L:10:5)\n    at g (file:///C:/x/b.js:3:1)\nlinha qualquer",
        "cause": {"traceId": "abc-123"}
    });
    let a = safe_error_log_attributes(&e);
    assert_eq!(a.tipo, "error");
    assert_eq!(a.nome.as_deref(), Some("TypeError"));
    assert_eq!(a.tag.as_deref(), Some("ProviderFailure"));
    assert_eq!(a.trace_id.as_deref(), Some("abc-123"));
    let pilha = a.pilha.unwrap();
    assert!(!pilha.contains("segredo") && !pilha.contains("token") && !pilha.contains("pw@"), "{pilha}");
    assert!(pilha.contains("https://app.local/a.js:10:5"), "{pilha}");
    assert_eq!(pilha.lines().count(), 2);
    assert_eq!(safe_error_log_attributes(&json!({"name": "segredo", "stack": "x"})).nome, None);
    assert_eq!(safe_error_log_attributes(&json!(null)).tipo, "null");
    assert_eq!(safe_error_log_attributes(&json!([1])).tipo, "array");
    assert_eq!(safe_error_log_attributes(&json!("texto")).tipo, "primitive");
    assert_eq!(safe_error_log_attributes(&json!({"traceId": "tem espaço"})).trace_id, None);
}
