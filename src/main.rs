#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod desktop;
mod graph;
mod local;
mod mcp;

fn main() -> local::Result<()> {
    let local = local::Local::load();
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--mcp") => mcp::serve(&local?),
        Some("--status") => {
            let local = local?;
            let status = local.memory_status()?;
            println!(
                "{}",
                serde_json::json!({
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
