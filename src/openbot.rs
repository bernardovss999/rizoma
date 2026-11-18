//! Envia uma passagem para um bot do OpenBot pela API "Local scripts" do próprio aplicativo.
//!
//! O contrato é o mesmo do `openbot-cli` que acompanha o OpenBot: a URL e o token ficam na pasta
//! `automation` do aplicativo e são lidos a cada envio. O token vai só no cabeçalho `Authorization`,
//! nunca em linha de comando, mensagem de erro ou log, e só é enviado para um endereço local.

use serde_json::{Value, json};
use std::{
    env, fmt, fs,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};

/// Por que um envio não aconteceu. `Unreachable` e `Stale` podem ser resolvidos abrindo o OpenBot
/// ou relendo a pasta `automation`; `Refused` é uma recusa do próprio OpenBot.
#[derive(Debug)]
pub enum Failure {
    Unreachable(String),
    Stale,
    Refused(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(reason) => write!(f, "{reason}"),
            Self::Stale => write!(f, "O OpenBot reiniciou e trocou o endereço local."),
            Self::Refused(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for Failure {}

type Outcome<T> = std::result::Result<T, Failure>;

pub struct Connection {
    addr: SocketAddr,
    host: String,
    token: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sent {
    pub agent: String,
    pub agent_id: String,
    pub delivery: String,
    pub status: String,
}

/// A situação de uma entrega, como `openbot-cli status` mostra.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delivery {
    pub status: String,
    pub answer: Option<String>,
    pub error: Option<String>,
}

impl Delivery {
    /// A entrega terminou: concluída, falhou, foi interrompida ou cancelada.
    pub fn ended(&self) -> bool {
        matches!(self.status.as_str(), "completed" | "failed" | "interrupted" | "cancelled")
    }
}

/// Muda o modelo, o esforço ou o runtime de um bot (`POST /v1/agents/{id}/settings`, como o `openbot-cli agent set-model`).
/// Devolve `runtime modelo (esforço)` como ficou salvo.
pub fn set_settings(target: &Connection, agent_id: &str, model: &str, effort: Option<&str>, provider: Option<&str>) -> Outcome<String> {
    let mut body = json!({ "model": model });
    if let Some(effort) = effort.filter(|e| !e.is_empty()) {
        body["reasoningEffort"] = json!(effort);
    }
    if let Some(provider) = provider.filter(|p| !p.is_empty()) {
        body["provider"] = json!(provider);
    }
    let value = checked(request(target, "POST", &format!("/v1/agents/{}/settings", segment(agent_id)), Some(&body))?)?;
    let text = |key: &str| value[key].as_str().unwrap_or("?").to_owned();
    Ok(format!("{} {} ({})", text("provider"), text("model"), text("reasoningEffort")))
}

/// Começa um chat novo no bot (`POST /v1/agents/{id}/context/clear`): ele esquece a conversa, a configuração fica.
pub fn clear_context(target: &Connection, agent_id: &str) -> Outcome<()> {
    checked(request(target, "POST", &format!("/v1/agents/{}/context/clear", segment(agent_id)), None)?)?;
    Ok(())
}

/// Dispara uma rotina fora da agenda (`POST /v1/agents/{id}/routines/{id}/run`). Devolve a entrega criada.
pub fn run_routine(target: &Connection, agent_id: &str, routine_id: &str) -> Outcome<String> {
    let value = checked(request(
        target,
        "POST",
        &format!("/v1/agents/{}/routines/{}/run", segment(agent_id), segment(routine_id)),
        Some(&json!({ "payload": "Disparada pelo Bernardo no Rizoma Desktop (Rodar agora)." })),
    )?)?;
    value["deliveryId"]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| Failure::Refused("O OpenBot não criou a execução da rotina.".into()))
}

/// Quantas perguntas, aprovações ou pedidos de controle do navegador esperam uma pessoa (`GET /pending`).
pub fn pending(target: &Connection, agent_id: &str) -> Outcome<usize> {
    let value = checked(request(target, "GET", &format!("/v1/agents/{}/pending", segment(agent_id)), None)?)?;
    Ok(["prompts", "approvals", "browserTakeovers"]
        .iter()
        .map(|key| value[*key].as_array().map_or(0, Vec::len))
        .sum())
}

/// Lê `GET /v1/agents/{id}/deliveries/{delivery}`.
pub fn delivery(target: &Connection, agent_id: &str, delivery: &str) -> Outcome<Delivery> {
    let value = checked(request(
        target,
        "GET",
        &format!("/v1/agents/{}/deliveries/{}", segment(agent_id), segment(delivery)),
        None,
    )?)?;
    let text = |key: &str| value[key].as_str().filter(|t| !t.trim().is_empty()).map(str::to_owned);
    Ok(Delivery {
        status: text("status").unwrap_or_else(|| "queued".into()),
        answer: text("answer"),
        error: text("error"),
    })
}

/// A pasta `automation`: `OPENBOT_AUTOMATION_DIR`, ou a do aplicativo instalado.
pub fn automation_dir() -> Outcome<PathBuf> {
    if let Some(dir) = env::var_os("OPENBOT_AUTOMATION_DIR") {
        return Ok(PathBuf::from(dir));
    }
    env::var_os("APPDATA")
        .map(|appdata| PathBuf::from(appdata).join("OpenBot").join("automation"))
        .ok_or_else(|| Failure::Unreachable("APPDATA ausente.".into()))
}

pub fn connection(dir: &Path) -> Outcome<Connection> {
    let read = |name: &str| fs::read_to_string(dir.join(name)).map(|text| text.trim().to_owned());
    let (Ok(url), Ok(token)) = (read("url"), read("token")) else {
        return Err(Failure::Unreachable(
            "O OpenBot está fechado ou nenhum bot tem Scripts locais ligados.".into(),
        ));
    };
    if token.is_empty() || token.contains(['\r', '\n']) {
        return Err(Failure::Unreachable("O token local do OpenBot está vazio.".into()));
    }
    let (addr, host) = parse_loopback(&url)?;
    Ok(Connection { addr, host, token })
}

/// Aceita só `http://` em um endereço deste computador, para o token nunca sair da máquina.
pub fn parse_loopback(url: &str) -> Outcome<(SocketAddr, String)> {
    let invalid = || Failure::Refused("O endereço local do OpenBot não é um endereço deste computador.".into());
    let rest = url.trim().strip_prefix("http://").ok_or_else(invalid)?;
    let host = rest.strip_suffix('/').unwrap_or(rest);
    if host.is_empty() || host.contains(['/', '?', '#', '@']) {
        return Err(invalid());
    }
    let addr = match host.strip_prefix("localhost:") {
        Some(port) => SocketAddr::new(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            port.parse().map_err(|_| invalid())?,
        ),
        None => host.parse::<SocketAddr>().map_err(|_| invalid())?,
    };
    if !addr.ip().is_loopback() || addr.port() == 0 {
        return Err(invalid());
    }
    Ok((addr, host.to_owned()))
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

fn request(target: &Connection, method: &str, path: &str, body: Option<&Value>) -> Outcome<Reply> {
    let mut stream = TcpStream::connect_timeout(&target.addr, Duration::from_secs(3))
        .map_err(|_| Failure::Stale)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let payload = body.map(Value::to_string).unwrap_or_default();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\nAccept: application/json\r\nConnection: close\r\n",
        target.host, target.token
    );
    if body.is_some() {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            payload.len()
        ));
    }
    head.push_str("\r\n");
    let lost = |_| Failure::Unreachable("A conexão com o OpenBot caiu durante o envio.".into());
    stream.write_all(head.as_bytes()).map_err(lost)?;
    stream.write_all(payload.as_bytes()).map_err(lost)?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(lost)?;
    parse_response(&raw)
}

