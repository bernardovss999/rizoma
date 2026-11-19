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
use libloading::Library;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs,
    path::Path,
    ptr,
};

type Row = HashMap<String, Option<String>>;

type DbHandle = *mut c_void;
type StatementHandle = *mut c_void;
type OpenV2 = unsafe extern "C" fn(*const c_char, *mut DbHandle, c_int, *const c_char) -> c_int;
type Close = unsafe extern "C" fn(DbHandle) -> c_int;
type ErrorMessage = unsafe extern "C" fn(DbHandle) -> *const c_char;
type Exec = unsafe extern "C" fn(
    DbHandle,
    *const c_char,
    *mut c_void,
    *mut c_void,
    *mut *mut c_char,
) -> c_int;
type PrepareV2 = unsafe extern "C" fn(
    DbHandle,
    *const c_char,
    c_int,
    *mut StatementHandle,
    *mut *const c_char,
) -> c_int;
type Step = unsafe extern "C" fn(StatementHandle) -> c_int;
type Finalize = unsafe extern "C" fn(StatementHandle) -> c_int;
type ColumnCount = unsafe extern "C" fn(StatementHandle) -> c_int;
type ColumnName = unsafe extern "C" fn(StatementHandle, c_int) -> *const c_char;
type ColumnType = unsafe extern "C" fn(StatementHandle, c_int) -> c_int;
type ColumnText = unsafe extern "C" fn(StatementHandle, c_int) -> *const u8;
type ColumnBytes = unsafe extern "C" fn(StatementHandle, c_int) -> c_int;

struct SqliteApi {
    open_v2: OpenV2,
    close: Close,
    error_message: ErrorMessage,
    exec: Exec,
    prepare_v2: PrepareV2,
    step: Step,
    finalize: Finalize,
    column_count: ColumnCount,
    column_name: ColumnName,
    column_type: ColumnType,
    column_text: ColumnText,
    column_bytes: ColumnBytes,
}

struct Sqlite {
    handle: DbHandle,
    api: SqliteApi,
    _library: Library,
}

impl Sqlite {
    fn open(path: &Path, readonly: bool) -> crate::local::Result<Self> {
        #[cfg(target_os = "windows")]
        let library_name = "winsqlite3.dll";
        #[cfg(target_os = "macos")]
        let library_name = "libsqlite3.dylib";
        #[cfg(all(unix, not(target_os = "macos")))]
        let library_name = "libsqlite3.so.0";
        #[cfg(not(any(windows, unix)))]
        let library_name = "sqlite3.dll";

        // No Windows, esta é a biblioteca SQLite do sistema. O importador mantém a biblioteca
        // carregada até fechar a conexão, sem precisar compilar ou distribuir uma cópia nativa.
        let library = unsafe { Library::new(library_name)? };
        unsafe fn symbol<T: Copy>(library: &Library, name: &[u8]) -> crate::local::Result<T> {
            Ok(*unsafe { library.get::<T>(name) }?)
        }
        let api = unsafe {
            SqliteApi {
                open_v2: symbol(&library, b"sqlite3_open_v2\0")?,
                close: symbol(&library, b"sqlite3_close\0")?,
                error_message: symbol(&library, b"sqlite3_errmsg\0")?,
                exec: symbol(&library, b"sqlite3_exec\0")?,
                prepare_v2: symbol(&library, b"sqlite3_prepare_v2\0")?,
                step: symbol(&library, b"sqlite3_step\0")?,
                finalize: symbol(&library, b"sqlite3_finalize\0")?,
                column_count: symbol(&library, b"sqlite3_column_count\0")?,
                column_name: symbol(&library, b"sqlite3_column_name\0")?,
                column_type: symbol(&library, b"sqlite3_column_type\0")?,
                column_text: symbol(&library, b"sqlite3_column_text\0")?,
                column_bytes: symbol(&library, b"sqlite3_column_bytes\0")?,
            }
        };
        let path = CString::new(path.to_string_lossy().as_bytes())?;
        let mut handle = ptr::null_mut();
        let flags = if readonly {
            0x0000_0001
        } else {
            0x0000_0002 | 0x0000_0004
        };
        let result = unsafe { (api.open_v2)(path.as_ptr(), &mut handle, flags, ptr::null()) };
        if result != 0 {
            let message = if handle.is_null() {
                "não foi possível abrir o SQLite".to_owned()
            } else {
                unsafe {
                    CStr::from_ptr((api.error_message)(handle))
                        .to_string_lossy()
                        .into_owned()
                }
            };
            if !handle.is_null() {
                unsafe {
                    (api.close)(handle);
                }
            }
            return Err(std::io::Error::other(message).into());
        }
        Ok(Self {
            handle,
            api,
            _library: library,
        })
    }

