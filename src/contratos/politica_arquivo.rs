//! Onde a política gerida mora na máquina e como lê-la: o arquivo de política, o perfil de
//! configuração do macOS e a chave de Políticas do registro do Windows (valor `Policy` com o JSON
//! inteiro ou os valores do modelo da Política de Grupo). Duas fontes são recusadas, nunca mescladas.
//!
//! Portions adapted from t3code (`packages/shared/src/managedPolicyFile.ts`), Copyright (c) 2026
//! T3 Tools Inc., MIT.
//!
//! Diferença local: o T3 lê o registro pela API Win32 (ffi-rs). O Rizoma não tem crate de FFI nem
//! de registro, então o leitor real usa `reg query` na visão de 64 bits; a decisão (o que é ausência,
//! o que é falha, como os valores viram documento) é a mesma e é testada com um registro falso.

use crate::contratos::politica_documento::decode_managed_policy_document;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::process::Command;

/// `ManagedPolicyFileError`: caminho e motivo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErroPolitica {
    pub path: String,
    pub reason: String,
}

impl ErroPolitica {
    fn novo(path: &str, reason: impl Into<String>) -> Self {
        Self { path: path.into(), reason: reason.into() }
    }

    /// A mensagem que impede o app de iniciar.
    pub fn message(&self) -> String {
        format!("T3 Code cannot use the managed policy at {}: {}. It will not start until an administrator fixes this.", self.path, self.reason)
    }
}

/// `managedPolicyPath`.
pub fn managed_policy_path(platform: &str) -> &'static str {
    match platform {
        "darwin" => "/Library/Application Support/T3Code/policy.json",
        // Nem ProgramData (o usuário cria a pasta antes) nem %ProgramFiles% (o usuário aponta).
        "win32" => "C:\\Program Files\\T3Code\\policy.json",
        _ => "/etc/t3code/policy.json",
    }
}

pub const MACOS_MANAGED_PREFERENCES_PATH: &str = "/Library/Managed Preferences/com.t3tools.t3code.plist";
pub const WINDOWS_POLICY_SUBKEY: &str = "SOFTWARE\\Policies\\T3Tools\\T3Code";
pub const WINDOWS_POLICY_KEY: &str = "HKLM\\SOFTWARE\\Policies\\T3Tools\\T3Code";
const PLUTIL: &str = "/usr/bin/plutil";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Texto,
    Json,
    Booleano,
}

/// `WINDOWS_POLICY_VALUES`: cada valor de controle da Política de Grupo e onde ele cai no documento.
const VALORES: &[(&str, Tipo, &[&str])] = &[
    ("Organization", Tipo::Texto, &["organization"]),
    ("SupportUrl", Tipo::Texto, &["supportUrl"]),
    ("Settings", Tipo::Json, &["settings"]),
    ("MaxRuntimeMode", Tipo::Texto, &["limits", "maxRuntimeMode"]),
    ("Connect", Tipo::Booleano, &["limits", "connect"]),
    ("WebhookTasks", Tipo::Booleano, &["limits", "webhookTasks"]),
    ("Telemetry", Tipo::Booleano, &["limits", "telemetry"]),
    ("BrowserCookieImport", Tipo::Booleano, &["limits", "browserCookieImport"]),
    ("PreviewTunnel", Tipo::Booleano, &["limits", "previewTunnel"]),
    ("ProviderInstances", Tipo::Json, &["limits", "providers", "instances"]),
    ("UpdatesMode", Tipo::Texto, &["limits", "updates", "mode"]),
    ("UpdatesFeedUrl", Tipo::Texto, &["limits", "updates", "feedUrl"]),
    ("AllowNightly", Tipo::Booleano, &["limits", "updates", "allowNightly"]),
];

/// `WINDOWS_POLICY_LISTS`: subchaves de caixas de seleção; cada valor 1 é um item da lista.
const LISTAS: &[(&str, &[&str])] = &[("Clients", &["limits", "clients"]), ("AllowedDrivers", &["limits", "providers", "allowedDrivers"])];

