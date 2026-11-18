//! Verificações determinísticas de turno, sem chamadas de modelo.
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default)]
pub struct Checks {
    pub checkpoint: Option<String>,
    pub command: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Result {
    pub diff_ok: Option<bool>,
    pub tests_ok: Option<bool>,
    pub detail: String,
}

impl Result {
    pub fn failed(&self) -> bool {
        self.diff_ok == Some(false) || self.tests_ok == Some(false)
    }

    pub fn label(&self) -> &'static str {
        if self.failed() {
            "Verificação falhou"
        } else if self.tests_ok == Some(true) {
            "Testes passaram"
        } else if self.diff_ok == Some(true) {
            "Git conferido"
        } else {
            "Sem verificação configurada"
        }
    }
}

pub fn run(
    checks: &Checks,
    cwd: &Path,
    answer: Option<&str>,
    cancelled: impl Fn() -> bool,
) -> (Result, Option<String>) {
    let complete = answer.is_some();
    let (diff, test_diff) = match checks
        .checkpoint
        .as_deref()
        .map(|commit| crate::t3::checkpoint::inspect_since(cwd, commit, complete))
    {
        Some(Ok((diff, status))) => (Some(diff), status),
        Some(Err(error)) => (None, Some(Err(error))),
        None => (None, None),
    };
    let tests = checks
        .command
        .split_first()
        .filter(|_| complete)
        .map(|(program, args)| {
            let mut command = Command::new(program);
            command.args(args).current_dir(cwd);
            run_process(
                &mut command,
                answer.unwrap_or_default(),
                Duration::from_secs(300),
                cancelled,
            )
        });
    let result = Result {
        diff_ok: test_diff.as_ref().map(std::result::Result::is_ok),
        tests_ok: tests.as_ref().map(std::result::Result::is_ok),
        detail: test_diff
            .and_then(std::result::Result::err)
            .into_iter()
            .chain(tests.and_then(std::result::Result::err))
            .collect::<Vec<_>>()
            .join("\n")
            .chars()
            .take(4000)
            .collect(),
    };
    (result, diff)
}

fn run_process(
    command: &mut Command,
    answer: &str,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
) -> std::result::Result<(), String> {
    if cancelled() {
        return Err("Verificação cancelada.".into());
    }
    let mut child = crate::local::hidden(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .spawn()
    .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let answer = answer.as_bytes().to_vec();
        thread::spawn(move || {
            let _ = stdin.write_all(&answer);
        });
    }
    let out = child
        .stdout
        .take()
        .map(|out| thread::spawn(move || tail(out)));
    let err = child
        .stderr
        .take()
        .map(|err| thread::spawn(move || tail(err)));
    let start = Instant::now();
    let status = loop {
        if cancelled() || start.elapsed() >= timeout {
            crate::sessions::kill_tree(child.id());
            let _ = child.wait();
            return Err(if cancelled() {
                "Verificação cancelada."
            } else {
                "A verificação excedeu cinco minutos."
            }
            .into());
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        thread::sleep(Duration::from_millis(40));
    };
    if status.success() {
        return Ok(());
    }
    let streams = [out, err];
    let until = Instant::now() + Duration::from_millis(100);
    while streams.iter().flatten().any(|h| !h.is_finished()) && Instant::now() < until {
        thread::sleep(Duration::from_millis(5));
    }
    let tail = streams
        .into_iter()
        .flatten()
        .filter(|handle| handle.is_finished())
        .filter_map(|handle| handle.join().ok())
        .collect::<Vec<_>>()
        .join("\n");
    Err(format!("Comando encerrou com {status}.\n{tail}"))
}

fn tail(stream: impl Read) -> String {
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    while let Ok(chunk) = reader.fill_buf() {
        if chunk.is_empty() {
            break;
        }
        bytes.extend_from_slice(chunk);
        if bytes.len() > 3000 {
            bytes.drain(..bytes.len() - 3000);
        }
        let read = chunk.len();
        reader.consume(read);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn parse_command(input: &str) -> std::result::Result<Vec<String>, String> {
    if input.trim().is_empty() {
        return Ok(Vec::new());
    }
    let args: Vec<String> = serde_json::from_str(input)
        .map_err(|_| "Use um array JSON, por exemplo [\"cargo\", \"test\", \"--locked\"].")?;
    if args.first().is_none_or(|program| program.trim().is_empty())
        || args.iter().any(|arg| arg.contains('\0'))
    {
        return Err("Informe um executável válido e seus argumentos.".into());
    }
    Ok(args)
}
