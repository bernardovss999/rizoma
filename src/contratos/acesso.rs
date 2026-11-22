//! Escopos de autorização do ambiente. Espelha o trecho testado de `auth.ts`.
//!
//! `review:write` ainda decodifica credencial antiga e não entra em concessão nova.
//! Permissão desconhecida some da lista. Servidor antigo empresta o escopo pai;
//! servidor que já anuncia `serverUpdateScope` não empresta.

pub const ENVIRONMENT_SCOPES: &[&str] = &[
    "orchestration:read",
    "orchestration:operate",
    "settings:write",
    "providers:manage",
    "environment:maintain",
    "preview:operate",
    "diagnostics:read",
    "terminal:read",
    "terminal:operate",
    "filesystem:read",
    "filesystem:write",
    "review:write",
    "source-control:write",
    "access:read",
    "access:write",
    "relay:read",
    "relay:write",
    "relay:configure",
];

const LEGACY_SCOPES: &[&str] = &[
    "orchestration:read",
    "orchestration:operate",
    "terminal:operate",
    "review:write",
    "access:read",
    "access:write",
    "relay:read",
    "relay:write",
];

pub const STANDARD_CLIENT_SCOPES: &[&str] = &[
    "orchestration:read",
    "orchestration:operate",
    "settings:write",
    "providers:manage",
    "environment:maintain",
    "preview:operate",
    "diagnostics:read",
    "terminal:read",
    "terminal:operate",
    "source-control:write",
    "filesystem:read",
    "filesystem:write",
    "relay:read",
    "access:read",
    "access:write",
    "relay:write",
];

fn known(scope: &str) -> bool {
    ENVIRONMENT_SCOPES.contains(&scope)
}

fn legacy_parent(scope: &str) -> Option<&'static str> {
    Some(match scope {
        "filesystem:read" | "diagnostics:read" => "orchestration:read",
        "settings:write" | "providers:manage" | "environment:maintain" | "preview:operate"
        | "source-control:write" | "filesystem:write" => "orchestration:operate",
        "terminal:read" => "terminal:operate",
        _ => return None,
    })
}

pub fn decode_environment_scopes(scopes: &[&str]) -> Result<Vec<String>, String> {
    scopes
        .iter()
        .map(|scope| known(scope).then(|| (*scope).to_owned()).ok_or_else(|| format!("escopo desconhecido: {scope}")))
        .collect()
}

pub fn decode_grant_scopes(scopes: &[&str]) -> Result<Vec<String>, String> {
    if scopes.iter().any(|scope| *scope == "review:write" || !known(scope)) {
        return Err("concessão fora da lista atual".into());
    }
    Ok(scopes.iter().map(|scope| (*scope).to_owned()).collect())
}

pub fn auth_scope_required(scope: &str) -> Option<(&'static str, &'static str)> {
    let permission = ENVIRONMENT_SCOPES.iter().copied().find(|item| *item == scope)?;
    let required = if scope == "relay:configure" {
        "relay:write"
    } else {
        legacy_parent(scope).unwrap_or(permission)
    };
    Some((required, permission))
}

pub fn auth_scope_response(scopes: &[&str]) -> (Vec<String>, Vec<String>) {
    let permissions: Vec<String> = scopes
        .iter()
        .copied()
        .filter(|scope| known(scope))
        .map(|scope| scope.to_owned())
        .collect();
    let legacy = permissions
        .iter()
        .filter(|scope| LEGACY_SCOPES.contains(&scope.as_str()))
        .cloned()
        .collect();
    (legacy, permissions)
}

/// `permissions == None` quer dizer que o servidor antigo não mandou o campo.
pub struct SessionGrant<'a> {
    pub authenticated: bool,
    pub scopes: &'a [&'a str],
    pub permissions: Option<&'a [&'a str]>,
    pub server_update_scope: Option<&'a str>,
}

pub fn session_grants_scope(session: &SessionGrant<'_>, scope: &str) -> bool {
    if !session.authenticated {
        return false;
    }
    if let Some(permissions) = session.permissions {
        return permissions.contains(&scope);
    }
    if session.scopes.contains(&scope) {
        return true;
    }
    if session.server_update_scope.is_some() {
        return false;
    }
    legacy_parent(scope).is_some_and(|parent| session.scopes.contains(&parent))
}

/// A mesma frase em toda superfície enquanto a permissão ainda não é conhecida.
/// Espelha `sessionPermissionsUnavailableMessage` de `packages/shared/src/authScopeOptions.ts`.
pub fn session_permissions_unavailable_message(connected: bool, failed: bool, rejected: bool) -> &'static str {
    if !connected {
        return "Connect to this environment to view this session’s permissions.";
    }
    if rejected {
        return "This environment did not accept your session. Reconnect to try again.";
    }
    if failed {
        "Could not verify your permissions. Retrying automatically."
    } else {
        "Checking permissions…"
    }
}

/// Permissão que esta versão não conhece sai. A lista vazia continua presente.
pub fn decode_session_permissions(permissions: &[&str]) -> Vec<String> {
    permissions
        .iter()
        .copied()
        .filter(|scope| known(scope))
        .map(|scope| scope.to_owned())
        .collect()
}
