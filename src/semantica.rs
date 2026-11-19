//! Busca por significado, só quando existe: detecta o Ollama local com o modelo `nomic-embed-text` e, havendo, calcula
//! embeddings e funde o ranking deles com o do BM25 (`busca.rs`). Sem o Ollama, nada muda: a busca continua BM25 e a
//! tela avisa o porquê. Sem dependência de HTTP: o Ollama fala HTTP simples em `127.0.0.1:11434`.

#![allow(dead_code)] // embed_at, semantic_rank e fuse esperam o índice de vetores (próximo passo); a detecção e o aviso já valem

use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    time::Duration,
};

/// O endereço padrão do Ollama.
pub const ADDR: &str = "127.0.0.1:11434";
/// O modelo de embeddings pedido no brief.
pub const MODEL: &str = "nomic-embed-text";

/// O que a busca pode usar agora.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Ollama não respondeu: fica o BM25.
    Absent,
    /// Ollama responde, mas falta o modelo (`ollama pull nomic-embed-text`).
    NoModel,
    Ready,
}

impl Status {
    /// A linha para a tela, em português.
    pub fn label(&self) -> &'static str {
        match self {
            Status::Absent => "Busca por palavras. Para buscar também por significado, instale o Ollama.",
            Status::NoModel => "Ollama encontrado, mas falta o modelo: rode `ollama pull nomic-embed-text`. Por enquanto, busca por palavras.",
            Status::Ready => "Busca por significado ligada (Ollama), somada à busca por palavras.",
        }
    }
}

/// Uma chamada HTTP/1.1 simples. Devolve o corpo (decodifica `chunked`). Tudo com prazo curto: o Ollama é local.
fn http(addr: &str, request: &str, timeout: Duration) -> Result<String, String> {
    let sock: SocketAddr = addr.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("endereço inválido")?;
    let mut stream = TcpStream::connect_timeout(&sock, timeout).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw); // o prazo de leitura encerra respostas sem fim; o que chegou vale
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").ok_or("resposta sem cabeçalho")?;
    if !head.lines().next().is_some_and(|l| l.contains(" 200")) {
        return Err(format!("resposta inesperada: {}", head.lines().next().unwrap_or_default()));
    }
    if head.to_lowercase().contains("transfer-encoding: chunked") { Ok(dechunk(body)) } else { Ok(body.to_owned()) }
}

fn dechunk(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some((size, after)) = rest.split_once("\r\n") {
        let Ok(n) = usize::from_str_radix(size.trim(), 16) else { break };
        if n == 0 || after.len() < n {
            break;
        }
        let Some(chunk) = after.get(..n) else { break };
        out.push_str(chunk);
        rest = after[n..].trim_start_matches("\r\n");
    }
    out
}

