// Fusão de uso: pasta compartilhada conta uma vez, leitura completa vence parcial, células novas da parcial entram, versões de contrato e custo por categoria (porte do usageMerge.test.ts).
use crate::contratos::fusao_uso::*;
use crate::contratos::fuso_uso::DirecaoDescompasso;
use crate::contratos::uso_resumo::*;
use serde_json::json;

const V: u32 = USAGE_CONTRACT_VERSION;

fn bucket(extra: serde_json::Value) -> UsageBucket {
    let mut base = json!({
        "day": "2026-08-07", "provider": "claude", "model": "claude-fable-5",
        "totals": {"uncachedInputTokens": 100, "cachedInputTokens": 1000, "cacheCreationTokens": 10, "outputTokens": 50, "reasoningTokens": 0},
        "costUsd": 10.0, "cacheSavingsUsd": 2.0, "costSource": "modelPriced", "records": 5, "unpricedRecords": 0, "sessions": 1
    });
    for (k, v) in extra.as_object().unwrap() {
        base[k] = v.clone();
    }
    serde_json::from_value(base).unwrap()
}

#[derive(Clone)]
struct Fonte {
    provider: &'static str,
    host: &'static str,
    home: String,
    volume: Option<String>,
    fisico: Option<&'static str>,
    sessoes: u64,
}

fn fonte(provider: &'static str, host: &'static str, home: &str) -> Fonte {
    Fonte { provider, host, home: home.into(), volume: None, fisico: None, sessoes: 1 }
}

fn summary(buckets: Vec<UsageBucket>, fontes: &[Fonte], versao: u32) -> UsageSummary {
    UsageSummary {
        contract_version: versao,
        read_at: "2026-08-07T00:00:00.000Z".into(),
        time_zone: "UTC".into(),
        since_day: "2026-08-01".into(),
        until_day: "2026-08-31".into(),
        buckets,
        sources: fontes
            .iter()
            .map(|f| UsageSource {
                fingerprint: UsageSourceFingerprint {
                    host_id: f.host.into(),
                    provider: f.provider.into(),
                    resolved_home_path: f.home.clone(),
                    volume_id: f.volume.clone().unwrap_or_else(|| format!("vol-{}", f.host)),
                    physical_source_id: f.fisico.map(str::to_string),
                },
                status: "ok".into(),
                scanned_files: 1,
                skipped_files: 0,
                malformed_records: 0,
                distinct_sessions: f.sessoes,
                message: None,
                refreshing: None,
            })
            .collect(),
        pricing: UsagePricing { status: "fresh".into(), source: "litellm".into(), fetched_at: None, known_models: 10 },
        scan_duration_ms: 1,
        model_filter: None,
    }
}

fn amb(id: &str, s: UsageSummary) -> EnvironmentUsage {
    EnvironmentUsage { environment_id: id.into(), label: id.into(), summary: s }
}

fn parcial(mut s: UsageSummary, read_at: &str) -> UsageSummary {
    s.read_at = read_at.into();
    for f in &mut s.sources {
        f.status = "partial".into();
    }
    s
}

#[test]
fn conta_cursor_uma_vez_e_mantem_os_outros_provedores() {
    let conta = Fonte { volume: Some("account-hash".into()), ..fonte("cursor", "cursor.com", "cursor-account:account-hash") };
    let sp = json!({"provider": "cursor", "sourcePath": "cursor-account:account-hash"});
    let m = merge_usage(
        &[
            amb("mac", summary(vec![bucket(sp.clone())], &[conta.clone()], V)),
            amb(
                "linux",
                summary(vec![bucket(sp), bucket(json!({"provider": "opencode", "sourcePath": "/opencode"}))], &[conta, fonte("opencode", "linux", "/opencode")], V),
            ),
        ],
        V,
    );
    let mut p: Vec<(String, f64)> = m.providers.iter().map(|p| (p.provider.clone(), p.cost_usd)).collect();
    p.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(p, vec![("cursor".to_string(), 10.0), ("opencode".to_string(), 10.0)]);
    assert_eq!(m.duplicate_sources.len(), 1);
}

#[test]
fn pasta_compartilhada_conta_uma_vez() {
    let f = fonte("claude", "mac", "/home/theo/.claude");
    let m = merge_usage(&[amb("env-a", summary(vec![bucket(json!({}))], &[f.clone()], V)), amb("env-b", summary(vec![bucket(json!({}))], &[f], V))], V);
    assert_eq!((m.cost_usd, m.records, m.sessions), (10.0, 5, 1));
    assert_eq!(m.duplicate_sources.len(), 1);
    assert_eq!(m.contributing_environments, vec!["env-a"]);
}

