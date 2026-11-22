// Conferência v0.1.0: a fixture do Grok tinha sido escrita à mão; esta é a saída real do `grok -p … --output-format
// streaming-json` (19/11/2026, caminho trocado por um genérico), com linhas `available_commands`, `usage` no meio e
// `tool_call_update` com `status: null`, que o leitor precisa ignorar sem quebrar o turno.
use crate::sessions::{Event, parse_grok_line};

#[test]
fn saida_real_do_grok_vira_raciocinio_ferramenta_texto_uso_e_fim() {
    let events: Vec<Event> = include_str!("../fixtures/grok-saida-real.jsonl").lines().flat_map(parse_grok_line).collect();
    assert!(events.iter().any(|e| matches!(e, Event::Thinking(_))), "raciocínio");
    assert!(events.iter().any(|e| matches!(e, Event::Tool { name, .. } if name == "grep")), "ferramenta");
    assert!(events.iter().any(|e| matches!(e, Event::Text(t) if t == "Brief")), "texto");
    let usages: Vec<&Event> = events.iter().filter(|e| matches!(e, Event::Usage { .. })).collect();
    assert_eq!(usages.len(), 1, "o uso fechado vem só do `end`, sem contar duas vezes as linhas `usage` do meio");
    assert!(matches!(usages[0], Event::Usage { output_tokens: 202, cost_usd: Some(_), .. }), "{:?}", usages[0]);
    assert!(events.iter().any(|e| matches!(e, Event::Started { session_id } if !session_id.is_empty())), "id da sessão");
    assert!(matches!(events.last(), Some(Event::Done { ok: true, .. })), "termina com sucesso");
    assert!(!events.iter().any(|e| matches!(e, Event::Error(_))), "nenhum erro numa execução normal");
}
