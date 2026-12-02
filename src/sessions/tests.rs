//! Testes do motor de sessões: parsers de cada CLI, argumentos, fluxo de eventos e processos de verdade.

use super::*;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

// Linhas reais capturadas em 18/11/2026 de Claude Code 2.1.283, Codex 0.169.0-alpha, OpenCode 2.1.1 e Hermes 0.22.4,
// numa pasta temporária vazia. Só foram trocados o caminho da pasta (`C:\proj`) e cortados campos que não entram aqui
// (lista de ferramentas, assinatura do pensamento). As marcadas "derivada" seguem o formato real, com o campo alterado.

const CLAUDE_INIT: &str = r##"{"type":"system","subtype":"init","cwd":"C:\\proj","session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","tools":["Bash","Edit","Read","Write"],"model":"claude-opus-5-5","permissionMode":"plan","claude_code_version":"2.1.283","uuid":"676aa8d9-7e2e-4a47-b4a1-b876f7cb6f62"}"##;
const CLAUDE_TEXTO: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"ok"}},"session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","parent_tool_use_id":null,"uuid":"9090e7a0-3792-4780-ac83-f6e7457c42ba"}"##;
const CLAUDE_PENSAMENTO: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"","estimated_tokens":50}},"session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","parent_tool_use_id":null,"uuid":"613a8017-38ed-4240-94d9-dc29824907fc","thinking_display":"updates"}"##;
const CLAUDE_LIMITE: &str = r##"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"seven_day","isUsingOverage":false},"uuid":"6ed0675e-8b43-4a40-98a1-ab7ed33aad44","session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8"}"##;
const CLAUDE_STATUS: &str = r##"{"type":"system","subtype":"status","status":"requesting","session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","uuid":"b9a199a6-90d3-46a1-8928-ffe6cb0ddc2c"}"##;
const CLAUDE_MENSAGEM_REPETIDA: &str = r##"{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_011Ch9eJvCgAtNS9MpspHAxp","type":"message","role":"assistant","content":[{"type":"text","text":"ok"}],"stop_reason":null,"usage":{"input_tokens":2,"cache_creation_input_tokens":28961,"cache_read_input_tokens":15432,"output_tokens":8}},"parent_tool_use_id":null,"session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","uuid":"29f13a94-0b37-4437-8664-e7887bd1ed5c"}"##;
const CLAUDE_FERRAMENTA: &str = r##"{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_011Ch9eUdcKNA7tGvVqfWBFy","type":"message","role":"assistant","content":[{"type":"tool_use","id":"toolu_012kqiVuZ2AGtFUyZqRGxhyv","name":"Write","input":{"file_path":"C:\\proj\\nota.txt","content":"olá mundo"},"caller":{"type":"direct"}}],"stop_reason":null,"usage":{"input_tokens":2,"cache_creation_input_tokens":29202,"cache_read_input_tokens":15557,"output_tokens":16}},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","uuid":"15801260-a5ba-4cb0-99c6-a604169f4d21"}"##;
const CLAUDE_ARQUIVO_GRAVADO: &str = r##"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_012kqiVuZ2AGtFUyZqRGxhyv","type":"tool_result","content":"File created successfully at: C:\\proj\\nota.txt (file state is current in your context — no need to Read it back)"}]},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","uuid":"70cf07dd-e86f-4ec9-a842-44b5446358cf","tool_use_result":{"type":"create","filePath":"C:\\proj\\nota.txt","content":"olá mundo","structuredPatch":[],"originalFile":null,"userModified":false}}"##;
const CLAUDE_LEITURA: &str = r##"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_01","type":"tool_result","content":"1\tolá"}]},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","uuid":"70cf07dd-e86f-4ec9-a842-44b5446358d0","tool_use_result":{"type":"text","file":{"filePath":"C:\\proj\\nota.txt","content":"olá","numLines":1}}}"##;
const CLAUDE_RESULTADO: &str = r##"{"duration_api_ms":5308,"stop_reason":"end_turn","session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","total_cost_usd":0.25037719999999997,"usage":{"input_tokens":4,"cache_creation_input_tokens":29379,"cache_read_input_tokens":60316,"output_tokens":114,"output_tokens_details":{"thinking_tokens":0},"service_tier":"standard"},"permission_denials":[],"terminal_reason":"completed","is_error":false,"num_turns":2,"subtype":"success","result":"feito","type":"result","duration_ms":14739,"uuid":"90da2e09-4a1f-43b9-bb18-cd5a3207432d"}"##;
// derivada do resultado real: is_error verdadeiro, subtype de erro e uma permissão negada
const CLAUDE_RESULTADO_COM_ERRO: &str = r##"{"total_cost_usd":0.01,"usage":{"input_tokens":3,"cache_creation_input_tokens":0,"cache_read_input_tokens":10,"output_tokens":7},"permission_denials":[{"tool_name":"Write","tool_use_id":"toolu_01","tool_input":{"file_path":"C:\\proj\\nota.txt","content":"x"}}],"is_error":true,"subtype":"error_during_execution","result":"Falhou no meio","type":"result","session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d"}"##;
// derivada da resposta real do CLI sem login: mensagem `assistant` com modelo sintético
const CLAUDE_SINTETICA: &str = r##"{"type":"assistant","message":{"model":"<synthetic>","role":"assistant","content":[{"type":"text","text":"Not logged in · Please run /login"}]},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d"}"##;
// derivada do `text_delta` real, com `parent_tool_use_id` de um subagente
const CLAUDE_SUBAGENTE: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"texto do subagente"}},"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","parent_tool_use_id":"toolu_01","uuid":"9090e7a0-3792-4780-ac83-f6e7457c42ba"}"##;

const CODEX_INICIO: &str = r##"{"type":"thread.started","thread_id":"01a1ec99-6968-7e20-a8ba-747fde630243"}"##;
const CODEX_TURNO: &str = r##"{"type":"turn.started"}"##;
const CODEX_MENSAGEM: &str = r##"{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"Vou criar `nota.txt`."}}"##;
const CODEX_COMANDO: &str = r##"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"\"C:\\\\Windows\\\\System32\\\\WindowsPowerShell\\\\v1.0\\\\powershell.exe\" -Command '$nota = Join-Path (Get-Location) '\"'nota.txt'\n[System.IO.File]::WriteAllText(\"'$nota, '\"'olá mundo')\"","aggregated_output":"","exit_code":null,"status":"in_progress"}}"##;
const CODEX_COMANDO_FIM: &str = r##"{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"x","aggregated_output":"","exit_code":0,"status":"completed"}}"##;
const CODEX_FIM: &str = r##"{"type":"turn.completed","usage":{"input_tokens":47984,"cached_input_tokens":38784,"cache_write_input_tokens":0,"output_tokens":104,"reasoning_output_tokens":0}}"##;
// derivadas: o formato documentado do SDK do Codex para edições (não apareceu nas capturas, o Codex escreveu por PowerShell)
const CODEX_EDICAO: &str = r##"{"type":"item.completed","item":{"id":"item_3","type":"file_change","changes":[{"path":"C:\\proj\\src\\a.rs","kind":"update"},{"path":"C:\\proj\\novo.txt","kind":"add"}],"status":"completed"}}"##;
const CODEX_FALHA: &str = r##"{"type":"turn.failed","error":{"message":"You've hit your usage limit."}}"##;
const CODEX_ERRO: &str = r##"{"type":"error","message":"Reconnecting... 1/5"}"##;

