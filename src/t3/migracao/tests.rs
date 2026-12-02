//! Testes da importação do banco do T3 Code: transcript V1, projeções V2, destino corrompido, timestamps e anexos.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "rizoma-t3-import-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn seed_v1(path: &Path) {
    let db = Sqlite::open(path, false).unwrap();
    db.exec_batch(r#"
            CREATE TABLE projection_projects(project_id TEXT, workspace_root TEXT);
            CREATE TABLE projection_threads(
              thread_id TEXT, project_id TEXT, title TEXT, model_selection_json TEXT,
              runtime_mode TEXT, interaction_mode TEXT, branch TEXT, worktree_path TEXT,
              created_at TEXT, updated_at TEXT, archived_at TEXT, pinned_at TEXT, deleted_at TEXT
            );
            CREATE TABLE projection_thread_messages(
              message_id TEXT, thread_id TEXT, role TEXT, text TEXT, attachments_json TEXT,
              context_json TEXT, is_streaming INTEGER, created_at TEXT, updated_at TEXT
            );
            INSERT INTO projection_projects VALUES ('project:legacy','/workspace/legacy');
            INSERT INTO projection_threads VALUES (
              'thread:legacy','project:legacy','Conversa antiga','{"instanceId":"codex","model":"gpt-5.4"}',
              'auto-accept-edits','plan',' main ',' /workspace/tree ',
              'bad-time','2026-07-13T14:13:00.000Z','bad-time','2026-07-13T13:00:00.000Z',NULL
            );
            INSERT INTO projection_thread_messages VALUES
              ('message:2','thread:legacy','assistant','Resposta parcial','[]','{broken-json',1,'2026-07-13T14:02:00.000Z','2026-07-13T14:03:00.000Z'),
              ('message:1','thread:legacy','user','Pergunta','[{"type":"file","name":"dados.csv"}]','{"version":1,"records":[]}',0,'2026-07-13T14:01:00.000Z','2026-07-13T14:01:00.000Z'),
              ('message:3','thread:legacy','tool','ignorada','[]',NULL,0,'2026-07-13T14:04:00.000Z','2026-07-13T14:04:00.000Z');
        "#).unwrap();
}

