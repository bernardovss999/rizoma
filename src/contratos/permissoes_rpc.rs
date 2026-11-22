//! Escopo que o cliente exige antes de mandar um RPC.
//! Espelha `packages/contracts/src/clientRpcPermissions.ts`.
//! O servidor continua autorizando. Preparar PR em worktree e abrir PR empilhado pedem um segundo escopo.

use serde_json::Value;

const GUARDED: &[(&str, &str)] = &[
    ("provider.auth.removeMethod", "providers:manage"),
    ("preview.close", "preview:operate"),
    ("preview.stopLocalServer", "terminal:operate"),
    ("server.runStorageCleanup", "settings:write"),
    ("server.reclaimDatabaseSpace", "environment:maintain"),
    ("server.checkOtlpEndpoint", "settings:write"),
    ("server.checkSecretSource", "settings:write"),
    ("server.listTextGeneratorModels", "settings:write"),
    ("server.refreshProviders", "orchestration:read"),
    ("pullRequests.runAction", "source-control:write"),
    ("pullRequests.update", "source-control:write"),
    ("pullRequests.comment", "source-control:write"),
    ("pullRequests.updateComment", "source-control:write"),
    ("pullRequests.submitReview", "source-control:write"),
    ("pullRequests.replyToThread", "source-control:write"),
    ("pullRequests.setThreadResolution", "source-control:write"),
    ("pullRequests.setReaction", "source-control:write"),
    ("pullRequests.setFilesViewed", "source-control:write"),
    ("pullRequests.requestReviewers", "source-control:write"),
    ("pullRequests.setLabels", "source-control:write"),
    ("issues.create", "source-control:write"),
    ("issues.comment", "source-control:write"),
    ("issues.update", "source-control:write"),
    ("issues.setState", "source-control:write"),
    ("issues.react", "source-control:write"),
    ("issueTrackers.connect", "settings:write"),
    ("issueTrackers.bindProject", "settings:write"),
    ("pullRequests.generateReviewGuide", "orchestration:operate"),
    ("projects.createFromThread", "orchestration:operate"),
    ("sourceControl.cloneRepository", "source-control:write"),
    ("sourceControl.publishRepository", "source-control:write"),
    ("sourceControl.star", "source-control:write"),
    ("sourceControl.signInStart", "settings:write"),
    ("sourceControl.signInWait", "settings:write"),
    ("sourceControl.signInCancel", "settings:write"),
    ("projectClone.start", "source-control:write"),
    ("projectClone.cancel", "source-control:write"),
    ("projectClone.retry", "source-control:write"),
    ("vcs.pull", "source-control:write"),
    ("git.runStackedAction", "source-control:write"),
    ("git.preparePullRequestThread", "source-control:write"),
    ("vcs.createWorktree", "source-control:write"),
    ("vcs.removeWorktree", "source-control:write"),
    ("vcs.createRef", "source-control:write"),
    ("vcs.switchRef", "source-control:write"),
    ("vcs.init", "source-control:write"),
    ("server.prepareTriage", "orchestration:operate"),
    ("scheduledTasks.upsert", "orchestration:operate"),
    ("scheduledTasks.setEnabled", "orchestration:operate"),
    ("scheduledTasks.delete", "orchestration:operate"),
    ("scheduledTasks.runNow", "orchestration:operate"),
    ("scheduledTasks.rotateWebhookToken", "orchestration:operate"),
    ("orchestration.stopWorkflow", "orchestration:operate"),
    ("orchestration.forceStopThread", "orchestration:operate"),
    ("guestShare.create", "access:write"),
    ("peerLinks.link", "access:write"),
    ("peerLinks.unlink", "access:write"),
    ("peerLinks.answerRequest", "access:write"),
];

fn trimmed(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty())
}

fn decode_prepare(input: &Value) -> Result<(String, Option<String>), String> {
    let mode = trimmed(input.get("mode")).ok_or("mode")?;
    if mode != "local" && mode != "worktree" {
        return Err("mode".into());
    }
    if trimmed(input.get("cwd")).is_none() || trimmed(input.get("reference")).is_none() {
        return Err("prepare".into());
    }
    let thread = match input.get("threadId") {
        None => None,
        Some(value) => Some(trimmed(Some(value)).ok_or("threadId")?.to_owned()),
    };
    Ok((mode.to_owned(), thread))
}

fn decode_stacked(input: &Value) -> Result<(String, Option<String>), String> {
    let action = trimmed(input.get("action")).ok_or("action")?;
    if !matches!(action, "commit" | "push" | "create_pr" | "commit_push" | "commit_push_pr") {
        return Err("action".into());
    }
    if trimmed(input.get("actionId")).is_none() || trimmed(input.get("cwd")).is_none() {
        return Err("stacked".into());
    }
    if let Some(message) = input.get("commitMessage") {
        let text = trimmed(Some(message)).ok_or("commitMessage")?;
        if text.encode_utf16().count() > 10_000 {
            return Err("commitMessage".into());
        }
    }
    let thread = match input.get("threadId") {
        None => None,
        Some(value) => Some(trimmed(Some(value)).ok_or("threadId")?.to_owned()),
    };
    Ok((action.to_owned(), thread))
}

/// `input == None` é o payload ausente. Payload presente e inválido falha, como o decode do T3.
pub fn client_rpc_required_scopes(method: &str, input: Option<&Value>) -> Result<Vec<&'static str>, String> {
    if method == "git.preparePullRequestThread" {
        if let Some(input) = input {
            let (mode, thread) = decode_prepare(input)?;
            if mode == "worktree" && thread.is_some() {
                return Ok(vec!["source-control:write", "orchestration:operate"]);
            }
        }
    }
    if method == "git.runStackedAction" {
        if let Some(input) = input {
            let (action, thread) = decode_stacked(input)?;
            if thread.is_some() && (action == "create_pr" || action == "commit_push_pr") {
                return Ok(vec!["source-control:write", "orchestration:read"]);
            }
        }
    }
    Ok(GUARDED.iter().find(|(name, _)| *name == method).map(|(_, scope)| vec![*scope]).unwrap_or_default())
}
