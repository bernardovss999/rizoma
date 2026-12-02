//! Testes do histórico de uso: datas, leitura das transcrições, varredura incremental e matriz com preço.

use super::*;

#[test]
fn datas_rfc3339_e_dia_local() {
    let ms = parse_rfc3339("2026-11-18T02:30:00.500Z").unwrap();
    assert_eq!(local_day(ms, 0), "2026-11-18");
    assert_eq!(local_day(ms, -3 * 3600), "2026-11-17", "em Brasília ainda é dia 17");
    assert_eq!(parse_rfc3339("2026-11-18T00:00:00-03:00").unwrap(), parse_rfc3339("2026-11-18T03:00:00Z").unwrap());
    assert_eq!(day_minus("2026-03-01", 1), "2026-02-28");
    assert_eq!(ms % 1000, 500);
}

fn claude_line(id: &str, req: &str, out: u64, entry: &str) -> String {
    format!(r#"{{"type":"assistant","timestamp":"2026-11-18T12:00:00Z","requestId":"{req}","entrypoint":"{entry}","message":{{"id":"{id}","model":"claude-sonnet-5-5","usage":{{"input_tokens":10,"cache_read_input_tokens":1000,"cache_creation_input_tokens":200,"output_tokens":{out}}}}}}}"#)
}

#[test]
fn claude_conta_cada_pedido_uma_vez_pelo_maior_valor() {
    let mut state = FileState::default();
    // Mesmo pedido repetido por bloco, com a saída crescendo: conta uma vez, com a saída final.
    for line in [claude_line("m1", "r1", 5, "sdk-cli"), claude_line("m1", "r1", 40, "sdk-cli"), claude_line("m2", "r2", 7, "cli")] {
        for rec in parse_claude_line(&line) {
            state.record(rec, 0);
        }
    }
    let headless = &state.buckets["2026-11-18|claude-sonnet-5-5|sdk-cli"];
    assert_eq!((headless.output, headless.cache_read, headless.requests), (40, 1000, 1));
    let tui = &state.buckets["2026-11-18|claude-sonnet-5-5|cli"];
    assert_eq!(tui.output, 7);
    assert!(parse_claude_line(r#"{"type":"user","message":{"content":"usage"}}"#).is_empty());
    assert!(parse_claude_line(&claude_line("m3", "r3", 1, "cli").replace("claude-sonnet-5-5", "<synthetic>")).is_empty());
}

#[test]
fn codex_usa_o_registro_por_pedido_e_ignora_contagem_repetida() {
    let mut s = CodexState::default();
    let meta = r#"{"type":"session_meta","timestamp":"2026-11-18T12:00:00Z","payload":{"id":"s1","originator":"codex_exec"}}"#;
    let ctx = r#"{"type":"turn_context","timestamp":"2026-11-18T12:00:01Z","payload":{"model":"gpt-5.5"}}"#;
    let count = r#"{"type":"event_msg","timestamp":"2026-11-18T12:00:02Z","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":1000,"cached_input_tokens":800,"output_tokens":50,"reasoning_output_tokens":20,"total_tokens":1050},"total_token_usage":{"input_tokens":1000,"cached_input_tokens":800,"output_tokens":50,"reasoning_output_tokens":20,"total_tokens":1050}}}}"#;
    assert!(parse_codex_line(meta, &mut s).is_empty());
    assert!(parse_codex_line(ctx, &mut s).is_empty());
    let recs = parse_codex_line(count, &mut s);
    assert_eq!(recs.len(), 1);
    assert_eq!((recs[0].tokens.uncached, recs[0].tokens.cache_read, recs[0].tokens.reasoning), (200, 800, 20));
    assert_eq!(recs[0].surface, "codex_exec");
    assert!(parse_codex_line(count, &mut s).is_empty(), "o mesmo acumulado reenviado não conta de novo");
}

#[test]
fn varredura_incremental_le_so_o_que_cresceu_e_espera_linha_inteira() {
    let dir = std::env::temp_dir().join(format!("rizoma-ledger-{}-{}", std::process::id(), crate::threads::now_ms()));
    let proj = dir.join("projects").join("p");
    fs::create_dir_all(&proj).unwrap();
    let file = proj.join("s.jsonl");
    fs::write(&file, format!("{}\n{}", claude_line("a", "1", 5, "sdk-cli"), &claude_line("b", "2", 9, "cli")[..30])).unwrap();
    let sources = vec![Source { kind: Kind::Claude, account: "padrao".into(), dir: dir.join("projects") }];
    let mut cache = Cache::default();
    scan(&mut cache, &sources, 0, &mut |_, _| {});
    let names: HashMap<String, String> = [("padrao".to_string(), "Padrão".to_string())].into();
    let r = rows(&cache, "PC", &names, "2026-01-01");
    assert_eq!(r.len(), 1, "a linha incompleta espera");
    fs::write(&file, format!("{}\n{}\n", claude_line("a", "1", 5, "sdk-cli"), claude_line("b", "2", 9, "cli"))).unwrap();
    let lido = scan(&mut cache, &sources, 0, &mut |_, _| {});
    assert!(lido > 0);
    let r = rows(&cache, "PC", &names, "2026-01-01");
    assert_eq!(r.len(), 2);
    assert!(r.iter().all(|row| row.account == "Padrão" && row.host == "PC"));
    assert_eq!(scan(&mut cache, &sources, 0, &mut |_, _| {}), 0, "nada novo, nada lido");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn matriz_cruza_modelo_conta_maquina_e_entrada_com_preco() {
    let t = |out| Tokens { uncached: 1_000_000, cache_read: 1_000_000, cache_write: 0, output: out, requests: 1, ..Default::default() };
    let rows = vec![
        Row { day: "2026-11-18".into(), host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "sdk-cli".into(), tokens: t(1_000_000) },
        Row { day: "2026-11-18".into(), host: "NOTE".into(), account: "Trabalho".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "cli".into(), tokens: t(0) },
        Row { day: "2026-10-01".into(), host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "velho".into(), surface: "cli".into(), tokens: t(5) },
    ];
    let prices = Prices::from_litellm(r#"{"claude-sonnet-5-5":{"input_cost_per_token":0.000003,"output_cost_per_token":0.000015,"cache_read_input_token_cost":0.0000003}}"#);
    let m = matrix(&rows, "2026-11-01", "", &prices);
    assert_eq!(m.models, vec!["claude-sonnet-5-5"]);
    assert_eq!(m.accounts.len(), 2);
    assert_eq!(m.hosts, vec!["NOTE", "PC"]);
    assert_eq!(m.by_surface.len(), 2);
    let cost = prices.cost("claude-sonnet-5-5", &m.by_model["claude-sonnet-5-5"]).unwrap();
    assert!((cost - (6.0 + 0.6 + 15.0)).abs() < 1e-6, "{cost}");
    assert!((prices.cache_savings("claude-sonnet-5-5", &m.total).unwrap() - 5.4).abs() < 1e-6);
    let so_pc = matrix(&rows, "2026-11-01", "PC", &prices);
    assert_eq!(so_pc.accounts, vec!["Claude · Padrão"]);
    assert_eq!(prices.rate("claude-sonnet-5-5-20261001").unwrap().input, 0.000003, "sufixo de data");
    let (_, sem_preco) = matrix_cost(&matrix(&rows, "2026-01-01", "", &prices), &prices);
    assert_eq!(sem_preco, vec!["velho"]);
}