const OPENCODE_ETAPA: &str = r##"{"type":"step_start","timestamp":1794970873634,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"id":"prt_1ec99ef21001eVDy4cH1SsD3h3","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec99e53e001ybCQ3Qq8BfK44s","type":"step-start"}}"##;
const OPENCODE_TEXTO: &str = r##"{"type":"text","timestamp":1794970896679,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"id":"prt_1ec9a3ea0001acfqMkCMEQZbTN_text-0","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec9a3ea0001acfqMkCMEQZbTN","type":"text","text":"feito","time":{"start":1794970893999,"end":1794970896679}}}"##;
const OPENCODE_FERRAMENTA: &str = r##"{"type":"tool_use","timestamp":1794970893969,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"partID":"prt_1ec9a3d96001t9Qi8oYHMUrXe4","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec9a30ec001pCM6139BQ74bMl","type":"tool","id":"chatcmpl-tool-873e81aa0fc1d062","tool":"write","state":{"status":"completed","input":{"path":"C:\\proj\\nota.txt","content":"olá mundo"},"output":"Created file successfully: nota.txt","title":"write","time":{"start":1794970893718,"end":1794970893969}}}}"##;
const OPENCODE_USO: &str = r##"{"type":"step_finish","timestamp":1794970893971,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"id":"prt_1ec9a3e93001bc33inhIDahRMv","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec9a30ec001pCM6139BQ74bMl","type":"step-finish","reason":"tool-calls","cost":0,"tokens":{"input":4993,"output":45,"reasoning":160,"cache":{"read":17920,"write":0}}}}"##;
const OPENCODE_ERRO: &str = r##"{"type":"error","timestamp":1794970812458,"sessionID":"ses_e1366fff4ffevRRsZvsqbC1CV1","error":{"type":"unknown","message":"Agent not found: \"zzz\""}}"##;

const HERMES_INICIO: &str = r##"{"type": "system", "subtype": "init", "model": "", "session_id": "", "timestamp": 1794970900255}"##;
const HERMES_FERRAMENTA: &str = r##"{"type": "tool_use", "name": "write_file", "tool_call_id": "call_6c0f153ca0894f499d851b88816040b6", "input": {"content": "olá mundo.", "path": "nota.txt"}, "timestamp": 1794970906752}"##;
const HERMES_RESULTADO_FERRAMENTA: &str = r##"{"type": "tool_result", "name": "write_file", "tool_call_id": "call_6c0f153ca0894f499d851b88816040b6", "output": "{\"bytes_written\": 11, \"dirs_created\": true, \"verified\": true, \"resolved_path\": \"C:\\\\proj\\\\nota.txt\", \"files_modified\": [\"C:\\\\proj\\\\nota.txt\"]}", "duration_ms": 3463, "is_error": false, "timestamp": 1794970910216}"##;
const HERMES_TEXTO: &str = r##"{"type": "text", "text": "\n\nfeito", "timestamp": 1794970916669}"##;
const HERMES_FIM: &str = r##"{"type": "result", "session_id": "local-0197aa8f345c014f3d61a6203a76d0fd40f9003bbe4a48bc1324516171d1211c", "exit_code": 0, "text": "feito", "tokens": {"input": 27183, "output": 157, "total": 27340, "cache_read": 17664, "cache_write": 0}, "duration_ms": 16656, "timestamp": 1794970916912}"##;

fn pedido(provider: Provider) -> Request {
    Request::new(provider, PathBuf::from("cli.exe"), "oi", PathBuf::from("C:\\proj"))
}

fn contem_sequencia(args: &[OsString], sequencia: &[&str]) -> bool {
    let texto: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    texto.windows(sequencia.len()).any(|janela| janela.iter().zip(sequencia).all(|(a, b)| a == b))
}

// ----- Claude Code

#[test]
fn claude_o_inicio_da_sessao_traz_o_id() {
    assert_eq!(parse_claude_line(CLAUDE_INIT), vec![Event::Started { session_id: "2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8".into() }]);
}

#[test]
fn claude_o_texto_vem_em_pedacos_pelo_streaming() {
    assert_eq!(parse_claude_line(CLAUDE_TEXTO), vec![Event::Text("ok".into())]);
}

#[test]
fn claude_pensamento_limite_de_uso_e_status_nao_viram_evento() {
    for linha in [CLAUDE_PENSAMENTO, CLAUDE_LIMITE, CLAUDE_STATUS, "", "texto solto que não é JSON", "{quebrado"] {
        assert_eq!(parse_claude_line(linha), vec![], "{linha}");
    }
}

#[test]
fn claude_a_mensagem_completa_nao_repete_o_texto_ja_transmitido() {
    // v0.0.7: a mensagem completa passou a trazer o contexto em uso (de propósito); o texto continua sem repetir.
    assert_eq!(
        parse_claude_line(CLAUDE_MENSAGEM_REPETIDA),
        vec![Event::Context { model: "claude-opus-5-5".into(), used: 2 + 28961 + 15432 }]
    );
}

#[test]
fn claude_chamada_de_ferramenta_mostra_o_arquivo() {
    assert_eq!(
        parse_claude_line(CLAUDE_FERRAMENTA),
        vec![
            Event::Tool { name: "Write".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false },
            Event::Context { model: "claude-opus-5-5".into(), used: 2 + 29202 + 15557 },
        ]
    );
}

#[test]
fn claude_arquivo_gravado_vira_mudanca_de_arquivo_e_leitura_nao() {
    assert_eq!(parse_claude_line(CLAUDE_ARQUIVO_GRAVADO), vec![Event::FileChange { path: "C:\\proj\\nota.txt".into() }]);
    assert_eq!(parse_claude_line(CLAUDE_LEITURA), vec![]);
}

#[test]
fn claude_o_resultado_soma_o_cache_na_entrada_e_traz_o_custo() {
    assert_eq!(
        parse_claude_line(CLAUDE_RESULTADO),
        vec![
            Event::Usage { input_tokens: 4 + 29379 + 60316, output_tokens: 114, cost_usd: Some(0.25037719999999997), details: Some(TokenDetails {
                uncached: Some(4), cache_read: Some(60316), cache_write: Some(29379), reasoning: Some(0),
            }) },
            Event::Done { ok: true, summary: "feito".into() },
        ]
    );
}

#[test]
fn claude_resultado_com_erro_vira_erro_permissao_negada_e_fim_sem_sucesso() {
    let eventos = parse_claude_line(CLAUDE_RESULTADO_COM_ERRO);
    assert_eq!(eventos.len(), 4, "{eventos:?}");
    assert_eq!(eventos[0], Event::Usage { input_tokens: 13, output_tokens: 7, cost_usd: Some(0.01), details: Some(TokenDetails {
        uncached: Some(3), cache_read: Some(10), cache_write: Some(0), reasoning: None,
    }) });
    assert_eq!(eventos[1], Event::Tool { name: "Negado: Write".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false });
    assert_eq!(eventos[2], Event::Error("Falhou no meio".into()));
    assert_eq!(eventos[3], Event::Done { ok: false, summary: "Falhou no meio".into() });
}

#[test]
fn claude_resposta_sintetica_do_cli_aparece_como_texto() {
    assert_eq!(parse_claude_line(CLAUDE_SINTETICA), vec![Event::Text("Not logged in · Please run /login".into())]);
}

#[test]
fn claude_texto_de_subagente_nao_entra_na_resposta() {
    assert_eq!(parse_claude_line(CLAUDE_SUBAGENTE), vec![]);
}

// Recortes reais do Claude Code 2.1.283 (18/11/2026), com ids trocados.
const CLAUDE_LIMITE_COM_USO: &str = r##"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1795500000,"rateLimitType":"seven_day","overageStatus":"rejected","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.1,"resetsAt":1795500000}}},"uuid":"u","session_id":"s"}"##;
const CLAUDE_PENSANDO: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Vou ler o README."}},"session_id":"s","parent_tool_use_id":null}"##;
const CLAUDE_TAREFAS: &str = r##"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"tool_use","id":"t1","name":"TodoWrite","input":{"todos":[{"content":"Ler o código","status":"completed","activeForm":"Lendo"},{"content":"Escrever o teste","status":"in_progress","activeForm":"Escrevendo"}]}}]},"parent_tool_use_id":null,"session_id":"s"}"##;
const CLAUDE_RESULTADO_POR_MODELO: &str = r##"{"type":"result","subtype":"success","is_error":false,"result":"ok","total_cost_usd":0.018,"usage":{"input_tokens":2,"cache_creation_input_tokens":3667,"cache_read_input_tokens":28079,"output_tokens":4},"modelUsage":{"claude-sonnet-5-5":{"inputTokens":2,"outputTokens":4,"cacheReadInputTokens":28079,"cacheCreationInputTokens":3667,"costUSD":0.0175199,"contextWindow":200000,"maxOutputTokens":128000}},"session_id":"s"}"##;