/// `WINDOWS_POLICY_GROUPS`: as listas e as atualizações; o DWORD próprio diz se a política está desativada.
const GRUPOS: &[(&str, &[&str])] = &[("Clients", &["limits", "clients"]), ("AllowedDrivers", &["limits", "providers", "allowedDrivers"]), ("Updates", &["limits", "updates"])];

const CLIENTES: [&str; 3] = ["desktop", "local-browser", "remote"];

/// Um valor do registro; `REG_EXPAND_SZ` e os demais tipos leem como `Outro`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValorRegistro {
    Texto { name: String, data: String },
    Dword { name: String, data: u32 },
    Outro { name: String },
}

impl ValorRegistro {
    pub fn name(&self) -> &str {
        match self {
            Self::Texto { name, .. } | Self::Dword { name, .. } | Self::Outro { name } => name,
        }
    }

    fn com_nome(&self, n: &str) -> Self {
        match self {
            Self::Texto { data, .. } => Self::Texto { name: n.into(), data: data.clone() },
            Self::Dword { data, .. } => Self::Dword { name: n.into(), data: *data },
            Self::Outro { .. } => Self::Outro { name: n.into() },
        }
    }
}

/// `RegistryKey`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChaveRegistro {
    pub values: Vec<ValorRegistro>,
    pub subkeys: Vec<String>,
}

/// `WindowsRegistryError`: o erro do Win32 (5 = acesso negado) ou `None` quando o leitor não carrega.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErroRegistro {
    pub code: Option<u32>,
}

impl ErroRegistro {
    pub fn message(&self) -> String {
        match self.code {
            None => "the registry API cannot load".into(),
            Some(c) => format!("Windows error {c}"),
        }
    }
}

/// `WindowsRegistry.readMachineKey`: valores e subchaves de `HKLM\subkey` (visão de 64 bits);
/// `Ok(None)` quando a chave não existe.
pub trait RegistroWindows {
    fn read_machine_key(&self, subkey: &str) -> Result<Option<ChaveRegistro>, ErroRegistro>;
}

/// O que a máquina oferece à leitura: arquivos, o conversor de plist e o registro.
pub trait Maquina {
    fn existe(&self, path: &str) -> Result<bool, String>;
    fn ler_texto(&self, path: &str) -> Result<String, String>;
    /// `plutil -convert json -o - path`: saída e código de saída.
    fn plutil(&self, path: &str) -> Result<(String, i32), String>;
    fn registro(&self) -> &dyn RegistroWindows;
}

/// A chave excedente do documento, no formato do esquema do T3 (`["limits"]["maxRuntimeMod"]`).
fn chave_excedente(v: &Value) -> Option<String> {
    fn checa(v: &Value, permitidas: &[&str], prefixo: &str) -> Option<String> {
        let o = v.as_object()?;
        o.keys().find(|k| !permitidas.contains(&k.as_str())).map(|k| format!("{prefixo}[\"{k}\"]"))
    }
    let top = checa(v, &["schemaVersion", "organization", "supportUrl", "settings", "limits"], "");
    if top.is_some() {
        return top;
    }
    if let Some(l) = v.get("limits") {
        let r = checa(l, &["maxRuntimeMode", "clients", "connect", "webhookTasks", "telemetry", "browserCookieImport", "previewTunnel", "providers", "updates"], "[\"limits\"]");
        if r.is_some() {
            return r;
        }
        if let Some(p) = l.get("providers") {
            let r = checa(p, &["allowedDrivers", "instances"], "[\"limits\"][\"providers\"]");
            if r.is_some() {
                return r;
            }
        }
        if let Some(u) = l.get("updates") {
            let r = checa(u, &["mode", "feedUrl", "allowNightly"], "[\"limits\"][\"updates\"]");
            if r.is_some() {
                return r;
            }
        }
    }
    if let Some(s) = v.get("settings").and_then(Value::as_object) {
        for (k, item) in s {
            let r = checa(item, &["value", "locked"], &format!("[\"settings\"][\"{k}\"]"));
            if r.is_some() {
                return r;
            }
        }
    }
    None
}

