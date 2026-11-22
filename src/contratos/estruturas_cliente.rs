//! Estruturas e utilitários puros do cliente do T3:
//! - `apps/web/src/lib/lruCache.ts` (cache LRU por entradas e por memória aproximada);
//! - `apps/web/src/lib/color.ts` (hex ⇄ HSV do seletor de cor);
//! - `apps/web/src/lib/utils.ts` (plataforma Windows, texto de busca normalizado, gerenciador de arquivos, UUID v4);
//! - `apps/web/src/lib/storage.ts` (armazenamento em memória e gravação adiada com debounce);
//! - `packages/client-runtime/src/errors/errorTrace.ts` (acha o `traceId` dentro de causas aninhadas).

use std::collections::{HashMap, VecDeque};

use serde_json::Value;

use super::caminhos::fold_latin_diacritics;

/// `LRUCache`: some a entrada mais antiga quando passa do número de entradas ou da memória.
#[derive(Debug)]
pub struct CacheLru<T> {
    max_entradas: usize,
    max_bytes: usize,
    ordem: VecDeque<String>,
    mapa: HashMap<String, (T, usize)>,
    total: usize,
}

impl<T: Clone> CacheLru<T> {
    pub fn new(max_entradas: usize, max_bytes: usize) -> Self {
        Self { max_entradas, max_bytes, ordem: VecDeque::new(), mapa: HashMap::new(), total: 0 }
    }

    pub fn get(&mut self, chave: &str) -> Option<T> {
        let v = self.mapa.get(chave)?.0.clone();
        self.promove(chave);
        Some(v)
    }

    fn promove(&mut self, chave: &str) {
        if let Some(p) = self.ordem.iter().position(|k| k == chave) {
            let k = self.ordem.remove(p).unwrap();
            self.ordem.push_back(k);
        }
    }

    pub fn set(&mut self, chave: &str, valor: T, tamanho: usize) {
        if tamanho > self.max_bytes {
            return;
        }
        if let Some((_, t)) = self.mapa.remove(chave) {
            self.total -= t;
            self.ordem.retain(|k| k != chave);
        }
        while (self.mapa.len() >= self.max_entradas || self.total + tamanho > self.max_bytes) && !self.mapa.is_empty() {
            let Some(velha) = self.ordem.pop_front() else { break };
            if let Some((_, t)) = self.mapa.remove(&velha) {
                self.total -= t;
            }
        }
        self.mapa.insert(chave.to_string(), (valor, tamanho));
        self.ordem.push_back(chave.to_string());
        self.total += tamanho;
    }

    pub fn clear(&mut self) {
        self.mapa.clear();
        self.ordem.clear();
        self.total = 0;
    }

    pub fn len(&self) -> usize {
        self.mapa.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mapa.is_empty()
    }

