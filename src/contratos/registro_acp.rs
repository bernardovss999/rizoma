//! Ícone e desinstalação do ACP Registry. Espelha o trecho testado de `acpRegistry.ts`.

const CDN: &str = "cdn.agentclientprotocol.com";

fn agent_id_ok(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '_' | '-'))
}

pub fn official_acp_registry_icon_url(agent_id: Option<&str>) -> Option<String> {
    let agent_id = agent_id?;
    if !agent_id_ok(agent_id) {
        return None;
    }
    Some(format!("https://{CDN}/registry/v1/latest/{agent_id}.svg"))
}

pub fn resolve_official_acp_registry_icon_url(icon: Option<&str>) -> Option<String> {
    let icon = icon.filter(|value| !value.is_empty())?;
    let rest = icon.strip_prefix("https://")?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..host_end];
    if authority.contains('@') || authority.contains(':') || authority != CDN {
        return None;
    }
    Some(icon.to_owned())
}

pub fn decode_managed_binary_uninstall(agent_id: &str, removed: Option<bool>) -> Result<(String, bool), String> {
    let agent_id = agent_id.trim();
    if agent_id.is_empty() || agent_id.chars().count() > 128 || !agent_id_ok(agent_id) {
        return Err("id de agente inválido".into());
    }
    Ok((agent_id.to_owned(), removed.ok_or("removed ausente")?))
}