/// `decodeDocument`: de texto JSON ou de um valor já lido; chave desconhecida é recusada.
fn decode_document(path: &str, raw: &Value) -> Result<Value, ErroPolitica> {
    let valor = match raw {
        Value::String(texto) => serde_json::from_str::<Value>(texto).ok(),
        outro => Some(outro.clone()),
    };
    let falha = |detalhe: String| ErroPolitica::novo(path, format!("it is not valid JSON or does not match the policy schema{detalhe}"));
    let Some(valor) = valor else { return Err(falha(String::new())) };
    if let Some(k) = chave_excedente(&valor) {
        return Err(falha(format!(" (Expected no excess property at {k})")));
    }
    match decode_managed_policy_document(&valor) {
        Ok(_) => Ok(valor),
        Err(e) => Err(falha(format!(" ({})", e.replace('\n', " ")))),
    }
}

/// `readManagedPolicyFile`: arquivo ausente é sem política.
pub fn read_managed_policy_file(m: &dyn Maquina, path: &str) -> Result<Option<Value>, ErroPolitica> {
    let existe = m.existe(path).map_err(|_| ErroPolitica::novo(path, "the file cannot be checked"))?;
    if !existe {
        return Ok(None);
    }
    let texto = m.ler_texto(path).map_err(|_| ErroPolitica::novo(path, "the file cannot be read"))?;
    decode_document(path, &Value::String(texto)).map(Some)
}

fn dword_booleano(v: &ValorRegistro) -> Option<bool> {
    match v {
        ValorRegistro::Dword { data: 0, .. } => Some(false),
        ValorRegistro::Dword { data: 1, .. } => Some(true),
        _ => None,
    }
}

fn poe(doc: &mut Map<String, Value>, caminho: &[&str], valor: Value) {
    let mut no = doc;
    for seg in &caminho[..caminho.len() - 1] {
        no = no.entry(seg.to_string()).or_insert_with(|| json!({})).as_object_mut().unwrap();
    }
    no.insert(caminho[caminho.len() - 1].to_string(), valor);
}