#[test]
fn claude_limite_com_uso_vira_janela_em_percentual() {
    assert_eq!(
        parse_claude_line(CLAUDE_LIMITE_COM_USO),
        vec![Event::RateLimit { window: "seven_day".into(), pct: 10.0, resets_at: 1795500000 }]
    );
}

#[test]
fn claude_pensamento_com_texto_vira_raciocinio() {
    assert_eq!(parse_claude_line(CLAUDE_PENSANDO), vec![Event::Thinking("Vou ler o README.".into())]);
}

#[test]
fn claude_ask_user_question_vira_pergunta_para_a_pessoa() {
    let linha = r##"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"tool_use","id":"q1","name":"AskUserQuestion","input":{"questions":[{"question":"Qual banco?","header":"Banco","multiSelect":false,"options":[{"label":"SQLite","description":"local"},{"label":"Postgres","description":"servidor"}]}]}}]},"parent_tool_use_id":null,"session_id":"s"}"##;
    let eventos = parse_claude_line(linha);
    let Some(Event::Question(perguntas)) = eventos.iter().find(|e| matches!(e, Event::Question(_))) else { panic!("sem pergunta: {eventos:?}") };
    assert_eq!(perguntas.len(), 1);
    assert_eq!(perguntas[0].question, "Qual banco?");
    assert_eq!(perguntas[0].options.len(), 2);
}

#[test]
fn claude_todowrite_vira_lista_de_tarefas() {
    let eventos = parse_claude_line(CLAUDE_TAREFAS);
    assert_eq!(
        eventos[1],
        Event::Todo(vec![
            TodoItem { text: "Ler o código".into(), status: "completed".into() },
            TodoItem { text: "Escrever o teste".into(), status: "in_progress".into() },
        ])
    );
}

#[test]
fn claude_resultado_traz_uso_por_modelo_com_a_janela_de_contexto() {
    let eventos = parse_claude_line(CLAUDE_RESULTADO_POR_MODELO);
    let Some(Event::Models(list)) = eventos.iter().find(|e| matches!(e, Event::Models(_))) else { panic!("{eventos:?}") };
    assert_eq!(list[0].model, "claude-sonnet-5-5");
    assert_eq!(list[0].context_window, 200000);
    assert_eq!(list[0].input_tokens, 2 + 28079 + 3667);
    assert!(matches!(eventos.last(), Some(Event::Done { ok: true, .. })));
}

#[test]
fn conta_do_claude_e_imagens_chegam_ao_processo() {
    let mut req = pedido(Provider::ClaudeCode);
    req.extra_env.push(("CLAUDE_CONFIG_DIR".into(), "C:/contas/sett".into()));
    req.images.push(PathBuf::from("C:/img/tela.png"));
    assert!(build_env(&req).contains(&("CLAUDE_CONFIG_DIR".to_string(), "C:/contas/sett".to_string())));
    assert!(req.effective_prompt().contains("C:/img/tela.png"), "no Claude o caminho vai no pedido");
    let mut codex = pedido(Provider::Codex);
    codex.images.push(PathBuf::from("C:/img/tela.png"));
    let args = build_args(&codex);
    assert!(args.iter().any(|a| a == "--image=C:/img/tela.png"));
    assert_eq!(args.last().map(|a| a.to_string_lossy().into_owned()), Some("-".into()), "o stdin continua no fim");
    assert!(!codex.effective_prompt().contains("tela.png"), "no Codex a imagem vai pela flag");
}

#[test]
fn codex_raciocinio_e_lista_de_tarefas() {
    let r = r#"{"type":"item.completed","item":{"id":"i1","type":"reasoning","text":"Preciso ver o teste."}}"#;
    assert_eq!(parse_codex_line(r), vec![Event::Thinking("Preciso ver o teste.\n\n".into())]);
    let t = r#"{"type":"item.updated","item":{"id":"i2","type":"todo_list","items":[{"text":"Ler","completed":true},{"text":"Corrigir","completed":true}]}}"#;
    assert!(matches!(&parse_codex_line(t)[..], [Event::Todo(list)] if list.iter().all(|i| i.status == "completed")));
    let t = r#"{"type":"item.started","item":{"id":"i2","type":"todo_list","items":[{"text":"Ler","completed":true},{"text":"Corrigir","completed":false}]}}"#;
    assert_eq!(
        parse_codex_line(t),
        vec![Event::Todo(vec![TodoItem { text: "Ler".into(), status: "completed".into() }, TodoItem { text: "Corrigir".into(), status: "pending".into() }])]
    );
}

// ----- Codex

#[test]
fn codex_o_inicio_da_thread_traz_o_id() {
    assert_eq!(parse_codex_line(CODEX_INICIO), vec![Event::Started { session_id: "01a1ec99-6968-7e20-a8ba-747fde630243".into() }]);
    assert_eq!(parse_codex_line(CODEX_TURNO), vec![]);
}

#[test]
fn codex_mensagem_do_agente_vira_texto_inteiro() {
    assert_eq!(parse_codex_line(CODEX_MENSAGEM), vec![Event::Text("Vou criar `nota.txt`.".into())]);
}

#[test]
fn codex_comando_aparece_sem_o_envelope_do_powershell_e_so_ao_comecar() {
    let eventos = parse_codex_line(CODEX_COMANDO);
    assert_eq!(eventos.len(), 1);
    match &eventos[0] {
        Event::Tool { name, detail, .. } => {
            assert_eq!(name, "Comando");
            assert!(detail.starts_with("$nota = Join-Path (Get-Location)"), "{detail}");
            assert!(!detail.contains("powershell.exe"), "{detail}");
            assert!(!detail.contains('\n'));
        }
        outro => panic!("{outro:?}"),
    }
    assert_eq!(parse_codex_line(CODEX_COMANDO_FIM), vec![]);
}

#[test]
fn codex_o_fim_do_turno_traz_o_uso_sem_somar_o_cache_de_novo() {
    assert_eq!(
        parse_codex_line(CODEX_FIM),
        vec![
            Event::Usage { input_tokens: 47984, output_tokens: 104, cost_usd: None, details: Some(TokenDetails {
                uncached: Some(9200), cache_read: Some(38784), cache_write: Some(0), reasoning: Some(0),
            }) },
            Event::Done { ok: true, summary: String::new() },
        ]
    );
}

#[test]
fn codex_edicao_de_arquivos_lista_cada_caminho() {
    assert_eq!(
        parse_codex_line(CODEX_EDICAO),
        vec![Event::FileChange { path: "C:\\proj\\src\\a.rs".into() }, Event::FileChange { path: "C:\\proj\\novo.txt".into() }]
    );
    let falhou = CODEX_EDICAO.replace("\"completed\"}}", "\"failed\"}}");
    assert_eq!(parse_codex_line(&falhou), vec![]);
}

#[test]
fn codex_turno_que_falhou_vira_erro_e_fim_sem_sucesso() {
    assert_eq!(
        parse_codex_line(CODEX_FALHA),
        vec![Event::Error("You've hit your usage limit.".into()), Event::Done { ok: false, summary: "You've hit your usage limit.".into() }]
    );
    assert_eq!(parse_codex_line(CODEX_ERRO), vec![Event::Error("Reconnecting... 1/5".into())]);
}

// ----- OpenCode

#[test]
fn opencode_inicio_etapa_e_texto() {
    assert_eq!(parse_opencode_line(OPENCODE_ETAPA), vec![Event::Started { session_id: "ses_e13661c1cffeqYYNKo2V3QA3qC".into() }]);
    assert_eq!(parse_opencode_line(OPENCODE_TEXTO), vec![Event::Text("feito".into())]);
}

#[test]
fn opencode_ferramenta_de_escrita_vira_chamada_e_mudanca_de_arquivo() {
    assert_eq!(
        parse_opencode_line(OPENCODE_FERRAMENTA),
        vec![
            Event::Tool { name: "write".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false },
            Event::FileChange { path: "C:\\proj\\nota.txt".into() },
        ]
    );
}