/// Lê uma resposta HTTP/1.1 com `Content-Length`, `chunked` ou fechamento da conexão.
pub fn parse_response(raw: &[u8]) -> Outcome<Reply> {
    let broken = || Failure::Unreachable("O OpenBot devolveu uma resposta inválida.".into());
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(broken)?;
    let head = std::str::from_utf8(&raw[..split]).map_err(|_| broken())?;
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(broken)?;
    let mut chunked = false;
    let mut length = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        if name == "transfer-encoding" && value.to_ascii_lowercase().contains("chunked") {
            chunked = true;
        } else if name == "content-length" {
            length = value.parse::<usize>().ok();
        }
    }
    let rest = &raw[split + 4..];
    let body = if chunked {
        decode_chunked(rest).ok_or_else(broken)?
    } else if let Some(length) = length {
        rest.get(..length).ok_or_else(broken)?.to_vec()
    } else {
        rest.to_vec()
    };
    Ok(Reply {
        status,
        body: String::from_utf8(body).map_err(|_| broken())?,
    })
}

fn decode_chunked(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let end = data.windows(2).position(|w| w == b"\r\n")?;
        let size = std::str::from_utf8(&data[..end]).ok()?;
        let size = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        data = &data[end + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(data.get(..size)?);
        data = data.get(size + 2..)?;
    }
}