/// `windowsPolicyDocument`: o documento que os valores do modelo descrevem, `Ok(None)` quando não
/// descrevem nenhum, ou por que não descrevem. `(subchave, valor)`, com `""` para a própria chave.
pub fn windows_policy_document(valores: &[(String, ValorRegistro)], drivers_conhecidos: &[&str]) -> Result<Option<Value>, String> {
    let canonico = |n: &str| -> String {
        VALORES.iter().map(|(k, _, _)| *k).chain(GRUPOS.iter().map(|(k, _)| *k)).find(|k| k.eq_ignore_ascii_case(n)).map(str::to_string).unwrap_or_else(|| n.to_string())
    };
    let valores: Vec<(String, ValorRegistro)> = valores.iter().map(|(k, v)| if k.is_empty() { (k.clone(), v.com_nome(&canonico(v.name()))) } else { (k.clone(), v.clone()) }).collect();
    let grupo = |n: &str| GRUPOS.iter().find(|(k, _)| *k == n).map(|(_, p)| *p);
    let lista_de = |n: &str| LISTAS.iter().find(|(k, _)| *k == n).map(|(_, p)| *p);
    let mut doc = Map::new();
    doc.insert("schemaVersion".into(), json!(1));
    let mut listas: Vec<(String, Vec<String>)> = vec![];
    let mut desativados: Vec<&[&str]> = vec![];
    for (k, v) in &valores {
        let Some(caminho) = (k.is_empty()).then(|| grupo(v.name())).flatten() else { continue };
        let Some(ativo) = dword_booleano(v) else { return Err(format!("{} must be a DWORD of 0 or 1", v.name())) };
        if !ativo {
            desativados.push(caminho);
        } else if lista_de(v.name()).is_some() {
            listas.push((v.name().to_string(), vec![]));
        }
    }
    let livre = |caminho: &[&str], desativados: &Vec<&[&str]>| !desativados.iter().any(|p| p.iter().enumerate().all(|(i, s)| caminho.get(i) == Some(s)));
    for (k, v) in &valores {
        let onde = if k.is_empty() { v.name().to_string() } else { format!("{k}\\{}", v.name()) };
        if !k.is_empty() {
            let Some(marcado) = dword_booleano(v) else { return Err(format!("{onde} must be a DWORD of 0 or 1")) };
            if !listas.iter().any(|(n, _)| n == k) {
                listas.push((k.clone(), vec![]));
            }
            if marcado {
                let nomes: Vec<&str> = if k == "Clients" { CLIENTES.to_vec() } else { drivers_conhecidos.to_vec() };
                let nome = nomes.iter().find(|n| n.eq_ignore_ascii_case(v.name())).map(|n| n.to_string()).unwrap_or_else(|| v.name().to_string());
                listas.iter_mut().find(|(n, _)| n == k).unwrap().1.push(nome);
            }
            continue;
        }
        if grupo(v.name()).is_some() {
            continue;
        }
        let Some((_, tipo, caminho)) = VALORES.iter().find(|(n, _, _)| *n == v.name()) else { return Err(format!("{} is not a T3 Code policy value", v.name())) };
        if *tipo == Tipo::Booleano {
            let Some(b) = dword_booleano(v) else { return Err(format!("{onde} must be a DWORD of 0 or 1")) };
            if livre(caminho, &desativados) {
                poe(&mut doc, caminho, json!(b));
            }
            continue;
        }
        let ValorRegistro::Texto { data, .. } = v else { return Err(format!("{onde} must be a string (REG_SZ)")) };
        // A Política de Grupo grava texto vazio para uma caixa deixada em branco.
        if data.is_empty() {
            continue;
        }
        let valor = if *tipo == Tipo::Texto { json!(data) } else { serde_json::from_str::<Value>(data).map_err(|_| format!("{onde} is not valid JSON"))? };
        if livre(caminho, &desativados) {
            poe(&mut doc, caminho, valor);
        }
    }
    for (k, lista) in listas {
        if let Some(caminho) = lista_de(&k) {
            if livre(caminho, &desativados) {
                poe(&mut doc, caminho, json!(lista));
            }
        }
    }
    // Políticas desativadas deixam valores que não restringem nada.
    if doc.len() == 1 {
        return Ok(None);
    }
    if !doc.contains_key("organization") {
        return Err("set the Organization policy whenever another T3 Code policy is set".into());
    }
    Ok(Some(Value::Object(doc)))
}

fn sem_chaves_de_perfil(v: Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(o.into_iter().filter(|(k, _)| !k.starts_with("Payload") && !k.starts_with('_')).collect()),
        outro => outro,
    }
}

