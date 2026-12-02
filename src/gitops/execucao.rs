//! Execução de `git` e `gh` com prazo: ambiente do Rizoma, leitura da saída sem travar, stdin em thread própria.

use super::*;

/// v0.2.3: o `git diff` da pasta regrava o índice mesmo com `GIT_OPTIONAL_LOCKS=0`; as leituras do app passam isto
/// antes do `diff` para não disputar o `index.lock` com o commit.
pub(crate) const DIFF_SEM_REGRAVAR: [&str; 2] = ["-c", "diff.autoRefreshIndex=false"];

/// T3 #41200 (`serverGitConfigEnv`): os `git` do próprio Rizoma não disparam a manutenção automática
/// (`gc --auto` que falha repete a cada busca e deixa um `tmp_pack_*` inteiro para trás) e não abrem
/// repositório bare implícito. Vai por `GIT_CONFIG_COUNT`/`KEY`/`VALUE`, somando ao que já veio do ambiente.
pub const CONFIG_GIT_DO_RIZOMA: [(&str, &str); 3] = [("safe.bareRepository", "explicit"), ("maintenance.auto", "false"), ("gc.auto", "0")];

pub fn config_git_do_rizoma(herdado: &[(String, String)]) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = herdado.to_vec();
    let mut somado: Vec<(String, String)> = Vec::new();
    for (chave, valor) in CONFIG_GIT_DO_RIZOMA {
        let novo = git_config_env(&env, chave, valor);
        for (k, v) in novo {
            env.retain(|(nome, _)| !nome.eq_ignore_ascii_case(&k));
            env.push((k.clone(), v.clone()));
            somado.retain(|(nome, _)| !nome.eq_ignore_ascii_case(&k));
            somado.push((k, v));
        }
    }
    somado
}

/// `gitConfigEnv` (Windows: o nome da variável não diferencia maiúsculas). Contagem herdada ilegível: não mexe.
pub(super) fn git_config_env(env: &[(String, String)], chave: &str, valor: &str) -> Vec<(String, String)> {
    let nomes: Vec<&String> = env.iter().map(|(n, _)| n).filter(|n| n.eq_ignore_ascii_case("GIT_CONFIG_COUNT")).collect();
    let nome = nomes.last().map(|n| n.to_string()).unwrap_or_else(|| "GIT_CONFIG_COUNT".into());
    let herdado = env.iter().rev().find(|(n, _)| *n == nome).map(|(_, v)| v.as_str());
    let contagem = match herdado {
        None | Some("") => 0,
        Some(v) => match v.trim_start().trim_start_matches('+').parse::<u32>() {
            Ok(n) if v.trim_start().trim_start_matches('+').bytes().all(|b| b.is_ascii_digit()) => n,
            _ => return Vec::new(),
        },
    };
    let mut fora: Vec<(String, String)> = nomes.iter().map(|n| (n.to_string(), (contagem + 1).to_string())).collect();
    if !fora.iter().any(|(n, _)| *n == nome) {
        fora.push((nome, (contagem + 1).to_string()));
    }
    fora.push((format!("GIT_CONFIG_KEY_{contagem}"), chave.to_string()));
    fora.push((format!("GIT_CONFIG_VALUE_{contagem}"), valor.to_string()));
    fora
}

/// Prazo de um `git` ou `gh` comum. Um push por SSH com passphrase, um credential helper com janela ou um `gh` sem
/// rede não podem prender quem chamou (nem a janela do app) para sempre.
pub(crate) const PRAZO_PADRAO: Duration = Duration::from_secs(120);

pub(super) fn descrever_prazo(prazo: Duration) -> String {
    if prazo.as_secs() >= 1 { format!("{} s", prazo.as_secs()) } else { format!("{} ms", prazo.as_millis()) }
}

