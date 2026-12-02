//! Importação explícita de conversas do banco SQLite do T3 Code.
//!
//! Portado de `apps/server/src/orchestration-v2/legacy/LegacyV1ThreadImporter.ts` e
//! de seus testes. O banco de origem é aberto somente para leitura. Quando as tabelas
//! legadas V1 e as projeções V2 coexistem, V2 fornece os metadados mais recentes e o
//! transcript V1 completo tem preferência; mensagens V2 preenchem threads sem V1.

use crate::{
    threads,
    threads::{Message, Role, Target, Thread},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

mod anexos;
use anexos::*;
pub use anexos::pasta_de_anexos_do_t3;
mod sqlite;
use sqlite::*;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resumo {
    pub threads_importadas: usize,
    pub mensagens_importadas: usize,
    pub existentes_pulados: usize,
    #[serde(default)]
    pub anexos_copiados: usize,
    #[serde(default)]
    pub anexos_ausentes: usize,
    /// Threads que tinham sessão ativa no T3.
    #[serde(default)]
    pub sessoes_ativas: Vec<String>,
    #[serde(default)]
    pub aviso: Option<String>,
}

/// Importa threads ausentes sem sobrescrever conversas que já existem no Rizoma.
/// O banco T3 é aberto com `SQLITE_OPEN_READ_ONLY` e não recebe alterações.
pub fn importar(origem: &Path, destino_threads: &Path) -> crate::local::Result<Resumo> {
    importar_com_anexos(origem, destino_threads, None)
}

/// Como `importar`, e copia o conteúdo dos anexos (imagens e arquivos) da pasta `attachments` do T3 para
/// `(pasta_t3, pasta_do_rizoma)`. Anexos que sumiram da pasta do T3 ficam anotados nos metadados, sem erro.
pub fn importar_com_anexos(
    origem: &Path,
    destino_threads: &Path,
    anexos: Option<(&Path, &Path)>,
) -> crate::local::Result<Resumo> {
    let connection = Sqlite::open(origem, true)?;
    let v1_threads = table_rows(&connection, "projection_threads")?;
    let v1_messages = table_rows(&connection, "projection_thread_messages")?;
    let projects = table_rows(&connection, "projection_projects")?;
    let v2_threads = table_rows(&connection, "orchestration_v2_projection_threads")?;
    let v2_messages = table_rows(&connection, "orchestration_v2_projection_messages")?;
    let ativas = sessoes_ativas(&connection)?;

    let roots = projects
        .iter()
        .filter_map(|row| {
            Some((
                get(row, "project_id")?.to_owned(),
                get(row, "workspace_root")?.to_owned(),
            ))
        })
        .collect::<HashMap<_, _>>();

    let now = now_iso();
    let mut imported = HashMap::<String, Thread>::new();
    let mut legacy_transcripts = HashMap::<String, Vec<Message>>::new();
    let mut v2_transcripts = HashMap::<String, Vec<Message>>::new();

    for row in &v1_threads {
        let Some(id) = get(row, "thread_id").filter(|id| !id.trim().is_empty()) else {
            continue;
        };
        // O T3 oculta threads apagadas e subagentes da lista principal.
        if nonempty(row, "deleted_at") {
            continue;
        }
        let project = get(row, "project_id").unwrap_or_default().to_owned();
        let created = valid_timestamp(get(row, "created_at"))
            .or_else(|| valid_timestamp(get(row, "updated_at")))
            .unwrap_or_else(|| now.clone());
        let updated = valid_timestamp(get(row, "updated_at")).unwrap_or_else(|| created.clone());
        let selection = parse_json(get(row, "model_selection_json"));
        let provider = selection
            .get("instanceId")
            .or_else(|| selection.get("provider"))
            .and_then(Value::as_str)
            .or_else(|| get(row, "default_provider"))
            .unwrap_or("codex");
        let model = selection
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let branch = trim(get(row, "branch"));
        let worktree = trim(get(row, "worktree_path"));
        let cwd = worktree
            .as_deref()
            .or_else(|| roots.get(&project).map(String::as_str))
            .unwrap_or_default()
            .to_owned();
        let title = get(row, "title")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Conversa importada")
            .to_owned();
        let interaction = get(row, "interaction_mode").unwrap_or_default();
        let runtime = get(row, "runtime_mode").unwrap_or_default();
        let mut thread = make_thread(
            &id,
            project,
            title,
            provider,
            model,
            &created,
            &updated,
            &cwd,
            branch.as_deref(),
            nonempty(row, "pinned_at"),
            nonempty(row, "archived_at"),
            interaction,
            runtime,
        );
        thread.import_metadata = Some(row_json(row));
        imported.insert(id.to_owned(), thread);
    }

    for row in &v1_messages {
        let Some(thread_id) = get(row, "thread_id") else {
            continue;
        };
        let Some(message) = v1_message(row, &now) else {
            continue;
        };
        legacy_transcripts
            .entry(thread_id.to_owned())
            .or_default()
            .push(message);
    }

    for row in &v2_threads {
        let payload = parse_json(get(row, "payload_json"));
        let id = payload
            .get("id")
            .and_then(Value::as_str)
            .or_else(|| get(row, "thread_id"));
        let Some(id) = id.filter(|id| !id.trim().is_empty()) else {
            continue;
        };
        let id = id.to_owned();
        if nonempty(row, "deleted_at")
            || !payload.get("deletedAt").unwrap_or(&Value::Null).is_null()
        {
            continue;
        }
        let project = payload
            .get("projectId")
            .and_then(Value::as_str)
            .or_else(|| get(row, "project_id"))
            .unwrap_or_default();
        let selection = payload
            .get("modelSelection")
            .cloned()
            .unwrap_or(Value::Null);
        let provider = payload
            .get("providerInstanceId")
            .and_then(Value::as_str)
            .or_else(|| selection.get("instanceId").and_then(Value::as_str))
            .or_else(|| selection.get("provider").and_then(Value::as_str))
            .or_else(|| get(row, "default_provider"))
            .unwrap_or("codex");
        let model = selection
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let created = valid_timestamp(payload.get("createdAt").and_then(Value::as_str))
            .or_else(|| valid_timestamp(get(row, "created_at")))
            .unwrap_or_else(|| now.clone());
        let updated = valid_timestamp(payload.get("updatedAt").and_then(Value::as_str))
            .or_else(|| valid_timestamp(get(row, "updated_at")))
            .unwrap_or_else(|| created.clone());
        let branch = trim(payload.get("branch").and_then(Value::as_str));
        let worktree = trim(payload.get("worktreePath").and_then(Value::as_str));
        let cwd = worktree
            .as_deref()
            .or_else(|| roots.get(project).map(String::as_str))
            .unwrap_or_default();
        let title = payload
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| get(row, "title").map(str::trim).filter(|s| !s.is_empty()))
            .unwrap_or("Conversa importada");
        let interaction = payload
            .get("interactionMode")
            .and_then(Value::as_str)
            .or_else(|| get(row, "interaction_mode"))
            .unwrap_or_default();
        let runtime = payload
            .get("runtimeMode")
            .and_then(Value::as_str)
            .or_else(|| get(row, "runtime_mode"))
            .unwrap_or_default();
        let pinned = payload
            .get("pinnedAt")
            .is_some_and(|value| !value.is_null())
            || nonempty(row, "pinned_at");
        let archived = payload
            .get("archivedAt")
            .is_some_and(|value| !value.is_null())
            || nonempty(row, "archived_at");
        let mut thread = make_thread(
            &id,
            project.to_owned(),
            title.to_owned(),
            provider,
            model,
            &created,
            &updated,
            cwd,
            branch.as_deref(),
            pinned,
            archived,
            interaction,
            runtime,
        );
        if let Some(parent) = payload
            .pointer("/forkedFrom/threadId")
            .and_then(Value::as_str)
        {
            thread.forked_from = parent.to_owned();
        }
        thread.import_metadata = Some(payload);
        imported.insert(id, thread);
    }

    for row in &v2_messages {
        let payload = parse_json(get(row, "payload_json"));
        let thread_id = payload
            .get("threadId")
            .and_then(Value::as_str)
            .or_else(|| get(row, "thread_id"));
        let Some(thread_id) = thread_id else { continue };
        let Some(message) = v2_message(row, &payload, &now) else {
            continue;
        };
        v2_transcripts
            .entry(thread_id.to_owned())
            .or_default()
            .push(message);
    }

    for (id, thread) in imported.iter_mut() {
        let messages = legacy_transcripts
            .remove(id)
            .filter(|messages| !messages.is_empty())
            .or_else(|| v2_transcripts.remove(id))
            .unwrap_or_default();
        thread.messages = sort_messages(messages);
    }

    let mut existing = read_destination(destino_threads)?;
    let existing_ids = existing
        .iter()
        .map(|thread| thread.id.clone())
        .collect::<HashSet<_>>();
    let mut resumo = Resumo::default();
    for (id, mut thread) in imported {
        if existing_ids.contains(&id) {
            resumo.existentes_pulados += 1;
            continue;
        }
        if ativas.contains(&id) {
            resumo.sessoes_ativas.push(id.clone());
        }
        if let Some((pasta_t3, pasta_rizoma)) = anexos {
            for mensagem in thread.messages.iter_mut() {
                copiar_anexos_da_mensagem(mensagem, &id, pasta_t3, pasta_rizoma, &mut resumo);
            }
        }
        resumo.mensagens_importadas += thread.messages.len();
        resumo.threads_importadas += 1;
        existing.push(thread);
    }
    resumo.sessoes_ativas.sort();
    resumo.aviso = aviso_de_sessoes(&resumo.sessoes_ativas);
    if resumo.threads_importadas > 0 {
        threads::save(destino_threads, &existing)?;
    }
    Ok(resumo)
}