    fn error(&self) -> std::io::Error {
        let message = unsafe {
            CStr::from_ptr((self.api.error_message)(self.handle))
                .to_string_lossy()
                .into_owned()
        };
        std::io::Error::other(message)
    }

    fn exec_batch(&self, sql: &str) -> crate::local::Result<()> {
        let sql = CString::new(sql)?;
        let code = unsafe {
            (self.api.exec)(
                self.handle,
                sql.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if code == 0 {
            Ok(())
        } else {
            Err(self.error().into())
        }
    }

    fn query(&self, sql: &str) -> crate::local::Result<Vec<Row>> {
        let sql = CString::new(sql)?;
        let mut statement = ptr::null_mut();
        let code = unsafe {
            (self.api.prepare_v2)(
                self.handle,
                sql.as_ptr(),
                -1,
                &mut statement,
                ptr::null_mut(),
            )
        };
        if code != 0 {
            return Err(self.error().into());
        }
        let result = (|| {
            let mut rows = Vec::new();
            loop {
                match unsafe { (self.api.step)(statement) } {
                    100 => {
                        let count = unsafe { (self.api.column_count)(statement) };
                        let mut row = Row::new();
                        for index in 0..count {
                            let name = unsafe {
                                CStr::from_ptr((self.api.column_name)(statement, index))
                                    .to_string_lossy()
                                    .into_owned()
                            };
                            let value = if unsafe { (self.api.column_type)(statement, index) } == 5
                            {
                                None
                            } else {
                                let pointer = unsafe { (self.api.column_text)(statement, index) };
                                let length = unsafe { (self.api.column_bytes)(statement, index) }
                                    .max(0) as usize;
                                let bytes = if pointer.is_null() {
                                    &[][..]
                                } else {
                                    unsafe { std::slice::from_raw_parts(pointer, length) }
                                };
                                Some(String::from_utf8_lossy(bytes).into_owned())
                            };
                            row.insert(name, value);
                        }
                        rows.push(row);
                    }
                    101 => break,
                    _ => return Err(self.error().into()),
                }
            }
            Ok(rows)
        })();
        unsafe {
            (self.api.finalize)(statement);
        }
        result
    }
}

impl Drop for Sqlite {
    fn drop(&mut self) {
        unsafe {
            (self.api.close)(self.handle);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resumo {
    pub threads_importadas: usize,
    pub mensagens_importadas: usize,
    pub existentes_pulados: usize,
}

/// Importa threads ausentes sem sobrescrever conversas que já existem no Rizoma.
/// O banco T3 é aberto com `SQLITE_OPEN_READ_ONLY` e não recebe alterações.
pub fn importar(origem: &Path, destino_threads: &Path) -> crate::local::Result<Resumo> {
    let connection = Sqlite::open(origem, true)?;
    let v1_threads = table_rows(&connection, "projection_threads")?;
    let v1_messages = table_rows(&connection, "projection_thread_messages")?;
    let projects = table_rows(&connection, "projection_projects")?;
    let v2_threads = table_rows(&connection, "orchestration_v2_projection_threads")?;
    let v2_messages = table_rows(&connection, "orchestration_v2_projection_messages")?;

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
    for (id, thread) in imported {
        if existing_ids.contains(&id) {
            resumo.existentes_pulados += 1;
            continue;
        }
        resumo.mensagens_importadas += thread.messages.len();
        resumo.threads_importadas += 1;
        existing.push(thread);
    }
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
        mcp: false,
        titled: true,
        watch_pr: String::new(),
        watch_fix: false,
        watch_seen: Vec::new(),
        pinned,
        archived,
        forked_from: String::new(),
        import_metadata: None,
        group: String::new(),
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
mod tests {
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
                existentes_pulados: 0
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
}