#[test]
fn importa_transcript_v1_preserva_campos_fallback_e_estado_interrompido() {
    let dir = temp_dir();
    let source = dir.join("t3.sqlite");
    let dest = dir.join("harness-threads.json");
    seed_v1(&source);
    let summary = importar(&source, &dest).unwrap();
    let saved: Vec<Thread> = serde_json::from_slice(&fs::read(&dest).unwrap()).unwrap();
    let thread = &saved[0];
    assert_eq!(
        summary,
        Resumo {
            threads_importadas: 1,
            mensagens_importadas: 2,
            existentes_pulados: 0,
            ..Default::default()
        }
    );
    assert_eq!(thread.id, "thread:legacy");
    assert_eq!(thread.project, "project:legacy");
    assert_eq!(thread.cwd, "/workspace/tree");
    assert_eq!(thread.worktree_from, "main");
    assert_eq!(thread.model, "gpt-5.4");
    assert_eq!(thread.mode, "plan");
    assert!(thread.pinned && thread.archived);
    assert_eq!(
        thread
            .messages
            .iter()
            .map(|m| m.text.as_str())
            .collect::<Vec<_>>(),
        ["Pergunta", "Resposta parcial"]
    );
    assert_eq!(thread.messages[0].files, ["dados.csv"]);
    assert!(thread.messages[0].import_metadata.as_ref().unwrap()["context"].is_object());
    assert_eq!(thread.messages[1].ok, Some(false));
    assert!(thread.session.is_none());
    assert_eq!(thread.created, "2026-07-13T14:13:00.000Z");
    assert!(thread.import_metadata.is_some());
    let again = importar(&source, &dest).unwrap();
    assert_eq!(again.existentes_pulados, 1);
    assert_eq!(again.threads_importadas, 0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn importa_projecoes_v2_quando_nao_ha_transcript_v1() {
    let dir = temp_dir();
    let source = dir.join("t3-v2.sqlite");
    let dest = dir.join("threads.json");
    let db = Sqlite::open(&source, false).unwrap();
    db.exec_batch(r#"
            CREATE TABLE orchestration_v2_projection_threads(
              thread_id TEXT, project_id TEXT, title TEXT, default_provider TEXT, runtime_mode TEXT,
              interaction_mode TEXT, created_at TEXT, updated_at TEXT, archived_at TEXT, deleted_at TEXT, payload_json TEXT
            );
            CREATE TABLE orchestration_v2_projection_messages(
              message_id TEXT, thread_id TEXT, role TEXT, streaming INTEGER, created_at TEXT, updated_at TEXT, payload_json TEXT
            );
        "#).unwrap();
    let payload = json!({
        "id":"thread:v2", "projectId":"project:v2", "title":"Thread atual",
        "providerInstanceId":"claude", "modelSelection":{"instanceId":"claude","model":"claude-sonnet"},
        "runtimeMode":"approval-required", "interactionMode":"default", "branch":"feature",
        "worktreePath":"/tmp/feature", "activeProviderThreadId":"provider-session",
        "createdAt":"2026-01-01T00:00:00.000Z", "updatedAt":"2026-01-02T00:00:00.000Z",
        "pinnedAt":"2026-01-01T01:00:00.000Z", "archivedAt":null, "deletedAt":null
    });
    db.exec_batch(&format!("INSERT INTO orchestration_v2_projection_threads VALUES ('thread:v2','project:v2','Thread atual','claude','approval-required','default','2026-01-01T00:00:00.000Z','2026-01-02T00:00:00.000Z',NULL,NULL,'{}')", payload.to_string().replace('\'', "''"))).unwrap();
    let message = json!({"id":"message:v2","threadId":"thread:v2","role":"assistant","text":"Fim","attachments":[{"type":"file","id":"f1","name":"arquivo.txt","mimeType":"text/plain","sizeBytes":4}],"streaming":false,"createdAt":"2026-01-02T00:00:00.000Z","updatedAt":"2026-01-02T00:00:00.000Z","context":{"version":1,"records":[]}});
    db.exec_batch(&format!("INSERT INTO orchestration_v2_projection_messages VALUES ('message:v2','thread:v2','assistant',0,'2026-01-02T00:00:00.000Z','2026-01-02T00:00:00.000Z','{}')", message.to_string().replace('\'', "''"))).unwrap();
    drop(db);
    let summary = importar(&source, &dest).unwrap();
    let saved: Vec<Thread> = serde_json::from_slice(&fs::read(&dest).unwrap()).unwrap();
    assert_eq!(summary.threads_importadas, 1);
    assert_eq!(saved[0].target.label(), "Claude Code");
    assert_eq!(saved[0].access, "approve");
    assert!(saved[0].pinned);
    assert!(saved[0].session.is_none());
    assert_eq!(saved[0].messages[0].files, ["arquivo.txt"]);
    assert_eq!(
        saved[0].messages[0].import_metadata.as_ref().unwrap()["payload"]["context"]["version"],
        1
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preserva_destino_corrompido_e_nao_escreve_no_banco_de_origem() {
    let dir = temp_dir();
    let source = dir.join("source.sqlite");
    let dest = dir.join("threads.json");
    seed_v1(&source);
    fs::write(&dest, "json inválido").unwrap();
    assert!(importar(&source, &dest).is_err());
    assert_eq!(fs::read_to_string(&dest).unwrap(), "json inválido");
    let db = Sqlite::open(&source, true).unwrap();
    let rows = db
        .query("SELECT COUNT(*) AS count FROM projection_threads")
        .unwrap();
    assert_eq!(get(&rows[0], "count"), Some("1"));
    drop(db);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejeita_timestamps_invalidos_e_formata_data_atual_em_utc() {
    assert!(valid_timestamp(Some("2026-07-13T14:13:00.3NZ")).is_none());
    assert_eq!(
        valid_timestamp(Some("2026-07-13T14:13:00.000Z")).as_deref(),
        Some("2026-07-13T14:13:00.000Z")
    );
    assert!(now_iso().ends_with('Z'));
    assert_eq!(civil_from_days(0), (1970, 1, 1));
}

fn seed_anexos(path: &Path) {
    let db = Sqlite::open(path, false).unwrap();
    db.exec_batch(r#"
            CREATE TABLE projection_projects(project_id TEXT, workspace_root TEXT);
            CREATE TABLE projection_threads(
              thread_id TEXT, project_id TEXT, title TEXT, model_selection_json TEXT,
              runtime_mode TEXT, interaction_mode TEXT, branch TEXT, worktree_path TEXT,
              created_at TEXT, updated_at TEXT, archived_at TEXT, pinned_at TEXT, deleted_at TEXT
            );
            CREATE TABLE projection_thread_messages(
              message_id TEXT, thread_id TEXT, role TEXT, text TEXT, attachments_json TEXT,
              context_json TEXT, is_streaming INTEGER, created_at TEXT, updated_at TEXT
            );
            CREATE TABLE projection_thread_sessions(thread_id TEXT, status TEXT);
            INSERT INTO projection_threads VALUES (
              'thread:a','p','Com anexos','{"instanceId":"codex","model":"m"}','auto','default',NULL,NULL,
              '2026-07-13T14:00:00.000Z','2026-07-13T14:00:00.000Z',NULL,NULL,NULL);
            INSERT INTO projection_threads VALUES (
              'thread:b','p','Parada','{"instanceId":"codex","model":"m"}','auto','default',NULL,NULL,
              '2026-07-13T14:00:00.000Z','2026-07-13T14:00:00.000Z',NULL,NULL,NULL);
            INSERT INTO projection_thread_sessions VALUES ('thread:a','running'),('thread:b','stopped');
            INSERT INTO projection_thread_messages VALUES
              ('m1','thread:a','user','olha','[{"type":"image","id":"thread-a-11111111-1111-1111-1111-111111111111","name":"foto.png","mimeType":"image/png","sizeBytes":4},{"type":"file","id":"thread-a-22222222-2222-2222-2222-222222222222","name":"notas.txt","mimeType":"text/plain","sizeBytes":5},{"type":"file","id":"../segredo","name":"../../x.txt","mimeType":"text/plain","sizeBytes":1},{"type":"file","id":"thread-a-sumiu","name":"sumiu.txt","mimeType":"text/plain","sizeBytes":1}]',NULL,0,'2026-07-13T14:01:00.000Z','2026-07-13T14:01:00.000Z');
        "#).unwrap();
}

#[test]
fn copia_o_conteudo_dos_anexos_e_avisa_de_sessao_ativa() {
    let dir = temp_dir();
    let source = dir.join("state").join("statev2.sqlite");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    seed_anexos(&source);
    let t3 = pasta_de_anexos_do_t3(&source);
    fs::create_dir_all(&t3).unwrap();
    fs::write(t3.join("thread-a-11111111-1111-1111-1111-111111111111.png"), [137u8, 80, 78, 71]).unwrap();
    fs::write(t3.join("thread-a-22222222-2222-2222-2222-222222222222.txt"), "notas").unwrap();
    fs::write(dir.join("state").join("segredo.txt"), "fora da pasta").unwrap();
    let destino_anexos = dir.join("rizoma").join("anexos");
    let dest = dir.join("harness-threads.json");

    let resumo = importar_com_anexos(&source, &dest, Some((&t3, &destino_anexos))).unwrap();
    assert_eq!(resumo.anexos_copiados, 2);
    assert_eq!(resumo.anexos_ausentes, 2, "o sumido e o id que tenta sair da pasta");
    assert_eq!(resumo.sessoes_ativas, ["thread:a"]);
    assert!(resumo.aviso.as_deref().unwrap().contains("thread:a"));
    assert!(!resumo.aviso.as_deref().unwrap().contains("thread:b"));

    let salvas: Vec<Thread> = serde_json::from_slice(&fs::read(&dest).unwrap()).unwrap();
    let a = salvas.iter().find(|t| t.id == "thread:a").unwrap();
    let meta = a.messages[0].import_metadata.as_ref().unwrap();
    let copiados = meta["anexosCopiados"].as_array().unwrap();
    assert_eq!(copiados.len(), 2);
    let foto = Path::new(copiados[0]["destino"].as_str().unwrap());
    assert!(foto.starts_with(&destino_anexos), "{foto:?}");
    assert_eq!(fs::read(foto).unwrap(), [137u8, 80, 78, 71]);
    assert_eq!(fs::read_to_string(copiados[1]["destino"].as_str().unwrap()).unwrap(), "notas");
    assert_eq!(meta["anexosAusentes"].as_array().unwrap().len(), 2);
    // Nada vazou para fora da pasta de anexos do Rizoma.
    assert!(!dir.join("rizoma").join("segredo.txt").exists());
    assert_eq!(fs::read_to_string(dir.join("state").join("segredo.txt")).unwrap(), "fora da pasta");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sem_pasta_de_anexos_a_importacao_segue_sem_copiar() {
    let dir = temp_dir();
    let source = dir.join("t3.sqlite");
    seed_anexos(&source);
    let resumo = importar(&source, &dir.join("harness-threads.json")).unwrap();
    assert_eq!((resumo.anexos_copiados, resumo.anexos_ausentes), (0, 0));
    assert_eq!(resumo.threads_importadas, 2);
    fs::remove_dir_all(dir).unwrap();
}