/// Transforma o código HTTP em mensagem para a pessoa, sem repetir o token.
fn checked(reply: Reply) -> Outcome<Value> {
    let value: Value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    match reply.status {
        200..=299 => Ok(value),
        401 => Err(Failure::Stale),
        403 => Err(Failure::Refused(
            "Este bot está com Scripts locais desligados. Ligue em Configurações do bot → Local scripts.".into(),
        )),
        429 => Err(Failure::Refused(
            "O limite de mensagens por hora dos Scripts locais foi atingido. Tente mais tarde.".into(),
        )),
        status => Err(Failure::Refused(match value["error"].as_str() {
            Some(reason) => format!("O OpenBot recusou o envio: {reason}"),
            None => format!("O OpenBot recusou o envio (HTTP {status})."),
        })),
    }
}

/// O bot com este ID, ou o único bot com este nome, sem diferenciar maiúsculas. Igual ao `openbot-cli`.
pub fn find_agent(agents: &Value, reference: &str) -> Outcome<(String, String)> {
    let list = agents.as_array().map(Vec::as_slice).unwrap_or_default();
    let pair = |agent: &Value| {
        Some((
            agent["id"].as_str()?.to_owned(),
            agent["name"].as_str()?.to_owned(),
        ))
    };
    if let Some(found) = list
        .iter()
        .filter_map(pair)
        .find(|(id, _)| id == reference)
    {
        return Ok(found);
    }
    let wanted = reference.trim().to_lowercase();
    let named: Vec<_> = list
        .iter()
        .filter_map(pair)
        .filter(|(_, name)| name.trim().to_lowercase() == wanted)
        .collect();
    match named.len() {
        1 => Ok(named.into_iter().next().unwrap_or_default()),
        0 => Err(Failure::Refused(format!(
            "O bot “{reference}” não aparece com Scripts locais ligados no OpenBot."
        ))),
        count => Err(Failure::Refused(format!(
            "Há {count} bots chamados “{reference}” no OpenBot. Renomeie um deles."
        ))),
    }
}

/// Coloca o texto na conversa do bot. O `client_id` torna o envio repetível sem duplicar a mensagem.
pub fn send(target: &Connection, reference: &str, text: &str, client_id: &str) -> Outcome<Sent> {
    if text.trim().is_empty() {
        return Err(Failure::Refused("A passagem está vazia.".into()));
    }
    let agents = checked(request(target, "GET", "/v1/agents", None)?)?;
    let (id, name) = find_agent(&agents, reference)?;
    let receipt = checked(request(
        target,
        "POST",
        &format!("/v1/agents/{}/messages", segment(&id)),
        Some(&json!({ "text": text, "clientMessageId": client_id })),
    )?)?;
    let delivery = receipt["deliveries"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|item| item["recipientAgentId"].as_str() == Some(id.as_str()))
        })
        .ok_or_else(|| Failure::Refused("O OpenBot não colocou a mensagem na fila do bot.".into()))?;
    Ok(Sent {
        agent: name,
        agent_id: id.clone(),
        delivery: delivery["id"].as_str().unwrap_or_default().to_owned(),
        status: delivery["status"].as_str().unwrap_or("queued").to_owned(),
    })
}

