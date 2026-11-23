// Conversas como chips de contexto: link colado vira chip (cópia, título daqui, rótulo), v1 e código ficam, conversas de outra máquina, remapeamento de anexos (porte de composerContextReferences.test.ts).
use std::collections::HashSet;

use crate::contratos::contexto_conversa::*;
use crate::contratos::links_conversa::ScopedThreadRef;
use crate::contratos::mensagem_usuario::to_composer_context_id;
use serde_json::{json, Value};

fn th(env: &str, id: &str) -> ScopedThreadRef {
    ScopedThreadRef::new(env, id)
}
fn reference(env: &str, id: &str, label: &str) -> String {
    let rec = thread_context_record(&th(env, id), label);
    format!("[{label}](t3-context://v1/thread/{})", rec["contextId"].as_str().unwrap())
}

#[test]
fn id_por_especie_nao_colide_com_prefixo() {
    assert_eq!(to_kind_scoped_composer_context_id("image", "x"), "image_x");
    assert_eq!(to_kind_scoped_composer_context_id("image", "image_x"), "image_image_x");
    assert_eq!(to_composer_context_id("file-comment-1700-1"), "file-comment-1700-1");
}

#[test]
fn chip_de_link_copiado_v2_e_rotulado_com_titulo_daqui() {
    let texto = [
        "https://app.t3.codes/threads/env-1/t1",
        "<t3-thread://v2/env-1/t2>",
        "[Written](https://app.t3.codes/threads/env-2/t3)",
    ]
    .join(" ");
    let colado = thread_link_context_references(&texto, &[], |r| if r.thread_id == "t3" { None } else { Some(format!("Title {}", r.thread_id)) }, None);
    assert_eq!(
        colado.text,
        [reference("env-1", "t1", "Title t1"), reference("env-1", "t2", "Title t2"), reference("env-2", "t3", "Written")].join(" ")
    );
    assert_eq!(
        colado.records,
        vec![
            thread_context_record(&th("env-1", "t1"), "Title t1"),
            thread_context_record(&th("env-1", "t2"), "Title t2"),
            thread_context_record(&th("env-2", "t3"), "Written"),
        ]
    );
    assert_eq!(colado.records[0]["contextId"], "thread_t1");
    assert_eq!(colado.records[0]["title"], "Title t1");
}

#[test]
fn prefere_o_registro_copiado_e_nomeia_desconhecida_com_neutro() {
    let copiado = thread_context_record(&th("env-1", "t1"), "Copied title");
    let colado = thread_link_context_references(
        "https://app.t3.codes/threads/env-1/t1 https://app.t3.codes/threads/env-9/t9",
        &[copiado.clone()],
        |_| Some("Here".to_string()),
        None,
    );
    assert_eq!(colado.records, vec![copiado, thread_context_record(&th("env-9", "t9"), "Here")]);
    let sem = thread_link_context_references("https://app.t3.codes/threads/env-9/t9", &[], |_| None, None);
    assert_eq!(sem.records, vec![thread_context_record(&th("env-9", "t9"), "Thread")]);
}

#[test]
fn recusado_v1_e_codigo_ficam_como_escritos() {
    let texto = ["https://app.t3.codes/threads/elsewhere/t1", "[Old](t3-thread://v1/t2)", "`https://app.t3.codes/threads/env-1/t3`"].join(" ");
    let recusa = |_: &Value| -> Option<String> { None };
    let colado = thread_link_context_references(&texto, &[], |_| Some("Title".to_string()), Some(&recusa));
    assert_eq!(colado.text, texto);
    assert!(colado.records.is_empty());
}

fn registro(id: &str, env: &str, thread: &str) -> Value {
    json!({"version": 1, "kind": "thread", "contextId": id, "label": id, "environmentId": env, "threadId": thread, "title": id})
}

#[test]
fn so_conversas_citadas_de_outra_maquina() {
    let local = registro("thread_local", "env-local", "local");
    let foreign = registro("thread_foreign", "env-remote", "remote");
    let removed = registro("thread_removed", "env-remote", "removed");
    let records = vec![local.clone(), foreign.clone(), removed];
    let local_ref = "[Local thread](t3-context://v1/thread/thread_local)";
    assert_eq!(
        thread_contexts_outside_environment(&format!("{local_ref} [Foreign](t3-context://v1/thread/thread_foreign)"), &records, "env-local", &HashSet::new()),
        vec![foreign]
    );
    assert!(thread_contexts_outside_environment(local_ref, &records, "env-local", &HashSet::new()).is_empty());
}

#[test]
fn maquina_ligada_passa_porque_o_agente_le_la() {
    let linked = registro("thread_linked", "env-vps", "a");
    let unlinked = registro("thread_unlinked", "env-other", "b");
    let ligados: HashSet<String> = ["env-vps".to_string()].into_iter().collect();
    assert_eq!(
        thread_contexts_outside_environment(
            "[A](t3-context://v1/thread/thread_linked) [B](t3-context://v1/thread/thread_unlinked)",
            &[linked, unlinked.clone()],
            "env-local",
            &ligados
        ),
        vec![unlinked]
    );
}

#[test]
fn anexos_remapeados_pela_posicao() {
    let ctx = json!({"records": [
        {"kind": "image", "contextId": "i", "attachmentId": "old-1"},
        {"kind": "file", "contextId": "f", "attachmentId": "old-2"},
        {"kind": "mention", "contextId": "m", "path": "a.rs"},
        {"kind": "image", "contextId": "j", "attachmentId": "keep"}
    ]});
    let out = remap_composer_context_attachments(Some(&ctx), &[Some("old-1".into()), None, Some("old-2".into())], &["new-1".into(), "x".into(), "new-2".into()]).unwrap();
    assert_eq!(out["records"][0]["attachmentId"], "new-1");
    assert_eq!(out["records"][1]["attachmentId"], "new-2");
    assert_eq!(out["records"][2]["path"], "a.rs");
    assert_eq!(out["records"][3]["attachmentId"], "keep");
    assert_eq!(remap_composer_context_attachments(None, &[], &[]), None);
}
