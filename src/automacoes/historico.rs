//! O histórico do compositor (seta para cima/baixo com o compositor vazio): só o que a pessoa digitou. Mensagens de
//! automação, de agente e do próprio app (papel de usuário, mas não escritas por ela) ficam de fora.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/chat/composerPromptHistory.ts`.

use crate::contratos::mensagem_usuario::{ATTACHMENT_ONLY_BOOTSTRAP_PROMPT, MensagemUsuario, resolve_user_message_presentation};

const ULTRATHINK: &str = "Ultrathink:\n";
const PLAN_PREFIX: &str = "PLEASE IMPLEMENT THIS PLAN:\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub id: String,
    pub prompt: String,
}

/// Onde a navegação está: a entrada lembrada e o texto que ela pôs no compositor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posicao {
    pub entry_id: String,
    pub recalled: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passo {
    pub posicao: Option<Posicao>,
    pub prompt: String,
}

fn tira_comentarios_de_revisao_no_fim(prompt: &str) -> String {
    let mut corte = prompt.len();
    loop {
        let antes = &prompt[..corte];
        let Some(fim) = antes.trim_end().strip_suffix("</review_comment>").map(|s| s.len()) else { break };
        let Some(inicio) = antes[..fim].rfind("<review_comment") else { break };
        if !prompt[fim + "</review_comment>".len()..corte].trim().is_empty() {
            break;
        }
        corte = inicio;
    }
    if corte == prompt.len() { prompt.to_owned() } else { prompt[..corte].trim_end().to_owned() }
}

/// O último bloco legado `<terminal_context|element_context|preview_annotation>` no fim do texto: (início, tag, corpo).
fn bloco_legado_no_fim(prompt: &str) -> Option<(usize, &'static str, String)> {
    let sem_fim = prompt.trim_end();
    for tag in ["terminal_context", "element_context", "preview_annotation"] {
        let fecha = format!("\n</{tag}>");
        let Some(corpo_fim) = sem_fim.strip_suffix(&fecha).map(|s| s.len()) else { continue };
        let abre = format!("<{tag}>\n");
        // A regex do T3 casa a abertura mais à esquerda cujo corpo vai até o fechamento no fim.
        let Some(abre_em) = sem_fim[..corpo_fim].find(&abre) else { continue };
        let corpo = sem_fim[abre_em + abre.len()..corpo_fim].to_owned();
        let inicio = sem_fim[..abre_em].trim_end_matches('\n').len();
        return Some((inicio, tag, corpo));
    }
    None
}

fn tira_rotulos_do_terminal(prompt: &str, cabecalhos: &[String]) -> String {
    let mut out = prompt.to_owned();
    for cab in cabecalhos {
        let Some((nome, linhas)) = cab.rsplit_once(" line").map(|(n, r)| (n, r.trim_start_matches('s').trim())) else { continue };
        if linhas.is_empty() || !linhas.chars().all(|c| c.is_ascii_digit() || c == '-') {
            continue;
        }
        let rotulo = format!("@{}:{linhas}", nome.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-"));
        let mut busca = 0;
        while let Some(rel) = out[busca..].find(&rotulo) {
            let i = busca + rel;
            let antes_ok = out[..i].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '@' || c == '.' || c == '-'));
            let depois = out[i + rotulo.len()..].chars().next();
            let depois_ok = depois.is_none_or(|c| !(c.is_ascii_digit() || c == '-'));
            if antes_ok && depois_ok {
                let (mut ini, mut fim) = (i, i + rotulo.len());
                if out[fim..].starts_with(' ') {
                    fim += 1;
                } else if ini > 0 && out[..ini].ends_with(' ') {
                    ini -= 1;
                }
                out.replace_range(ini..fim, "");
                break;
            }
            busca = i + rotulo.len();
        }
    }
    out
}

/// As menções anexadas que o Rizoma mostra no fim da mensagem (`[Contexto: título — fonte]`): (título, fonte).
/// A lembrança as devolve ao rascunho como chips (o `mentions` do T3).
pub fn mencoes_de_conversa(texto: &str) -> Vec<(String, String)> {
    texto
        .lines()
        .filter_map(|l| l.trim().strip_prefix("[Contexto: ")?.strip_suffix(']')?.rsplit_once(" — ").map(|(t, f)| (t.to_owned(), f.to_owned())))
        .collect()
}

/// A última referência `[rótulo](t3-context://…)` (com `!` opcional na frente): (início, fim) em bytes.
fn referencia_de_contexto(texto: &str) -> Option<(usize, usize)> {
    let alvo = "](t3-context://";
    let meio = texto.rfind(alvo)?;
    let abre = texto[..meio].rfind('[')?;
    if texto[abre + 1..meio].contains(['[', ']', '\n']) {
        return None;
    }
    let fecha = meio + texto[meio..].find(')')? + 1;
    let inicio = if abre > 0 && texto[..abre].ends_with('!') { abre - 1 } else { abre };
    Some((inicio, fecha))
}

