//! `JSON.parse` e `JSON.stringify(valor, null, 2)` com a semântica do JavaScript, para os portes
//! que reformatam texto de ferramenta: a ordem das chaves é a do texto (com as chaves de índice de
//! array primeiro, em ordem numérica, como num objeto JS), números viram `f64` e são escritos como
//! `Number.prototype.toString` (`1e+21`, `1e-7`, `0.1`), e chave repetida fica na primeira posição
//! com o último valor. O `serde_json` do projeto ordena as chaves, então não serve para isso.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

/// `Number.prototype.toString()` (base 10).
pub fn js_number_to_string(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v == 0.0 {
        return "0".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v < 0.0 {
        return format!("-{}", js_number_to_string(-v));
    }
    // Dígitos mais curtos que voltam ao mesmo f64 (o Rust e o JS concordam nesses dígitos).
    let e = format!("{v:e}");
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp + 1;
    if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sinal = if n - 1 < 0 { '-' } else { '+' };
        let ex = (n - 1).abs();
        if k == 1 {
            format!("{digits}e{sinal}{ex}")
        } else {
            format!("{}.{}e{sinal}{ex}", &digits[..1], &digits[1..])
        }
    }
}

struct Leitor<'a> {
    s: &'a [u8],
    i: usize,
}

impl Leitor<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn valor(&mut self) -> Option<Json> {
        self.ws();
        match *self.s.get(self.i)? {
            b'n' => self.literal("null", Json::Null),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'"' => self.texto().map(Json::Str),
            b'[' => {
                self.i += 1;
                let mut itens = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(Json::Arr(itens));
                }
                loop {
                    itens.push(self.valor()?);
                    self.ws();
                    match *self.s.get(self.i)? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(Json::Arr(itens));
                        }
                        _ => return None,
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut campos: Vec<(String, Json)> = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(Json::Obj(campos));
                }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') {
                        return None;
                    }
                    let chave = self.texto()?;
                    self.ws();
                    if self.s.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    let v = self.valor()?;
                    match campos.iter_mut().find(|(k, _)| *k == chave) {
                        Some(c) => c.1 = v,
                        None => campos.push((chave, v)),
                    }
                    self.ws();
                    match *self.s.get(self.i)? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(Json::Obj(ordem_js(campos)));
                        }
                        _ => return None,
                    }
                }
            }
            b'-' | b'0'..=b'9' => self.numero(),
            _ => None,
        }
    }

    fn literal(&mut self, p: &str, v: Json) -> Option<Json> {
        if self.s[self.i..].starts_with(p.as_bytes()) {
            self.i += p.len();
            Some(v)
        } else {
            None
        }
    }

    fn numero(&mut self) -> Option<Json> {
        let ini = self.i;
        if self.s.get(self.i) == Some(&b'-') {
            self.i += 1;
        }
        match self.s.get(self.i)? {
            b'0' => self.i += 1,
            b'1'..=b'9' => {
                while self.s.get(self.i).is_some_and(u8::is_ascii_digit) {
                    self.i += 1;
                }
            }
            _ => return None,
        }
        if self.s.get(self.i) == Some(&b'.') {
            self.i += 1;
            let d = self.i;
            while self.s.get(self.i).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
            if self.i == d {
                return None;
            }
        }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.s.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            let d = self.i;
            while self.s.get(self.i).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
            if self.i == d {
                return None;
            }
        }
        let t = std::str::from_utf8(&self.s[ini..self.i]).ok()?;
        t.parse::<f64>().ok().map(Json::Num)
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }

    fn texto(&mut self) -> Option<String> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let a = self.hex4()?;
                            if (0xD800..0xDC00).contains(&a) && self.s[self.i..].starts_with(b"\\u") {
                                let volta = self.i;
                                self.i += 2;
                                let b = self.hex4()?;
                                if (0xDC00..0xE000).contains(&b) {
                                    char::from_u32(0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00))?
                                } else {
                                    self.i = volta;
                                    '\u{FFFD}'
                                }
                            } else {
                                char::from_u32(a).unwrap_or('\u{FFFD}')
                            }
                        }
                        _ => return None,
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                0..=0x1f => return None,
                _ => out.push(c),
            }
        }
    }
}

fn indice_de_array(k: &str) -> Option<u32> {
    let n: u32 = k.parse().ok()?;
    (n.to_string() == k && n != u32::MAX).then_some(n)
}

/// Objeto JS: chaves de índice primeiro, em ordem numérica; o resto na ordem de inserção.
fn ordem_js(campos: Vec<(String, Json)>) -> Vec<(String, Json)> {
    let (mut idx, resto): (Vec<_>, Vec<_>) = campos.into_iter().partition(|(k, _)| indice_de_array(k).is_some());
    idx.sort_by_key(|(k, _)| indice_de_array(k).unwrap());
    idx.into_iter().chain(resto).collect()
}

/// `JSON.parse`: `None` onde o JS lança.
pub fn parse(texto: &str) -> Option<Json> {
    let mut l = Leitor { s: texto.as_bytes(), i: 0 };
    let v = l.valor()?;
    l.ws();
    (l.i == l.s.len()).then_some(v)
}

fn escrever_texto(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn escrever(out: &mut String, v: &Json, nivel: usize) {
    let recuo = |n: usize| "  ".repeat(n);
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Num(n) => out.push_str(&if n.is_finite() { js_number_to_string(*n) } else { "null".into() }),
        Json::Str(s) => escrever_texto(out, s),
        Json::Arr(a) if a.is_empty() => out.push_str("[]"),
        Json::Obj(o) if o.is_empty() => out.push_str("{}"),
        Json::Arr(a) => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                out.push_str(&recuo(nivel + 1));
                escrever(out, x, nivel + 1);
                if i + 1 < a.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&recuo(nivel));
            out.push(']');
        }
        Json::Obj(o) => {
            out.push_str("{\n");
            for (i, (k, x)) in o.iter().enumerate() {
                out.push_str(&recuo(nivel + 1));
                escrever_texto(out, k);
                out.push_str(": ");
                escrever(out, x, nivel + 1);
                if i + 1 < o.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&recuo(nivel));
            out.push('}');
        }
    }
}

/// `JSON.stringify(valor, null, 2)`.
pub fn stringify_pretty(v: &Json) -> String {
    let mut out = String::new();
    escrever(&mut out, v, 0);
    out
}

/// Converte um `serde_json::Value` (chaves já em ordem alfabética, limitação do `serde_json` sem
/// `preserve_order`) para `Json`, reaplicando a ordem de objeto JS.
pub fn from_value(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => Json::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Json::Str(s.clone()),
        Value::Array(a) => Json::Arr(a.iter().map(from_value).collect()),
        Value::Object(o) => Json::Obj(ordem_js(o.iter().map(|(k, v)| (k.clone(), from_value(v))).collect())),
    }
}

/// `JSON.stringify(valor, null, 2)` de um `serde_json::Value`.
pub fn stringify_value_pretty(v: &Value) -> String {
    stringify_pretty(&from_value(v))
}