#[test]
fn descarta_so_o_provedor_duplicado() {
    let claude = fonte("claude", "mac", "/home/theo/.claude");
    let m = merge_usage(
        &[
            amb("env-a", summary(vec![bucket(json!({}))], &[claude.clone()], V)),
            amb(
                "env-b",
                summary(vec![bucket(json!({})), bucket(json!({"provider": "codex", "model": "gpt-5.6-sol", "costUsd": 4.0}))], &[claude, fonte("codex", "mac", "/home/theo/.codex")], V),
            ),
        ],
        V,
    );
    assert_eq!(m.cost_usd, 14.0);
    assert_eq!(m.sessions, 2);
    let mut s: Vec<(String, u64)> = m.providers.iter().map(|p| (p.provider.clone(), p.sessions)).collect();
    s.sort();
    assert_eq!(s, vec![("claude".into(), 1), ("codex".into(), 1)]);
}

#[test]
fn raizes_sobrepostas_contam_uma_vez_e_as_unicas_ficam() {
    let u = |sp: &str, c: f64| bucket(json!({"provider": "opencode", "sourcePath": sp, "costUsd": c}));
    let f = |h: &str| fonte("opencode", "host", h);
    let m = merge_usage(
        &[
            amb("env-a", summary(vec![u("/shared", 10.0), u("/a", 2.0)], &[f("/shared"), f("/a")], V)),
            amb("env-b", summary(vec![u("/shared", 10.0), u("/b", 3.0)], &[f("/shared"), f("/b")], V)),
        ],
        V,
    );
    assert_eq!(m.cost_usd, 15.0);
    assert_eq!(m.sessions, 3);
}

#[test]
fn leitura_mais_nova_vence_em_qualquer_ordem() {
    let f = fonte("claude", "mac", "/home/theo/.claude");
    let a = amb("env-a", summary(vec![bucket(json!({"costUsd": 4.0, "records": 2}))], &[f.clone()], V));
    let mut sb = summary(vec![bucket(json!({}))], &[f], V);
    sb.read_at = "2026-08-07T01:00:00.000Z".into();
    let b = amb("env-b", sb);
    for ordem in [vec![a.clone(), b.clone()], vec![b.clone(), a.clone()]] {
        let m = merge_usage(&ordem, V);
        assert_eq!((m.cost_usd, m.records, m.sessions), (10.0, 5, 1));
        assert_eq!(m.contributing_environments, vec!["env-b"]);
        assert_eq!(m.duplicate_sources, vec!["env-a: /home/theo/.claude"]);
    }
}

#[test]
fn leitura_completa_vence_parcial_mais_nova() {
    let f = fonte("claude", "mac", "/home/theo/.claude");
    let p = amb("new", parcial(summary(vec![bucket(json!({"costUsd": 4.0, "records": 2}))], &[f.clone()], V), "2026-08-07T01:00:00.000Z"));
    let c = amb("old", summary(vec![bucket(json!({}))], &[f], V));
    for ordem in [vec![p.clone(), c.clone()], vec![c.clone(), p.clone()]] {
        let m = merge_usage(&ordem, V);
        assert_eq!(m.cost_usd, 10.0);
        assert_eq!(m.contributing_environments, vec!["old"]);
        assert_eq!(m.duplicate_sources, vec!["new: /home/theo/.claude"]);
    }
    assert_eq!(merge_usage(&[p], V).cost_usd, 4.0);
}