/// Pergunta ao Ollama (`GET /api/tags`) se o modelo de embeddings existe.
pub fn detect_at(addr: &str, timeout: Duration) -> Status {
    let request = format!("GET /api/tags HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    let Ok(body) = http(addr, &request, timeout) else { return Status::Absent };
    let Ok(json) = serde_json::from_str::<Value>(&body) else { return Status::Absent };
    let has = json["models"].as_array().is_some_and(|m| m.iter().any(|x| x["name"].as_str().is_some_and(|n| n.starts_with(MODEL))));
    if has { Status::Ready } else { Status::NoModel }
}

/// A detecção no endereço padrão, com prazo de 400 ms (chame fora da thread da janela).
pub fn detect() -> Status {
    detect_at(ADDR, Duration::from_millis(400))
}

/// O embedding de um texto (`POST /api/embeddings`).
pub fn embed_at(addr: &str, text: &str, timeout: Duration) -> Result<Vec<f32>, String> {
    let body = serde_json::json!({"model": MODEL, "prompt": text}).to_string();
    let request = format!("POST /api/embeddings HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let json: Value = serde_json::from_str(&http(addr, &request, timeout)?).map_err(|e| e.to_string())?;
    let vector: Vec<f32> = json["embedding"].as_array().ok_or("o Ollama não devolveu embedding")?.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
    if vector.is_empty() { Err("embedding vazio".into()) } else { Ok(vector) }
}

/// Cosseno entre dois vetores (0 se faltar um ou se tamanhos diferem).
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 { 0.0 } else { dot / (na.sqrt() * nb.sqrt()) }
}

/// Os índices dos documentos do mais parecido com a consulta ao menos, ignorando os de cosseno zero.
pub fn semantic_rank(query: &[f32], docs: &[Vec<f32>]) -> Vec<usize> {
    let mut scored: Vec<(usize, f32)> = docs.iter().enumerate().map(|(i, d)| (i, cosine(query, d))).filter(|(_, s)| *s > 0.0).collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.into_iter().map(|(i, _)| i).collect()
}

/// Funde dois rankings (índices, melhor primeiro) por Reciprocal Rank Fusion (k = 60): quem aparece alto nos dois sobe.
/// Com o ranking semântico vazio (sem Ollama), devolve o do BM25 como está.
pub fn fuse(bm25: &[usize], semantic: &[usize]) -> Vec<usize> {
    if semantic.is_empty() {
        return bm25.to_vec();
    }
    let mut score: std::collections::HashMap<usize, f64> = std::collections::HashMap::new();
    for ranking in [bm25, semantic] {
        for (pos, doc) in ranking.iter().enumerate() {
            *score.entry(*doc).or_default() += 1.0 / (60.0 + pos as f64 + 1.0);
        }
    }
    let mut out: Vec<(usize, f64)> = score.into_iter().collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.into_iter().map(|(d, _)| d).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Um Ollama de mentira: responde a cada conexão com o corpo dado.
    fn fake(body: &'static str, chunked: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(2) {
                let Ok(mut stream) = stream else { return };
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let reply = if chunked {
                    format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n", body.len())
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len())
                };
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        addr
    }

    #[test]
    fn sem_ollama_a_deteccao_diz_ausente_rapido() {
        // Porta que acabou de ser liberada: ninguém escuta.
        let addr = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
        let started = std::time::Instant::now();
        assert_eq!(detect_at(&addr, Duration::from_millis(300)), Status::Absent);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(Status::Absent.label().contains("palavras") && Status::Absent.label().contains("Ollama"));
    }

    #[test]
    fn com_ollama_distingue_modelo_presente_e_ausente() {
        let pronto = fake(r#"{"models":[{"name":"llama3:latest"},{"name":"nomic-embed-text:latest"}]}"#, false);
        assert_eq!(detect_at(&pronto, Duration::from_secs(2)), Status::Ready);
        let sem_modelo = fake(r#"{"models":[{"name":"llama3:latest"}]}"#, true);
        assert_eq!(detect_at(&sem_modelo, Duration::from_secs(2)), Status::NoModel);
        let lixo = fake("não é json", false);
        assert_eq!(detect_at(&lixo, Duration::from_secs(2)), Status::Absent);
    }

    #[test]
    fn embedding_vem_do_corpo_da_resposta() {
        let addr = fake(r#"{"embedding":[0.5,-1.0,2.0]}"#, true);
        assert_eq!(embed_at(&addr, "olá", Duration::from_secs(2)).unwrap(), vec![0.5, -1.0, 2.0]);
        let vazio = fake(r#"{"embedding":[]}"#, false);
        assert!(embed_at(&vazio, "olá", Duration::from_secs(2)).is_err());
    }

    #[test]
    fn cosseno_e_ranking_semantico() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert_eq!(cosine(&[1.0, 0.0], &[0.0, 1.0]), 0.0);
        assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0, "tamanhos diferentes");
        let docs = vec![vec![0.0, 1.0], vec![1.0, 0.1], vec![0.7, 0.7]];
        assert_eq!(semantic_rank(&[1.0, 0.0], &docs), vec![1, 2]);
    }

    #[test]
    fn fusao_sobe_quem_aparece_alto_nos_dois_e_sem_semantica_mantem_o_bm25() {
        assert_eq!(fuse(&[4, 7, 2], &[]), vec![4, 7, 2], "degrada para o BM25");
        let fused = fuse(&[5, 2, 7], &[9, 2, 8]);
        assert_eq!(fused[0], 2, "2 é o segundo nos dois");
        assert!(fused.contains(&9) && fused.contains(&5) && fused.len() == 5);
        assert_eq!(fuse(&[], &[5, 6]), vec![5, 6]);
    }
}
