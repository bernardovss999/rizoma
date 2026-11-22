//! Verificações determinísticas de turno, sem chamadas de modelo.
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Checks {
    pub checkpoint: Option<String>,
    pub command: Vec<String>,
    /// Faixa de palavras pedida pela pessoa (`word_range`), conferida na resposta sem chamar modelo.
    pub words: Option<(usize, usize)>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Result {
    pub diff_ok: Option<bool>,
    pub tests_ok: Option<bool>,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words_ok: Option<bool>,
}

/// Palavras como a régua dos testes de aceitação: sequências de letras, números, `_`, `%` e `-`.
/// Um trecho só de `-` ou `%` (marcador de lista, travessão) não conta, como no `\b[\w%-]+\b` dos testes.
pub fn count_words(text: &str) -> usize {
    let mut count = 0;
    let mut run_has_alnum = false;
    let mut inside = false;
    for c in text.chars() {
        let word = c.is_alphanumeric() || c == '_' || c == '%' || c == '-';
        if word {
            run_has_alnum |= c.is_alphanumeric() || c == '_';
        } else if inside {
            count += run_has_alnum as usize;
            run_has_alnum = false;
        }
        inside = word;
    }
    count + (inside && run_has_alnum) as usize
}

fn number(token: &str) -> Option<usize> {
    let digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
    let clean = token.trim_matches(|c: char| !c.is_ascii_digit());
    (!digits.is_empty() && clean.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')).then(|| digits.parse().ok()).flatten()
}

/// A faixa de palavras que o pedido exige: "450 a 750 palavras", "entre 300 e 500 palavras", "no máximo 200
/// palavras", "pelo menos 800 palavras", "between 300 and 500 words", "up to 200 words". `None` sem faixa clara.
pub fn word_range(request: &str) -> Option<(usize, usize)> {
    let lower = request.to_lowercase();
    let tokens: Vec<String> = lower
        .split_whitespace()
        .flat_map(|t| t.split(['–', '—']).map(str::to_owned).collect::<Vec<_>>())
        .flat_map(|t| {
            // "450-750" vira dois números.
            if t.chars().filter(|c| *c == '-').count() == 1 && t.split('-').all(|p| number(p).is_some()) {
                t.split('-').map(str::to_owned).collect::<Vec<_>>()
            } else {
                vec![t]
            }
        })
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()).to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    for (i, token) in tokens.iter().enumerate() {
        if !(token.starts_with("palavra") || token.starts_with("word")) {
            continue;
        }
        let window = &tokens[i.saturating_sub(5)..i];
        let numbers: Vec<usize> = window.iter().filter_map(|t| number(t)).collect();
        let has = |words: &[&str]| window.iter().any(|t| words.contains(&t.as_str()));
        match numbers.as_slice() {
            [.., a, b] if a < b && *b <= 100_000 => return Some((*a, *b)),
            [.., n] if *n > 0 && *n <= 100_000 => {
                // "pelo menos" é mínimo: o mínimo vem antes do "menos (de)" do máximo.
                if has(&["mínimo", "minimo", "pelo", "least", "mais", "over"]) {
                    return Some((*n, usize::MAX));
                }
                if has(&["máximo", "maximo", "até", "ate", "max", "most", "up", "menos", "under", "exceder", "passar"]) {
                    return Some((1, *n));
                }
            }
            _ => {}
        }
    }
    None
}

fn target(range: (usize, usize)) -> usize {
    match range {
        (1, max) => max * 85 / 100,
        (min, usize::MAX) => min * 115 / 100,
        (min, max) => (min + max) / 2,
    }
}

/// O aviso que vai no fim do pedido quando há faixa de palavras.
pub fn length_hint(range: (usize, usize)) -> String {
    let faixa = match range {
        (1, max) => format!("no máximo {max}"),
        (min, usize::MAX) => format!("pelo menos {min}"),
        (min, max) => format!("de {min} a {max}"),
    };
    format!("(O Rizoma conta as palavras da resposta automaticamente: precisa ter {faixa}. Mire cerca de {} palavras; contam todas as palavras, inclusive títulos e listas.)", target(range))
}

fn check_words(range: (usize, usize), answer: &str) -> std::result::Result<(), String> {
    let n = count_words(answer);
    if n >= range.0 && n <= range.1 {
        return Ok(());
    }
    let pedido = match range {
        (1, max) => format!("no máximo {max}"),
        (min, usize::MAX) => format!("pelo menos {min}"),
        (min, max) => format!("de {min} a {max}"),
    };
    let alvo = target(range);
    Err(format!("A resposta tem {n} palavras; o pedido pede {pedido}. Reescreva a resposta inteira com cerca de {alvo} palavras, mantendo o conteúdo e a estrutura."))
}

impl Result {
    pub fn failed(&self) -> bool {
        self.diff_ok == Some(false) || self.tests_ok == Some(false) || self.words_ok == Some(false)
    }

    pub fn label(&self) -> &'static str {
        if self.words_ok == Some(false) && self.diff_ok != Some(false) && self.tests_ok != Some(false) {
            "Tamanho fora do pedido"
        } else if self.failed() {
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
    let words = checks.words.zip(answer).map(|(range, text)| check_words(range, text));
    let result = Result {
        diff_ok: test_diff.as_ref().map(std::result::Result::is_ok),
        tests_ok: tests.as_ref().map(std::result::Result::is_ok),
        words_ok: words.as_ref().map(std::result::Result::is_ok),
        detail: test_diff
            .and_then(std::result::Result::err)
            .into_iter()
            .chain(tests.and_then(std::result::Result::err))
            .chain(words.and_then(std::result::Result::err))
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

#[cfg(test)]
mod palavras {
    use super::*;

    #[test]
    fn faixas_em_portugues_e_ingles() {
        assert_eq!(word_range("entre 300 e 500 palavras, por favor"), Some((300, 500)));
        assert_eq!(word_range("texto de 450–750 palavras"), Some((450, 750)));
        assert_eq!(word_range("no máximo 200 palavras"), Some((1, 200)));
        assert_eq!(word_range("até 150 palavras."), Some((1, 150)));
        assert_eq!(word_range("pelo menos 800 palavras"), Some((800, usize::MAX)));
        assert_eq!(word_range("between 300 and 500 words"), Some((300, 500)));
        assert_eq!(word_range("up to 200 words"), Some((1, 200)));
        assert_eq!(word_range("1.000 a 1.500 palavras"), Some((1000, 1500)));
        assert_eq!(word_range("escreva umas palavras sobre 2026"), None, "sem faixa clara");
        assert_eq!(word_range("use 1.240 e 18% no texto"), None);
        assert_eq!(word_range("resuma em 300 palavras"), None, "número exato sem limite não vira faixa");
    }

    #[test]
    fn contagem_igual_a_regua_dos_testes() {
        // Diagnóstico, 18%, dos, pedidos, 42, s, custo-benefício (o "-" da lista e o travessão não contam).
        assert_eq!(count_words("## Diagnóstico\n\n- 18% dos pedidos, 42 s — custo-benefício."), 7);
        assert_eq!(count_words("menos de 50 palavras"), 4);
        assert_eq!(count_words(""), 0);
    }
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