/// `unwrapForced`: o perfil instalado guarda as chaves direto, os do estilo MCX sob
/// `Forced[0].mcx_preference_settings`; chave ao lado do invólucro ou segunda entrada não desembrulha.
pub fn unwrap_forced(texto: &str) -> Value {
    let Ok(lido) = serde_json::from_str::<Value>(texto) else { return Value::String(texto.into()) };
    let prefs = sem_chaves_de_perfil(lido);
    if let Some(o) = prefs.as_object() {
        if o.len() == 1 {
            if let Some(Value::Array(forced)) = o.get("Forced") {
                if forced.len() == 1 {
                    if let Some(f) = forced[0].as_object() {
                        if f.len() == 1 {
                            if let Some(s) = f.get("mcx_preference_settings") {
                                return sem_chaves_de_perfil(s.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    prefs
}

/// A política vinda da plataforma, com a fonte; `Ok(None)` sem política.
pub fn read_platform_policy(m: &dyn Maquina, platform: &str, drivers: &[&str]) -> Result<Option<(String, Value)>, ErroPolitica> {
    if platform == "darwin" {
        let path = MACOS_MANAGED_PREFERENCES_PATH;
        if !m.existe(path).map_err(|_| ErroPolitica::novo(path, "the profile cannot be checked"))? {
            return Ok(None);
        }
        let (saida, codigo) = m.plutil(path).map_err(|_| ErroPolitica::novo(path, "the profile cannot be read"))?;
        if codigo != 0 {
            return Err(ErroPolitica::novo(path, "the profile cannot be read"));
        }
        return Ok(Some((path.into(), decode_document(path, &unwrap_forced(&saida))?)));
    }
    if platform != "win32" {
        return Ok(None);
    }
    let path = WINDOWS_POLICY_KEY;
    let ler = |sub: &str| {
        m.registro().read_machine_key(sub).map_err(|e| {
            ErroPolitica::novo(
                path,
                match e.code {
                    None => "this T3 Code install cannot load its registry reader; reinstall T3 Code".to_string(),
                    Some(_) => format!("the registry cannot be read ({})", e.message()),
                },
            )
        })
    };
    let recusa = |motivo: String| ErroPolitica::novo(path, motivo);
    let Some(raiz) = ler(WINDOWS_POLICY_SUBKEY)? else { return Ok(None) };
    if let Some(json) = raiz.values.iter().find(|v| v.name().eq_ignore_ascii_case("policy")) {
        // "Não configurado" limpa os valores de uma lista mas pode deixar a subchave vazia.
        let mut do_modelo = raiz.values.len() > 1;
        for sub in &raiz.subkeys {
            if do_modelo {
                break;
            }
            let filho = ler(&format!("{WINDOWS_POLICY_SUBKEY}\\{sub}"))?;
            do_modelo = filho.is_some_and(|f| !f.values.is_empty() || !f.subkeys.is_empty());
        }
        if do_modelo {
            return Err(recusa("it holds both a Policy value and Group Policy settings; deploy the policy one way".into()));
        }
        let ValorRegistro::Texto { data, .. } = json else { return Err(recusa("its Policy value is not a string (REG_SZ)".into())) };
        return Ok(Some((path.into(), decode_document(path, &Value::String(data.clone()))?)));
    }
    let mut valores: Vec<(String, ValorRegistro)> = raiz.values.iter().map(|v| (String::new(), v.clone())).collect();
    for sub in &raiz.subkeys {
        let Some((lista, _)) = LISTAS.iter().find(|(n, _)| n.eq_ignore_ascii_case(sub)) else { return Err(recusa(format!("{sub} is not a T3 Code policy key"))) };
        let Some(caixas) = ler(&format!("{WINDOWS_POLICY_SUBKEY}\\{sub}"))? else { continue };
        if let Some(neta) = caixas.subkeys.first() {
            return Err(recusa(format!("{sub}\\{neta} is not a T3 Code policy key")));
        }
        valores.extend(caixas.values.iter().map(|v| (lista.to_string(), v.clone())));
    }
    match windows_policy_document(&valores, drivers).map_err(recusa)? {
        None => Ok(None),
        Some(doc) => Ok(Some((path.into(), decode_document(path, &doc)?))),
    }
}

/// `readManagedPolicy`: a política da máquina, de onde o administrador a pôs. Duas fontes são
/// recusadas, para que o que vale nunca seja uma mistura que ninguém escreveu.
pub fn read_managed_policy(m: &dyn Maquina, platform: &str, drivers: &[&str]) -> Result<Option<(String, Value)>, ErroPolitica> {
    let arquivo_path = managed_policy_path(platform);
    let plataforma = read_platform_policy(m, platform, drivers);
    let arquivo = read_managed_policy_file(m, arquivo_path);
    let (plataforma, arquivo) = (plataforma?, arquivo?);
    if let (Some((fonte, _)), Some(_)) = (&plataforma, &arquivo) {
        return Err(ErroPolitica::novo(fonte, format!("a policy file at {arquivo_path} also exists; deploy the policy one way")));
    }
    Ok(plataforma.or(arquivo.map(|d| (arquivo_path.to_string(), d))))
}

// ---------------------------------------------------------------------------------------------
// A máquina real
// ---------------------------------------------------------------------------------------------

/// Leitor de registro por `reg query` (visão de 64 bits).
pub struct RegistroReg;

/// Lê a saída de `reg query HKLM\subkey`: linhas de valor (`    nome    TIPO    dado`) e subchaves.
pub fn ler_saida_reg(subkey: &str, saida: &str) -> ChaveRegistro {
    let raiz = format!("HKEY_LOCAL_MACHINE\\{subkey}").to_lowercase();
    let mut chave = ChaveRegistro::default();
    for linha in saida.lines() {
        if let Some(resto) = linha.strip_prefix("    ") {
            let partes: Vec<&str> = resto.splitn(3, "    ").collect();
            let (nome, tipo, dado) = (partes.first().copied().unwrap_or(""), partes.get(1).copied().unwrap_or(""), partes.get(2).copied().unwrap_or(""));
            let nome = if nome == "(Default)" || nome == "(Padrão)" { "" } else { nome };
            chave.values.push(match tipo {
                "REG_SZ" => ValorRegistro::Texto { name: nome.into(), data: dado.into() },
                "REG_DWORD" => match u32::from_str_radix(dado.trim().trim_start_matches("0x"), 16) {
                    Ok(n) => ValorRegistro::Dword { name: nome.into(), data: n },
                    Err(_) => ValorRegistro::Outro { name: nome.into() },
                },
                _ => ValorRegistro::Outro { name: nome.into() },
            });
        } else if linha.to_lowercase().starts_with(&format!("{raiz}\\")) {
            chave.subkeys.push(linha[raiz.len() + 1..].trim_end().to_string());
        }
    }
    chave
}

/// Como uma falha do `reg query` se lê: ausência, acesso negado ou falha sem explicação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalhaReg {
    Ausente,
    Negado,
    Desconhecida,
}

/// Classifica o `stderr` do `reg.exe` (a mensagem é traduzida: inglês e pt-BR).
pub fn classificar_falha_reg(stderr: &str) -> FalhaReg {
    let e = stderr.to_lowercase();
    if e.contains("denied") || e.contains("negado") {
        FalhaReg::Negado
    } else if e.contains("unable to find") || e.contains("localizar") || e.contains("não foi possível encontrar") {
        FalhaReg::Ausente
    } else {
        FalhaReg::Desconhecida
    }
}

impl RegistroWindows for RegistroReg {
    fn read_machine_key(&self, subkey: &str) -> Result<Option<ChaveRegistro>, ErroRegistro> {
        // Com a máquina carregada o `reg.exe` às vezes falha sem dizer por quê: tenta de novo
        // (até três vezes) em vez de tomar a falha por ausência da chave.
        for tentativa in 0..3 {
            let saida = Command::new("reg").args(["query", &format!("HKLM\\{subkey}"), "/reg:64"]).output().map_err(|_| ErroRegistro { code: None })?;
            if saida.status.success() {
                return Ok(Some(ler_saida_reg(subkey, &String::from_utf8_lossy(&saida.stdout))));
            }
            match classificar_falha_reg(&String::from_utf8_lossy(&saida.stderr)) {
                FalhaReg::Negado => return Err(ErroRegistro { code: Some(5) }),
                FalhaReg::Ausente => return Ok(None),
                FalhaReg::Desconhecida if tentativa < 2 => std::thread::sleep(std::time::Duration::from_millis(100)),
                FalhaReg::Desconhecida => {}
            }
        }
        Err(ErroRegistro { code: None })
    }
}

/// A máquina local: disco, `plutil` e `reg query`.
pub struct MaquinaLocal {
    pub registro: RegistroReg,
}

impl Maquina for MaquinaLocal {
    fn existe(&self, path: &str) -> Result<bool, String> {
        Path::new(path).try_exists().map_err(|e| e.to_string())
    }

    fn ler_texto(&self, path: &str) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|e| e.to_string())
    }

    fn plutil(&self, path: &str) -> Result<(String, i32), String> {
        let s = Command::new(PLUTIL).args(["-convert", "json", "-o", "-", path]).output().map_err(|e| e.to_string())?;
        Ok((String::from_utf8_lossy(&s.stdout).into_owned(), s.status.code().unwrap_or(-1)))
    }

    fn registro(&self) -> &dyn RegistroWindows {
        &self.registro
    }
}
