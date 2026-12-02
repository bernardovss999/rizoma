//! Testes de `models`.

use super::*;

// Recorte real do `claude --help` (Claude Code 2.1.283).
const CLAUDE_HELP: &str = "Options:
  --effort <level>                      Effort level for the current session
                                        (low, medium, high, xhigh, max)
  --environment <environment_id>        Create a new cloud session that runs on
  --model <model>                       Model for the current session. Provide
                                        an alias for the latest model (e.g.
                                        'fable', 'opus', or 'sonnet') or a
                                        model's full name (e.g.
                                        'claude-fable-5').
  -n, --name <name>                     Set a display name for this session
  --permission-mode <mode>              Permission mode to use for the session
                                        (choices: \"acceptEdits\", \"auto\",
                                        \"bypassPermissions\", \"manual\",
                                        \"dontAsk\", \"plan\")
";

// Recorte real do `hermes chat --help` (Hermes Agent 0.22.4).
const HERMES_HELP: &str = "options:
  -m, --model MODEL     Model to use (e.g., anthropic/claude-sonnet-4)
  --reasoning LEVEL     Reasoning effort for this session: none, minimal, low,
                        medium, high, xhigh, max, or ultra. Overrides
                        agent.reasoning_effort for this run only (same levels
                        as the /reasoning slash command).
  -s, --skills SKILLS   Preload one or more skills for the session (repeat
";

// Forma real do `config.yaml` do Hermes (bloco `model:`), com nomes trocados.
const HERMES_YAML: &str = "agent:
  reasoning_effort: medium
model:
  default: gpt-6-luna
  provider: openai-codex
  aliases:
    gemma4: ollama-local/gemma4:26b
    sonnet: openrouter/anthropic/claude-sonnet-5
providers:
  local:
    provider: local
";

// Forma real de `~/.codex/models_cache.json` (campos usados), com 3 modelos.
const CODEX_CACHE: &str = r#"{"fetched_at":"2026-11-18T00:00:00Z","models":[
      {"slug":"gpt-6-luna","display_name":"GPT-6-Luna","default_reasoning_level":"medium","visibility":"list","priority":8,
       "supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"},{"effort":"xhigh"},{"effort":"max"}]},
      {"slug":"gpt-reserve","display_name":"GPT-Reserve","visibility":"hide","priority":2,"supported_reasoning_levels":[]},
      {"slug":"gpt-6.1-sol","display_name":"GPT-6.1-Sol","default_reasoning_level":"low","visibility":"list","priority":1,
       "supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"},{"effort":"xhigh"},{"effort":"max"},{"effort":"ultra"}]}
    ]}"#;

#[test]
fn codex_le_modelos_visiveis_por_prioridade_e_o_padrao_do_config() {
    let c = codex_from_cache(CODEX_CACHE, Some("model = \"gpt-6-luna\"\nmodel_reasoning_effort = \"high\"\n\n[projects.'x']\nmodel = \"outro\"\n")).unwrap();
    assert_eq!(c.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["gpt-6.1-sol", "gpt-6-luna"]);
    assert_eq!(c.models[0].label, "GPT-6.1-Sol");
    assert_eq!(c.models[0].default_effort.as_deref(), Some("low"));
    assert_eq!(c.models[0].efforts.last().map(String::as_str), Some("ultra"));
    assert_eq!(c.default_model.as_deref(), Some("gpt-6-luna"));
    assert_eq!(c.default_effort.as_deref(), Some("high"));
    assert_eq!(c.efforts_for(None), c.models[1].efforts.as_slice(), "sem escolha, os esforços do modelo padrão");
    assert_eq!(c.efforts_for(Some("gpt-6.1-sol")).len(), 6);
    assert!(codex_from_cache("{}", None).is_none());
    assert!(codex_from_cache("não é json", None).is_none());
}

