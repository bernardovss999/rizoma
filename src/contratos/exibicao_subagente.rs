//! Exibição de subagentes (`packages/client-runtime/src/state/subagentDisplay.ts`): resumo do grupo,
//! contagem por estado, título, modelo e workspace do cartão, prévia e detalhe limpos.
//! Inclui `formatModelSlugName` de `packages/shared/src/model.ts`, que o metadado usa.

use super::caminhos::file_basename;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusItem {
    Idle,
    Pending,
    Running,
    Waiting,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl StatusItem {
    pub fn ativo(self) -> bool {
        matches!(self, Self::Pending | Self::Running | Self::Waiting)
    }
    pub fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled | Self::Interrupted)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumoGrupo {
    pub rotulo: String,
    pub ativo: bool,
    pub falhou: bool,
}

pub fn subagent_group_summary(membros: &[StatusItem]) -> ResumoGrupo {
    let ativo = membros.iter().any(|s| s.ativo());
    let n = membros.len();
    let plural = if n == 1 { "subagente" } else { "subagentes" };
    let rotulo = if ativo { format!("Iniciou {n} {plural}") } else { format!("Rodou {n} {plural}") };
    ResumoGrupo { rotulo, ativo, falhou: membros.contains(&StatusItem::Failed) }
}

/// "2 trabalhando · 1 concluído", na ordem trabalhando, concluídos, falhos, parados, ociosos.
pub fn summarize_subagent_statuses(estados: &[StatusItem]) -> String {
    let mut c = [0usize; 5];
    for s in estados {
        let i = match s {
            s if s.ativo() => 0,
            StatusItem::Completed => 1,
            StatusItem::Failed => 2,
            StatusItem::Idle => 4,
            _ => 3,
        };
        c[i] += 1;
    }
    let nomes = [("trabalhando", "trabalhando"), ("concluído", "concluídos"), ("falhou", "falharam"), ("parado", "parados"), ("ocioso", "ociosos")];
    c.iter()
        .zip(nomes)
        .filter(|(n, _)| **n > 0)
        .map(|(n, (um, varios))| format!("{n} {}", if *n == 1 { um } else { varios }))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Tira "Subagent:" e transforma `/root/.../nome_do_agente` em "Nome Do Agente".
pub fn format_subagent_display_title(titulo: &str) -> String {
    let t = titulo.trim_start();
    let t = if t.len() >= 9 && t[..9].eq_ignore_ascii_case("subagent:") { t[9..].trim_start() } else { titulo };
    let Some(resto) = t.strip_prefix("/root/") else { return t.to_string() };
    let resto = resto.strip_suffix('/').unwrap_or(resto);
    if resto.is_empty() || resto.contains("//") {
        return t.to_string();
    }
    let ultimo = resto.rsplit('/').next().unwrap_or("");
    let nome = ultimo.split(|c: char| c == '_' || c.is_whitespace()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let capitalizado = nome
        .split(' ')
        .map(|p| {
            let mut cs = p.chars();
            cs.next().map(|c| c.to_uppercase().collect::<String>() + cs.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");
    if capitalizado.is_empty() { t.to_string() } else { capitalizado }
}

fn comeca_ci(s: &str, p: &str) -> bool {
    s.len() >= p.len() && s[..p.len()].eq_ignore_ascii_case(p)
}

/// `formatModelSlugName`: "claude-opus-4-5" → "Claude Opus 4.5", "gpt-5-codex" → "GPT-5-Codex".
pub fn format_model_slug_name(slug: &str) -> String {
    let sep = slug.rfind('/').map(|i| i + 1).unwrap_or(0);
    let (prefixo, nome) = slug.split_at(sep);
    let digito_apos = |p: &str| comeca_ci(nome, p) && nome[p.len()..].chars().next().is_some_and(|c| c.is_ascii_digit());
    if digito_apos("gpt-") {
        let mut s = String::from("GPT");
        let mut cs = nome[3..].chars().peekable();
        while let Some(c) = cs.next() {
            s.push(c);
            if c == '-' {
                if let Some(n) = cs.peek().copied().filter(|n| n.is_ascii_lowercase()) {
                    s.push(n.to_ascii_uppercase());
                    cs.next();
                }
            }
        }
        return format!("{prefixo}{s}");
    }
    let familias = ["claude-opus-", "claude-sonnet-", "claude-haiku-", "claude-fable-", "gemini-", "grok-", "composer-"];
    if !familias.iter().any(|f| digito_apos(f)) {
        return slug.to_string();
    }
    let partes: Vec<&str> = nome.split('-').collect();
    let mut juntas: Vec<String> = Vec::new();
    let mut i = 0;
    while i < partes.len() {
        // claude-<família>-<maior>-<menor de 1 ou 2 dígitos> vira "<maior>.<menor>".
        if i == 2 && comeca_ci(nome, "claude-") && partes[2].chars().all(|c| c.is_ascii_digit()) && i + 1 < partes.len() {
            let menor = partes[3].split('[').next().unwrap_or("");
            if (1..=2).contains(&menor.len()) && menor.chars().all(|c| c.is_ascii_digit()) {
                juntas.push(format!("{}.{}", partes[2], partes[3]));
                i += 2;
                continue;
            }
        }
        juntas.push(partes[i].to_string());
        i += 1;
    }
    let titulo = juntas
        .iter()
        .map(|p| {
            let mut cs = p.chars();
            cs.next().map(|c| c.to_uppercase().collect::<String>() + cs.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("{prefixo}{titulo}")
}

#[derive(Debug, Clone)]
pub struct ModeloCatalogo {
    pub slug: String,
    pub nome: String,
    pub nome_curto: Option<String>,
    pub subprovedor: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EntradaMetadado<'a> {
    pub modelo: Option<&'a str>,
    pub modelo_selecionado: Option<&'a str>,
    pub catalogo: Option<&'a [ModeloCatalogo]>,
    pub projeto_pai: Option<&'a str>,
    pub workspace_pai: Option<&'a str>,
    pub projeto_filho: Option<(&'a str, &'a str)>,
    pub branch_filho: Option<&'a str>,
    pub worktree_filho: Option<&'a str>,
    pub workspace_projeto_filho: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadadoSubagente {
    pub rotulo_modelo: String,
    pub slug: Option<String>,
    pub workspace: Vec<(String, String)>,
}

/// Rótulo do modelo (catálogo, senão o slug formatado) e as linhas de projeto/branch do cartão.
pub fn resolve_subagent_metadata(e: &EntradaMetadado) -> MetadadoSubagente {
    let modelo = e.modelo.map(str::trim).filter(|m| !m.is_empty()).or(e.modelo_selecionado.map(str::trim));
    let do_catalogo = e.catalogo.and_then(|c| c.iter().find(|m| Some(m.slug.as_str()) == modelo));
    let reportado = match (do_catalogo, modelo) {
        (Some(m), _) => m.nome_curto.clone().unwrap_or_else(|| m.nome.clone()),
        (None, Some(m)) => format_model_slug_name(m),
        (None, None) => "Não informado".to_string(),
    };
    let rotulo_modelo = match do_catalogo.and_then(|m| m.subprovedor.as_deref()).map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) if comeca_ci(&reportado, q) => {
            let resto = reportado[q.len()..].trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | '/' | '-')).trim();
            let separou = reportado[q.len()..].starts_with(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | '/' | '-'));
            if separou && !resto.is_empty() { resto.to_string() } else { reportado.clone() }
        }
        _ => reportado.clone(),
    };
    let ws_pai = e.workspace_pai;
    let ws_filho = e.worktree_filho.or(e.workspace_projeto_filho);
    let mut workspace = Vec::new();
    if let (Some(pai), Some((id, titulo))) = (e.projeto_pai, e.projeto_filho) {
        if id != pai {
            workspace.push(("Projeto".to_string(), titulo.to_string()));
        }
    }
    if let (Some(p), Some(f)) = (ws_pai, ws_filho) {
        if p != f {
            let rotulo = if e.branch_filho.is_some() { "Branch" } else if e.worktree_filho.is_some() { "Worktree" } else { "Workspace" };
            workspace.push((rotulo.to_string(), e.branch_filho.map(str::to_string).unwrap_or_else(|| file_basename(f))));
        }
    }
    MetadadoSubagente { rotulo_modelo, slug: modelo.map(str::to_string), workspace }
}

/// Prévia de até 280 caracteres (UTF-16), espaços colapsados; terminal mostra o resultado, senão o progresso.
pub fn subagent_detail_preview(status: StatusItem, resultado: Option<&str>, progresso: Option<&str>) -> Option<String> {
    let (pref, reserva) = if status.terminal() { (resultado, progresso) } else { (progresso, resultado) };
    // Espaço do JS: inclui o BOM (U+FEFF), que o `char::is_whitespace` do Rust não conta.
    let ws = |c: char| c.is_whitespace() || c == '\u{FEFF}';
    let detalhe = pref.map(|s| s.trim_start_matches(ws)).filter(|s| !s.is_empty()).or(reserva.map(|s| s.trim_start_matches(ws))).unwrap_or("");
    let compacto = detalhe.split(ws).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if compacto.is_empty() {
        return None;
    }
    let unidades: Vec<u16> = compacto.encode_utf16().collect();
    if unidades.len() <= 280 {
        return Some(compacto);
    }
    let mut fim = 280;
    if (0xD800..=0xDBFF).contains(&unidades[fim - 1]) {
        fim -= 1;
    }
    Some(format!("{}…", String::from_utf16_lossy(&unidades[..fim]).trim_end()))
}

/// Detalhe do cartão sem links markdown, crases e marcadores; "Child task ended with status" some.
pub fn subagent_card_detail(detalhe: Option<&str>) -> Option<String> {
    let d = detalhe?;
    if d.is_empty() || comeca_ci(d, "child task ended with status") {
        return None;
    }
    let mut sem_links = String::new();
    let cs: Vec<char> = d.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let inicio = if cs[i] == '!' && cs.get(i + 1) == Some(&'[') { i + 1 } else { i };
        if cs[inicio] == '[' {
            if let Some(fecha) = cs[inicio + 1..].iter().position(|&c| c == ']').map(|p| p + inicio + 1) {
                if fecha > inicio + 1 && cs.get(fecha + 1) == Some(&'(') {
                    let mut prof = 0;
                    let mut j = fecha + 1;
                    let mut fim = None;
                    while j < cs.len() {
                        match cs[j] {
                            '\\' => j += 1,
                            '(' => prof += 1,
                            ')' => {
                                prof -= 1;
                                if prof == 0 {
                                    fim = Some(j);
                                    break;
                                }
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    if let Some(f) = fim {
                        sem_links.extend(&cs[inicio + 1..fecha]);
                        i = f + 1;
                        continue;
                    }
                }
            }
        }
        sem_links.push(cs[i]);
        i += 1;
    }
    let linhas: Vec<String> = sem_links
        .replace('`', "")
        .split('\n')
        .map(|l| {
            let t = l.trim_start_matches([' ', '\t']);
            match t.strip_prefix(['-', '*']) {
                Some(r) if r.starts_with([' ', '\t']) => r.trim_start_matches([' ', '\t']).to_string(),
                _ => l.to_string(),
            }
        })
        .collect();
    let s = linhas.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}