#[test]
fn celulas_novas_da_parcial_entram_sem_recontar_as_antigas() {
    let f = fonte("claude", "mac", "/home/theo/.claude");
    let c = amb("old", summary(vec![bucket(json!({}))], &[f.clone()], USAGE_MERGE_COMPATIBLE_SINCE));
    let sp = "/home/theo/.claude";
    let ps = summary(
        vec![bucket(json!({"sourcePath": sp, "costUsd": 4.0, "records": 2})), bucket(json!({"day": "2026-08-08", "sourcePath": sp, "costUsd": 3.0, "records": 1}))],
        &[Fonte { sessoes: 2, ..f }],
        V,
    );
    let p = amb("new", parcial(ps, "2026-08-08T01:00:00.000Z"));
    for ordem in [vec![c.clone(), p.clone()], vec![p.clone(), c.clone()]] {
        let m = merge_usage(&ordem, V);
        assert_eq!((m.cost_usd, m.records, m.sessions), (13.0, 6, 2));
        let d: Vec<(String, f64)> = m.daily.iter().map(|d| (d.day.clone(), d.cost_usd)).collect();
        assert_eq!(d, vec![("2026-08-07".into(), 10.0), ("2026-08-08".into(), 3.0)]);
        let esperado: Vec<String> = ordem.iter().map(|e| e.environment_id.clone()).collect();
        assert_eq!(m.contributing_environments, esperado);
        assert_eq!(m.duplicate_sources, vec!["new: /home/theo/.claude"]);
    }
    // Leitura sob outro filtro de modelo conta outros registros: as células dela não são as que faltam.
    let mut filtrada = p.clone();
    filtrada.summary.model_filter = Some(UsageModelFilter { include: None, exclude: Some(vec![UsageModelSelector { provider: None, model: "claude-fable-5".into() }]) });
    let m = merge_usage(&[c, filtrada], V);
    assert_eq!((m.cost_usd, m.sessions), (10.0, 1));
}

#[test]
fn celula_completa_fica_quando_a_parcial_maior_pode_ter_pulado_registros() {
    let f = fonte("claude", "mac", "/home/theo/.claude");
    let c = amb("old", summary(vec![bucket(json!({}))], &[f.clone()], V));
    let b = bucket(json!({"costUsd": 4.0, "records": 6, "totals": {"uncachedInputTokens": 80, "cachedInputTokens": 500, "cacheCreationTokens": 10, "outputTokens": 30, "reasoningTokens": 0}}));
    let p = amb("new", parcial(summary(vec![b], &[Fonte { sessoes: 2, ..f }], V), "2026-08-07T01:00:00.000Z"));
    let m = merge_usage(&[c, p], V);
    assert_eq!((m.cost_usd, m.total_tokens, m.records, m.sessions), (10.0, 1160, 5, 1));
    assert_eq!(m.contributing_environments, vec!["old"]);
}

#[test]
fn versoes_de_contrato_antiga_nova_e_anterior_compativel() {
    let m = merge_usage(
        &[
            amb("env-a", summary(vec![bucket(json!({}))], &[fonte("claude", "mac", "/a")], V)),
            amb("env-b", summary(vec![bucket(json!({}))], &[fonte("claude", "linux", "/b")], USAGE_MERGE_COMPATIBLE_SINCE - 1)),
        ],
        V,
    );
    assert_eq!(m.cost_usd, 10.0);
    assert_eq!(
        m.contract_mismatches,
        vec![UsageContractMismatch { environment_id: "env-b".into(), direction: DirecaoDescompasso::ServerBehind, contract_version: USAGE_MERGE_COMPATIBLE_SINCE - 1 }]
    );
    let m = merge_usage(&[amb("env-a", summary(vec![bucket(json!({}))], &[fonte("claude", "mac", "/a")], V + 1))], V);
    assert_eq!(m.cost_usd, 0.0);
    assert_eq!(m.contract_mismatches[0].direction, DirecaoDescompasso::ClientBehind);
    let m = merge_usage(
        &[
            amb("env-a", summary(vec![bucket(json!({}))], &[fonte("claude", "mac", "/a")], V)),
            amb("env-b", summary(vec![bucket(json!({"costUsd": 4.0, "provider": "codex", "model": "gpt-5.6-sol"}))], &[fonte("codex", "linux", "/b")], V - 1)),
        ],
        V,
    );
    assert_eq!(m.cost_usd, 14.0);
    assert!(m.contract_mismatches.is_empty());
}

fn resumo_json(s: &UsageSummary) -> serde_json::Value {
    json!({
        "contractVersion": s.contract_version, "readAt": s.read_at, "timeZone": s.time_zone,
        "sinceDay": s.since_day, "untilDay": s.until_day,
        "buckets": s.buckets, "sources": s.sources, "pricing": s.pricing, "scanDurationMs": s.scan_duration_ms
    })
}