#[test]
fn claude_le_apelidos_e_esforcos_do_help() {
    let c = claude_from_help(CLAUDE_HELP, Some(r#"{"model":"opus","effortLevel":"high"}"#));
    // v0.0.7: o Sonnet 5.5 entra pelo id completo, antes do apelido `sonnet` (Sonnet 5).
    assert_eq!(c.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["fable", "opus", "claude-sonnet-5-5", "sonnet"]);
    assert_eq!(c.models[0].label, "Fable 5.2");
    assert_eq!(c.models[1].label, "Opus 5.5");
    assert_eq!(c.models[2].label, "Sonnet 5.5");
    assert_eq!(c.models[3].label, "Sonnet 5");
    assert_eq!(c.efforts, strings(&["low", "medium", "high", "xhigh", "max"]));
    assert_eq!((c.default_model.as_deref(), c.default_effort.as_deref()), (Some("opus"), Some("high")));
    assert_eq!(c.source, "claude --help");
    let reserva = claude_from_help("", None);
    assert_eq!(reserva.source, "reserva");
    assert_eq!(reserva.models.len(), 4, "a reserva também tem o Sonnet 5.5");
    assert!(reserva.models.iter().any(|m| m.id == "claude-sonnet-5-5" && m.label == "Sonnet 5.5"));
    assert_eq!(choices_in(&help_block(CLAUDE_HELP, "--permission-mode").unwrap()), strings(&["acceptEdits", "auto", "bypassPermissions", "manual", "dontAsk", "plan"]));
}

#[test]
fn opencode_le_a_lista_do_cli_e_nao_tem_esforco() {
    let c = opencode_from_list("opencode/big-pickle\nopencode/deepseek-v4.1-flash-free\n\nINFO aviso qualquer\n");
    assert_eq!(c.models.iter().map(|m| (m.id.as_str(), m.label.as_str())).collect::<Vec<_>>(), vec![("opencode/big-pickle", "big-pickle"), ("opencode/deepseek-v4.1-flash-free", "deepseek-v4.1-flash-free")]);
    assert!(c.efforts.is_empty());
    assert_eq!(opencode_from_list("").source, "reserva");
}

#[test]
fn hermes_le_padrao_provedor_apelidos_e_niveis_de_raciocinio() {
    let c = hermes_from(Some(HERMES_YAML), Some(HERMES_HELP));
    assert_eq!(c.default_model.as_deref(), Some("gpt-6-luna"));
    assert_eq!(c.models[0].model_provider.as_deref(), Some("openai-codex"));
    assert_eq!(c.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["gpt-6-luna", "gemma4", "sonnet"]);
    assert_eq!(c.models[1].label, "gemma4 (ollama-local/gemma4:26b)");
    assert_eq!(c.efforts, strings(&HERMES_RESERVA_ESFORCOS));
    let sem_nada = hermes_from(None, None);
    assert!(sem_nada.models.is_empty());
    assert_eq!(sem_nada.efforts.len(), 8);
}

fn claude_niveis() -> Vec<String> {
    strings(&["low", "medium", "high", "xhigh", "max", "ultracode", "ultrathink"])
}

// EffortGlyph.test.ts: "fills bars up to the current level and leaves max and workflow levels off the scale"
#[test]
fn barras_cheias_ate_o_nivel_atual_sem_max_e_niveis_de_fluxo() {
    assert_eq!(
        effort_glyph(&claude_niveis(), Some("xhigh"), &["ultrathink"]),
        Some(EffortGlyph { count: 4, filled: 4, special: None, label: "Muito alto".into() })
    );
}

// EffortGlyph.test.ts: "names max instead of drawing it" e "names Ultracode and Ultrathink…"
#[test]
fn max_e_niveis_de_fluxo_viram_nome() {
    assert_eq!(effort_glyph(&claude_niveis(), Some("max"), &["ultrathink"]).unwrap().special.as_deref(), Some("Máximo"));
    assert_eq!(effort_glyph(&claude_niveis(), Some("ultracode"), &["ultrathink"]).unwrap().special.as_deref(), Some("Ultracode"));
    assert_eq!(effort_glyph(&claude_niveis(), Some("ultrathink"), &["ultrathink"]).unwrap().special.as_deref(), Some("Ultrathink"));
}

// EffortGlyph.test.ts: "draws the lowest level as one bar, and an off level as none"
#[test]
fn nivel_mais_baixo_e_uma_barra_e_desligado_nenhuma() {
    assert_eq!(effort_glyph(&claude_niveis(), Some("low"), &["ultrathink"]).map(|g| (g.count, g.filled)), Some((4, 1)));
    assert_eq!(effort_glyph(&claude_niveis(), Some("medium"), &["ultrathink"]).map(|g| (g.count, g.filled)), Some((4, 2)));
    assert_eq!(
        effort_glyph(&strings(&["off", "low", "high"]), Some("off"), &[]),
        Some(EffortGlyph { count: 2, filled: 0, special: None, label: "Nenhum".into() })
    );
}

// EffortGlyph.test.ts: "falls back to the word when the value is unknown or the scale is too short or long"
#[test]
fn sem_barras_quando_o_nivel_e_desconhecido_ou_a_escala_nao_cabe() {
    assert_eq!(effort_glyph(&claude_niveis(), Some("unknown"), &[]), None);
    assert_eq!(effort_glyph(&strings(&["high"]), Some("high"), &[]), None);
    let oito: Vec<String> = (0..8).map(|i| format!("level{i}")).collect();
    assert_eq!(effort_glyph(&oito, Some("level0"), &[]), None);
    assert_eq!(effort_glyph(&claude_niveis(), None, &[]), None);
}

// EffortGlyph.test.ts: "rises by one whole-pixel step and ends at full height"
#[test]
fn barras_sobem_em_passos_inteiros_ate_a_altura_cheia() {
    for count in 3..=7 {
        let alturas = effort_bar_heights(count, 12);
        assert_eq!(alturas.len(), count);
        assert_eq!(*alturas.last().unwrap(), 12);
        let passos: std::collections::HashSet<i64> = alturas.windows(2).map(|w| w[1] as i64 - w[0] as i64).collect();
        assert_eq!(passos.len(), 1, "{alturas:?}");
        assert!(*passos.iter().next().unwrap() > 0);
    }
}

#[test]
fn nomes_com_versao_em_todos_os_formatos() {
    assert_eq!(versioned_label("claude-opus-5-5", "opus"), "Opus 5.5");
    assert_eq!(versioned_label("claude-fable-5-2[1m]", "Fable"), "Fable 5.2 · 1M");
    assert_eq!(versioned_label("claude-sonnet-5", ""), "Sonnet 5");
    assert_eq!(versioned_label("claude-haiku-4-5", "Haiku"), "Haiku 4.5");
    assert_eq!(versioned_label("opus", ""), "Opus 5.5");
    assert_eq!(versioned_label("gpt-6.1-sol", "GPT-6.1-Sol"), "GPT-6.1-Sol");
    let mut outra = claude_from_help(CLAUDE_HELP, None);
    apply_account_models(&mut outra, r#"{"additionalModelOptionsCache":[{"value":"claude-fable-5-1[1m]","label":"Fable","description":"Fable 5.1 · Most capable"}]}"#);
    assert_eq!(outra.models.iter().find(|m| m.id == "fable").map(|m| m.label.as_str()), Some("Fable 5.2"), "o apelido não herda a versão do extra");
    assert_eq!(outra.models[0].label, "Fable 5.1 · 1M");
    let mut catalog = claude_from_help(CLAUDE_HELP, None);
    apply_account_models(
        &mut catalog,
        r#"{"additionalModelOptionsCache":{"value":"claude-fable-5-2[1m]","label":"Fable","description":"Fable 5.2 — Most capable"}}"#,
    );
    assert_eq!(catalog.models[0].id, "claude-fable-5-2[1m]");
    assert_eq!(catalog.models[0].label, "Fable 5.2 · 1M");
    // Regressão v0.0.7: o apelido repetia "Fable 5.2 · 1M" e o seletor mostrava dois itens iguais.
    assert_eq!(catalog.models.iter().find(|m| m.id == "fable").map(|m| m.label.as_str()), Some("Fable 5.2"));
    let labels: Vec<&str> = catalog.models.iter().map(|m| m.label.as_str()).collect();
    let unique: std::collections::HashSet<&&str> = labels.iter().collect();
    assert_eq!(unique.len(), labels.len(), "rótulos repetidos no seletor: {labels:?}");
}

#[test]
fn nomes_dos_esforcos_em_portugues() {
    assert_eq!(effort_label("xhigh"), "Muito alto");
    assert_eq!(effort_label("minimal"), "Mínimo");
    assert_eq!(effort_label("turbo"), "Turbo");
}

#[test]
#[ignore = "lê as fontes locais deste computador (roda os CLIs)"]
fn catalogos_reais_deste_computador() {
    let var = |n: &str| PathBuf::from(std::env::var_os(n).unwrap_or_default());
    let codex = std::fs::read_dir(var("LOCALAPPDATA").join("OpenAI/Codex/bin"))
        .ok()
        .and_then(|d| d.filter_map(|e| Some(e.ok()?.path().join("codex.exe"))).find(|p| p.is_file()))
        .unwrap_or_default();
    for (p, exe) in [
        (Provider::Codex, codex),
        (Provider::ClaudeCode, var("APPDATA").join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")),
        (Provider::OpenCode, var("LOCALAPPDATA").join("Programs/@opencodedesktop/resources/opencode-cli.exe")),
        (Provider::Hermes, var("LOCALAPPDATA").join("hermes/bin/hermes.exe")),
    ] {
        let c = load(p, &exe);
        eprintln!(
            "[{p:?}] fonte={} modelos={} ({}) padrão={:?}/{:?} esforços={:?}",
            c.source,
            c.models.len(),
            c.models.iter().take(4).map(|m| m.id.as_str()).collect::<Vec<_>>().join(", "),
            c.default_model,
            c.default_effort,
            c.efforts
        );
        assert_ne!(c.source, "reserva", "{p:?} caiu na reserva");
    }
}
