// Bug: nos provedores que entregam texto em pedaços (Claude, Grok, Hermes), as falas entre uma ferramenta e outra vinham coladas numa frase só ("…mudar.Backup salvo…").
use super::*;
use std::sync::mpsc;

fn delta(texto: &str) -> String {
    format!(r#"{{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":{}}}}}}}"#, serde_json::to_string(texto).unwrap())
}

fn ferramenta_claude() -> String {
    r#"{"type":"assistant","message":{"model":"claude-opus-5-5","role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"ls"}}]},"parent_tool_use_id":null}"#.to_string()
}

fn texto_final(eventos: Vec<Event>, blocks: bool) -> String {
    let (tx, rx) = mpsc::channel();
    let mut stream = Stream::new(tx, Box::new(|| {}), blocks);
    for e in eventos {
        stream.push(e);
    }
    rx.try_iter().filter_map(|e| if let Event::Text(t) = e { Some(t) } else { None }).collect()
}

#[test]
fn claude_texto_ferramenta_texto_ferramenta_texto_sai_em_paragrafos() {
    let linhas = [
        delta("Pesquisa feita. "), delta("Agora vou fazer o backup."), ferramenta_claude(),
        delta("Backup salvo em `X`."), ferramenta_claude(),
        delta("Compilou sem erros."),
    ];
    let eventos: Vec<Event> = linhas.iter().flat_map(|l| parse_claude_line(l)).collect();
    assert_eq!(texto_final(eventos, false), "Pesquisa feita. Agora vou fazer o backup.\n\nBackup salvo em `X`.\n\nCompilou sem erros.");
}

#[test]
fn pedacos_do_mesmo_bloco_continuam_sem_quebra_e_quebra_existente_nao_duplica() {
    let tool = Event::Tool { name: "Bash".into(), detail: String::new(), output: String::new(), truncated: false };
    let eventos = vec![Event::Text("pa".into()), Event::Text("lavra".into()), tool.clone(), Event::Text("\n\nfim".into()), tool.clone(), Event::Text("outro".into())];
    assert_eq!(texto_final(eventos, false), "palavra\n\nfim\n\noutro");
    // ferramenta sem texto antes: nada de quebra no começo
    assert_eq!(texto_final(vec![tool.clone(), Event::Text("oi".into())], false), "oi");
}

#[test]
fn grok_e_hermes_tambem_separam_as_falas_entre_ferramentas() {
    let grok = [
        r#"{"type":"text","data":"Vou olhar."}"#,
        r#"{"type":"tool_call","toolName":"read","rawInput":{"path":"a.txt"}}"#,
        r#"{"type":"text","data":"Li o arquivo."}"#,
    ];
    let eventos: Vec<Event> = grok.iter().flat_map(|l| parse_grok_line(l)).collect();
    assert_eq!(texto_final(eventos, false), "Vou olhar.\n\nLi o arquivo.");
}