#[test]
fn provedores_e_variantes_novos_sao_descartados_na_decodificacao() {
    let conhecido = summary(vec![bucket(json!({}))], &[fonte("claude", "mac", "/a")], V);
    let mut j = resumo_json(&conhecido);
    let mut futuro = serde_json::to_value(bucket(json!({}))).unwrap();
    futuro["provider"] = "future-provider".into();
    futuro["costUsd"] = 100.0.into();
    let mut preco = serde_json::to_value(bucket(json!({}))).unwrap();
    preco["costSource"] = "future-pricing".into();
    j["buckets"].as_array_mut().unwrap().extend([futuro, preco]);
    let mut fonte_futura = j["sources"][0].clone();
    fonte_futura["fingerprint"]["provider"] = "future-provider".into();
    j["sources"].as_array_mut().unwrap().push(fonte_futura);
    let decodificado = decodificar_resumo(&j).unwrap();
    assert_eq!(decodificado, conhecido);
    let m = merge_usage(&[amb("env-a", decodificado)], V);
    assert_eq!((m.cost_usd, m.total_tokens), (10.0, 1160));
}

#[test]
fn nome_do_modelo_e_aparado_antes_de_agrupar() {
    let s = summary(vec![bucket(json!({"provider": "codex", "model": " gpt-5 "})), bucket(json!({"provider": "codex", "model": "gpt-5"}))], &[fonte("codex", "mac", "/a")], V);
    let d = decodificar_resumo(&resumo_json(&s)).unwrap();
    assert_eq!(d.buckets.iter().map(|b| b.model.as_str()).collect::<Vec<_>>(), vec!["gpt-5", "gpt-5"]);
    let m = merge_usage(&[amb("env-a", d)], V);
    assert_eq!(m.models.len(), 1);
    assert_eq!((m.models[0].model.as_str(), m.models[0].cost_usd, m.models[0].total_tokens), ("gpt-5", 20.0, 2320));
}

#[test]
fn modelo_sem_preco_e_desconhecido_e_nao_gratis_e_custo_por_categoria_e_velocidade() {
    let fontes = [fonte("claude", "mac", "/a/.claude"), fonte("codex", "mac", "/a/.codex")];
    let m = merge_usage(
        &[
            amb(
                "env-a",
                summary(
                    vec![
                        bucket(json!({"costUsd": 10.0, "categoryCostUsd": {"input": 1.0, "cacheRead": 2.0, "cacheWrite": 3.0, "output": 4.0}, "fastCostUsd": 6.0, "speedPremiumUsd": 3.0})),
                        bucket(json!({"provider": "codex", "model": "unknown-model", "costUsd": 0.0, "costSource": "unpriced", "unpricedRecords": 5})),
                        bucket(json!({"provider": "codex", "model": "partly-reported", "costUsd": 0.0, "unpricedRecords": 4})),
                    ],
                    &fontes,
                    V,
                ),
            ),
            amb("env-b", summary(vec![bucket(json!({"costUsd": 5.0}))], &[fonte("claude", "linux", "/b/.claude")], USAGE_MERGE_COMPATIBLE_SINCE)),
        ],
        V,
    );
    assert_eq!(m.category_cost, CategoryCost { input: 1.0, cache_read: 2.0, cache_write: 3.0, output: 4.0, unsplit: 5.0 });
    assert_eq!(m.speed_cost, SpeedCost { standard: 9.0, fast: 6.0, ultrafast: 0.0, premium: 3.0 });
    let u: Vec<(String, f64)> = m.models.iter().map(|x| (x.model.clone(), x.unpriced_tokens)).collect();
    assert_eq!(u, vec![("claude-fable-5".into(), 0.0), ("unknown-model".into(), 1160.0), ("partly-reported".into(), 928.0)]);
    assert_eq!(m.models.iter().filter(|x| is_model_cost_unknown(x)).map(|x| x.model.as_str()).collect::<Vec<_>>(), vec!["unknown-model"]);
}

#[test]
fn maquinas_com_mesmo_host_e_pasta_ficam_separadas() {
    let a = Fonte { volume: Some("16777220:1234".into()), ..fonte("claude", "mac", "/Users/theo/.claude") };
    let b = Fonte { volume: Some("16777221:9999".into()), ..a.clone() };
    let m = merge_usage(&[amb("env-a", summary(vec![bucket(json!({}))], &[a], V)), amb("env-b", summary(vec![bucket(json!({}))], &[b], V))], V);
    assert_eq!(m.cost_usd, 20.0);
    assert!(m.duplicate_sources.is_empty());
}

fn windows() -> Fonte {
    Fonte { volume: Some("1280555009:3659174697951285".into()), fisico: Some("physical-claude-projects"), sessoes: 142, ..fonte("claude", "MainPC", "C:\\Users\\user\\.claude\\projects") }
}
fn wsl() -> Fonte {
    Fonte { volume: Some("112:3659174697951287".into()), fisico: Some("physical-claude-projects"), sessoes: 142, ..fonte("claude", "MainPC", "/mnt/c/Users/user/.claude/projects") }
}