fn make_thread(
    id: &str,
    project: String,
    title: String,
    provider: &str,
    model: &str,
    created: &str,
    updated: &str,
    cwd: &str,
    branch: Option<&str>,
    pinned: bool,
    archived: bool,
    interaction: &str,
    runtime: &str,
) -> Thread {
    let (access, edit) = match runtime {
        "approval-required" => ("approve", false),
        "auto-accept-edits" => ("edit", true),
        "auto" | "full-access" => ("full", true),
        _ => ("full", true),
    };
    let mode = if interaction == "plan" {
        "plan"
    } else {
        "talk"
    };
    Thread {
        id: id.to_owned(),
        title,
        project,
        target: target_for(provider),
        cwd: cwd.to_owned(),
        edit,
        access: access.to_owned(),
        mode: mode.to_owned(),
        session: None,
        created: created.to_owned(),
        updated: updated.to_owned(),
        messages: Vec::new(),
        adds: 0,
        dels: 0,
        effort: String::new(),
        plan: mode == "plan",
        model: model.to_owned(),
        account: String::new(),
        notice_next: String::new(),
        queue: Vec::new(),
        verify_command: Vec::new(),
        worktree_from: branch.unwrap_or_default().to_owned(),
        mcp: true,
        titled: true,
        watch_pr: String::new(),
        watch_fix: false,
        watch_seen: Vec::new(),
        pinned,
        archived,
        forked_from: String::new(),
        import_metadata: None,
        group: String::new(),
        settled: false,
        snoozed_until: 0,
        marked_unread: false,
    }
}

