//! Do `packages/shared` do T3:
//! - `thirdPartyLicenses.ts`: lê o manifesto de licenças (recusa link que não é http(s) e entrada repetida),
//!   filtra por termos, rotula os pacotes e dá a chave de navegação de cada entrada;
//! - `PtyAdapter.ts`: a mensagem do erro ao abrir o PTY e a entrada binária (um byte por unidade). O processo
//!   em si é o `term::Session` (portable-pty), que abre, escreve, redimensiona e encerra.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntradaLicenca {
    pub bundles: Vec<String>,
    /// `custom` ou `package`.
    pub kind: String,
    pub license: String,
    pub name: String,
    pub notice_text: String,
    pub source_url: Option<String>,
    pub version: Option<String>,
}

fn is_http_url(v: &str) -> bool {
    let baixo = v.trim_start().to_ascii_lowercase();
    let resto = baixo.strip_prefix("https://").or_else(|| baixo.strip_prefix("http://"));
    resto.is_some_and(|r| !r.is_empty() && !r.starts_with('/'))
}

fn decode_entry(v: &Value, i: usize) -> Result<EntradaLicenca, String> {
    let Some(r) = v.as_object() else {
        return Err(format!("A entrada de licença {} não é um objeto.", i + 1));
    };
    let invalida = || format!("A entrada de licença {} tem formato inválido.", i + 1);
    let bundles: Option<Vec<String>> = r.get("bundles").and_then(Value::as_array).and_then(|a| a.iter().map(|e| e.as_str().map(str::to_owned)).collect());
    let bundles = bundles.filter(|b| !b.is_empty()).ok_or_else(invalida)?;
    let kind = r.get("kind").and_then(Value::as_str).filter(|k| *k == "custom" || *k == "package").ok_or_else(invalida)?;
    let texto = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    let (license, name, notice) = (texto("license"), texto("name"), texto("noticeText"));
    let (Some(license), Some(name), Some(notice_text)) = (license, name, notice) else { return Err(invalida()) };
    let source_url = match r.get("sourceUrl") {
        Some(Value::Null) => None,
        Some(Value::String(u)) if is_http_url(u) => Some(u.clone()),
        _ => return Err(invalida()),
    };
    let version = match r.get("version") {
        Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        _ => return Err(invalida()),
    };
    Ok(EntradaLicenca { bundles, kind: kind.to_owned(), license, name, notice_text, source_url, version })
}

/// `decodeThirdPartyLicenseManifest`.
pub fn decode_third_party_license_manifest(v: &Value) -> Result<Vec<EntradaLicenca>, String> {
    let entradas = match v.as_object() {
        Some(r) if r.get("schemaVersion").and_then(Value::as_u64) == Some(1) => r.get("entries").and_then(Value::as_array),
        _ => None,
    }
    .ok_or_else(|| "O manifesto de licenças de código aberto tem um formato sem suporte.".to_owned())?;
    let entradas: Vec<EntradaLicenca> = entradas.iter().enumerate().map(|(i, e)| decode_entry(e, i)).collect::<Result<_, _>>()?;
    let mut chaves = std::collections::HashSet::new();
    for e in &entradas {
        let k = third_party_license_entry_key(e);
        if !chaves.insert(k.clone()) {
            return Err(format!("O manifesto de licenças de código aberto tem uma entrada repetida: {k}"));
        }
    }
    Ok(entradas)
}

/// `filterThirdPartyLicenseEntries`: todos os termos têm de aparecer em nome, versão, licença ou pacotes.
pub fn filter_third_party_license_entries<'a>(es: &'a [EntradaLicenca], busca: &str) -> Vec<&'a EntradaLicenca> {
    let termos: Vec<String> = busca.split_whitespace().map(str::to_lowercase).collect();
    es.iter()
        .filter(|e| {
            if termos.is_empty() {
                return true;
            }
            let mut partes = vec![e.name.clone()];
            partes.extend(e.version.clone());
            partes.push(e.license.clone());
            partes.extend(e.bundles.iter().cloned());
            let alvo = partes.join(" ").to_lowercase();
            termos.iter().all(|t| alvo.contains(t))
        })
        .collect()
}

/// `formatLicenseBundles` (rótulos em pt-BR; desconhecido fica como veio).
pub fn format_license_bundles(bundles: &[String]) -> String {
    bundles
        .iter()
        .map(|b| match b.as_str() {
            "android" => "Android".to_owned(),
            "assets" => "Recursos".to_owned(),
            "desktop" => "Desktop".to_owned(),
            "device-tools" => "Ferramentas de dispositivo".to_owned(),
            "ios" => "iOS".to_owned(),
            "mobile" => "Celular".to_owned(),
            "server" => "Servidor".to_owned(),
            "web" => "Web".to_owned(),
            outro => outro.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `encodeURIComponent` do JS.
fn encode_uri_component(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// `thirdPartyLicenseEntryKey`: JSON de `[kind, name, version]`, codificado para URL; delimitadores não colidem.
pub fn third_party_license_entry_key(e: &EntradaLicenca) -> String {
    let json = serde_json::to_string(&serde_json::json!([e.kind, e.name, e.version])).unwrap_or_default();
    encode_uri_component(&json)
}

pub fn find_third_party_license_entry<'a>(es: &'a [EntradaLicenca], chave: &str) -> Option<&'a EntradaLicenca> {
    es.iter().find(|e| third_party_license_entry_key(e) == chave)
}

// ------------------------------------------------------------------------------------------------
// PtyAdapter
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErroAberturaPty {
    pub adapter: String,
    pub shell: Option<String>,
    pub attempted_shells: Vec<String>,
}

impl std::fmt::Display for ErroAberturaPty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let shell = self.shell.as_ref().map(|s| format!(" '{s}'")).unwrap_or_default();
        let tentados = if self.attempted_shells.is_empty() { String::new() } else { format!(" Shells tentados: {}.", self.attempted_shells.join(", ")) };
        write!(f, "Não foi possível abrir o processo do PTY{shell} com {}.{tentados}", self.adapter)
    }
}

/// `ptyInput`: entrada binária do terminal vira um byte por unidade (latin1); texto vai em UTF-8.
pub fn pty_input(data: &str, binary: bool) -> Vec<u8> {
    if binary {
        data.encode_utf16().map(|u| (u & 0xff) as u8).collect()
    } else {
        data.as_bytes().to_vec()
    }
}
