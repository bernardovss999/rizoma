//! Saída mostrada de um comando.
//! Espelha `packages/shared/src/commandOutput.ts`.
//! Só o Claude anterior a 2026-10-08 abre o envelope cru de Bash. O resto fica literal.

const CUTOFF: &str = "2026-10-08T00:00:00Z";

pub fn command_item_output(driver: &str, started_at: Option<&str>, output: Option<&str>) -> Option<String> {
    let output = output?;
    if driver != "claudeAgent" {
        return Some(output.to_owned());
    }
    let Some(started) = started_at else { return Some(output.to_owned()) };
    if !before_cutoff(started) || !output.trim_start().starts_with("{\"stdout\"") {
        return Some(output.to_owned());
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(output.trim()) else {
        return Some(output.to_owned());
    };
    let Some(stdout) = value.get("stdout").and_then(|item| item.as_str()) else {
        return Some(output.to_owned());
    };
    let Some(stderr) = value.get("stderr").and_then(|item| item.as_str()) else {
        return Some(output.to_owned());
    };
    if !value.get("interrupted").is_some_and(|item| item.is_boolean()) {
        return Some(output.to_owned());
    }
    let out = if stdout.trim().is_empty() { "" } else { stdout };
    let err = if stderr.trim().is_empty() { "" } else { stderr };
    if !out.is_empty() && !err.is_empty() && !out.ends_with('\n') {
        Some(format!("{out}\n{err}"))
    } else {
        Some(format!("{out}{err}"))
    }
}

fn before_cutoff(value: &str) -> bool {
    let stamp = value.trim().trim_end_matches('Z');
    let cutoff = CUTOFF.trim_end_matches('Z');
    stamp.len() >= 19 && cutoff.len() >= 19 && stamp[..19] < cutoff[..19]
}
