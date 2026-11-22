//! A última mensagem que a pessoa deve ler, pulando o prefixo genérico do despacho.
//! Origem: `apps/server/src/orchestration-v2/UserFacingErrors.ts`. Textos em português.

use serde_json::Value;

const PREFIXOS_GENERICOS: &[&str] = &[
    "Failed to dispatch orchestration V2 command",
    "Failed to dispatch orchestration command ",
    "Provider adapter failed while dispatching orchestration command ",
    "Falha ao despachar o comando de orquestração ",
];

pub fn mensagem_de_banco(codigo: i64) -> Option<&'static str> {
    Some(match codigo & 0xff {
        5 => "O banco do Rizoma está ocupado. Espere um instante e tente de novo. Se continuar, veja se outro Rizoma usa a mesma pasta de dados.",
        6 => "O banco do Rizoma está travado. Espere um instante e tente de novo. Se continuar, veja o registro de quem segura o banco.",
        8 => "O banco do Rizoma está só para leitura. Confira se a pasta de dados aceita escrita e se o disco não está montado só para leitura.",
        10 => "O Rizoma não conseguiu ler ou gravar o banco. Confira espaço e saúde do disco e tente de novo.",
        11 => "O banco do Rizoma parece danificado. Preserve a pasta de dados antes de restaurar uma cópia.",
        13 => "O Rizoma não gravou porque o banco ou o disco está cheio. Libere espaço e tente de novo.",
        14 => "O Rizoma não abriu um arquivo do banco. Confira espaço e se as pastas de dados e temporários existem e aceitam escrita.",
        26 => "O Rizoma não reconheceu o arquivo do banco. Preserve a pasta de dados e confira o caminho antes de restaurar uma cópia.",
        _ => return None,
    })
}

pub fn nome_do_provedor(instancia: &str) -> String {
    let conhecido = match instancia {
        "claude" | "claudeAgent" => Some("Claude"),
        "codex" => Some("Codex"),
        "grok" => Some("Grok"),
        "opencode" => Some("OpenCode"),
        "cursor" => Some("Cursor"),
        "pi" => Some("Pi"),
        "acp" => Some("ACP"),
        _ => None,
    };
    if let Some(nome) = conhecido {
        return nome.to_owned();
    }
    let mut base = instancia.trim_end_matches("Agent").trim().to_owned();
    if base.is_empty() {
        return instancia.to_owned();
    }
    let mut chars = base.chars();
    if let Some(p) = chars.next() {
        base = p.to_uppercase().collect::<String>() + chars.as_str();
    }
    base
}

pub fn mensagem_de_capacidade(capacidade: &str, provedor: &str) -> Option<String> {
    let nome = nome_do_provedor(provedor);
    let texto = match capacidade {
        "queued_messages" => format!("{nome} não enfileira mensagens atrás de um turno ativo."),
        "active_steering" | "interrupt_restart_steering" => format!("{nome} não redireciona um turno ativo. Pare o turno e envie a mensagem de novo."),
        "interrupt" => format!("{nome} não para um turno depois que ele começou."),
        "native_fork" => format!("{nome} não bifurca esta conversa no provedor."),
        "fork_from_turn" => format!("{nome} não bifurca a partir de um ponto anterior desta conversa."),
        "rollback" => format!("{nome} não rebobina a conversa, então este ponto não pode ser restaurado aqui."),
        "rollback_snapshot" => format!("{nome} não informou o estado rebobinado, então o ponto não foi restaurado."),
        "context_handoff" => format!("{nome} não recebe o handoff de contexto desta troca."),
        "strong_terminal_status" => format!("{nome} não confirma o fim dos turnos com segurança bastante para isto."),
        _ => return None,
    };
    Some(texto)
}

fn generica(mensagem: &str) -> bool {
    PREFIXOS_GENERICOS.iter().any(|p| mensagem.starts_with(p))
}

fn texto(valor: &Value) -> Option<String> {
    match valor {
        Value::String(s) => {
            let s = s.trim();
            (!s.is_empty()).then(|| s.to_owned())
        }
        Value::Object(mapa) => {
            if mapa.get("_tag").and_then(|v| v.as_str()) == Some("CommandPolicyCapabilityUnsupportedError") {
                let cap = mapa.get("capability").and_then(|v| v.as_str()).unwrap_or("");
                let prov = mapa.get("providerInstanceId").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(msg) = mensagem_de_capacidade(cap, prov) {
                    return Some(msg);
                }
            }
            if let Some(codigo) = mapa.get("errcode").and_then(|v| v.as_i64())
                && let Some(msg) = mensagem_de_banco(codigo)
            {
                return Some(msg.to_owned());
            }
            mapa.get("detail").and_then(texto).or_else(|| mapa.get("message").and_then(texto))
        }
        _ => None,
    }
}

fn coletar(valor: &Value, saida: &mut Vec<String>, vistos: &mut Vec<String>) {
    let marca = valor.to_string();
    if vistos.iter().any(|v| v == &marca) {
        return;
    }
    vistos.push(marca);
    match valor {
        Value::Array(itens) => {
            for item in itens {
                coletar(item, saida, vistos);
            }
        }
        Value::Object(mapa) => {
            if let Some(msg) = texto(valor) {
                saida.push(msg);
            }
            for chave in ["cause", "error", "errors"] {
                if let Some(filho) = mapa.get(chave) {
                    coletar(filho, saida, vistos);
                }
            }
        }
        _ => {
            if let Some(msg) = texto(valor) {
                saida.push(msg);
            }
        }
    }
}

/// A última mensagem específica. Prefere a causa interna ao prefixo genérico do despacho.
pub fn mensagem_para_a_pessoa(causa: &Value) -> Option<String> {
    let mut msgs = Vec::new();
    coletar(causa, &mut msgs, &mut Vec::new());
    let mut unicas = Vec::new();
    for msg in msgs {
        if generica(&msg) || unicas.iter().any(|u| u == &msg) {
            continue;
        }
        unicas.push(msg);
    }
    unicas.pop()
}
