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
    /// Pré-aquecimento como no Início: o Claude abre `prewarm_ms` antes do envio (o tempo de digitar). O relógio do
    /// turno começa no envio.
    #[serde(default)]
    prewarm_ms: u64,
    /// Modo enxuto (sem os MCP do usuário) quando a sessão não é isolada.
    #[serde(default)]
    lean: bool,
    /// Autocorreção do Início: se a verificação reprovar, uma segunda rodada na mesma sessão recebe o motivo.
    #[serde(default)]
    auto_fix: bool,
}

pub fn run(input: Option<String>, output: Option<String>) -> crate::local::Result<()> {
    let case: Case = serde_json::from_slice(&fs::read(input.ok_or("Informe a entrada JSON.")?)?)?;
    let output = output.ok_or("Informe a saída JSON.")?;
    let report =
        run_case(case).unwrap_or_else(|error| json!({"ok":false,"error":error.to_string()}));
    fs::write(output, serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}

#[derive(Default)]
struct Turn {
    ok: bool,
    fail: String,
    text: String,
    events: Vec<Value>,
    steps: u64,
    tool_failures: u64,
    errors: u64,
    approvals: u64,
    first_text_ms: Option<u64>,
    used_model: String,
    session_id: String,
    verification: Option<verify::Result>,
    tokens: [Option<u64>; 4],
    cost: Option<f64>,
}

fn run_turn(req: Request, warm: Option<sessions::Warm>, steer: &mut Option<String>, approve: Option<bool>) -> crate::local::Result<Turn> {
    let start = Instant::now();
    let session = sessions::spawn_warm(req, warm, || {})?;
    let mut t = Turn { fail: "Tempo limite do benchmark.".into(), ..Default::default() };
    while start.elapsed() < Duration::from_secs(240) {
        if let Some(approval) = session.approval() {
            session.decide(&approval.id, approve.unwrap_or(false))?;
            t.approvals += 1;
        }
        // Envia somente depois que o provedor realmente começou a trabalhar.
        if t.steps > 0
            && session.can_steer()
            && let Some(orientation) = steer.take()
        {
            session.steer(&orientation)?;
        }
        let event = match session.events.recv_timeout(Duration::from_millis(80)) {
            Ok(event) => event,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => {
                t.fail = "O provedor fechou sem resultado.".into();
                break;
            }
        };
        match event {
            Event::Started { session_id: id } => t.session_id = id,
            Event::Text(part) => t.text.push_str(&part),
            Event::FirstText(ms) => t.first_text_ms = Some(ms),
            Event::Usage { input_tokens, output_tokens, cost_usd, details } => {
                if let Some(d) = &details {
                    t.tokens = [d.uncached, d.cache_read, d.cache_write, Some(output_tokens)];
                }
                t.cost = cost_usd;
                t.events.push(json!({"input_tokens":input_tokens,"output_tokens":output_tokens,"cost_usd":cost_usd,"details":details}))
            }
            Event::Tool { .. } => t.steps += 1,
            Event::ToolFailure => t.tool_failures += 1,
            Event::Error(_) => t.errors += 1,
            Event::Context { model, .. } if !model.is_empty() => t.used_model = model,
            Event::Models(models) => t.events.push(json!({"models": models})),
            Event::RateLimit { window, pct, resets_at } => t.events.push(json!({"window":window,"pct":pct,"resets_at":resets_at})),
            Event::Verified(result) => {
                t.events.push(json!({"verification":result}));
                t.verification = Some(result);
            }
            Event::SteerAccepted(_) => t.events.push(json!({"steer_accepted":true})),
            Event::SteerRejected(_) => t.events.push(json!({"steer_accepted":false})),
            Event::Done { ok: success, summary } => {
                t.ok = success && t.errors == 0;
                t.fail = if t.ok { String::new() } else { summary.clone() };
                if t.text.trim().is_empty() { t.text = summary; }
                break;
            }
            _ => {}
        }
    }
    if start.elapsed() >= Duration::from_secs(240) {
        session.cancel();
    }
    Ok(t)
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

    let words = verify::word_range(&req.prompt);
    if !case.legacy && (!case.read_only || !case.verify.is_empty() || words.is_some()) {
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
            words,
        });
    }

    req.lean = case.lean;
    let warm = if case.prewarm_ms > 0 {
        let warm = sessions::prewarm(&req)?;
        std::thread::sleep(Duration::from_millis(case.prewarm_ms));
        Some(warm)
    } else {
        None
    };
    let start = Instant::now();
    let mut steer = case.steer;
    let first = run_turn(req.clone(), warm, &mut steer, case.approve)?;
    let mut turns = vec![first];
    let failed_check = turns[0].verification.as_ref().filter(|v| v.failed()).map(|v| v.detail.clone());
    if case.auto_fix && !turns[0].session_id.is_empty() && let Some(detail) = failed_check {
        let mut fix = req.clone();
        fix.prompt = sessions::autofix_prompt(&detail);
        fix.resume = Some(turns[0].session_id.clone());
        fix.images.clear();
        turns.push(run_turn(fix, None, &mut None, case.approve)?);
    }
    let last = turns.last().expect("um turno");
    // Tokens e custo somados das rodadas: a autocorreção não esconde o gasto extra.
    let mut tokens = [Some(0u64); 4];
    let mut cost = Some(0.0);
    for t in &turns {
        for (sum, v) in tokens.iter_mut().zip(t.tokens) {
            *sum = match (*sum, v) { (Some(a), Some(b)) => Some(a + b), _ => None };
        }
        cost = match (cost, t.cost) { (Some(a), Some(b)) => Some(a + b), _ => None };
    }
    let events: Vec<Value> = turns.iter().flat_map(|t| t.events.clone()).collect();
    Ok(
        json!({"ok":last.ok,"error":last.fail,"text":last.text,"ms":start.elapsed().as_millis(),"first_text_ms":turns[0].first_text_ms,
        "session_id":last.session_id,"effective_model":last.used_model,"steps":turns.iter().map(|t| t.steps).sum::<u64>(),
        "tool_failures":turns.iter().map(|t| t.tool_failures).sum::<u64>(),"errors":last.errors,
        "approvals":turns.iter().map(|t| t.approvals).sum::<u64>(),"events":events,"rounds":turns.len(),
        "tokens_total":{"uncached":tokens[0],"cache_read":tokens[1],"cache_write":tokens[2],"output":tokens[3]},"cost_total":cost}),
    )
}