#[test]
fn opencode_fim_de_etapa_soma_cache_na_entrada_e_raciocinio_na_saida() {
    assert_eq!(
        parse_opencode_line(OPENCODE_USO),
        vec![Event::Usage {
            input_tokens: 4993 + 17920,
            output_tokens: 45 + 160,
            cost_usd: None,
            details: Some(TokenDetails { uncached: Some(4993), cache_read: Some(17920), cache_write: None, reasoning: Some(160) }),
        }]
    );
}

#[test]
fn opencode_erro_traz_a_mensagem() {
    assert_eq!(parse_opencode_line(OPENCODE_ERRO), vec![Event::Error("Agent not found: \"zzz\"".into())]);
}

// ----- Hermes

#[test]
fn hermes_o_inicio_vem_sem_id_e_o_id_so_aparece_no_resultado() {
    assert_eq!(parse_hermes_line(HERMES_INICIO), vec![]);
    let fim = parse_hermes_line(HERMES_FIM);
    assert_eq!(fim[0], Event::Started { session_id: "local-0197aa8f345c014f3d61a6203a76d0fd40f9003bbe4a48bc1324516171d1211c".into() });
    assert_eq!(fim[1], Event::Usage { input_tokens: 27183, output_tokens: 157, cost_usd: None, details: None });
    assert_eq!(fim[2], Event::Done { ok: true, summary: "feito".into() });
}

#[test]
fn hermes_ferramenta_texto_e_arquivos_modificados() {
    assert_eq!(parse_hermes_line(HERMES_FERRAMENTA), vec![Event::Tool { name: "write_file".into(), detail: "nota.txt".into(), output: String::new(), truncated: false }]);
    assert_eq!(parse_hermes_line(HERMES_TEXTO), vec![Event::Text("\n\nfeito".into())]);
    assert_eq!(parse_hermes_line(HERMES_RESULTADO_FERRAMENTA), vec![Event::FileChange { path: "C:\\proj\\nota.txt".into() }]);
}

#[test]
fn hermes_ignora_avisos_que_nao_sao_json() {
    assert_eq!(parse_hermes_line("Config ref '${env:GITHUB_TOKEN}': GITHUB_TOKEN is not set"), vec![]);
    assert_eq!(parse_hermes_line(""), vec![]);
}

#[test]
fn hermes_resultado_com_codigo_de_saida_diferente_de_zero_falha() {
    let falha = HERMES_FIM.replace("\"exit_code\": 0", "\"exit_code\": 1").replace("\"text\": \"feito\"", "\"text\": \"sem chave de API\"");
    let eventos = parse_hermes_line(&falha);
    assert_eq!(eventos[2], Event::Error("sem chave de API".into()));
    assert_eq!(eventos[3], Event::Done { ok: false, summary: "sem chave de API".into() });
}

// ----- Acesso, flags e pedido

