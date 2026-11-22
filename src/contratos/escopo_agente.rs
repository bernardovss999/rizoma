//! Comando que sobe o OOM score e, se houver, entra no scope do systemd (`AgentScope.ts`).

pub const AGENT_OOM_SCORE_ADJ: i32 = 800;

pub fn raise_oom_score_line() -> String {
    format!("{{ echo {AGENT_OOM_SCORE_ADJ} >/proc/self/oom_score_adj; }} 2>/dev/null")
}

fn launch_script() -> String {
    format!("{}\nexec \"$@\"", raise_oom_score_line())
}

fn scoped_launch_script() -> String {
    format!(
        "{}\n: \"${{XDG_RUNTIME_DIR:=$1}}\"\nexport XDG_RUNTIME_DIR\nshift\nexec \"$@\"",
        raise_oom_score_line()
    )
}

pub struct AgentScopeCommand {
    pub command: String,
    pub args: Vec<String>,
    pub unit: Option<String>,
}

pub struct AgentSystemdScope {
    pub systemd_run: String,
    pub slice: String,
    pub unit: String,
    pub runtime_dir: String,
    pub options: Vec<String>,
}

fn quote_shell(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub fn agent_scope_launcher_script(launch: &AgentScopeCommand) -> String {
    let command = std::iter::once(launch.command.as_str()).chain(launch.args.iter().map(String::as_str)).map(quote_shell).collect::<Vec<_>>().join(" ");
    format!("#!/bin/sh\nexec {command} \"$@\"\n")
}

pub fn agent_scope_command(command: &str, args: &[String], scope: Option<&AgentSystemdScope>) -> AgentScopeCommand {
    let Some(scope) = scope else {
        let mut argv = vec!["-c".into(), launch_script(), "t3-agent".into(), command.to_owned()];
        argv.extend(args.iter().cloned());
        return AgentScopeCommand { command: "/bin/sh".into(), args: argv, unit: None };
    };
    let mut argv = vec![
        "-c".into(),
        scoped_launch_script(),
        "t3-agent".into(),
        scope.runtime_dir.clone(),
        scope.systemd_run.clone(),
        "--user".into(),
        "--scope".into(),
        "--quiet".into(),
        format!("--slice={}", scope.slice),
        format!("--unit={}", scope.unit),
    ];
    argv.extend(scope.options.iter().cloned());
    argv.push("--".into());
    argv.push(command.to_owned());
    argv.extend(args.iter().cloned());
    AgentScopeCommand { command: "/bin/sh".into(), args: argv, unit: Some(scope.unit.clone()) }
}