fn target_for(provider: &str) -> Target {
    let label = match provider.to_ascii_lowercase().as_str() {
        "claude" | "claude-code" | "claude_code" => "Claude Code".to_owned(),
        "codex" | "openai-codex" => "Codex CLI".to_owned(),
        "opencode" => "OpenCode".to_owned(),
        "cursor" => "Cursor".to_owned(),
        "hermes" => "Hermes".to_owned(),
        "grok" => "Grok".to_owned(),
        _ => provider.to_owned(),
    };
    Target::Cli { label }
}

fn v1_message(row: &Row, now: &str) -> Option<Message> {
    let role = match get(row, "role")? {
        "user" => Role::User,
        "assistant" => Role::Agent,
        _ => return None,
    };
    let created = valid_timestamp(get(row, "created_at"))
        .or_else(|| valid_timestamp(get(row, "updated_at")))
        .unwrap_or_else(|| now.to_owned());
    let updated = valid_timestamp(get(row, "updated_at")).unwrap_or_else(|| created.clone());
    let attachments = parse_json(get(row, "attachments_json"));
    let context = parse_json(get(row, "context_json"));
    let id = get(row, "message_id").unwrap_or_default();
    let interrupted = get(row, "is_streaming").and_then(|s| s.parse::<i64>().ok()) == Some(1);
    Some(Message {
        role,
        text: get(row, "text").unwrap_or_default().to_owned(),
        files: attachment_names(&attachments),
        at: created,
        ok: Some(if role == Role::Agent && interrupted {
            false
        } else {
            true
        }),
        import_metadata: Some(
            json!({"origem":"t3-v1", "id":id, "attachments":attachments, "context":context, "updatedAt":updated}),
        ),
        ..Default::default()
    })
}

fn v2_message(row: &Row, payload: &Value, now: &str) -> Option<Message> {
    let role = match payload
        .get("role")
        .and_then(Value::as_str)
        .or_else(|| get(row, "role"))?
    {
        "user" => Role::User,
        "assistant" => Role::Agent,
        "system" => Role::Note,
        _ => return None,
    };
    let created = valid_timestamp(payload.get("createdAt").and_then(Value::as_str))
        .or_else(|| valid_timestamp(get(row, "created_at")))
        .unwrap_or_else(|| now.to_owned());
    let updated = valid_timestamp(payload.get("updatedAt").and_then(Value::as_str))
        .or_else(|| valid_timestamp(get(row, "updated_at")))
        .unwrap_or_else(|| created.clone());
    let attachments = payload
        .get("attachments")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let id = payload
        .get("id")
        .and_then(Value::as_str)
        .or_else(|| get(row, "message_id"))
        .unwrap_or_default();
    let interrupted = payload
        .get("streaming")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || row
            .get("streaming")
            .and_then(Option::as_deref)
            .and_then(|s| s.parse::<i64>().ok())
            == Some(1);
    Some(Message {
        role,
        text: payload
            .get("text")
            .and_then(Value::as_str)
            .or_else(|| get(row, "text"))
            .unwrap_or_default()
            .to_owned(),
        files: attachment_names(&attachments),
        at: created,
        ok: Some(if role == Role::Agent && interrupted {
            false
        } else {
            true
        }),
        import_metadata: Some(
            json!({"origem":"t3-v2", "id":id, "payload":payload, "updatedAt":updated}),
        ),
        ..Default::default()
    })
}