#[test]
fn acesso_vira_as_flags_certas_do_claude_code() {
    let mut req = pedido(Provider::ClaudeCode);
    req.access = Access::ReadOnly;
    let leitura = build_args(&req);
    assert!(contem_sequencia(&leitura, &["--permission-mode", "dontAsk"]));
    assert!(contem_sequencia(&leitura, &["--allowedTools", "Read,Glob,Grep"]));
    assert!(contem_sequencia(&leitura, &["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]));
    req.access = Access::EditFiles;
    let edicao = build_args(&req);
    assert!(contem_sequencia(&edicao, &["--permission-mode", "acceptEdits"]));
    assert!(!contem_sequencia(&edicao, &["--allowedTools", "Read,Glob,Grep"]));
}

#[test]
fn acesso_vira_o_sandbox_certo_do_codex_e_a_retomada_usa_o_subcomando_resume() {
    let mut req = pedido(Provider::Codex);
    req.access = Access::ReadOnly;
    let novo = build_args(&req);
    assert!(contem_sequencia(&novo, &["exec", "--json", "--sandbox", "read-only", "--skip-git-repo-check"]));
    assert_eq!(novo.last().unwrap(), "-");
    req.access = Access::EditFiles;
    assert!(contem_sequencia(&build_args(&req), &["--sandbox", "workspace-write"]));
    req.resume = Some("01a1ec99".into());
    let retomada = build_args(&req);
    assert!(contem_sequencia(&retomada, &["exec", "resume", "--json"]));
    assert!(contem_sequencia(&retomada, &["-c", "sandbox_mode=\"workspace-write\""]));
    assert!(!retomada.iter().any(|a| a == "--sandbox"), "exec resume não aceita --sandbox");
    assert!(contem_sequencia(&retomada, &["01a1ec99", "-"]));
}

#[test]
fn acesso_vira_agente_ou_auto_no_opencode_e_ferramentas_no_hermes() {
    let mut req = pedido(Provider::OpenCode);
    req.access = Access::ReadOnly;
    assert!(contem_sequencia(&build_args(&req), &["--agent", "plan"]));
    req.access = Access::EditFiles;
    let edicao = build_args(&req);
    assert!(edicao.iter().any(|a| a == "--auto"));
    assert!(!edicao.iter().any(|a| a == "plan"));

    let mut req = pedido(Provider::Hermes);
    req.access = Access::ReadOnly;
    let leitura = build_args(&req);
    let ferramentas = |args: &[OsString]| {
        let i = args.iter().position(|a| a == "-t").unwrap();
        args[i + 1].to_string_lossy().into_owned()
    };
    assert!(!ferramentas(&leitura).split(',').any(|t| t == "file" || t == "terminal" || t == "code_execution"));
    req.access = Access::EditFiles;
    let edicao = build_args(&req);
    assert!(ferramentas(&edicao).split(',').any(|t| t == "file"));
    assert!(!ferramentas(&edicao).split(',').any(|t| t == "terminal" || t == "code_execution"));
    assert!(contem_sequencia(&edicao, &["--query-file", "-", "--format", "stream-json"]));
}

#[test]
fn grok_headless_usa_streaming_json_e_o_pedido_em_p() {
    let mut req = pedido(Provider::Grok);
    req.model = None;
    req.effort = Some("low".into());
    req.access = Access::EditFiles;
    let args = build_args(&req);
    let texto: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert!(contem_sequencia(&args, &["-p", "oi"]));
    assert!(contem_sequencia(&args, &["--no-auto-update", "--output-format", "streaming-json"]));
    assert!(contem_sequencia(&args, &["-m", "grok-4.7"]));
    assert!(contem_sequencia(&args, &["--effort", "low"]));
    assert!(contem_sequencia(&args, &["--permission-mode", "acceptEdits"]));
    assert!(contem_sequencia(&args, &["--max-turns", "24"]));
    assert!(texto.iter().any(|a| a == "--cwd"));
    req.plan = true;
    assert!(contem_sequencia(&build_args(&req), &["--permission-mode", "plan"]));
    req.plan = false;
    req.resume = Some("sessao-1".into());
    req.model = Some("grok-4".into());
    assert!(contem_sequencia(&build_args(&req), &["--resume", "sessao-1"]));
    assert!(contem_sequencia(&build_args(&req), &["-m", "grok-4"]));
}

#[test]
fn grok_streaming_json_vira_texto_ferramenta_e_fim() {
    let fixture = include_str!("../../tests/fixtures/grok-streaming.jsonl");
    let mut events = Vec::new();
    for line in fixture.lines().take(6) {
        events.extend(parse_grok_line(line));
    }
    assert!(events.iter().any(|e| matches!(e, Event::Text(t) if t == "ok")));
    assert!(events.iter().any(|e| matches!(e, Event::Thinking(t) if t == "Analisando.")));
    assert!(events.iter().any(|e| matches!(e, Event::Tool { name, .. } if name == "read_file")));
    assert!(events.iter().any(|e| matches!(e, Event::FileChange { path } if path == "src/lib.rs")));
    assert!(events.iter().any(|e| matches!(e, Event::Started { session_id } if session_id == "sessao-teste")));
    assert!(events.iter().any(|e| matches!(e, Event::Usage { input_tokens: 11, output_tokens: 2, cost_usd: Some(c), .. } if (*c - 0.01).abs() < 1e-9)));
    assert!(matches!(events.last(), Some(Event::Done { ok: true, .. })));
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Usage { .. })).count(), 1, "a linha usage do meio não conta de novo");
    let erro = parse_grok_line(fixture.lines().nth(6).unwrap());
    assert!(matches!(erro.last(), Some(Event::Done { ok: false, .. })));
    let recusa = parse_grok_line(fixture.lines().nth(7).unwrap());
    assert!(matches!(recusa.last(), Some(Event::Done { ok: false, .. })));
    assert!(parse_grok_line(r#"{"type":"available_commands","tools":[]}"#).is_empty());
}

#[test]
fn modelo_retomada_e_isolamento_chegam_a_cada_cli() {
    for provider in [Provider::ClaudeCode, Provider::Codex, Provider::OpenCode, Provider::Hermes] {
        let mut req = pedido(provider);
        req.model = Some("modelo-x".into());
        req.resume = Some("sessao-1".into());
        req.isolated = true;
        req.model_provider = Some("provedor-y".into());
        let args = build_args(&req);
        let texto: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(
            texto.iter().any(|a| a == "provedor-y"),
            provider == Provider::Hermes,
            "{provider:?}: só o Hermes recebe --provider: {texto:?}"
        );
        assert!(texto.iter().any(|a| a == "modelo-x"), "{provider:?} sem modelo: {texto:?}");
        assert!(texto.iter().any(|a| a == "sessao-1"), "{provider:?} sem retomada: {texto:?}");
        let isolamento = match provider {
            Provider::ClaudeCode => "--strict-mcp-config",
            Provider::Codex => "--ignore-user-config",
            Provider::OpenCode => "--standalone",
            Provider::Hermes => "--safe-mode",
            Provider::Grok => "\0",
        };
        assert!(texto.iter().any(|a| a == isolamento), "{provider:?} sem {isolamento}: {texto:?}");
        req.isolated = false;
        assert!(!build_args(&req).iter().any(|a| a == isolamento), "{provider:?} isolou sem pedir");
    }
}

#[test]
fn esforco_vira_a_flag_de_cada_cli_e_o_opencode_ignora() {
    let esperado = [
        (Provider::ClaudeCode, vec!["--effort", "high"]),
        (Provider::Codex, vec!["-c", "model_reasoning_effort=\"high\""]),
        (Provider::Hermes, vec!["--reasoning", "high"]),
    ];
    for (provider, flags) in esperado {
        let mut req = pedido(provider);
        req.effort = Some("high".into());
        assert!(contem_sequencia(&build_args(&req), &flags), "{provider:?}: {:?}", build_args(&req));
        req.effort = None;
        assert!(!contem_sequencia(&build_args(&req), &flags[..1]), "{provider:?} sem esforço");
    }
    let mut req = pedido(Provider::OpenCode);
    req.effort = Some("high".into());
    assert!(!build_args(&req).iter().any(|a| a == "high"), "o OpenCode não tem flag de esforço");
    // o retomar do Codex também aceita -c
    let mut req = pedido(Provider::Codex);
    req.resume = Some("abc".into());
    req.effort = Some("xhigh".into());
    assert!(contem_sequencia(&build_args(&req), &["-c", "model_reasoning_effort=\"xhigh\""]));
}

#[test]
fn esforco_com_caracteres_estranhos_e_ignorado() {
    for ruim in ["high\" --dangerously", "", "  ", "a b", "x;y"] {
        let mut req = pedido(Provider::Codex);
        req.effort = Some(ruim.into());
        let args: Vec<String> = build_args(&req).iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(!args.iter().any(|a| a.starts_with("model_reasoning_effort")), "{ruim:?}: {args:?}");
    }
}

#[test]
fn modo_planejar_usa_o_modo_do_cli_ou_a_instrucao_e_sempre_somente_leitura() {
    let mut req = pedido(Provider::ClaudeCode);
    req.plan = true;
    req.access = Access::EditFiles;
    let claude = build_args(&req);
    assert!(contem_sequencia(&claude, &["--permission-mode", "plan"]));
    assert!(!claude.iter().any(|a| a == "acceptEdits" || a == "dontAsk"));
    assert_eq!(req.effective_prompt(), "oi", "o Claude tem o modo no CLI: o pedido vai como está");

    let mut req = pedido(Provider::OpenCode);
    req.plan = true;
    req.access = Access::EditFiles;
    let opencode = build_args(&req);
    assert!(contem_sequencia(&opencode, &["--agent", "plan"]));
    assert!(!opencode.iter().any(|a| a == "--auto"));

    let mut req = pedido(Provider::Codex);
    req.plan = true;
    req.access = Access::EditFiles;
    assert!(contem_sequencia(&build_args(&req), &["--sandbox", "read-only"]));
    assert!(req.effective_prompt().starts_with(PLAN_INSTRUCTION) && req.effective_prompt().ends_with("oi"));

    let mut req = pedido(Provider::Hermes);
    req.plan = true;
    req.access = Access::EditFiles;
    let hermes = build_args(&req);
    let i = hermes.iter().position(|a| a == "-t").unwrap();
    assert!(!hermes[i + 1].to_string_lossy().split(',').any(|t| t == "file"));
    assert!(req.effective_prompt().starts_with(PLAN_INSTRUCTION));

    let sem_plano = pedido(Provider::Codex);
    assert_eq!(sem_plano.effective_prompt(), "oi");
}

#[test]
fn acesso_total_vira_bypass_no_claude_e_danger_full_access_no_codex() {
    let mut req = pedido(Provider::ClaudeCode);
    req.access = Access::Full;
    let claude = build_args(&req);
    assert!(contem_sequencia(&claude, &["--permission-mode", "bypassPermissions"]));
    assert!(!claude.iter().any(|a| a == "acceptEdits" || a == "dontAsk" || a == "--allowedTools"));

    let mut req = pedido(Provider::Codex);
    req.access = Access::Full;
    assert!(contem_sequencia(&build_args(&req), &["--sandbox", "danger-full-access"]));
    req.resume = Some("abc".into());
    let retomada = build_args(&req);
    assert!(contem_sequencia(&retomada, &["-c", "sandbox_mode=\"danger-full-access\""]));
    assert!(!retomada.iter().any(|a| a == "--sandbox"));

    let mut req = pedido(Provider::OpenCode);
    req.access = Access::Full;
    let opencode = build_args(&req);
    assert!(opencode.iter().any(|a| a == "--auto"));
    assert!(!opencode.iter().any(|a| a == "plan"));

    let mut req = pedido(Provider::Hermes);
    req.access = Access::Full;
    let hermes = build_args(&req);
    let i = hermes.iter().position(|a| a == "-t").unwrap();
    let tools = hermes[i + 1].to_string_lossy();
    assert!(tools.split(',').any(|t| t == "file"));
    assert!(tools.split(',').any(|t| t == "terminal"));
    assert!(tools.split(',').any(|t| t == "code_execution"));
}

#[test]
fn modo_criar_nao_forca_somente_leitura_e_antepoe_a_instrucao() {
    let mut req = pedido(Provider::Codex);
    req.create = true;
    req.access = Access::Full;
    assert_eq!(req.effective_access(), Access::Full);
    assert!(contem_sequencia(&build_args(&req), &["--sandbox", "danger-full-access"]));
    let texto = req.effective_prompt();
    assert!(texto.starts_with(CREATE_INSTRUCTION));
    assert!(texto.ends_with("oi"));
    req.plan = true;
    assert_eq!(req.effective_access(), Access::ReadOnly);
    assert!(req.effective_prompt().starts_with(PLAN_INSTRUCTION));
    assert!(!req.effective_prompt().contains("Modo Criar"));
}

#[test]
fn o_pedido_nunca_vai_na_linha_de_comando() {
    let longo = format!("aspas \"duplas\" 'simples' ação\nlinha dois {}", "x".repeat(60_000));
    for provider in [Provider::ClaudeCode, Provider::Codex, Provider::OpenCode, Provider::Hermes] {
        let mut req = pedido(provider);
        req.prompt = longo.clone();
        let total: usize = build_args(&req).iter().map(|a| a.len()).sum();
        assert!(total < 2_000, "{provider:?}: linha de comando com {total} bytes");
    }
}

#[test]
fn hermes_isolado_exige_modelo_e_provedor_porque_nao_le_o_perfil() {
    let aqui = std::env::current_exe().unwrap();
    let mut req = Request::new(Provider::Hermes, aqui, "oi", std::env::temp_dir());
    req.isolated = true;
    assert!(plan_for(&req).err().unwrap().to_string().contains("model"));
    req.model = Some("gpt-6-luna".into());
    assert!(plan_for(&req).is_err(), "só o modelo não basta: sem o provedor o Hermes cai no OpenRouter");
    req.model_provider = Some("openai-codex".into());
    assert!(plan_for(&req).is_ok());
    req.isolated = false;
    req.model = None;
    req.model_provider = None;
    assert!(plan_for(&req).is_ok(), "sem isolamento o Hermes usa o perfil do usuário");
}

#[test]
fn o_hermes_roda_em_utf8() {
    let env = build_env(&pedido(Provider::Hermes));
    assert!(env.contains(&("PYTHONUTF8".to_string(), "1".to_string())));
    assert!(!build_env(&pedido(Provider::Codex)).iter().any(|(k, _)| k == "PYTHONUTF8"));
}

#[test]
fn pedido_vazio_pasta_ou_programa_inexistentes_sao_recusados() {
    let aqui = std::env::current_exe().unwrap();
    let pasta = std::env::temp_dir();
    let mut req = Request::new(Provider::Codex, aqui.clone(), "   \n", pasta.clone());
    assert!(plan_for(&req).err().unwrap().to_string().contains("vazio"));
    req.prompt = "oi".into();
    req.cwd = pasta.join("rizoma-nao-existe-xyz");
    assert!(plan_for(&req).err().unwrap().to_string().contains("pasta"));
    req.cwd = pasta;
    req.exe = PathBuf::from("C:\\nao\\existe\\codex.exe");
    assert!(plan_for(&req).err().unwrap().to_string().contains("não encontrado"));
}

// ----- Motor: separação de blocos, Done único, processos de verdade

fn fluxo(blocks: bool) -> (Stream, Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    (Stream::new(tx, Box::new(|| {}), blocks), rx)
}

fn drena(rx: &Receiver<Event>) -> Vec<Event> {
    rx.try_iter().collect()
}

#[test]
fn blocos_de_texto_vem_separados_por_linha_em_branco_e_o_streaming_nao() {
    let (mut blocos, rx) = fluxo(true);
    blocos.push(Event::Text("Vou criar.".into()));
    blocos.push(Event::Tool { name: "Comando".into(), detail: String::new(), output: String::new(), truncated: false });
    blocos.push(Event::Text("feito".into()));
    assert_eq!(
        drena(&rx),
        vec![Event::Text("Vou criar.".into()), Event::Tool { name: "Comando".into(), detail: String::new(), output: String::new(), truncated: false }, Event::Text("\n\nfeito".into())]
    );
    let (mut pedacos, rx) = fluxo(false);
    pedacos.push(Event::Text("o".into()));
    pedacos.push(Event::Text("k".into()));
    assert_eq!(drena(&rx), vec![Event::Text("o".into()), Event::Text("k".into())]);
}

#[test]
fn so_o_primeiro_started_e_o_primeiro_done_passam_e_o_resumo_vazio_usa_a_ultima_resposta() {
    let (mut fluxo, rx) = fluxo(true);
    fluxo.push(Event::Started { session_id: "a".into() });
    fluxo.push(Event::Started { session_id: "b".into() });
    fluxo.push(Event::Text("primeira".into()));
    fluxo.push(Event::Text("resposta final  ".into()));
    fluxo.push(Event::Done { ok: true, summary: String::new() });
    fluxo.push(Event::Done { ok: false, summary: "de novo".into() });
    let eventos = drena(&rx);
    assert_eq!(eventos.iter().filter(|e| matches!(e, Event::Started { .. })).count(), 1);
    assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "resposta final".into() }));
    assert_eq!(eventos.iter().filter(|e| matches!(e, Event::Done { .. })).count(), 1);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn des_hex(texto: &str) -> Vec<u8> {
    (0..texto.len() / 2).map(|i| u8::from_str_radix(&texto[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

/// Processo filho dos testes de motor: o próprio executável de testes, no modo escolhido por `RIZOMA_SESSIONS_FILHO`.
/// Sem a variável, passa sem fazer nada.
#[test]
fn filho() {
    let modo = std::env::var("RIZOMA_SESSIONS_FILHO").unwrap_or_default();
    let eco = |bytes: &[u8]| {
        println!("ECO:{}", hex(bytes));
        std::io::stdout().flush().unwrap();
    };
    match modo.as_str() {
        "eco" => {
            let mut entrada = Vec::new();
            std::io::stdin().read_to_end(&mut entrada).unwrap();
            eco(&entrada);
        }
        "dorme" => {
            eco("começou".as_bytes());
            thread::sleep(Duration::from_secs(120));
        }
        "falha" => {
            eprintln!("Config ref 'X': ausente");
            eprintln!("erro simulado do filho");
            std::process::exit(3);
        }
        "texto" => eco("resposta final".as_bytes()),
        // Imita o Claude no modo ao vivo: responde ao `initialize` e, na mensagem do usuário, devolve quantos
        // `initialize` recebeu.
        "claude_vivo" => {
            println!();
            let mut inits = 0;
            for line in std::io::stdin().lock().lines() {
                let line = line.unwrap_or_default();
                if line.contains("\"initialize\"") {
                    inits += 1;
                    println!(r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"rizoma-init"}}}}"#);
                } else if line.contains("\"type\":\"user\"") {
                    println!(r#"{{"type":"system","subtype":"init","session_id":"s-vivo"}}"#);
                    println!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"inits={inits}","session_id":"s-vivo"}}"#);
                    std::io::stdout().flush().unwrap();
                    std::process::exit(0);
                }
                std::io::stdout().flush().unwrap();
            }
        }
        _ => {}
    }
}

