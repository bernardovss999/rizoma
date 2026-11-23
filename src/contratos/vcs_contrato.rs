//! Contrato de controle de versão (T3 `packages/contracts/src/vcs.ts`): driver, frescor, capacidades,
//! identidade do repositório, remotos, lista de arquivos e a família de erros com as mensagens do T3.
//! Os textos básicos de `vcs_erro.rs` continuam valendo; aqui está o contrato inteiro.

use serde_json::Value;

use crate::contratos::vcs_erro::{vcs_exit_detail, vcs_exit_message, vcs_spawn_message};

pub const VCS_DRIVER_KINDS: [&str; 3] = ["git", "jj", "unknown"];
pub const VCS_FRESHNESS_SOURCES: [&str; 4] = ["live-local", "cached-local", "cached-remote", "explicit-remote"];
pub const VCS_EXIT_FAILURE_KINDS: [&str; 4] = ["authentication", "not-found", "rate-limited", "command-failed"];

fn texto<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.as_str()
}

fn texto_aparado(v: &Value, k: &str) -> Result<String, String> {
    texto(v, k).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| format!("{k} inválido"))
}

fn literal(v: &Value, k: &str, lista: &[&str]) -> Result<String, String> {
    texto(v, k).filter(|s| lista.contains(s)).map(str::to_string).ok_or_else(|| format!("{k} inválido"))
}

fn booleano(v: &Value, k: &str) -> Result<bool, String> {
    v.get(k).and_then(Value::as_bool).ok_or_else(|| format!("{k} inválido"))
}

