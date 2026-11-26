#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod acervo;
mod anexos;
mod agenda;
mod agendador;
mod automacoes;
mod atividades;
mod agentes;
mod bench_turn;
mod busca;
mod contas;
mod contratos;
mod desktop;
mod ecosystem;
mod fontes;
mod grok;
mod controle_codigo;
mod gitops;
mod handoff;
mod harness;
mod ledger;
mod local;
mod marca;
mod mcp;
mod motion;
mod orquestracao;
mod pick;
mod previa;
mod provedores;
mod rotinas;
mod padroes;
mod tema;
mod tema_importado;
mod avisos;
mod projetos;
mod runner;
mod semantica;
mod sessions;
mod servico;
mod t3;
mod term;
mod textgen;
mod threads;
mod uso;
mod verify;
mod vigia;
mod worktree;

/// Escreve uma linha na saída padrão sem entrar em pânico quando ela está fechada (o `println!` derrubava o app).
pub(crate) fn say_to(out: &mut impl std::io::Write, text: impl std::fmt::Display) {
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

fn say(text: impl std::fmt::Display) {
    say_to(&mut std::io::stdout(), text);
}

fn main() -> local::Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    if command.as_deref() == Some("--version") {
        say(format!("Rizoma {}", env!("CARGO_PKG_VERSION")));
        return Ok(());
    }
    if command.as_deref() == Some("--turno-iniciar") {
        let dir = args.next().ok_or("Informe a pasta do turno.")?;
        return runner::launch(std::path::Path::new(&dir));
    }
    if command.as_deref() == Some("--turno") {
        let dir = args.next().ok_or("Informe a pasta do turno.")?;
        // O executor também registra pânico em `falhas.log` (a pasta de dados fica dois níveis acima: turnos\<id>).
        if let Some(data) = std::path::Path::new(&dir).parent().and_then(|p| p.parent()) {
            vigia::install(data);
        }
        return runner::serve(std::path::Path::new(&dir));
    }
    if command.as_deref() == Some("--bench-turn") {
        return bench_turn::run(args.next(), args.next());
    }
    let local = local::Local::load();
    // O vigia e o gancho de pânico valem para a janela e para o executor de turnos.
    if let Ok(local) = &local {
        vigia::install(&local.data_path(""));
    }
    if command.as_deref() == Some("--importar-t3") {
        let local = local?;
        let origem = args.next().ok_or("Informe o caminho do banco SQLite do T3.")?;
        let origem = std::path::PathBuf::from(origem);
        let pasta_t3 = t3::migracao::pasta_de_anexos_do_t3(&origem);
        let pasta_rizoma = local.data_path("anexos").join("t3");
        let resumo = t3::migracao::importar_com_anexos(
            &origem,
            &local.data_path("harness-threads.json"),
            Some((pasta_t3.as_path(), pasta_rizoma.as_path())),
        )?;
        say(serde_json::to_string_pretty(&resumo)?);
        return Ok(());
    }
    if command.as_deref() == Some("--agendado") {
        // Chamado pelo Agendador do Windows: marca o pendente; com o app fechado, abre o Rizoma minimizado.
        let local = local?;
        let id = args.next().ok_or("Informe o agendamento.")?;
        agenda::mark_pending(&local.data_path(""), &id)?;
        // Depois de uma suspensão o carimbo de vida está velho com o app aberto; a trava da janela não envelhece.
        if agenda::app_alive(&local.data_path("")) || rotinas::ha_janela_aberta(&local.data_path("")) {
            return Ok(());
        }
        return desktop::launch(Ok(local), None, "agendado").map_err(|error| error.to_string().into());
    }
    if command.as_deref() == Some("--busca") {
        let local = local?;
        let query = args.collect::<Vec<_>>().join(" ");
        let started = std::time::Instant::now();
        let index = busca::refresh(&local.data_path(""), &local.python(), local.vault(), &local.data_path("ai-memory").join("wiki"));
        let built = started.elapsed().as_secs_f64();
        let found: Vec<_> = index.search(&query, 8).into_iter().map(|f| serde_json::json!({"titulo": f.title, "onde": format!("{:?} / {}", f.origin, f.rel), "termos": f.matched, "pontos": (f.score * 10.0).round() / 10.0})).collect();
        say(serde_json::to_string_pretty(&serde_json::json!({"notas": index.len(), "segundos": built, "resultados": found}))?);
        return Ok(());
    }
    if command.as_deref() == Some("--uso") {
        let local = local?;
        let days: i64 = args.next().and_then(|d| d.parse().ok()).unwrap_or(7);
        let started = std::time::Instant::now();
        let accounts = contas::load(&local.data_path("claude-contas.json"));
        let data = local.data_path("");
        let (rows, read) = ledger::refresh(&data, &ledger::share_dir(&data), &accounts, &mut |_, _| {})?;
        let prices = ledger::prices(&data);
        let today = ledger::local_day(threads::now_ms() as i64, ledger::local_offset_secs());
        let m = ledger::matrix(&rows, &ledger::day_minus(&today, days - 1), "", &prices);
        let (cost, unpriced) = ledger::matrix_cost(&m, &prices);
        let cell = |t: &ledger::Tokens, model: Option<&str>| serde_json::json!({
            "requests": t.requests, "uncached": t.uncached, "cache_read": t.cache_read, "cache_write": t.cache_write,
            "output": t.output, "cache_hit": (t.cache_hit() * 1000.0).round() / 10.0,
            "usd": model.and_then(|m| prices.cost(m, t)).map(|c| (c * 100.0).round() / 100.0),
        });
        say(serde_json::to_string_pretty(&serde_json::json!({
            "dias": days, "lidos_mb": read / 1_000_000, "segundos": started.elapsed().as_secs_f64(),
            "maquinas": m.hosts, "contas": m.accounts, "custo_usd": (cost * 100.0).round() / 100.0, "sem_preco": unpriced,
            "por_modelo": m.models.iter().map(|k| (k.clone(), cell(&m.by_model[k], Some(k)))).collect::<serde_json::Map<_, _>>(),
            "por_entrada": m.by_surface.iter().map(|(k, t)| {
                let mut c = cell(t, None);
                c["usd"] = serde_json::json!((m.surface_cost.get(k).copied().unwrap_or(0.0) * 100.0).round() / 100.0);
                (k.clone(), c)
            }).collect::<serde_json::Map<_, _>>(),
        }))?);
        return Ok(());
    }
    match command.as_deref() {
        Some("--mcp") => mcp::serve(&local?),
        Some("--status") => {
            let local = local?;
            let status = local.memory_status()?;
            say(serde_json::json!({
                "rizoma":env!("CARGO_PKG_VERSION"),
                "ai_memory":status["version"],
                "vault":local.vault_status()?,
                "inventory":local.inventory()?.apps.len()
            }));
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