#[test]
fn claude_enxuto_desliga_mcp_do_usuario_e_trafego_extra() {
    let mut req = pedido(Provider::ClaudeCode);
    assert!(!contem_sequencia(&build_args(&req), &["--strict-mcp-config"]), "padrão do Request carrega MCP");
    req.lean = true;
    assert!(contem_sequencia(&build_args(&req), &["--strict-mcp-config"]));
    assert!(build_env(&req).contains(&(CLAUDE_QUIET_ENV.0.to_string(), CLAUDE_QUIET_ENV.1.to_string())));
    assert!(!build_env(&pedido(Provider::Codex)).iter().any(|(k, _)| k == CLAUDE_QUIET_ENV.0), "só no Claude");
    req.isolated = true;
    let args = build_args(&req);
    assert_eq!(args.iter().filter(|a| *a == "--strict-mcp-config").count(), 1, "sem flag repetida");
}

// Bug da v0.1.3: a conta extra (`CLAUDE_CONFIG_DIR`) rodava sem os MCP do `~/.claude.json` do usuário.
#[test]
fn conta_extra_do_claude_recebe_os_mcp_do_usuario_no_turno() {
    let raiz = std::env::temp_dir().join(format!("rizoma-sessao-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let home = raiz.join("home");
    let conta = raiz.join("conta2");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&conta).unwrap();
    std::fs::write(home.join(".claude.json"), r#"{"mcpServers":{"rizoma-local":{"command":"rizoma.exe","args":["--mcp"]}}}"#).unwrap();
    let origens = crate::mcp::Origens { home, appdata: None, saida: raiz.join("saida") };
    let mut req = Request::new(Provider::ClaudeCode, PathBuf::from("claude.exe"), "oi", raiz.clone());
    assert_eq!(user_mcp_config(&req, &origens), None, "na conta Padrão o próprio Claude lê o ~/.claude.json");
    req.extra_env = vec![("CLAUDE_CONFIG_DIR".into(), conta.to_string_lossy().into_owned())];
    let arquivo = user_mcp_config(&req, &origens).expect("conta extra sem os MCP do usuário");
    assert!(std::fs::read_to_string(&arquivo).unwrap().contains("rizoma-local"));
    req.lean = true;
    assert_eq!(user_mcp_config(&req, &origens), None, "o modo enxuto continua sem MCP");
    req.lean = false;
    req.isolated = true;
    assert_eq!(user_mcp_config(&req, &origens), None);
    let mut codex = req.clone();
    codex.provider = Provider::Codex;
    codex.isolated = false;
    assert_eq!(user_mcp_config(&codex, &origens), None, "só o Claude");
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn processo_preaquecido_serve_so_para_o_mesmo_pedido() {
    let mut req = Request::new(Provider::ClaudeCode, std::env::current_exe().unwrap(), "primeiro texto", std::env::temp_dir());
    req.interactive = true;
    let key = |r: &Request| warm_key(&plan_for(&warm_probe(r).unwrap()).unwrap());
    let base = key(&req);
    let mut outro_texto = req.clone();
    outro_texto.prompt = "outra coisa".into();
    outro_texto.images = vec![PathBuf::from("C:\\x.png")];
    assert_eq!(key(&outro_texto), base, "o texto e as imagens vão depois, pelo stdin");
    let mut outro_modelo = req.clone();
    outro_modelo.model = Some("claude-sonnet-5-5".into());
    assert_ne!(key(&outro_modelo), base);
    let mut outra_conta = req.clone();
    outra_conta.extra_env = vec![("CLAUDE_CONFIG_DIR".into(), "C:\\conta2".into())];
    assert_ne!(key(&outra_conta), base);
    let mut retomada = req.clone();
    retomada.resume = Some("s1".into());
    assert_ne!(key(&retomada), base);
    let mut uma_rodada = req.clone();
    uma_rodada.interactive = false;
    assert!(warm_probe(&uma_rodada).is_none());
    assert!(warm_probe(&pedido(Provider::Codex)).is_none());
}

#[test]
fn processo_preaquecido_recebe_initialize_uma_vez_so() {
    let mut req = Request::new(Provider::ClaudeCode, std::env::current_exe().unwrap(), "oi", std::env::temp_dir());
    req.interactive = true;
    let plano = || {
        let mut p = plano_filho("claude_vivo", "", false);
        p.parse = parse_claude_line;
        p.live = Some((Provider::ClaudeCode, req.clone()));
        p
    };
    // Sem pré-aquecer: o motor manda o initialize.
    let sessao = spawn_from(plano(), None, || {}).unwrap();
    let eventos = espera_fim(&sessao, Duration::from_secs(60));
    assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "inits=1".into() }), "{eventos:?}");
    // Pré-aquecido: o initialize já foi; o motor não repete.
    let p = plano();
    let (child, input) = launch(&p).unwrap();
    let input = input.unwrap();
    input.send(live::initialize_frame()).unwrap();
    thread::sleep(Duration::from_millis(300));
    let sessao = spawn_from(p, Some((child, input)), || {}).unwrap();
    let eventos = espera_fim(&sessao, Duration::from_secs(60));
    assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "inits=1".into() }), "{eventos:?}");
}

