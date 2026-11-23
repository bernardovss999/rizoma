//! Cargas de uma resposta HTTP de servidor MCP (`packages/shared/src/mcpResponsePayloads.ts`).
//!
//! 202/204 não têm carga. `text/event-stream` (pelo tipo de mídia, em qualquer caixa) é lido como SSE: eventos
//! separados por duas quebras de linha (`\n`, `\r` ou `\r\n`, mesmo partidas entre pedaços de bytes), só as
//! linhas `data:` contam, cada evento é um JSON; o último evento sem separador não é entregue. O resto é um JSON
//! único (corpo vazio = nada).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde_json::Value;

/// Um separador começa no máximo três caracteres antes do que o pedaço novo completa.
const SEPARATOR_OVERLAP: usize = 3;

/// Leitor incremental de SSE: recebe pedaços de bytes e devolve os dados de cada evento completo.
#[derive(Default)]
pub struct LeitorSse {
    bytes_pendentes: Vec<u8>,
    texto: String,
    varrer_de: usize,
}

/// Fim de linha em `i`: `\r\n`, `\r` sem `\n` depois, ou `\n`. Devolve o tamanho.
fn fim_de_linha(b: &[u8], i: usize) -> Option<usize> {
    match b.get(i)? {
        b'\r' if b.get(i + 1) == Some(&b'\n') => Some(2),
        b'\r' | b'\n' => Some(1),
        _ => None,
    }
}

fn separador(b: &[u8], de: usize) -> Option<(usize, usize)> {
    (de..b.len()).find_map(|i| {
        let a = fim_de_linha(b, i)?;
        let c = fim_de_linha(b, i + a)?;
        Some((i, a + c))
    })
}

fn dados_do_evento(evento: &str) -> String {
    let mut linhas = Vec::new();
    let b = evento.as_bytes();
    let mut ini = 0;
    let mut i = 0;
    while i <= b.len() {
        let fim = if i == b.len() { Some(0) } else { fim_de_linha(b, i) };
        match fim {
            Some(n) => {
                linhas.push(&evento[ini..i]);
                i += n.max(1);
                ini = i;
            }
            None => i += 1,
        }
    }
    linhas
        .into_iter()
        .filter_map(|l| l.strip_prefix("data:"))
        .map(str::trim_start)
        .collect::<Vec<_>>()
        .join("\n")
}

impl LeitorSse {
    fn decodifica(&mut self, pedaco: &[u8]) {
        self.bytes_pendentes.extend_from_slice(pedaco);
        loop {
            match std::str::from_utf8(&self.bytes_pendentes) {
                Ok(s) => {
                    self.texto.push_str(s);
                    self.bytes_pendentes.clear();
                    return;
                }
                Err(e) => {
                    let ok = e.valid_up_to();
                    self.texto.push_str(std::str::from_utf8(&self.bytes_pendentes[..ok]).unwrap_or_default());
                    match e.error_len() {
                        None => {
                            self.bytes_pendentes.drain(..ok);
                            return;
                        }
                        Some(n) => {
                            self.texto.push('\u{FFFD}');
                            self.bytes_pendentes.drain(..ok + n);
                        }
                    }
                }
            }
        }
    }

    /// Junta um pedaço e devolve os dados (`data:`) dos eventos que ele completou, sem os vazios.
    pub fn alimenta(&mut self, pedaco: &[u8]) -> Vec<String> {
        self.decodifica(pedaco);
        let mut saida = Vec::new();
        while let Some((i, n)) = separador(self.texto.as_bytes(), self.varrer_de) {
            let dados = dados_do_evento(&self.texto[..i]);
            self.texto.drain(..i + n);
            self.varrer_de = 0;
            if !dados.is_empty() {
                saida.push(dados);
            }
        }
        let mut v = self.texto.len().saturating_sub(SEPARATOR_OVERLAP);
        while !self.texto.is_char_boundary(v) {
            v -= 1;
        }
        self.varrer_de = v;
        saida
    }
}

/// `responsePayloads` sobre a resposta inteira (status, `content-type` e pedaços do corpo como chegaram).
pub fn response_payloads(status: u16, content_type: Option<&str>, pedacos: &[&[u8]]) -> Result<Vec<Value>, String> {
    if status == 202 || status == 204 {
        return Ok(vec![]);
    }
    let midia = content_type.unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if midia == "text/event-stream" {
        let mut leitor = LeitorSse::default();
        let mut saida = Vec::new();
        for p in pedacos {
            for d in leitor.alimenta(p) {
                saida.push(serde_json::from_str(&d).map_err(|e| e.to_string())?);
            }
        }
        return Ok(saida);
    }
    let corpo: Vec<u8> = pedacos.concat();
    let texto = String::from_utf8_lossy(&corpo);
    if texto.trim().is_empty() {
        return Ok(vec![]);
    }
    serde_json::from_str(&texto).map(|v| vec![v]).map_err(|e| e.to_string())
}