fn sort_messages(mut messages: Vec<Message>) -> Vec<Message> {
    messages.sort_by(|a, b| {
        a.at.cmp(&b.at).then_with(|| {
            let a = a
                .import_metadata
                .as_ref()
                .and_then(|v| v.get("id"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let b = b
                .import_metadata
                .as_ref()
                .and_then(|v| v.get("id"))
                .and_then(Value::as_str)
                .unwrap_or("");
            a.cmp(b)
        })
    });
    messages
}

fn attachment_names(attachments: &Value) -> Vec<String> {
    attachments
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|attachment| {
            attachment
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}


/// Threads com sessão de provedor ou run ainda ativos no banco do T3 (o histórico entra como estava; a sessão não).
fn sessoes_ativas(connection: &Sqlite) -> crate::local::Result<Vec<String>> {
    let mut ids = HashSet::new();
    for row in table_rows(connection, "projection_thread_sessions")? {
        if matches!(get(&row, "status"), Some("starting" | "running")) {
            ids.extend(get(&row, "thread_id").map(str::to_owned));
        }
    }
    for row in table_rows(connection, "orchestration_v2_projection_runs")? {
        if matches!(get(&row, "status"), Some("preparing" | "queued" | "starting" | "running" | "waiting")) {
            ids.extend(get(&row, "thread_id").map(str::to_owned));
        }
    }
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort();
    Ok(ids)
}

fn aviso_de_sessoes(ativas: &[String]) -> Option<String> {
    if ativas.is_empty() {
        return None;
    }
    Some(format!(
        "{} conversa(s) tinham sessão ativa no T3 ({}). O histórico foi importado como estava, mas a sessão não é retomada: feche o T3 antes de continuar por aqui.",
        ativas.len(),
        ativas.join(", ")
    ))
}

fn read_destination(path: &Path) -> crate::local::Result<Vec<Thread>> {
    match fs::read_to_string(path) {
        Ok(raw) => Ok(serde_json::from_str(raw.trim_start_matches('\u{feff}'))?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

fn table_rows(connection: &Sqlite, table: &str) -> crate::local::Result<Vec<Row>> {
    let exists = connection.query(&format!(
        "SELECT name FROM sqlite_master WHERE type='table' AND name='{}'",
        table.replace('\'', "''")
    ))?;
    if exists.is_empty() {
        return Ok(Vec::new());
    }
    connection.query(&format!("SELECT * FROM \"{table}\""))
}

fn row_json(row: &Row) -> Value {
    Value::Object(
        row.iter()
            .map(|(key, value)| {
                (
                    key.clone(),
                    value
                        .as_ref()
                        .map(|s| Value::String(s.clone()))
                        .unwrap_or(Value::Null),
                )
            })
            .collect(),
    )
}

fn get<'a>(row: &'a Row, key: &str) -> Option<&'a str> {
    row.get(key).and_then(Option::as_deref)
}
fn nonempty(row: &Row, key: &str) -> bool {
    get(row, key).is_some_and(|value| !value.trim().is_empty())
}
fn trim(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
fn parse_json(raw: Option<&str>) -> Value {
    raw.and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null)
}

fn valid_timestamp(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || !matches!(bytes.get(10), Some(b'T' | b't'))
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    if ![0..4, 5..7, 8..10, 11..13, 14..16, 17..19]
        .iter()
        .all(|range| bytes[range.clone()].iter().all(u8::is_ascii_digit))
    {
        return None;
    }
    let mut suffix = &value[19..];
    if suffix.starts_with('.') {
        let fraction = suffix[1..].bytes().take_while(u8::is_ascii_digit).count();
        if fraction == 0 {
            return None;
        }
        suffix = &suffix[fraction + 1..];
    }
    let valid_zone = suffix == "Z" || suffix == "z" || {
        let zone = suffix.as_bytes();
        zone.len() == 6
            && matches!(zone[0], b'+' | b'-')
            && zone[1..3].iter().all(u8::is_ascii_digit)
            && zone[3] == b':'
            && zone[4..6].iter().all(u8::is_ascii_digit)
    };
    if !valid_zone {
        return None;
    }
    Some(value.to_owned())
}

fn now_iso() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z",
        day_seconds / 3600,
        (day_seconds % 3600) / 60,
        day_seconds % 60
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;