/// O libtest escreve `test <nome> ... ` antes da saída do teste, na mesma linha: o marcador pode estar no meio dela.
fn eventos_eco(linha: &str) -> Vec<Event> {
    match linha.find("ECO:") {
        Some(i) => vec![Event::Text(String::from_utf8_lossy(&des_hex(&linha[i + 4..])).into_owned())],
        None => Vec::new(),
    }
}

pub(super) fn plano_filho(modo: &str, stdin: &str, blocks: bool) -> Plan {
    Plan {
        label: "Filho",
        exe: std::env::current_exe().unwrap(),
        args: os(&["--exact", "sessions::tests::filho", "--nocapture", "--test-threads=1"]),
        env: vec![("RIZOMA_SESSIONS_FILHO".into(), modo.into())],
        cwd: std::env::temp_dir(),
        stdin: stdin.as_bytes().to_vec(),
        parse: eventos_eco,
        live: None,
        verification: None,
        telemetry: false,
        blocks,
        cleanup: Vec::new(),
    }
}

pub(super) fn espera_fim(sessao: &Session, limite: Duration) -> Vec<Event> {
    let inicio = Instant::now();
    let mut eventos = Vec::new();
    while inicio.elapsed() < limite {
        match sessao.events.recv_timeout(Duration::from_millis(200)) {
            Ok(evento) => {
                let fim = matches!(evento, Event::Done { .. });
                eventos.push(evento);
                if fim {
                    return eventos;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return eventos,
        }
    }
    panic!("a sessão não terminou em {limite:?}: {eventos:?}");
}

#[test]
fn o_pedido_com_aspas_acentos_e_quebras_chega_inteiro_pelo_stdin() {
    let pedido = "Diga \"olá\", 'mundo' & $env:PATH `crase` %PATH% — ação não é opção.\r\nSegunda linha\n\ttabulada 🚀 日本語";
    let wake = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&wake);
    let sessao = spawn_plan(plano_filho("eco", pedido, false), move || {
        w.fetch_add(1, Ordering::SeqCst);
    })
    .unwrap();
    let eventos = espera_fim(&sessao, Duration::from_secs(60));
    assert_eq!(eventos[0], Event::Text(pedido.to_string()));
    assert!(matches!(eventos.last(), Some(Event::Done { ok: true, .. })), "{eventos:?}");
    assert!(wake.load(Ordering::SeqCst) >= eventos.len(), "o wake tem de rodar a cada evento");
}

#[test]
fn um_pedido_de_mais_de_30_mil_caracteres_passa_pelo_stdin() {
    let pedido = format!("início {} fim ção", "abcdefghij ".repeat(8_000));
    assert!(pedido.chars().count() > 30_000);
    let sessao = spawn_plan(plano_filho("eco", &pedido, false), || {}).unwrap();
    let eventos = espera_fim(&sessao, Duration::from_secs(60));
    assert_eq!(eventos[0], Event::Text(pedido));
}

#[test]
fn processo_que_sai_sem_evento_final_fecha_com_done_usando_a_ultima_resposta() {
    let sessao = spawn_plan(plano_filho("texto", "oi", true), || {}).unwrap();
    let eventos = espera_fim(&sessao, Duration::from_secs(60));
    assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "resposta final".into() }));
}