/// `recallableComposerPrompt`: o texto de uma mensagem como o compositor pode guardar. Tira o `Ultrathink:`, os
/// comentários de revisão e os blocos de contexto colados no fim, e os anexos que o Rizoma mostra no fim do texto.
pub fn lembravel(texto: &str) -> String {
    let mut prompt = texto.trim().to_owned();
    if let Some(resto) = prompt.strip_prefix(ULTRATHINK) {
        prompt = resto.to_owned();
    }
    // O Rizoma mostra os contextos e imagens anexados como linhas no fim da mensagem.
    loop {
        let t = prompt.trim_end();
        let Some(i) = t.rfind("\n\n[") else { break };
        let linha = &t[i + 2..];
        if (linha.starts_with("[Contexto: ") || linha.starts_with("[Imagem: ")) && linha.ends_with(']') && !linha.contains('\n') {
            prompt = t[..i].to_owned();
        } else {
            break;
        }
    }
    while !prompt.is_empty() {
        let sem = tira_comentarios_de_revisao_no_fim(&prompt);
        if sem != prompt {
            prompt = sem;
            continue;
        }
        if let Some((inicio, tag, corpo)) = bloco_legado_no_fim(&prompt) {
            if tag == "preview_annotation" && corpo.lines().any(|l| l.trim_end() == "<preview_annotation>") && !corpo.lines().any(|l| ["Id: ", "Page: ", "Comment: ", "Targets: "].iter().any(|p| l.starts_with(p))) {
                break;
            }
            let cabecalhos: Vec<String> = corpo.lines().filter_map(|l| l.strip_prefix("- ").and_then(|r| r.strip_suffix(':')).map(str::to_owned)).collect();
            if tag != "preview_annotation" && cabecalhos.is_empty() {
                break;
            }
            prompt = prompt[..inicio].trim_end().to_owned();
            if tag == "terminal_context" {
                prompt = tira_rotulos_do_terminal(&prompt, &cabecalhos);
            }
            continue;
        }
        break;
    }
    // Referências de contexto (`[Terminal](t3-context://…)`, `![imagem](t3-context://…)`) viram chips sem registro no
    // compositor: saem do texto lembrado, com um espaço vizinho.
    while let Some((ini, fim)) = referencia_de_contexto(&prompt) {
        let (mut ini, mut fim) = (ini, fim);
        if prompt[fim..].starts_with(' ') {
            fim += 1;
        } else if ini > 0 && prompt[..ini].ends_with(' ') {
            ini -= 1;
        }
        prompt.replace_range(ini..fim, "");
    }
    let t = prompt.trim();
    if t == ATTACHMENT_ONLY_BOOTSTRAP_PROMPT || t.starts_with(PLAN_PREFIX) || t == "Leia o contexto anexado." {
        return String::new();
    }
    t.to_owned()
}

/// `buildComposerPromptHistoryEntries`: só mensagens de usuário escritas pela pessoa, sem vazias, com repetições
/// seguidas juntadas no id mais novo.
pub fn entradas(mensagens: &[MensagemUsuario]) -> Vec<Entrada> {
    let mut out: Vec<Entrada> = Vec::new();
    for (i, m) in mensagens.iter().enumerate() {
        if m.role != "user" {
            continue;
        }
        // Automações e outros agentes mandam mensagens de usuário; lembre só o que a pessoa digitou.
        if resolve_user_message_presentation(m).attribution.is_some() {
            continue;
        }
        let prompt = lembravel(&m.text);
        if prompt.is_empty() {
            continue;
        }
        let entrada = Entrada { id: m.id.clone().unwrap_or_else(|| format!("m{i}")), prompt };
        if out.last().is_some_and(|ultima| ultima.prompt == entrada.prompt) {
            *out.last_mut().unwrap() = entrada;
            continue;
        }
        out.push(entrada);
    }
    out
}

fn ativa(entradas: &[Entrada], posicao: &Posicao) -> Option<usize> {
    entradas.iter().position(|e| e.entry_id_eq(&posicao.entry_id)).or_else(|| entradas.iter().rposition(|e| e.prompt == posicao.recalled))
}

impl Entrada {
    fn entry_id_eq(&self, id: &str) -> bool {
        self.id == id
    }
}

fn lembra(e: &Entrada) -> Passo {
    Passo { posicao: Some(Posicao { entry_id: e.id.clone(), recalled: e.prompt.clone() }), prompt: e.prompt.clone() }
}

/// `stepComposerPromptHistory`: para trás anda das mais novas para as mais velhas (só com o compositor vazio ou com
/// o texto lembrado intacto); para frente volta e, depois da mais nova, esvazia o compositor.
pub fn passo(para_tras: bool, entradas: &[Entrada], posicao: Option<&Posicao>, atual: &str) -> Option<Passo> {
    let indice = posicao.filter(|p| p.recalled == atual).and_then(|p| ativa(entradas, p));
    if para_tras {
        if indice.is_none() && !atual.is_empty() {
            return None;
        }
        let alvo = match indice {
            None => entradas.len().checked_sub(1)?,
            Some(i) => i.checked_sub(1)?,
        };
        return entradas.get(alvo).map(lembra);
    }
    let i = indice?;
    match entradas.get(i + 1) {
        Some(e) => Some(lembra(e)),
        None => Some(Passo { posicao: None, prompt: String::new() }),
    }
}
