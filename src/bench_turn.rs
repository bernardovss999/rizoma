//! Entrada de benchmark do mesmo motor de sessões usado pelo Início.
use crate::{
    sessions::{self, Access, Event, Provider, Request},
    verify,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
struct Case {
    provider: String,
    exe: PathBuf,
    cwd: PathBuf,
    prompt: String,
    model: String,
    effort: String,
    #[serde(default)]
    legacy: bool,
    #[serde(default)]
    isolated: bool,
    #[serde(default)]
    read_only: bool,
    #[serde(default)]
    verify: Vec<String>,
    #[serde(default)]
    resume: Option<String>,
    #[serde(default)]
    stable_instructions: String,
    #[serde(default)]
    no_verifier_guidance: bool,
    // Fixture controlada: permite testar steer e aprovação sem abrir uma janela nativa.
    #[serde(default)]
    steer: Option<String>,
    #[serde(default)]
    approve: Option<bool>,
}

pub fn run(input: Option<String>, output: Option<String>) -> crate::local::Result<()> {
    let case: Case = serde_json::from_slice(&fs::read(input.ok_or("Informe a entrada JSON.")?)?)?;
    let output = output.ok_or("Informe a saída JSON.")?;
    let report =
        run_case(case).unwrap_or_else(|error| json!({"ok":false,"error":error.to_string()}));
    fs::write(output, serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}

fn run_case(case: Case) -> crate::local::Result<Value> {
    let provider = match case.provider.as_str() {
        "claude" => Provider::ClaudeCode,
        "codex" => Provider::Codex,
        _ => return Err("Provedor de benchmark inválido.".into()),
    };
    let mut req = Request::new(provider, case.exe, case.prompt, case.cwd);
    req.model = Some(case.model);
    req.effort = Some(case.effort);
    req.resume = case.resume;
    req.interactive = !case.legacy;
    req.isolated = case.isolated;
    req.telemetry = true;
    req.stable_instructions = case.stable_instructions;
    req.verifier_guidance = !case.no_verifier_guidance;
    req.access = if case.read_only {
        Access::ReadOnly
    } else if case.approve.is_some() {
        Access::Approve
    } else {
        Access::EditFiles
    };

    if !case.legacy && (!case.read_only || !case.verify.is_empty()) {
        let point = if case.read_only {
            None
        } else {
            let id = format!("bench-{}-{}", std::process::id(), crate::threads::now_ms());
            crate::t3::checkpoint::capture(
                Path::new(&req.cwd),
                &crate::t3::checkpoint::ref_name(&id, 1),
            )?
        };
        req.verification = Some(verify::Checks {
            checkpoint: point,
            command: case.verify,
        });
    }

    let start = Instant::now();
    let session = sessions::spawn(req, || {})?;
    let mut events = Vec::new();
    let mut text = String::new();
    let mut steer = case.steer;
    let mut approvals = 0;
    let mut steps = 0;
    let mut tool_failures = 0;
    let mut errors = 0;
    let mut first_text_ms = None;
    let mut used_model = String::new();
    let mut session_id = String::new();

    let mut fail = "Tempo limite do benchmark.".to_string();
    let mut ok = false;
    while start.elapsed() < Duration::from_secs(240) {
        if let Some(approval) = session.approval() {
            session.decide(&approval.id, case.approve.unwrap_or(false))?;
            approvals += 1;
        }
        // Envia somente depois que o provedor realmente começou a trabalhar.
        if steps > 0
            && session.can_steer()
            && let Some(orientation) = steer.take()
        {
            session.steer(&orientation)?;
        }
        let event = match session.events.recv_timeout(Duration::from_millis(80)) {
            Ok(event) => event,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => {
                fail = "O provedor fechou sem resultado.".into();
                break;
            }
        };
        match event {
            Event::Started { session_id: id } => session_id = id,
            Event::Text(part) => text.push_str(&part),
            Event::FirstText(ms) => first_text_ms = Some(ms),
            Event::Usage { input_tokens, output_tokens, cost_usd, details } => events.push(json!({
                "input_tokens":input_tokens,"output_tokens":output_tokens,"cost_usd":cost_usd,"details":details
            })),
            Event::Tool { .. } => steps += 1,
            Event::ToolFailure => tool_failures += 1,
            Event::Error(_) => errors += 1,
            Event::Context { model, .. } if !model.is_empty() => used_model = model,
            Event::Models(models) => events.push(json!({"models": models})),
            Event::RateLimit { window, pct, resets_at } => events.push(json!({"window":window,"pct":pct,"resets_at":resets_at})),
            Event::Verified(result) => events.push(json!({"verification":result})),
            Event::SteerAccepted(_) => events.push(json!({"steer_accepted":true})),
            Event::SteerRejected(_) => events.push(json!({"steer_accepted":false})),
            Event::Done { ok: success, summary } => {
                ok = success && errors == 0;
                fail = if ok { String::new() } else { summary.clone() };
                if text.trim().is_empty() { text = summary; }
                break;
            }
            _ => {}
        }
    }
    if start.elapsed() >= Duration::from_secs(240) {
        session.cancel();
    }
    Ok(
        json!({"ok":ok,"error":fail,"text":text,"ms":start.elapsed().as_millis(),"first_text_ms":first_text_ms,
        "session_id":session_id,"effective_model":used_model,"steps":steps,"tool_failures":tool_failures,"errors":errors,
        "approvals":approvals,"events":events}),
    )
}