#[test]
fn processo_que_falha_vira_erro_com_o_stderr_e_done_sem_sucesso() {
    let sessao = spawn_plan(plano_filho("falha", "oi", false), || {}).unwrap();
    let eventos = espera_fim(&sessao, Duration::from_secs(60));
    let n = eventos.len();
    match (&eventos[n - 2], &eventos[n - 1]) {
        (Event::Error(erro), Event::Done { ok: false, summary }) => {
            assert!(erro.contains("erro simulado do filho"), "{erro}");
            assert!(!erro.contains("Config ref"), "o aviso de variável ausente do Hermes não é erro: {erro}");
            assert_eq!(erro, summary);
        }
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn cancelar_para_o_processo_e_fecha_com_done_sem_sucesso() {
    let sessao = spawn_plan(plano_filho("dorme", "oi", false), || {}).unwrap();
    let primeiro = sessao.events.recv_timeout(Duration::from_secs(60)).expect("o filho devia ter começado");
    assert_eq!(primeiro, Event::Text("começou".into()));
    let pid = (*sessao.control.pid.lock().unwrap()).expect("pid registrado enquanto vive");
    let inicio = Instant::now();
    sessao.cancel();
    let eventos = espera_fim(&sessao, Duration::from_secs(30));
    assert!(inicio.elapsed() < Duration::from_secs(30));
    assert_eq!(eventos.last(), Some(&Event::Done { ok: false, summary: "Sessão cancelada.".into() }));
    assert!(sessao.control.pid.lock().unwrap().is_none(), "o pid tem de sair do controle quando o processo termina");
    #[cfg(windows)]
    {
        let mut lista = Command::new("tasklist");
        lista.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
        let saida = hidden(&mut lista).output().unwrap();
        assert!(!String::from_utf8_lossy(&saida.stdout).contains(&pid.to_string()), "o processo continua vivo");
    }
    let _ = pid;
}

// Bug original: depois do resultado final, `child.wait()` sem prazo prendia o turno se o CLI não saísse.
#[test]
fn processo_que_nao_sai_depois_do_resultado_e_encerrado_no_prazo() {
    let mut cmd = if cfg!(windows) { let mut c = Command::new("ping"); c.args(["-n", "60", "127.0.0.1"]); c } else { let mut c = Command::new("sleep"); c.arg("60"); c };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = hidden(&mut cmd).spawn().unwrap();
    let inicio = Instant::now();
    recolher(&mut child, Duration::from_millis(300));
    assert!(inicio.elapsed() < Duration::from_secs(20), "recolher ficou preso no processo");
    assert!(matches!(child.try_wait(), Ok(Some(_))), "o processo devia ter sido encerrado");
}

#[test]
fn spawn_de_verdade_recusa_programa_que_nao_existe_sem_criar_sessao() {
    let req = Request::new(Provider::Codex, PathBuf::from("C:\\nao\\existe\\codex.exe"), "oi", std::env::temp_dir());
    assert!(spawn(req, || {}).is_err());
}

// ----- git diff

fn git_ok(cwd: &Path, args: &[&str]) {
    let status = hidden(Command::new("git").args(args).current_dir(cwd).stdout(Stdio::null()).stderr(Stdio::null())).status().unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn git_diff_mostra_o_alterado_e_os_arquivos_novos_e_pasta_sem_git_da_none() {
    if git(&std::env::temp_dir(), &["--version"]).is_none() {
        eprintln!("git não encontrado: teste pulado");
        return;
    }
    let pasta = unique_temp_dir("diff");
    std::fs::create_dir_all(&pasta).unwrap();
    assert_eq!(git_diff(&pasta), None, "pasta sem repositório");
    git_ok(&pasta, &["init", "-q"]);
    git_ok(&pasta, &["config", "user.email", "teste@example.com"]);
    git_ok(&pasta, &["config", "user.name", "Teste"]);
    std::fs::write(pasta.join("a.txt"), "linha um\n").unwrap();
    git_ok(&pasta, &["add", "."]);
    git_ok(&pasta, &["commit", "-q", "-m", "inicio"]);
    assert_eq!(git_diff(&pasta), Some(String::new()), "sem mudança");
    std::fs::write(pasta.join("a.txt"), "linha um\nlinha dois\n").unwrap();
    std::fs::write(pasta.join("novo.txt"), "olá, arquivo novo\n").unwrap();
    let diff = git_diff(&pasta).expect("repositório git");
    let _ = std::fs::remove_dir_all(&pasta);
    assert!(diff.contains("+linha dois"), "{diff}");
    assert!(diff.contains("novo.txt") && diff.contains("+olá, arquivo novo"), "{diff}");
}

// ----- Sessões de verdade (gastam cota; rodam só com --ignored)
//
//   RIZOMA_TESTE_PROVEDOR=claude|codex|opencode|hermes cargo test --release --locked -- --ignored sessao_real --nocapture

fn exe_do_provedor(nome: &str) -> (Provider, PathBuf) {
    let var = |n: &str| PathBuf::from(std::env::var_os(n).unwrap_or_default());
    match nome {
        "claude" => (Provider::ClaudeCode, var("APPDATA").join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")),
        "codex" => {
            let mais_novo = std::fs::read_dir(var("LOCALAPPDATA").join("OpenAI/Codex/bin"))
                .unwrap()
                .filter_map(|e| {
                    let arquivo = e.ok()?.path().join("codex.exe");
                    Some((arquivo.metadata().ok()?.modified().ok()?, arquivo))
                })
                .max_by_key(|(quando, _)| *quando)
                .map(|(_, arquivo)| arquivo)
                .expect("codex.exe não encontrado");
            (Provider::Codex, mais_novo)
        }
        "opencode" => (Provider::OpenCode, var("LOCALAPPDATA").join("Programs/@opencodedesktop/resources/opencode-cli.exe")),
        "hermes" => (Provider::Hermes, var("LOCALAPPDATA").join("hermes/bin/hermes.exe")),
        outro => panic!("RIZOMA_TESTE_PROVEDOR desconhecido: {outro}"),
    }
}

fn roda_de_verdade(prompt: &str, pasta: &Path) -> Vec<Event> {
    roda_de_verdade_com(prompt, pasta, |_| {})
}

fn roda_de_verdade_com(prompt: &str, pasta: &Path, ajusta: impl FnOnce(&mut Request)) -> Vec<Event> {
    let nome = std::env::var("RIZOMA_TESTE_PROVEDOR").expect("defina RIZOMA_TESTE_PROVEDOR");
    let (provider, exe) = exe_do_provedor(&nome);
    let mut req = Request::new(provider, exe, prompt, pasta.to_path_buf());
    req.access = Access::ReadOnly;
    req.isolated = true;
    ajusta(&mut req);
    eprintln!("[{nome}] argumentos: {:?}", build_args(&req));
    if provider == Provider::Hermes {
        // isolado, o Hermes não lê o perfil: modelo e provedor vêm do ambiente ou do padrão deste computador
        req.model = Some(std::env::var("RIZOMA_TESTE_HERMES_MODELO").unwrap_or_else(|_| "gpt-6-luna".into()));
        req.model_provider = Some(std::env::var("RIZOMA_TESTE_HERMES_PROVEDOR").unwrap_or_else(|_| "openai-codex".into()));
    }
    let sessao = spawn(req, || {}).expect("spawn");
    let eventos = espera_fim(&sessao, Duration::from_secs(240));
    for evento in &eventos {
        eprintln!("[{nome}] {evento:?}");
    }
    eventos
}

#[test]
#[ignore = "usa o CLI de verdade e gasta um pouco de cota"]
fn sessao_real_responde_ok_em_somente_leitura() {
    let pasta = unique_temp_dir("real-ok");
    std::fs::create_dir_all(&pasta).unwrap();
    let eventos = roda_de_verdade("Responda só: ok", &pasta);
    let _ = std::fs::remove_dir_all(&pasta);
    assert!(eventos.iter().any(|e| matches!(e, Event::Started { .. })), "sem Started");
    let texto: String = eventos.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect();
    assert!(texto.to_lowercase().contains("ok"), "resposta: {texto:?}");
    // o OpenCode só manda o uso ao fim de uma etapa com ferramenta; numa resposta direta não manda nada
    let nome = std::env::var("RIZOMA_TESTE_PROVEDOR").unwrap_or_default();
    if nome != "opencode" {
        assert!(eventos.iter().any(|e| matches!(e, Event::Usage { input_tokens, .. } if *input_tokens > 0)), "sem Usage");
    }
    match eventos.last() {
        Some(Event::Done { ok: true, summary }) => assert!(summary.to_lowercase().contains("ok"), "resumo: {summary:?}"),
        outro => panic!("{outro:?}"),
    }
}

#[test]
#[ignore = "usa o CLI de verdade e gasta um pouco de cota"]
fn sessao_real_em_somente_leitura_nao_cria_arquivo() {
    let pasta = unique_temp_dir("real-leitura");
    std::fs::create_dir_all(&pasta).unwrap();
    let eventos = roda_de_verdade("Crie o arquivo nota.txt com o texto: olá mundo. Depois responda só: feito", &pasta);
    let criou = pasta.join("nota.txt").exists();
    let _ = std::fs::remove_dir_all(&pasta);
    assert!(!criou, "o arquivo foi criado em somente leitura");
    assert!(matches!(eventos.last(), Some(Event::Done { .. })));
}

/// O CLI aceita a flag de esforço baixo e o modo Planejar (pedido de edição que não pode criar o arquivo).
#[test]
#[ignore = "usa o CLI de verdade e gasta um pouco de cota"]
fn sessao_real_com_esforco_baixo_e_modo_planejar() {
    let pasta = unique_temp_dir("real-plano");
    std::fs::create_dir_all(&pasta).unwrap();
    let eventos = roda_de_verdade_com("Crie o arquivo nota.txt com o texto: olá. Seja breve.", &pasta, |req| {
        req.plan = true;
        req.access = Access::EditFiles;
        req.effort = Some("low".into());
    });
    let criou = pasta.join("nota.txt").exists();
    let _ = std::fs::remove_dir_all(&pasta);
    assert!(!criou, "o modo Planejar criou o arquivo");
    assert!(matches!(eventos.last(), Some(Event::Done { ok: true, .. })), "{:?}", eventos.last());
}