    pub fn tamanho_total(&self) -> usize {
        self.total
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

pub fn hex_to_hsv(hex: &str) -> Hsv {
    let n = u32::from_str_radix(hex.get(1..).unwrap_or(""), 16).unwrap_or(0);
    let r = ((n >> 16) & 255) as f64 / 255.0;
    let g = ((n >> 8) & 255) as f64 / 255.0;
    let b = (n & 255) as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let mut h = 0.0;
    if d != 0.0 {
        h = if max == r {
            ((g - b) / d) % 6.0
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h *= 60.0;
        if h < 0.0 {
            h += 360.0;
        }
    }
    Hsv { h, s: if max == 0.0 { 0.0 } else { d / max }, v: max }
}

pub fn hsv_to_hex(h: f64, s: f64, v: f64) -> String {
    let hn = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - (((hn / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if hn < 60.0 {
        (c, x, 0.0)
    } else if hn < 120.0 {
        (x, c, 0.0)
    } else if hn < 180.0 {
        (0.0, c, x)
    } else if hn < 240.0 {
        (0.0, x, c)
    } else if hn < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let canal = |v: f64| format!("{:02x}", ((v + m) * 255.0 + 0.5).floor() as u8);
    format!("#{}{}{}", canal(r), canal(g), canal(b))
}

pub fn is_windows_platform(plataforma: &str) -> bool {
    let p = plataforma.to_ascii_lowercase();
    p.starts_with("win")
}

pub fn is_mac_platform(plataforma: &str) -> bool {
    let p = plataforma.to_ascii_lowercase();
    p.starts_with("mac") || p == "darwin" || p.contains("iphone") || p.contains("ipad")
}

/// NFKD sem marcas, minúsculas, espaços colapsados e aparado.
pub fn normalize_search_text(valor: &str) -> String {
    let sem_marca: String = fold_latin_diacritics(valor)
        .chars()
        .filter(|c| !matches!(*c as u32, 0x300..=0x36F))
        .map(|c| match c {
            '\u{FB01}' => "fi".to_string(),
            '\u{FB02}' => "fl".to_string(),
            c if ('\u{FF01}'..='\u{FF5E}').contains(&c) => char::from_u32(c as u32 - 0xFEE0).unwrap().to_string(),
            c => c.to_string(),
        })
        .collect();
    sem_marca.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn get_local_file_manager_name(plataforma: &str) -> &'static str {
    if is_mac_platform(plataforma) {
        "Finder"
    } else if is_windows_platform(plataforma) {
        "Explorador de Arquivos"
    } else {
        "Arquivos"
    }
}

/// UUID v4 com bytes do gerador aleatório do sistema (semente do `RandomState`) e do relógio.
pub fn random_uuid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for (i, pedaco) in bytes.chunks_mut(8).enumerate() {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_usize(i);
        pedaco.copy_from_slice(&h.finish().to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

/// Armazenamento em memória, o reserva do `resolveStorage` quando não há outro.
#[derive(Debug, Default, Clone)]
pub struct ArmazemMemoria {
    mapa: HashMap<String, String>,
}

impl ArmazemMemoria {
    pub fn get_item(&self, nome: &str) -> Option<String> {
        self.mapa.get(nome).cloned()
    }
    pub fn set_item(&mut self, nome: &str, valor: &str) {
        self.mapa.insert(nome.into(), valor.into());
    }
    pub fn remove_item(&mut self, nome: &str) {
        self.mapa.remove(nome);
    }
}

/// `createDeferredStorage`: grava só depois de `espera_ms` sem novas escritas; `flush` grava já;
/// `remove_item` cancela a escrita pendente.
#[derive(Debug)]
pub struct ArmazemAdiado {
    pub base: ArmazemMemoria,
    espera_ms: u64,
    pendente: Option<(String, String, u64)>,
}

impl ArmazemAdiado {
    pub fn new(base: ArmazemMemoria, espera_ms: u64) -> Self {
        Self { base, espera_ms, pendente: None }
    }

    pub fn get_item(&self, nome: &str) -> Option<String> {
        self.base.get_item(nome)
    }

    pub fn set_item(&mut self, nome: &str, valor_serializado: String, agora_ms: u64) {
        self.pendente = Some((nome.into(), valor_serializado, agora_ms + self.espera_ms));
    }

    /// Chamado pelo laço; grava quando o prazo venceu.
    pub fn tique(&mut self, agora_ms: u64) {
        if self.pendente.as_ref().is_some_and(|(_, _, prazo)| agora_ms >= *prazo) {
            self.flush();
        }
    }

    pub fn flush(&mut self) {
        if let Some((n, v, _)) = self.pendente.take() {
            self.base.set_item(&n, &v);
        }
    }

    pub fn remove_item(&mut self, nome: &str) {
        self.pendente = None;
        self.base.remove_item(nome);
    }
}

const MAX_ERROR_TRACE_NODES: usize = 128;

/// Procura o primeiro `traceId` não vazio em `cause`, `errors[]` e falhas de `Cause` (`reasons`),
/// em profundidade, visitando no máximo 128 nós.
pub fn find_error_trace_id(erro: &Value) -> Option<String> {
    let mut pendentes: Vec<&Value> = vec![erro];
    let mut vistos: Vec<*const Value> = Vec::new();
    let mut inspecionados = 0;
    while let Some(atual) = pendentes.pop() {
        if inspecionados >= MAX_ERROR_TRACE_NODES {
            break;
        }
        inspecionados += 1;
        let Value::Object(reg) = atual else { continue };
        let ptr = atual as *const Value;
        if vistos.contains(&ptr) {
            continue;
        }
        vistos.push(ptr);
        if let Some(Value::String(t)) = reg.get("traceId") {
            if !t.trim().is_empty() {
                return Some(t.clone());
            }
        }
        if let Some(Value::Array(erros)) = reg.get("errors") {
            for e in erros.iter().rev() {
                pendentes.push(e);
            }
        }
        if let Some(Value::Array(razoes)) = reg.get("reasons") {
            for r in razoes.iter().rev() {
                match r.get("_tag").and_then(Value::as_str) {
                    Some("Fail") => pendentes.extend(r.get("error")),
                    Some("Die") => pendentes.extend(r.get("defect")),
                    _ => {}
                }
            }
        }
        if let Some(c) = reg.get("cause") {
            pendentes.push(c);
        }
    }
    None
}
