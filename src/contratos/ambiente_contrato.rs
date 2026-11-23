//! Contrato do ambiente de execução (T3 `packages/contracts/src/environment.ts`): plataforma, tipo de
//! máquina, modo da conversa (local/worktree), submódulos, capacidades, descritor e a identidade do
//! repositório com o agrupamento por origem (bifurcações agrupam com o repositório de origem).
//! A instalação do servidor fica em `ambiente.rs`.

use serde_json::Value;

pub const ORCHESTRATION_PROTOCOL_VERSION: u32 = 2;
pub const ENVIRONMENT_MACHINE_KINDS: [&str; 7] = ["server", "cloud", "linux", "desktop", "laptop", "mac-mini", "mac-studio"];
pub const PLATFORM_OS: [&str; 4] = ["darwin", "linux", "windows", "unknown"];
pub const PLATFORM_ARCH: [&str; 3] = ["arm64", "x64", "other"];
pub const THREAD_ENV_MODES: [&str; 2] = ["local", "worktree"];
pub const WORKTREE_SUBMODULES: [&str; 3] = ["recursive", "top-level", "none"];

/// `isEnvironmentMachineKind`.
pub fn is_environment_machine_kind(v: &str) -> bool {
    ENVIRONMENT_MACHINE_KINDS.contains(&v)
}

fn aparado(v: &Value, k: &str) -> Result<String, String> {
    v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| format!("{k} inválido"))
}

fn aparado_opcional(v: &Value, k: &str) -> Result<Option<String>, String> {
    match v.get(k) {
        None => Ok(None),
        Some(_) => aparado(v, k).map(Some),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    pub os: String,
    pub arch: String,
    /// Compatível adiante: tipo de máquina desconhecido vira `None` em vez de erro.
    pub machine: Option<String>,
}

pub fn decode_platform(v: &Value) -> Result<Platform, String> {
    let lit = |k: &str, l: &[&str]| v.get(k).and_then(Value::as_str).filter(|s| l.contains(s)).map(str::to_string).ok_or_else(|| format!("{k} inválido"));
    Ok(Platform { os: lit("os", &PLATFORM_OS)?, arch: lit("arch", &PLATFORM_ARCH)?, machine: v.get("machine").and_then(Value::as_str).filter(|m| is_environment_machine_kind(m)).map(str::to_string) })
}

/// `ExecutionEnvironmentCapabilities`: `repositoryIdentity` ausente vale `false`; as outras são opcionais.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub repository_identity: bool,
    pub flags: Vec<(String, bool)>,
    pub file_attachments_max_upload_bytes: Option<u64>,
}

impl Capabilities {
    pub fn tem(&self, nome: &str) -> bool {
        self.flags.iter().any(|(k, v)| k == nome && *v)
    }
}

pub fn decode_capabilities(v: &Value) -> Result<Capabilities, String> {
    let o = v.as_object().ok_or("capabilities inválido")?;
    let mut c = Capabilities::default();
    for (k, x) in o {
        match (k.as_str(), x) {
            ("repositoryIdentity", Value::Bool(b)) => c.repository_identity = *b,
            ("repositoryIdentity", _) => return Err("repositoryIdentity inválido".into()),
            ("fileAttachments", f) => {
                let n = f.get("maxUploadBytes").and_then(Value::as_u64).filter(|n| *n >= 1).ok_or("fileAttachments inválido")?;
                c.file_attachments_max_upload_bytes = Some(n);
            }
            (_, Value::Bool(b)) => c.flags.push((k.clone(), *b)),
            _ => {}
        }
    }
    Ok(c)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentDescriptor {
    pub environment_id: String,
    pub label: String,
    pub platform: Platform,
    pub server_version: String,
    pub orchestration_protocol_version: Option<i64>,
    pub database_migration: Option<i64>,
    pub capabilities: Capabilities,
}

pub fn decode_environment_descriptor(v: &Value) -> Result<EnvironmentDescriptor, String> {
    let int = |k: &str| -> Result<Option<i64>, String> {
        match v.get(k) {
            None => Ok(None),
            Some(n) => n.as_i64().map(Some).ok_or_else(|| format!("{k} inválido")),
        }
    };
    Ok(EnvironmentDescriptor {
        environment_id: aparado(v, "environmentId")?,
        label: aparado(v, "label")?,
        platform: decode_platform(v.get("platform").ok_or("platform ausente")?)?,
        server_version: aparado(v, "serverVersion")?,
        orchestration_protocol_version: int("orchestrationProtocolVersion")?,
        database_migration: int("databaseMigration")?,
        capabilities: decode_capabilities(v.get("capabilities").ok_or("capabilities ausente")?)?,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepositoryOrigin {
    pub canonical_key: String,
    pub remote_url: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepositoryIdentity {
    pub canonical_key: String,
    pub remote_name: String,
    pub remote_url: String,
    pub web_url: Option<String>,
    pub root_path: Option<String>,
    pub display_name: Option<String>,
    pub provider: Option<String>,
    pub owner: Option<String>,
    pub name: Option<String>,
    pub origin: Option<RepositoryOrigin>,
}

pub fn decode_repository_identity(v: &Value) -> Result<RepositoryIdentity, String> {
    let loc = v.get("locator").ok_or("locator ausente")?;
    if loc.get("source").and_then(Value::as_str) != Some("git-remote") {
        return Err("locator.source inválido".into());
    }
    let origin = match v.get("origin") {
        None => None,
        Some(o) => Some(RepositoryOrigin { canonical_key: aparado(o, "canonicalKey")?, remote_url: aparado_opcional(o, "remoteUrl")?, display_name: aparado_opcional(o, "displayName")? }),
    };
    Ok(RepositoryIdentity {
        canonical_key: aparado(v, "canonicalKey")?,
        remote_name: aparado(loc, "remoteName")?,
        remote_url: aparado(loc, "remoteUrl")?,
        web_url: aparado_opcional(v, "webUrl")?,
        root_path: aparado_opcional(v, "rootPath")?,
        display_name: aparado_opcional(v, "displayName")?,
        provider: aparado_opcional(v, "provider")?,
        owner: aparado_opcional(v, "owner")?,
        name: aparado_opcional(v, "name")?,
        origin,
    })
}

/// `repositoryGroupingKeyOf`: a chave da origem, senão a do próprio repositório.
pub fn repository_grouping_key_of(i: &RepositoryIdentity) -> &str {
    i.origin.as_ref().map(|o| o.canonical_key.as_str()).unwrap_or(&i.canonical_key)
}

/// `repositoryGroupingDisplayNameOf`: com origem, o nome dela (ou a chave); sem, o nome do repositório.
pub fn repository_grouping_display_name_of(i: &RepositoryIdentity) -> Option<&str> {
    match &i.origin {
        Some(o) => Some(o.display_name.as_deref().unwrap_or(&o.canonical_key)),
        None => i.display_name.as_deref(),
    }
}

/// `ScopedThreadRef` / `ScopedProjectRef`: (ambiente, id).
pub fn decode_scoped_ref(v: &Value, campo_id: &str) -> Result<(String, String), String> {
    Ok((aparado(v, "environmentId")?, aparado(v, campo_id)?))
}