fn segment(text: &str) -> String {
    let mut escaped = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, sync::mpsc, thread};

    const TOKEN: &str = "segredo-de-teste-123";

    #[test]
    fn aceita_apenas_endereco_local() {
        assert_eq!(parse_loopback("http://127.0.0.1:4321").unwrap().0.port(), 4321);
        assert_eq!(parse_loopback("http://localhost:80/\n").unwrap().0.port(), 80);
        for url in [
            "https://127.0.0.1:4321",
            "http://192.168.0.10:4321",
            "http://example.com:80",
            "http://127.0.0.1:4321/v1",
            "http://user@127.0.0.1:4321",
            "http://127.0.0.1:0",
            "",
        ] {
            assert!(parse_loopback(url).is_err(), "{url} deveria ser recusado");
        }
    }

    #[test]
    fn le_resposta_com_tamanho_e_chunked() {
        let plain = parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]extra").unwrap();
        assert_eq!((plain.status, plain.body.as_str()), (200, "[]"));
        let chunked = parse_response(
            b"HTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n{\"a\"\r\n3;x=1\r\n:1}\r\n0\r\n\r\n",
        )
        .unwrap();
        assert_eq!((chunked.status, chunked.body.as_str()), (201, "{\"a\":1}"));
        let closed = parse_response(b"HTTP/1.1 403 Forbidden\r\n\r\n{}").unwrap();
        assert_eq!(closed.status, 403);
        assert!(parse_response(b"lixo").is_err());
    }

    #[test]
    fn encontra_bot_por_id_ou_nome_unico() {
        let agents = json!([
            {"id": "agent-1", "name": "Sett"},
            {"id": "agent-2", "name": "Sett Conteúdo"},
            {"id": "agent-3", "name": "Duplo"},
            {"id": "agent-4", "name": "duplo "}
        ]);
        assert_eq!(find_agent(&agents, "agent-2").unwrap().1, "Sett Conteúdo");
        assert_eq!(find_agent(&agents, "sett conteúdo").unwrap().0, "agent-2");
        assert_eq!(find_agent(&agents, "SETT").unwrap().0, "agent-1");
        assert!(matches!(find_agent(&agents, "Duplo"), Err(Failure::Refused(_))));
        assert!(matches!(find_agent(&agents, "Ninguém"), Err(Failure::Refused(_))));
    }

    #[test]
    fn mensagens_de_erro_nunca_contem_o_token() {
        for status in [401, 403, 429, 500] {
            let reply = Reply {
                status,
                body: format!("{{\"error\":\"falhou\"}}"),
            };
            let error = checked(reply).unwrap_err().to_string();
            assert!(!error.contains(TOKEN));
        }
    }

    /// Um OpenBot falso que responde às duas chamadas do envio e devolve o que recebeu.
    fn fake_openbot(status_for_post: u16) -> (Connection, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (seen, received) = mpsc::channel();
        thread::spawn(move || {
            for stream in listener.incoming().take(2) {
                let mut stream = stream.unwrap();
                let mut raw = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let read = stream.read(&mut buffer).unwrap();
                    raw.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&raw);
                    if let Some(split) = text.find("\r\n\r\n") {
                        let length = text[..split]
                            .lines()
                            .find_map(|l| l.strip_prefix("Content-Length: "))
                            .and_then(|n| n.trim().parse::<usize>().ok())
                            .unwrap_or(0);
                        if raw.len() >= split + 4 + length {
                            break;
                        }
                    }
                    if read == 0 {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&raw).to_string();
                let (code, body) = if text.starts_with("GET /v1/agents ") {
                    (200, r#"[{"id":"agent-9","name":"Sett"}]"#.to_owned())
                } else {
                    (
                        status_for_post,
                        r#"{"messageId":"m1","deliveries":[{"id":"d1","recipientAgentId":"agent-9","status":"queued"}]}"#.to_owned(),
                    )
                };
                seen.send(text).unwrap();
                let answer = format!(
                    "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        let target = Connection {
            addr,
            host: addr.to_string(),
            token: TOKEN.into(),
        };
        (target, received)
    }

    #[test]
    fn envia_a_passagem_para_a_conversa_do_bot() {
        let (target, received) = fake_openbot(202);
        let text = "Destino: OpenBot / Sett\nObjetivo: animações “já”";
        let sent = send(&target, "sett", text, "rizoma-1").unwrap();
        assert_eq!(
            sent,
            Sent {
                agent: "Sett".into(),
                agent_id: "agent-9".into(),
                delivery: "d1".into(),
                status: "queued".into()
            }
        );
        let list = received.recv().unwrap();
        assert!(list.contains(&format!("Authorization: Bearer {TOKEN}\r\n")));
        let post = received.recv().unwrap();
        assert!(post.starts_with("POST /v1/agents/agent-9/messages HTTP/1.1\r\n"));
        let body: Value = serde_json::from_str(&post[post.find("\r\n\r\n").unwrap() + 4..]).unwrap();
        assert_eq!(body["text"], text);
        assert_eq!(body["clientMessageId"], "rizoma-1");
    }

    #[test]
    fn bot_com_scripts_locais_desligados_vira_recusa_clara() {
        let (target, _received) = fake_openbot(403);
        let error = send(&target, "Sett", "oi", "rizoma-2").unwrap_err();
        assert!(matches!(error, Failure::Refused(ref m) if m.contains("Scripts locais")));
    }

    /// Um OpenBot falso que responde uma única chamada com o corpo dado.
    fn fake_once(body: &'static str) -> (Connection, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (seen, received) = mpsc::channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // Lê o pedido inteiro (cabeçalho e corpo) antes de responder: fechar a conexão no meio do corpo de
            // um POST fazia o envio falhar de vez em quando (teste instável).
            let mut raw = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let read = stream.read(&mut buffer).unwrap();
                raw.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&raw);
                if let Some(split) = text.find("\r\n\r\n") {
                    let length = text[..split]
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .and_then(|n| n.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if raw.len() >= split + 4 + length {
                        break;
                    }
                }
                if read == 0 {
                    break;
                }
            }
            seen.send(String::from_utf8_lossy(&raw).to_string()).unwrap();
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
        });
        (Connection { addr, host: addr.to_string(), token: TOKEN.into() }, received)
    }

    #[test]
    fn acompanha_a_entrega_ate_a_resposta_do_bot() {
        let (target, received) =
            fake_once(r#"{"id":"d1","status":"completed","answer":"Lote pronto: 15 leads.","error":null}"#);
        let done = delivery(&target, "agent-9", "d1").unwrap();
        assert!(done.ended());
        assert_eq!(done.answer.as_deref(), Some("Lote pronto: 15 leads."));
        assert_eq!(done.error, None);
        assert!(received.recv().unwrap().starts_with("GET /v1/agents/agent-9/deliveries/d1 HTTP/1.1\r\n"));
        let (target, _r) = fake_once(r#"{"id":"d2","status":"running","answer":""}"#);
        let running = delivery(&target, "agent-9", "d2").unwrap();
        assert!(!running.ended());
        assert_eq!(running.answer, None, "resposta vazia não conta");
    }

    #[test]
    fn roda_uma_rotina_pela_rota_oficial() {
        let (target, received) = fake_once(r#"{"runId":"run-1","deliveryId":"d-7"}"#);
        assert_eq!(run_routine(&target, "agent-9", "r 1").unwrap(), "d-7");
        let raw = received.recv().unwrap();
        assert!(raw.starts_with("POST /v1/agents/agent-9/routines/r%201/run HTTP/1.1\r\n"), "{raw}");
        assert!(raw.contains("\"payload\""));
        let (target, _r) = fake_once(r#"{"runId":"run-1"}"#);
        assert!(matches!(run_routine(&target, "a", "r"), Err(Failure::Refused(_))), "sem entrega é recusa");
    }

    #[test]
    fn configura_o_modelo_e_o_esforco_do_bot() {
        let (target, received) = fake_once(r#"{"name":"Sett Leads","provider":"codex","model":"gpt-6-luna","reasoningEffort":"medium"}"#);
        let saved = set_settings(&target, "agent-9", "gpt-6-luna", Some("medium"), None).unwrap();
        assert_eq!(saved, "codex gpt-6-luna (medium)");
        let raw = received.recv().unwrap();
        assert!(raw.starts_with("POST /v1/agents/agent-9/settings HTTP/1.1\r\n"), "{raw}");
        let body: Value = serde_json::from_str(&raw[raw.find("\r\n\r\n").unwrap() + 4..]).unwrap();
        assert_eq!(body, json!({"model": "gpt-6-luna", "reasoningEffort": "medium"}), "runtime não informado não vai");
        let (target, received) = fake_once("{}");
        clear_context(&target, "agent-9").unwrap();
        assert!(received.recv().unwrap().starts_with("POST /v1/agents/agent-9/context/clear HTTP/1.1\r\n"));
    }

    #[test]
    fn conta_o_que_espera_uma_pessoa() {
        let (target, received) =
            fake_once(r#"{"prompts":[{"id":"p1"}],"approvals":[{"id":"a1"},{"id":"a2"}],"browserTakeovers":[]}"#);
        assert_eq!(pending(&target, "agent-9").unwrap(), 3);
        assert!(received.recv().unwrap().starts_with("GET /v1/agents/agent-9/pending HTTP/1.1\r\n"));
        let (target, _r) = fake_once(r#"{}"#);
        assert_eq!(pending(&target, "agent-9").unwrap(), 0, "campos ausentes contam zero");
    }

    #[test]
    fn openbot_fechado_e_tratado_como_inalcancavel() {
        let dir = env::temp_dir().join(format!("rizoma-sem-openbot-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        assert!(matches!(connection(&dir), Err(Failure::Unreachable(_))));
        let _ = fs::remove_dir_all(&dir);
    }
}
