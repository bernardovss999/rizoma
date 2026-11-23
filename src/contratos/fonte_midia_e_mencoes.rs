//! Fonte de mídia, menções de modelo e texto traduzível de erro, do cliente do T3:
//! - `packages/client-runtime/src/mediaSource.ts` (imagem/vídeo direto, do workspace ou indisponível);
//! - `packages/client-runtime/src/composerModelMentions.ts` (`@modelo` no compositor e `model:<instância>/<modelo>`);
//! - `packages/client-runtime/src/errors/translatable.ts` (texto do erro: o traduzido, senão `message`).

use serde_json::Value;

use super::busca_modelos::{ordenar, ModeloBuscavel};
use super::caminhos::file_basename;
use super::edicao_pr_e_midia::{media_file_reference, media_reference_file_name, media_url_reference, RefMidia};
use super::imagens_markdown::{classify_markdown_image_source, markdown_image_source_fragment, MarkdownImageSource};
use super::preview_arquivo::{audio_mime_type_from_extension, media_mime_type, media_mime_type_from_extension};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcessoMidia {
    Direto(String),
    /// Lido do disco pela conversa; `so_host` quando o caminho era relativo.
    Ambiente { conversa: String, caminho: String, so_host: bool },
    Indisponivel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FonteMidia {
    pub tipo: &'static str,
    pub mime: String,
    pub nome: String,
    pub referencia: Option<RefMidia>,
    pub fragmento: String,
    pub acesso: AcessoMidia,
}

fn sem_busca_e_ancora(uri: &str) -> &str {
    uri.split(['?', '#']).next().unwrap_or(uri)
}

/// Tira `:linha[:coluna]` do fim do caminho.
fn sem_posicao(caminho: &str) -> &str {
    let mut fim = caminho.len();
    for _ in 0..2 {
        let parte = &caminho[..fim];
        match parte.rfind(':') {
            Some(i) if i + 1 < parte.len() && parte[i + 1..].chars().all(|c| c.is_ascii_digit()) && i > 1 => fim = i,
            _ => break,
        }
    }
    &caminho[..fim]
}

pub fn resolve_media_source(fonte: &str, conversa: Option<&str>, workspace: Option<&str>, caminho_resolvido: Option<&str>, imagem_embutida: bool) -> Option<FonteMidia> {
    let classe = match caminho_resolvido {
        Some(p) => MarkdownImageSource::WorkspaceFile { path: p.to_string(), relative: false },
        None => classify_markdown_image_source(Some(fonte), workspace),
    };
    let (caminho, relativo) = match &classe {
        MarkdownImageSource::Blocked => return None,
        MarkdownImageSource::Direct { uri } => (sem_busca_e_ancora(uri).to_string(), false),
        MarkdownImageSource::WorkspaceFile { path, relative } => (sem_posicao(path).to_string(), *relative),
    };
    let base = if caminho.to_ascii_lowercase().starts_with("data:") { String::new() } else { file_basename(&caminho) };
    let detectado = match &classe {
        MarkdownImageSource::Direct { uri } => media_mime_type(uri),
        _ => base.rfind('.').and_then(|i| {
            let ext = &base[i..];
            media_mime_type_from_extension(ext).or_else(|| audio_mime_type_from_extension(ext)).map(str::to_string)
        }),
    };
    let mime = detectado.or_else(|| imagem_embutida.then(|| "image/*".to_string()))?;
    if mime.starts_with("audio/") {
        return None;
    }
    let tipo = if mime.starts_with("video/") { "video" } else { "image" };
    let referencia = match &classe {
        MarkdownImageSource::Direct { uri } => media_url_reference(uri),
        _ => Some(media_file_reference(&caminho, workspace)),
    };
    let nome = referencia.as_ref().and_then(media_reference_file_name).filter(|n| !n.is_empty()).unwrap_or_else(|| if base.is_empty() { tipo.to_string() } else { base.clone() });
    let acesso = match (&classe, conversa) {
        (MarkdownImageSource::Direct { uri }, _) => AcessoMidia::Direto(uri.clone()),
        (_, None) => AcessoMidia::Indisponivel,
        (_, Some(c)) => AcessoMidia::Ambiente { conversa: c.to_string(), caminho: caminho.clone(), so_host: relativo },
    };
    Some(FonteMidia { tipo, mime, nome, referencia, fragmento: markdown_image_source_fragment(fonte), acesso })
}

const LIMITE_MENCOES: usize = 8;

/// Menções não têm espaço, então `:`, `/` e `-` separam palavras, como em `@gpt:traex`.
fn consultas_da_mencao(q: &str) -> Vec<String> {
    let espacado = q.split([':', '/']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ").trim().to_string();
    let sem_hifen = espacado.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    if sem_hifen.chars().filter(|c| !c.is_whitespace()).count() < 2 {
        return vec![];
    }
    if sem_hifen == espacado { vec![espacado] } else { vec![espacado, sem_hifen] }
}

fn comeca_palavra(palheiro: &str, token: &str) -> bool {
    let mut inicio = 0;
    while let Some(i) = palheiro[inicio..].find(token) {
        let pos = inicio + i;
        if pos == 0 || palheiro[..pos].chars().last().is_some_and(|c| !c.is_alphanumeric()) {
            return true;
        }
        inicio = pos + token.len().max(1);
        if inicio >= palheiro.len() {
            break;
        }
    }
    false
}

/// Modelos que casam com uma menção `@`, os melhores primeiro; `@` sozinho não casa nada.
pub fn rank_composer_model_mentions<T: Clone>(candidatos: &[T], busca: &str, buscavel: impl Fn(&T) -> ModeloBuscavel) -> Vec<T> {
    for palavras in consultas_da_mencao(busca) {
        let tokens: Vec<String> = palavras.to_lowercase().split_whitespace().map(str::to_string).collect();
        let literais: Vec<T> = candidatos
            .iter()
            .filter(|c| {
                let m = buscavel(c);
                let palheiro = [m.name, m.short_name.unwrap_or_default(), m.sub_provider.unwrap_or_default(), m.driver_kind, m.provider_display_name].join(" ").to_lowercase();
                tokens.iter().all(|t| comeca_palavra(&palheiro, t))
            })
            .cloned()
            .collect();
        let ordenados = ordenar(&literais, &palavras, &buscavel);
        if !ordenados.is_empty() {
            return ordenados.into_iter().take(LIMITE_MENCOES).collect();
        }
    }
    vec![]
}

/// Texto do pedido que nomeia instância e modelo para o agente (sem `@`, que viraria chip de arquivo).
pub fn format_composer_model_mention(instancia: &str, modelo: &str) -> String {
    format!("model:{instancia}/{modelo}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MencaoModelo {
    pub instancia: String,
    pub modelo: String,
    pub fonte: String,
    pub inicio: usize,
    pub fim: usize,
}

fn apara_slug(slug: &str) -> &str {
    let cs: Vec<char> = slug.chars().collect();
    let conta = |c: char| cs.iter().filter(|&&x| x == c).count() as i64;
    let mut fim = cs.len();
    let mut sobra: std::collections::HashMap<char, i64> = Default::default();
    while fim > 0 {
        let ult = cs[fim - 1];
        if ".;:!?".contains(ult) {
            fim -= 1;
            continue;
        }
        let abre = match ult {
            ')' => '(',
            ']' => '[',
            _ => break,
        };
        let excesso = *sobra.entry(ult).or_insert_with(|| conta(ult) - conta(abre));
        if excesso <= 0 {
            break;
        }
        sobra.insert(ult, excesso - 1);
        fim -= 1;
    }
    let bytes: usize = cs[..fim].iter().map(|c| c.len_utf8()).sum();
    &slug[..bytes]
}

/// Acha as referências `model:<instância>/<modelo>` (índices em bytes).
pub fn collect_composer_model_mentions(texto: &str) -> Vec<MencaoModelo> {
    let mut saida = Vec::new();
    let mut de = 0;
    while let Some(i) = texto[de..].find("model:") {
        let ini = de + i;
        de = ini + 6;
        let antes_ok = texto[..ini].chars().last().is_none_or(|c| c.is_whitespace() || matches!(c, ',' | '(' | '[' | '"' | '\''));
        if !antes_ok {
            continue;
        }
        let resto = &texto[ini + 6..];
        let inst_fim = resto.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(resto.len());
        let inst = &resto[..inst_fim];
        if inst.is_empty() || !inst.starts_with(|c: char| c.is_ascii_alphabetic()) || !resto[inst_fim..].starts_with('/') {
            continue;
        }
        let depois = &resto[inst_fim + 1..];
        let slug_fim = depois.find(|c: char| c.is_whitespace() || matches!(c, ',' | '"' | '\'')).unwrap_or(depois.len());
        let modelo = apara_slug(&depois[..slug_fim]);
        if modelo.is_empty() {
            continue;
        }
        let fim = ini + 6 + inst.len() + 1 + modelo.len();
        saida.push(MencaoModelo { instancia: inst.into(), modelo: modelo.into(), fonte: texto[ini..fim].into(), inicio: ini, fim });
        de = fim;
    }
    saida
}

/// Frases marcadas mostradas juntas, separadas por espaço.
pub fn resolve_marked_text(frases: &[String]) -> String {
    frases.join(" ")
}

/// `i18nMessage` do erro, quando é uma lista de textos.
pub fn error_i18n_message(erro: &Value) -> Option<Vec<String>> {
    let lista = erro.get("i18nMessage")?.as_array()?;
    lista.iter().map(|v| v.as_str().map(str::to_string)).collect()
}

/// O que mostrar para um erro: o texto marcado, senão `message` não vazio, senão nada.
pub fn error_display_message(erro: &Value) -> Option<String> {
    if let Some(t) = error_i18n_message(erro) {
        return Some(resolve_marked_text(&t));
    }
    erro.get("message").and_then(Value::as_str).filter(|m| !m.trim().is_empty()).map(str::to_string)
}

/// Texto de um `Error` lançado (objeto com `message`): o marcado, senão `message` mesmo vazio.
pub fn thrown_error_message(erro: &Value) -> Option<String> {
    let m = erro.get("message")?.as_str()?;
    Some(error_i18n_message(erro).map(|t| resolve_marked_text(&t)).unwrap_or_else(|| m.to_string()))
}

/// Leva a mensagem de outro erro (e o texto marcado, se houver) para `detail`/`message`.
pub fn detail_from_error(erro: &Value) -> (String, Option<Vec<String>>) {
    (erro.get("message").and_then(Value::as_str).unwrap_or("").to_string(), error_i18n_message(erro))
}