/// `Schema.Option` em JSON: `{"_tag":"None"}` / `{"_tag":"Some","value":..}`, ou `null`/valor direto.
fn opcao_texto(v: &Value, k: &str) -> Result<Option<String>, String> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(o) => match o.get("_tag").and_then(Value::as_str) {
            Some("None") => Ok(None),
            Some("Some") => o.get("value").and_then(Value::as_str).map(|s| Some(s.to_string())).ok_or_else(|| format!("{k} inválido")),
            _ => Err(format!("{k} inválido")),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsFreshness {
    pub source: String,
    pub observed_at: String,
    pub expires_at: Option<String>,
}

pub fn decode_vcs_freshness(v: &Value) -> Result<VcsFreshness, String> {
    Ok(VcsFreshness { source: literal(v, "source", &VCS_FRESHNESS_SOURCES)?, observed_at: texto_aparado(v, "observedAt")?, expires_at: opcao_texto(v, "expiresAt")? })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsDriverCapabilities {
    pub kind: String,
    pub supports_worktrees: bool,
    pub supports_bookmarks: bool,
    pub supports_atomic_snapshot: bool,
    pub supports_push_default_remote: bool,
    pub ignore_classifier: String,
}

pub fn decode_vcs_driver_capabilities(v: &Value) -> Result<VcsDriverCapabilities, String> {
    Ok(VcsDriverCapabilities {
        kind: literal(v, "kind", &VCS_DRIVER_KINDS)?,
        supports_worktrees: booleano(v, "supportsWorktrees")?,
        supports_bookmarks: booleano(v, "supportsBookmarks")?,
        supports_atomic_snapshot: booleano(v, "supportsAtomicSnapshot")?,
        supports_push_default_remote: booleano(v, "supportsPushDefaultRemote")?,
        ignore_classifier: literal(v, "ignoreClassifier", &["native", "git-compatible-fallback"])?,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsRepositoryIdentity {
    pub kind: String,
    pub root_path: String,
    pub metadata_path: Option<String>,
    pub freshness: VcsFreshness,
}

pub fn decode_vcs_repository_identity(v: &Value) -> Result<VcsRepositoryIdentity, String> {
    let metadata_path = match v.get("metadataPath") {
        Some(Value::Null) => None,
        Some(_) => Some(texto_aparado(v, "metadataPath")?),
        None => return Err("metadataPath ausente".into()),
    };
    Ok(VcsRepositoryIdentity {
        kind: literal(v, "kind", &VCS_DRIVER_KINDS)?,
        root_path: texto_aparado(v, "rootPath")?,
        metadata_path,
        freshness: decode_vcs_freshness(v.get("freshness").ok_or("freshness ausente")?)?,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsRemote {
    pub name: String,
    pub url: String,
    pub push_url: Option<String>,
    pub is_primary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsListRemotesResult {
    pub remotes: Vec<VcsRemote>,
    pub freshness: VcsFreshness,
}

pub fn decode_vcs_list_remotes(v: &Value) -> Result<VcsListRemotesResult, String> {
    let remotes = v
        .get("remotes")
        .and_then(Value::as_array)
        .ok_or("remotes inválido")?
        .iter()
        .map(|r| Ok(VcsRemote { name: texto_aparado(r, "name")?, url: texto_aparado(r, "url")?, push_url: opcao_texto(r, "pushUrl")?, is_primary: booleano(r, "isPrimary")? }))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(VcsListRemotesResult { remotes, freshness: decode_vcs_freshness(v.get("freshness").ok_or("freshness ausente")?)? })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsListWorkspaceFilesResult {
    pub paths: Vec<String>,
    pub truncated: bool,
    pub freshness: VcsFreshness,
}

pub fn decode_vcs_list_workspace_files(v: &Value) -> Result<VcsListWorkspaceFilesResult, String> {
    let paths = v
        .get("paths")
        .and_then(Value::as_array)
        .ok_or("paths inválido")?
        .iter()
        .map(|p| p.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| "caminho inválido".to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(VcsListWorkspaceFilesResult { paths, truncated: booleano(v, "truncated")?, freshness: decode_vcs_freshness(v.get("freshness").ok_or("freshness ausente")?)? })
}

/// O contexto do processo (`VcsProcessErrorContext`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcsContexto {
    pub operation: String,
    pub command: String,
    pub cwd: String,
    pub argument_count: Option<u64>,
}

/// `VcsError`: a união dos erros de controle de versão.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VcsError {
    CheckpointStorage { operation: String, cwd: String, stage: String },
    ProcessSpawn { ctx: VcsContexto, cause: String },
    ProcessExit { ctx: VcsContexto, exit_code: i64, detail: String, failure_kind: Option<String>, retryable: Option<bool>, stderr_length: Option<u64>, stderr_truncated: Option<bool> },
    ProcessTimeout { ctx: VcsContexto, timeout_ms: u64 },
    StdinWrite { ctx: VcsContexto, stdin_bytes: u64 },
    OutputRead { ctx: VcsContexto, stream: String },
    OutputLimit { ctx: VcsContexto, stream: String, max_bytes: u64, observed_bytes: u64 },
    MissingExitCode { ctx: VcsContexto },
    RepositoryDetection { operation: String, cwd: String, detail: String },
    UnsupportedOperation { operation: String, kind: String, detail: String },
}

impl VcsError {
    pub fn tag(&self) -> &'static str {
        match self {
            VcsError::CheckpointStorage { .. } => "VcsCheckpointStorageError",
            VcsError::ProcessSpawn { .. } => "VcsProcessSpawnError",
            VcsError::ProcessExit { .. } => "VcsProcessExitError",
            VcsError::ProcessTimeout { .. } => "VcsProcessTimeoutError",
            VcsError::StdinWrite { .. } => "VcsProcessStdinWriteError",
            VcsError::OutputRead { .. } => "VcsProcessOutputReadError",
            VcsError::OutputLimit { .. } => "VcsProcessOutputLimitError",
            VcsError::MissingExitCode { .. } => "VcsProcessMissingExitCodeError",
            VcsError::RepositoryDetection { .. } => "VcsRepositoryDetectionError",
            VcsError::UnsupportedOperation { .. } => "VcsUnsupportedOperationError",
        }
    }

    pub fn message(&self) -> String {
        match self {
            VcsError::CheckpointStorage { stage, .. } => format!("Could not {stage} checkpoint objects."),
            VcsError::ProcessSpawn { ctx, .. } => vcs_spawn_message(&ctx.operation, &ctx.command, &ctx.cwd),
            VcsError::ProcessExit { ctx, exit_code, detail, .. } => vcs_exit_message(&ctx.operation, &ctx.command, &ctx.cwd, *exit_code, detail),
            VcsError::ProcessTimeout { ctx, timeout_ms } => format!("VCS process timed out in {}: {} ({}) after {timeout_ms}ms", ctx.operation, ctx.command, ctx.cwd),
            VcsError::StdinWrite { ctx, stdin_bytes } => format!("VCS process failed to write {stdin_bytes} bytes to stdin in {}: {} ({})", ctx.operation, ctx.command, ctx.cwd),
            VcsError::OutputRead { ctx, stream } => format!("VCS process failed to read {stream} in {}: {} ({})", ctx.operation, ctx.command, ctx.cwd),
            VcsError::OutputLimit { ctx, stream, max_bytes, observed_bytes } => {
                format!("VCS process {stream} produced {observed_bytes} bytes in {}: {} ({}), exceeding the {max_bytes} byte limit", ctx.operation, ctx.command, ctx.cwd)
            }
            VcsError::MissingExitCode { ctx } => format!("VCS process completed without an exit code in {}: {} ({})", ctx.operation, ctx.command, ctx.cwd),
            VcsError::RepositoryDetection { operation, cwd, detail } => format!("VCS repository detection failed in {operation}: {cwd} - {detail}"),
            VcsError::UnsupportedOperation { operation, kind, detail } => format!("VCS operation is unsupported for {kind} in {operation}: {detail}"),
        }
    }

    /// `VcsProcessExitError.fromProcessExit`: o detalhe vem do tipo de falha; `retryable` só quando verdadeiro.
    pub fn from_process_exit(ctx: VcsContexto, exit_code: i64, stderr: &str, stderr_truncated: bool, failure_kind: &str, retryable: bool, not_found_detail: Option<&str>) -> VcsError {
        VcsError::ProcessExit {
            ctx,
            exit_code,
            detail: vcs_exit_detail(failure_kind, not_found_detail),
            failure_kind: Some(failure_kind.to_string()),
            retryable: retryable.then_some(true),
            stderr_length: Some(stderr.encode_utf16().count() as u64),
            stderr_truncated: Some(stderr_truncated),
        }
    }
}
