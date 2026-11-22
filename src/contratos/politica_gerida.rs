//! Mensagens e teto da política administrada.
//! Espelha as funções de `packages/contracts/src/managedPolicy.ts`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeMode {
    ApprovalRequired,
    AutoAcceptEdits,
    Auto,
    FullAccess,
}

impl RuntimeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ApprovalRequired => "approval-required",
            Self::AutoAcceptEdits => "auto-accept-edits",
            Self::Auto => "auto",
            Self::FullAccess => "full-access",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "approval-required" => Self::ApprovalRequired,
            "auto-accept-edits" => Self::AutoAcceptEdits,
            "auto" => Self::Auto,
            "full-access" => Self::FullAccess,
            _ => return None,
        })
    }

    fn rank(self) -> u8 {
        match self {
            Self::ApprovalRequired => 0,
            Self::AutoAcceptEdits => 1,
            Self::Auto => 2,
            Self::FullAccess => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::ApprovalRequired => "Supervised",
            Self::AutoAcceptEdits => "Auto-accept edits",
            Self::Auto => "Auto",
            Self::FullAccess => "Full access",
        }
    }
}

pub const RUNTIME_MODES: [RuntimeMode; 4] = [
    RuntimeMode::ApprovalRequired,
    RuntimeMode::AutoAcceptEdits,
    RuntimeMode::Auto,
    RuntimeMode::FullAccess,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    RemoteClients,
    Connect,
    WebhookTasks,
    BrowserCookieImport,
    PreviewTunnel,
}

impl Capability {
    fn label(self) -> &'static str {
        match self {
            Self::RemoteClients => "connecting from other devices",
            Self::Connect => "T3 Connect",
            Self::WebhookTasks => "webhook tasks",
            Self::BrowserCookieImport => "importing browser cookies",
            Self::PreviewTunnel => "opening this machine's local servers on other devices",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicySummary {
    pub organization: String,
    pub locked_settings: Vec<String>,
    pub max_runtime_mode: Option<RuntimeMode>,
    pub clients: Option<Vec<String>>,
    pub connect: Option<bool>,
    pub webhook_tasks: Option<bool>,
    pub browser_cookie_import: Option<bool>,
    pub preview_tunnel: Option<bool>,
    pub allowed_drivers: Option<Vec<String>>,
    pub updates_off: bool,
}

pub fn is_runtime_mode_above(mode: RuntimeMode, ceiling: Option<RuntimeMode>) -> bool {
    ceiling.is_some_and(|ceiling| mode.rank() > ceiling.rank())
}

pub fn managed_updates_message(organization: &str) -> String {
    format!("{organization} manages T3 Code updates.")
}

pub fn managed_nightly_denied_message(organization: &str) -> String {
    format!("{} Only stable releases can be installed.", managed_updates_message(organization))
}

pub fn is_managed_setting_path(locked_settings: Option<&[String]>, path: &str) -> bool {
    let Some(locked_settings) = locked_settings else { return false };
    locked_settings.iter().any(|locked| locked == path || locked.starts_with(&format!("{path}.")) || path.starts_with(&format!("{locked}.")))
}

pub fn managed_policy_denied_message(organization: &str, capability: &str) -> String {
    format!("{organization}'s policy does not allow {capability}.")
}

pub fn managed_runtime_mode_ceiling_message(organization: &str, ceiling: RuntimeMode) -> String {
    format!("{organization} limits threads to {}.", ceiling.label())
}

pub fn managed_runtime_mode_denial(summary: Option<&PolicySummary>, mode: RuntimeMode) -> Option<String> {
    let summary = summary?;
    let ceiling = summary.max_runtime_mode?;
    is_runtime_mode_above(mode, Some(ceiling)).then(|| managed_runtime_mode_ceiling_message(&summary.organization, ceiling))
}

pub fn clamp_managed_runtime_mode(summary: Option<&PolicySummary>, mode: RuntimeMode, modes: &[RuntimeMode]) -> Option<RuntimeMode> {
    let ceiling = summary.and_then(|summary| summary.max_runtime_mode);
    if !is_runtime_mode_above(mode, ceiling) {
        return Some(mode);
    }
    modes.iter().rev().find(|candidate| !is_runtime_mode_above(**candidate, ceiling)).copied()
}

pub fn managed_capability_denial(summary: Option<&PolicySummary>, capability: Capability) -> Option<String> {
    let summary = summary?;
    let denied = match capability {
        Capability::RemoteClients => summary.clients.as_ref().is_some_and(|clients| !clients.iter().any(|client| client == "remote")),
        Capability::Connect => summary.connect == Some(false),
        Capability::WebhookTasks => summary.webhook_tasks == Some(false),
        Capability::BrowserCookieImport => summary.browser_cookie_import == Some(false),
        Capability::PreviewTunnel => summary.preview_tunnel == Some(false),
    };
    denied.then(|| managed_policy_denied_message(&summary.organization, capability.label()))
}

pub fn allows_preview_tunnel(enable_preview_tunnel: bool, summary: Option<&PolicySummary>) -> bool {
    enable_preview_tunnel && summary.and_then(|summary| summary.preview_tunnel) != Some(false)
}

pub fn is_managed_driver_allowed(summary: Option<&PolicySummary>, driver: &str) -> bool {
    summary
        .and_then(|summary| summary.allowed_drivers.as_ref())
        .is_none_or(|allowed| allowed.iter().any(|candidate| candidate == driver))
}

pub fn managed_updates_denial(summary: Option<&PolicySummary>) -> Option<String> {
    let summary = summary?;
    summary.updates_off.then(|| managed_updates_message(&summary.organization))
}