/// A única porta de entrada dos comandos externos do núcleo (git, gh, curl): spawn, leitura de stdout e stderr em
/// threads, prazo e `kill_tree` ao estourar. O `git` roda sempre com `core.quotepath=false` (nomes com acento sem
/// escape) e sem prompt de credencial. Devolve `(código de saída, stdout, stderr)` sem cortar nem interpretar nada.
pub(crate) fn executar_bruto(program: &str, cwd: &Path, args: &[&str], stdin: Option<&str>, prazo: Duration) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new(program);
    if program == "git" {
        cmd.args(["-c", "core.quotepath=false"]);
    }
    cmd.current_dir(cwd).args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    rodar_com_prazo(cmd, program, stdin, prazo)
}

/// A segunda metade de `executar_bruto`, para quem monta o comando com ambiente próprio (o ponto de restauração).
pub(crate) fn rodar_com_prazo(mut cmd: Command, program: &str, stdin: Option<&str>, prazo: Duration) -> Result<(i32, String, String), String> {
    // Sem prompt no terminal (ninguém o veria). A janela de login do gerenciador de credenciais continua valendo,
    // dentro do prazo.
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    let mut child = hidden(&mut cmd).spawn().map_err(|e| format!("{program} indisponível: {e}"))?;
    // O texto entra por outra thread: um corpo grande não pode travar enquanto o programa ainda escreve a saída.
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let text = text.to_owned();
        std::thread::spawn(move || {
            let _ = pipe.write_all(text.as_bytes());
        });
    }
    let ler = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let leitor_out = ler(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let leitor_err = ler(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let limite = Instant::now() + prazo;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() >= limite => {
                crate::sessions::kill_tree(child.id());
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(erro) => return Err(erro.to_string()),
        }
    };
    let esperar = |leitor: std::thread::JoinHandle<Vec<u8>>| {
        let fim = Instant::now() + Duration::from_secs(2);
        while !leitor.is_finished() && Instant::now() < fim {
            std::thread::sleep(Duration::from_millis(10));
        }
        if leitor.is_finished() { leitor.join().unwrap_or_default() } else { Vec::new() }
    };
    let (out, err) = (esperar(leitor_out), esperar(leitor_err));
    let Some(status) = status else {
        return Err(format!("{program} demorou demais (prazo de {}) e foi encerrado.", descrever_prazo(prazo)));
    };
    Ok((status.code().unwrap_or(-1), String::from_utf8_lossy(&out).into_owned(), String::from_utf8_lossy(&err).into_owned()))
}

/// `executar_bruto` no formato de texto do app: o stdout sem o espaço ASCII do fim em caso de sucesso, a mensagem de
/// erro (stderr, ou o stdout se vazio) em caso de falha.
pub(crate) fn executar(program: &str, cwd: &Path, args: &[&str], stdin: Option<&str>, prazo: Duration) -> Result<String, String> {
    let (codigo, out, err) = executar_bruto(program, cwd, args, stdin, prazo)?;
    // T3 #41274: só o espaço ASCII sai; um ramo pode terminar em espaço Unicode.
    let out = out.trim_end_matches(|c: char| c.is_ascii_whitespace()).to_string();
    if codigo == 0 {
        Ok(out)
    } else {
        let err = err.trim().to_string();
        Err(if err.is_empty() { out } else { err })
    }
}

/// Clonar, enviar, buscar e commitar (com os hooks do projeto, que podem rodar testes) levam mais que um comando comum.
pub(crate) const PRAZO_LONGO: Duration = Duration::from_secs(15 * 60);

pub(super) fn prazo_de(program: &str, args: &[&str]) -> Duration {
    if program == "git" && args.iter().any(|a| matches!(*a, "clone" | "push" | "fetch" | "pull" | "commit")) {
        PRAZO_LONGO
    } else {
        PRAZO_PADRAO
    }
}

pub(crate) fn run_program(program: &str, cwd: &Path, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    executar(program, cwd, args, stdin, prazo_de(program, args))
}

pub(crate) fn git_output(cwd: &Path, args: &[&str]) -> Result<String, String> {
    run_program("git", cwd, args, None)
}
