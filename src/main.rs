#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod acervo;
mod agentes;
mod bench_turn;
mod contas;
mod desktop;
mod ecosystem;
mod esteiras;
mod fontes;
mod harness;
mod local;
mod mcp;
mod motion;
mod openbot;
mod pick;
mod sessions;
mod t3;
mod term;
mod threads;
mod uso;
mod verify;
mod worktree;

fn main() -> local::Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    if command.as_deref() == Some("--version") {
        println!("Rizoma {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if command.as_deref() == Some("--bench-turn") {
        return bench_turn::run(args.next(), args.next());
    }
    let local = local::Local::load();
    match command.as_deref() {
        Some("--mcp") => mcp::serve(&local?),
        Some("--status") => {
            let local = local?;
            let status = local.memory_status()?;
            println!(
                "{}",
                serde_json::json!({
                    "rizoma":env!("CARGO_PKG_VERSION"),
                    "ai_memory":status["version"],
                    "vault":local.vault_status()?,
                    "inventory":local.inventory()?.apps.len()
                })
            );
            Ok(())
        }
        Some("--pass-note") => {
            desktop::launch(local, args.next(), "").map_err(|error| error.to_string().into())
        }
        Some("--graph") => {
            desktop::launch(local, None, "graph").map_err(|error| error.to_string().into())
        }
        Some("--projects") => {
            desktop::launch(local, None, "projects").map_err(|error| error.to_string().into())
        }
        _ => desktop::launch(local, None, "").map_err(|error| error.to_string().into()),
    }
}

#[cfg(test)]
mod tests {
    /// Cada versão do Rizoma precisa de uma entrada no histórico do README.
    #[test]
    fn historico_tem_a_versao_atual() {
        let readme = include_str!("../README.md");
        let entry = format!("### v{} — ", env!("CARGO_PKG_VERSION"));
        assert!(readme.contains(&entry), "README sem a entrada {entry}");
    }
}

#[cfg(test)]
#[path = "../tests/regression/mod.rs"]
mod regression;