#[test]
fn windows_e_wsl_mesma_pasta_conta_uma_vez() {
    let (w, l) = (windows(), wsl());
    let a = amb("windows", summary(vec![bucket(json!({"sourcePath": w.home, "records": 22433}))], &[w.clone()], V));
    let mut sl = summary(vec![bucket(json!({"sourcePath": l.home, "records": 22432}))], &[l], V);
    sl.read_at = "2026-08-07T00:05:00.000Z".into();
    let b = amb("wsl", sl);
    for ordem in [vec![a.clone(), b.clone()], vec![b.clone(), a.clone()]] {
        let m = merge_usage(&ordem, V);
        assert_eq!((m.sessions, m.records, m.cost_usd), (142, 22432, 10.0));
        assert_eq!(m.contributing_environments, vec!["wsl"]);
        assert_eq!(m.duplicate_sources, vec![format!("windows: {}", w.home)]);
    }
}

#[test]
fn parcial_pelo_outro_lado_traz_so_celulas_novas() {
    let (w, l) = (windows(), wsl());
    let c = amb("windows", summary(vec![bucket(json!({"sourcePath": w.home}))], &[w], V));
    let ps = summary(
        vec![bucket(json!({"sourcePath": l.home, "costUsd": 4.0, "records": 2})), bucket(json!({"day": "2026-08-08", "sourcePath": l.home, "costUsd": 3.0}))],
        &[Fonte { sessoes: 143, ..l }],
        V,
    );
    let m = merge_usage(&[c, amb("wsl", parcial(ps, "2026-08-08T01:00:00.000Z"))], V);
    assert_eq!((m.cost_usd, m.sessions), (13.0, 143));
    assert_eq!(m.daily.iter().map(|d| (d.day.as_str(), d.cost_usd)).collect::<Vec<_>>(), vec![("2026-08-07", 10.0), ("2026-08-08", 3.0)]);
}

#[test]
fn dois_pontos_de_montagem_no_mesmo_servidor_contam_uma_vez() {
    let l = wsl();
    let segundo = Fonte { home: "/mnt/win/Users/user/.claude/projects".into(), ..l.clone() };
    let m = merge_usage(
        &[amb("wsl", summary(vec![bucket(json!({"sourcePath": l.home})), bucket(json!({"day": "2026-08-08", "sourcePath": segundo.home, "costUsd": 3.0}))], &[l, segundo.clone()], V))],
        V,
    );
    assert_eq!((m.cost_usd, m.sessions), (10.0, 142));
    assert_eq!(m.daily.iter().map(|d| d.day.as_str()).collect::<Vec<_>>(), vec!["2026-08-07"]);
    assert_eq!(m.duplicate_sources, vec![format!("wsl: {}", segundo.home)]);
}

#[test]
fn identidade_fisica_de_um_so_lado_ou_escopos_diferentes_ainda_une() {
    let w = windows();
    let antigo = Fonte { fisico: None, ..w.clone() };
    let m = merge_usage(&[amb("desktop", summary(vec![bucket(json!({"sourcePath": w.home}))], &[w.clone()], V)), amb("standalone", summary(vec![bucket(json!({"sourcePath": antigo.home}))], &[antigo], V))], V);
    assert_eq!((m.cost_usd, m.sessions, m.duplicate_sources.len()), (10.0, 142, 1));
    let outro = Fonte { fisico: Some("physical-other-scope"), ..w.clone() };
    let m = merge_usage(&[amb("packaged", summary(vec![bucket(json!({"sourcePath": w.home}))], &[w.clone()], V)), amb("dev-build", summary(vec![bucket(json!({"sourcePath": w.home}))], &[outro], V))], V);
    assert_eq!((m.cost_usd, m.sessions, m.duplicate_sources.len()), (10.0, 142, 1));
}

#[test]
fn sessoes_vem_da_contagem_distinta_por_pasta() {
    let m = merge_usage(&[amb("env-a", summary(vec![bucket(json!({"day": "2026-08-06"})), bucket(json!({"day": "2026-08-07"}))], &[fonte("claude", "mac", "/a/.claude")], V))], V);
    assert_eq!(m.sessions, 1);
    assert_eq!(m.providers[0].sessions, 1);
    assert_eq!(merge_usage(&[], V), MergedUsage::default());
}
