//! Contrato de controle de código-fonte (T3 `packages/contracts/src/sourceControl.ts`): espécie do
//! host (aceita hosts desconhecidos: minúsculas, dígitos e `-`, até 64), pedido de mudança,
//! repositório, clonar/publicar, descoberta (VCS e hosts, com autenticação e contas), entrar por
//! código de dispositivo, acesso do app, favorito e os três erros com as mensagens do T3.
//!
//! Cada `decode_*` valida o JSON como o `Schema` do T3 e devolve o valor normalizado (textos
//! aparados, campos opcionais ausentes omitidos).

use serde_json::{Map, Value};

use crate::contratos::vcs_contrato::VCS_DRIVER_KINDS;

#[derive(Clone, Copy)]
enum T {
    /// `TrimmedNonEmptyString`.
    Aparado,
    Texto,
    Bool,
    Numero,
    /// `PositiveInt`.
    InteiroPositivo,
    /// `SourceControlProviderKind`.
    Especie,
    Literal(&'static [&'static str]),
    /// `Schema.Option(X)` em JSON (`{"_tag":"None"|"Some"}`, ou nulo/valor direto).
    Opcao(&'static T),
    NuloOu(&'static T),
    Lista(&'static T),
    Estrutura(&'static [Campo]),
}

#[derive(Clone, Copy, PartialEq)]
enum Req {
    Sim,
    /// `Schema.optional` / `optionalKey`.
    Nao,
}

type Campo = (&'static str, T, Req);

fn especie_ok(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && t.len() <= 64
        && t.starts_with(|c: char| c.is_ascii_lowercase())
        && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn validar(v: &Value, t: T, caminho: &str) -> Result<Value, String> {
    let erro = || Err(format!("{caminho} inválido"));
    match t {
        T::Aparado => match v.as_str().map(str::trim) {
            Some(s) if !s.is_empty() => Ok(Value::String(s.to_string())),
            _ => erro(),
        },
        T::Texto => if v.is_string() { Ok(v.clone()) } else { erro() },
        T::Bool => if v.is_boolean() { Ok(v.clone()) } else { erro() },
        T::Numero => if v.is_number() { Ok(v.clone()) } else { erro() },
        T::InteiroPositivo => match v.as_f64() {
            Some(n) if n.fract() == 0.0 && n >= 1.0 => Ok(v.clone()),
            _ => erro(),
        },
        T::Especie => match v.as_str() {
            // O filtro de padrão olha o valor já aparado.
            Some(s) if especie_ok(s) && s.trim() == s.trim() => Ok(Value::String(s.trim().to_string())),
            _ => erro(),
        },
        T::Literal(lista) => match v.as_str() {
            Some(s) if lista.contains(&s) => Ok(v.clone()),
            _ => erro(),
        },
        T::Opcao(inner) => match v {
            Value::Null => Ok(Value::Null),
            Value::Object(o) if o.get("_tag").and_then(Value::as_str) == Some("None") => Ok(Value::Null),
            Value::Object(o) if o.get("_tag").and_then(Value::as_str) == Some("Some") => validar(o.get("value").unwrap_or(&Value::Null), *inner, caminho),
            outro => validar(outro, *inner, caminho),
        },
        T::NuloOu(inner) => if v.is_null() { Ok(Value::Null) } else { validar(v, *inner, caminho) },
        T::Lista(inner) => match v.as_array() {
            Some(a) => a.iter().enumerate().map(|(i, x)| validar(x, *inner, &format!("{caminho}[{i}]"))).collect::<Result<Vec<_>, _>>().map(Value::Array),
            None => erro(),
        },
        T::Estrutura(campos) => {
            let Some(o) = v.as_object() else { return erro() };
            let mut out = Map::new();
            for (nome, tipo, req) in campos {
                let sub = if caminho.is_empty() { nome.to_string() } else { format!("{caminho}.{nome}") };
                match o.get(*nome) {
                    None if *req == Req::Nao => {}
                    // `Schema.Option` ausente é `None`.
                    None if matches!(tipo, T::Opcao(_)) => {
                        out.insert(nome.to_string(), Value::Null);
                    }
                    None => return Err(format!("{sub} ausente")),
                    Some(x) => {
                        out.insert(nome.to_string(), validar(x, *tipo, &sub)?);
                    }
                }
            }
            Ok(Value::Object(out))
        }
    }
}

const ESTADOS_PEDIDO: &[&str] = &["open", "closed", "merged"];
pub const SOURCE_CONTROL_REPOSITORY_VISIBILITY: &[&str] = &["private", "public"];
pub const SOURCE_CONTROL_CLONE_PROTOCOL: &[&str] = &["auto", "ssh", "https"];
pub const SOURCE_CONTROL_PUBLISH_STATUS: &[&str] = &["pushed", "remote_added"];
pub const SOURCE_CONTROL_DISCOVERY_STATUS: &[&str] = &["available", "missing"];
pub const SOURCE_CONTROL_PROVIDER_AUTH_STATUS: &[&str] = &["authenticated", "unauthenticated", "unknown"];
pub const SOURCE_CONTROL_SIGN_IN_FAILURE: &[&str] = &["unsupported", "not-started", "cancelled", "denied", "expired", "failed"];
const APP_ACCESS: &[&str] = &["covered", "not-covered", "signed-out"];

const PROVIDER_INFO: &[Campo] = &[("kind", T::Especie, Req::Sim), ("name", T::Aparado, Req::Sim), ("baseUrl", T::Texto, Req::Sim)];

const CHANGE_REQUEST: &[Campo] = &[
    ("provider", T::Especie, Req::Sim),
    ("number", T::InteiroPositivo, Req::Sim),
    ("title", T::Aparado, Req::Sim),
    ("url", T::Texto, Req::Sim),
    ("baseRefName", T::Aparado, Req::Sim),
    ("headRefName", T::Aparado, Req::Sim),
    ("headSha", T::Aparado, Req::Nao),
    ("state", T::Literal(ESTADOS_PEDIDO), Req::Sim),
    ("isDraft", T::Bool, Req::Nao),
    ("closedAt", T::NuloOu(&T::Texto), Req::Nao),
    ("mergedAt", T::NuloOu(&T::Texto), Req::Nao),
    ("updatedAt", T::Opcao(&T::Aparado), Req::Sim),
    ("isCrossRepository", T::Bool, Req::Nao),
    ("headRepositoryNameWithOwner", T::NuloOu(&T::Aparado), Req::Nao),
    ("headRepositoryOwnerLogin", T::NuloOu(&T::Aparado), Req::Nao),
];

const CLONE_URLS: &[Campo] = &[("nameWithOwner", T::Aparado, Req::Sim), ("url", T::Aparado, Req::Sim), ("sshUrl", T::Aparado, Req::Sim)];

const REPOSITORY_INFO: &[Campo] = &[
    ("provider", T::Especie, Req::Sim),
    ("nameWithOwner", T::Aparado, Req::Sim),
    ("url", T::Aparado, Req::Sim),
    ("sshUrl", T::Aparado, Req::Sim),
];

const LOOKUP_INPUT: &[Campo] = &[("provider", T::Especie, Req::Sim), ("repository", T::Aparado, Req::Sim), ("cwd", T::Aparado, Req::Nao)];

const CLONE_INPUT: &[Campo] = &[
    ("provider", T::Especie, Req::Nao),
    ("repository", T::Aparado, Req::Nao),
    ("remoteUrl", T::Aparado, Req::Nao),
    ("destinationPath", T::Aparado, Req::Sim),
    ("protocol", T::Literal(SOURCE_CONTROL_CLONE_PROTOCOL), Req::Nao),
];

const CLONE_RESULT: &[Campo] = &[("cwd", T::Aparado, Req::Sim), ("remoteUrl", T::Aparado, Req::Sim), ("repository", T::NuloOu(&T::Estrutura(REPOSITORY_INFO)), Req::Sim)];

const PUBLISH_INPUT: &[Campo] = &[
    ("cwd", T::Aparado, Req::Sim),
    ("provider", T::Especie, Req::Sim),
    ("repository", T::Aparado, Req::Sim),
    ("visibility", T::Literal(SOURCE_CONTROL_REPOSITORY_VISIBILITY), Req::Sim),
    ("remoteName", T::Aparado, Req::Nao),
    ("protocol", T::Literal(SOURCE_CONTROL_CLONE_PROTOCOL), Req::Nao),
];

const PUBLISH_RESULT: &[Campo] = &[
    ("repository", T::Estrutura(REPOSITORY_INFO), Req::Sim),
    ("remoteName", T::Aparado, Req::Sim),
    ("remoteUrl", T::Aparado, Req::Sim),
    ("branch", T::Aparado, Req::Sim),
    ("status", T::Literal(SOURCE_CONTROL_PUBLISH_STATUS), Req::Sim),
];

const AUTH_ACCOUNT: &[Campo] = &[
    ("host", T::Aparado, Req::Sim),
    ("account", T::Aparado, Req::Sim),
    ("active", T::Bool, Req::Sim),
    ("authenticated", T::Bool, Req::Sim),
    ("error", T::Aparado, Req::Nao),
    // Login vindo de variável de token (como `GH_TOKEN`), que vence as Configurações.
    ("environmentVariable", T::Aparado, Req::Nao),
];

const PROVIDER_AUTH: &[Campo] = &[
    ("status", T::Literal(SOURCE_CONTROL_PROVIDER_AUTH_STATUS), Req::Sim),
    ("account", T::Opcao(&T::Aparado), Req::Sim),
    ("host", T::Opcao(&T::Aparado), Req::Sim),
    ("detail", T::Opcao(&T::Aparado), Req::Sim),
    ("accounts", T::Lista(&T::Estrutura(AUTH_ACCOUNT)), Req::Nao),
];

const VCS_DISCOVERY_ITEM: &[Campo] = &[
    ("kind", T::Literal(&VCS_DRIVER_KINDS), Req::Sim),
    ("implemented", T::Bool, Req::Sim),
    ("label", T::Aparado, Req::Sim),
    ("executable", T::Aparado, Req::Nao),
    ("status", T::Literal(SOURCE_CONTROL_DISCOVERY_STATUS), Req::Sim),
    ("version", T::Opcao(&T::Aparado), Req::Sim),
    ("installHint", T::Aparado, Req::Sim),
    ("detail", T::Opcao(&T::Aparado), Req::Sim),
];

const PROVIDER_DISCOVERY_ITEM: &[Campo] = &[
    ("kind", T::Especie, Req::Sim),
    ("label", T::Aparado, Req::Sim),
    ("executable", T::Aparado, Req::Nao),
    ("status", T::Literal(SOURCE_CONTROL_DISCOVERY_STATUS), Req::Sim),
    ("version", T::Opcao(&T::Aparado), Req::Sim),
    ("installHint", T::Aparado, Req::Sim),
    ("detail", T::Opcao(&T::Aparado), Req::Sim),
    ("auth", T::Estrutura(PROVIDER_AUTH), Req::Sim),
    // O servidor entra pelo app do host; o cliente só oferece então.
    ("appSignIn", T::Bool, Req::Nao),
];

const DISCOVERY_RESULT: &[Campo] = &[
    ("versionControlSystems", T::Lista(&T::Estrutura(VCS_DISCOVERY_ITEM)), Req::Sim),
    ("sourceControlProviders", T::Lista(&T::Estrutura(PROVIDER_DISCOVERY_ITEM)), Req::Sim),
];

const SIGN_IN_INPUT: &[Campo] = &[("provider", T::Especie, Req::Sim), ("host", T::Aparado, Req::Sim)];
const SIGN_IN_PROMPT: &[Campo] = &[("userCode", T::Aparado, Req::Sim), ("verificationUri", T::Aparado, Req::Sim), ("expiresAt", T::Numero, Req::Sim)];
const SIGN_IN_RESULT: &[Campo] = &[("account", T::Aparado, Req::Sim)];
const APP_ACCESS_INPUT: &[Campo] = &[("provider", T::Especie, Req::Sim), ("host", T::Aparado, Req::Sim), ("repository", T::Aparado, Req::Sim)];
const APP_ACCESS_RESULT: &[Campo] = &[("status", T::Literal(APP_ACCESS), Req::Sim)];

macro_rules! decodificador {
    ($($nome:ident => $spec:expr;)*) => {
        $(pub fn $nome(v: &Value) -> Result<Value, String> {
            validar(v, T::Estrutura($spec), "")
        })*
    };
}

decodificador! {
    decode_source_control_provider_info => PROVIDER_INFO;
    decode_change_request => CHANGE_REQUEST;
    decode_source_control_repository_clone_urls => CLONE_URLS;
    decode_source_control_repository_info => REPOSITORY_INFO;
    decode_source_control_repository_lookup_input => LOOKUP_INPUT;
    decode_source_control_clone_repository_input => CLONE_INPUT;
    decode_source_control_clone_repository_result => CLONE_RESULT;
    decode_source_control_publish_repository_input => PUBLISH_INPUT;
    decode_source_control_publish_repository_result => PUBLISH_RESULT;
    decode_source_control_provider_auth => PROVIDER_AUTH;
    decode_vcs_discovery_item => VCS_DISCOVERY_ITEM;
    decode_source_control_provider_discovery_item => PROVIDER_DISCOVERY_ITEM;
    decode_source_control_discovery_result => DISCOVERY_RESULT;
    decode_source_control_sign_in_input => SIGN_IN_INPUT;
    decode_source_control_sign_in_prompt => SIGN_IN_PROMPT;
    decode_source_control_sign_in_result => SIGN_IN_RESULT;
    decode_source_control_app_access_input => APP_ACCESS_INPUT;
    decode_source_control_app_access => APP_ACCESS_RESULT;
    decode_source_control_starred_input => APP_ACCESS_INPUT;
}

/// `SourceControlProviderKind`: aceita hosts desconhecidos para o cliente cair na apresentação genérica.
pub fn decode_source_control_provider_kind(v: &str) -> Option<String> {
    especie_ok(v).then(|| v.trim().to_string())
}

/// `SourceControlProviderError.message`.
pub fn source_control_provider_error_message(provider: &str, operation: &str, detail: &str) -> String {
    format!("Source control provider {provider} failed in {operation}: {detail}")
}

/// `SourceControlSignInError.message` é o próprio detalhe.
pub fn source_control_sign_in_error_message(detail: &str) -> String {
    detail.to_string()
}

/// `SourceControlRepositoryError.message`.
pub fn source_control_repository_error_message(provider: &str, operation: &str, detail: &str) -> String {
    format!("Source control repository operation {operation} failed for {provider}: {detail}")
}
