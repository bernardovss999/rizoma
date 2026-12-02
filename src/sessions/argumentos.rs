//! Argumentos, ambiente e plano de execução de cada provedor: como um [`Request`] vira a linha de comando do CLI.

use super::*;

pub(super) fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

/// Argumentos do CLI. O pedido não está aqui: vai por stdin. A pasta de trabalho é a do processo (`current_dir`),
/// exceto no Hermes, que também recebe `--in`.
pub fn build_args(req: &Request) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    let live = live_provider(req);
    if live == Some(Provider::Codex) {
        return os(&["app-server", "--stdio"]);
    }
    let effort = req.effort_flag();
    let access = req.effective_access();
    let mut add = |items: &[&str]| args.extend(os(items));
    match req.provider {
        Provider::ClaudeCode => {
            add(&["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]);
            if live.is_some() {
                add(&["--input-format", "stream-json", "--replay-user-messages"]);
            }
            if let Some(prefix) = req.stable_prefix() {
                add(&[&format!("--append-system-prompt={prefix}")]);
            }
            match (req.plan, access) {
                (true, _) => add(&["--permission-mode", "plan"]),
                (false, Access::ReadOnly) => add(&["--permission-mode", "dontAsk", "--allowedTools", "Read,Glob,Grep"]),
                (false, Access::EditFiles) => add(&["--permission-mode", "acceptEdits"]),
                (false, Access::Approve) => add(&["--permission-mode", "default", "--permission-prompt-tool", "stdio", "--permission-prompts", "host"]),
                (false, Access::Full) => add(&["--permission-mode", "bypassPermissions"]),
            }
            if let Some(model) = &req.model {
                add(&["--model", model]);
            }
            if let Some(effort) = effort {
                add(&["--effort", effort]);
            }
            if req.fast_mode {
                add(&["--settings", crate::contratos::modo_rapido::CLAUDE_ARGUMENTO]);
            }
            if let Some(id) = &req.resume {
                add(&["--resume", id]);
            }
            if req.isolated {
                add(&["--setting-sources", "project,local", "--strict-mcp-config"]);
            } else if req.lean {
                add(&["--strict-mcp-config"]);
            }
            if req.prompt_suggestions && live.is_some() {
                add(&["--prompt-suggestions", "true"]); // ENCAIXE paridade-b (T3 #28047)
            }
        }
        Provider::Codex => {
            let sandbox = match access {
                Access::ReadOnly => "read-only",
                Access::EditFiles | Access::Approve => "workspace-write",
                Access::Full => "danger-full-access",
            };
            add(&["exec"]);
            if req.resume.is_some() {
                // `exec resume` não aceita --sandbox nem -C: o sandbox vai por -c e a pasta é a do processo.
                add(&["resume", "--json", "--skip-git-repo-check", "-c", &format!("sandbox_mode=\"{sandbox}\"")]);
            } else {
                add(&["--json", "--sandbox", sandbox, "--skip-git-repo-check"]);
            }
            if let Some(model) = &req.model {
                add(&["--model", model]);
            }
            if let Some(effort) = effort {
                add(&["-c", &format!("model_reasoning_effort=\"{effort}\"")]);
            }
            if req.isolated {
                add(&["--ignore-user-config", "--ignore-rules"]);
            }
            for image in &req.images {
                // `--image=…` numa palavra só: `-i` aceita vários valores e engoliria o `-` do stdin.
                add(&[&format!("--image={}", image.display())]);
            }
            if let Some(id) = &req.resume {
                add(&[id]);
            }
            add(&["-"]); // "-" = ler o pedido do stdin
        }
        Provider::OpenCode => {
            add(&["run", "--format", "json"]);
            // o agente `plan` do OpenCode é ao mesmo tempo o modo Planejar e o somente leitura
            match access {
                Access::ReadOnly => add(&["--agent", "plan"]),
                // O OpenCode não tem flag mais larga que --auto.
                Access::EditFiles | Access::Approve | Access::Full => add(&["--auto"]),
            }
            if let Some(model) = &req.model {
                add(&["--model", model]);
            }
            if let Some(id) = &req.resume {
                add(&["--session", id]);
            }
            if req.isolated {
                add(&["--standalone"]);
            }
        }
        Provider::Grok => {
            // O pedido vai em `-p`: o headless do Grok não lê o stdin como o Codex. O formato é uma linha JSON
            // por evento (`streaming-json`), no mesmo papel do `--json` do Codex e do `--format json` do OpenCode.
            args.extend(os(&["-p"]));
            args.push(OsString::from(req.effective_prompt()));
            // Sem a checagem de atualização: ela segura o turno e, nesta máquina, pode abrir o PowerShell.
            args.extend(os(&["--no-auto-update", "--output-format", "streaming-json", "--cwd"]));
            args.push(req.cwd.clone().into_os_string());
            let model = req.model.as_deref().map(str::trim).filter(|m| !m.is_empty()).unwrap_or("grok-4.7");
            args.extend(os(&["-m", model]));
            if let Some(effort) = effort {
                args.extend(os(&["--effort", effort]));
            }
            let mode = match (req.plan, access) {
                (true, _) => "plan",
                (false, Access::ReadOnly) => "dontAsk",
                (false, Access::EditFiles) => "acceptEdits",
                (false, Access::Approve) => "default",
                (false, Access::Full) => "bypassPermissions",
            };
            args.extend(os(&["--permission-mode", mode]));
            // Sem teto o CLI segue em outro turno depois da resposta e não manda `end` (visto em 19/11 com "ok").
            args.extend(os(&["--max-turns", "24"]));
            if let Some(id) = &req.resume {
                args.extend(os(&["--resume", id]));
            }
        }
        Provider::Hermes => {
            add(&["chat", "--query-file", "-", "--format", "stream-json"]);
            args.push("--in".into());
            args.push(req.cwd.clone().into_os_string());
            let toolsets = match access {
                Access::ReadOnly => "web,vision,skills,todo,clarify,session_search",
                Access::EditFiles | Access::Approve => "file,web,vision,skills,todo,clarify,session_search",
                Access::Full => "file,web,vision,skills,todo,clarify,session_search,terminal,code_execution",
            };
            args.extend(os(&["-t", toolsets]));
            if let Some(provider) = &req.model_provider {
                args.extend(os(&["--provider", provider]));
            }
            if let Some(model) = &req.model {
                args.extend(os(&["-m", model]));
            }
            if let Some(effort) = effort {
                args.extend(os(&["--reasoning", effort]));
            }
            if let Some(id) = &req.resume {
                args.extend(os(&["--resume", id]));
            }
            if req.isolated {
                args.extend(os(&["--safe-mode"]));
            }
        }
    }
    args
}

pub(super) fn build_env(req: &Request) -> Vec<(String, String)> {
    let mut env = vec![("NO_COLOR".to_string(), "1".to_string())];
    if req.provider == Provider::Hermes {
        // O Hermes é Python: sem isso o stdin e o stdout podem sair na página de código do Windows.
        env.push(("PYTHONUTF8".into(), "1".into()));
        env.push(("PYTHONIOENCODING".into(), "utf-8".into()));
    }
    if req.provider == Provider::ClaudeCode {
        env.push((CLAUDE_QUIET_ENV.0.into(), CLAUDE_QUIET_ENV.1.into()));
    }
    env.extend(req.extra_env.iter().cloned());
    env
}

pub(super) fn live_provider(req: &Request) -> Option<Provider> {
    match req.provider {
        Provider::ClaudeCode if req.interactive => Some(req.provider),
        Provider::Codex if req.interactive && !req.isolated => Some(req.provider),
        _ => None,
    }
}

pub(super) struct Plan {
    pub(super) label: &'static str,
    pub(super) exe: PathBuf,
    pub(super) args: Vec<OsString>,
    pub(super) env: Vec<(String, String)>,
    pub(super) cwd: PathBuf,
    pub(super) stdin: Vec<u8>,
    pub(super) parse: fn(&str) -> Vec<Event>,
    pub(super) live: Option<(Provider, Request)>,
    pub(super) verification: Option<crate::verify::Checks>,
    pub(super) telemetry: bool,
    /// Texto em blocos inteiros (Codex, OpenCode): o motor separa um bloco do outro com `\n\n`.
    pub(super) blocks: bool,
    /// Pastas temporárias criadas para a sessão, apagadas no fim.
    pub(super) cleanup: Vec<PathBuf>,
}

/// Os MCP do usuário entram em todo turno do Claude, também nas contas extras: com `CLAUDE_CONFIG_DIR`, o Claude lê o
/// `.claude.json` da outra pasta e perderia os servidores do `~/.claude.json`. O que a conta não carregaria sozinha vai
/// num `--mcp-config` (`mcp::arquivo_do_turno`). Modo enxuto e sessão isolada continuam sem MCP do usuário.
pub(super) fn user_mcp_config(req: &Request, origens: &crate::mcp::Origens) -> Option<PathBuf> {
    if req.provider != Provider::ClaudeCode || req.isolated || req.lean {
        return None;
    }
    let conta = req.extra_env.iter().find(|(k, v)| k == "CLAUDE_CONFIG_DIR" && !v.trim().is_empty()).map(|(_, v)| PathBuf::from(v.trim()));
    crate::mcp::arquivo_do_turno(origens, &req.cwd, conta.as_deref())
}

pub(super) fn plan_for(req: &Request) -> Res<Plan> {
    if req.prompt.trim().is_empty() {
        return Err("O pedido está vazio.".into());
    }
    if !req.exe.is_file() {
        return Err(format!("{} não encontrado em {}.", req.provider.label(), req.exe.display()).into());
    }
    if !req.cwd.is_dir() {
        return Err(format!("A pasta de trabalho não existe: {}.", req.cwd.display()).into());
    }
    if req.provider == Provider::Hermes && req.isolated && (req.model.is_none() || req.model_provider.is_none()) {
        return Err("O Hermes isolado não lê o perfil do usuário: informe model e model_provider (ex.: gpt-6-luna e openai-codex).".into());
    }
    let live_provider = live_provider(req);
    if req.effective_access() == Access::Approve && live_provider.is_none() {
        return Err("Aprovações exigem Claude Code ou Codex com canal interativo.".into());
    }
    let mut env = build_env(req);
    let mut cleanup = Vec::new();
    if req.isolated && req.provider == Provider::OpenCode {
        // As instruções globais do OpenCode ficam na pasta de configuração; uma pasta vazia as desliga e mantém o login
        // (que fica na pasta de dados).
        let vazia = unique_temp_dir("opencode-config");
        std::fs::create_dir_all(&vazia).map_err(|e| format!("Pasta temporária indisponível: {e}"))?;
        env.push(("XDG_CONFIG_HOME".into(), vazia.to_string_lossy().into_owned()));
        cleanup.push(vazia);
    }
    let mut args = build_args(req);
    if let Some(path) = user_mcp_config(req, &crate::mcp::Origens::do_sistema()) {
        // Por último: `--mcp-config` aceita vários valores e engoliria o que viesse depois.
        args.push(OsString::from("--mcp-config"));
        args.push(path.into_os_string());
    }
    let (parse, blocks): (fn(&str) -> Vec<Event>, bool) = match req.provider {
        Provider::ClaudeCode => (parse_claude_line, false),
        Provider::Codex => (parse_codex_line, live_provider.is_none()),
        Provider::OpenCode => (parse_opencode_line, true),
        Provider::Hermes => (parse_hermes_line, false),
        Provider::Grok => (parse_grok_line, false),
    };
    Ok(Plan {
        label: req.provider.label(),
        exe: req.exe.clone(),
        args,
        env,
        cwd: req.cwd.clone(),
        stdin: if live_provider.is_some() || req.provider == Provider::Grok {
            Vec::new()
        } else {
            req.effective_prompt().into_bytes()
        },
        live: live_provider.map(|provider| (provider, req.clone())),
        verification: req.verification.clone(),
        telemetry: req.telemetry,
        parse,
        blocks,
        cleanup,
    })
}

pub(super) fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("rizoma-{tag}-{}-{nanos}", std::process::id()))
}
