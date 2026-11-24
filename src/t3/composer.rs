//! A lógica do compositor do t3code, sem interface: os gatilhos `@` (arquivo) e `/` (comando), a busca de arquivos da
//! pasta, os comandos e o envelope de contexto que vai com o pedido.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `apps/web/src/composer-logic.ts` (`detectComposerTrigger`: a palavra antes do cursor que começa com `/` é
//!   comando, com `@` é caminho; `/` com outra barra no meio é caminho e não comando);
//! - `packages/shared/src/searchRanking.ts` (`scoreSubsequenceMatch`: menor é melhor; posição do começo × 2, buracos × 3,
//!   extensão e diferença de tamanho até 64);
//! - `apps/server/src/workspace/WorkspaceSearchIndex.ts` (índice de até 25 mil arquivos, a lista do git primeiro);
//! - `apps/web/src/components/chat/useComposerMenuItems.ts` (`/model`, `/clear` que começa sessão nova mantendo as
//!   mensagens, e os comandos do provedor como `/compact`);
//! - `packages/shared/src/composerContextReferences.ts` (o envelope `<t3_context>` com cada contexto marcado).

use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriggerKind {
    Slash,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub kind: TriggerKind,
    pub query: String,
    /// Em caracteres (não bytes): onde a palavra começa e onde está o cursor.
    pub start: usize,
    pub end: usize,
}

/// `isSameTrigger` (T3 #37122): o mesmo tipo começando no mesmo lugar, mesmo com o cursor em outro ponto da palavra.
pub fn mesmo_gatilho(a: Option<&Trigger>, b: Option<&Trigger>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a.kind == b.kind && a.start == b.start)
}

/// O gatilho na palavra antes do cursor (`cursor` em caracteres).
pub fn detect_trigger(text: &str, cursor: usize) -> Option<Trigger> {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    let mut start = cursor;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let token: String = chars[start..cursor].iter().collect();
    if let Some(query) = token.strip_prefix('/') {
        // `/usr/bin` é caminho, não comando; e o comando só vale no começo da mensagem
        if query.contains('/') || query.contains('\\') || chars[..start].iter().any(|c| !c.is_whitespace()) {
            return None;
        }
        return Some(Trigger { kind: TriggerKind::Slash, query: query.to_string(), start, end: cursor });
    }
    token
        .strip_prefix('@')
        .map(|query| Trigger { kind: TriggerKind::Path, query: query.to_string(), start, end: cursor })
}

/// Troca a palavra do gatilho por `replacement` e devolve o texto e o cursor novo (em caracteres).
pub fn apply_trigger(text: &str, trigger: &Trigger, replacement: &str) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let before: String = chars[..trigger.start.min(chars.len())].iter().collect();
    let after: String = chars[trigger.end.min(chars.len())..].iter().collect();
    let after = after.strip_prefix(' ').unwrap_or(&after).to_string();
    let joined = format!("{before}{replacement} {after}");
    let cursor = before.chars().count() + replacement.chars().count() + 1;
    (joined, cursor)
}

/// `scoreSubsequenceMatch`: `None` quando a consulta não é subsequência; menor é melhor.
pub fn score_subsequence(value: &str, query: &str) -> Option<u32> {
    if query.is_empty() {
        return Some(0);
    }
    let v: Vec<char> = value.chars().collect();
    let q: Vec<char> = query.chars().collect();
    let (mut qi, mut first, mut prev, mut gaps) = (0usize, None::<usize>, None::<usize>, 0usize);
    for (vi, c) in v.iter().enumerate() {
        if *c != q[qi] {
            continue;
        }
        first.get_or_insert(vi);
        if let Some(p) = prev {
            gaps += vi - p - 1;
        }
        prev = Some(vi);
        qi += 1;
        if qi == q.len() {
            let first = first.unwrap_or(0);
            let span = vi - first + 1 - q.len();
            let length = (v.len() - q.len()).min(64);
            return Some((first * 2 + gaps * 3 + span + length) as u32);
        }
    }
    None
}

/// Os arquivos que mais casam com a consulta: o nome do arquivo ganha do caminho inteiro, e a ordem é a pontuação e
/// depois o caminho mais curto.
pub fn rank_files<'a>(files: &'a [String], query: &str, limit: usize) -> Vec<&'a str> {
    let q = query.trim().to_lowercase().replace('\\', "/");
    if q.is_empty() {
        return files.iter().take(limit).map(String::as_str).collect();
    }
    let mut scored: Vec<(u32, &str)> = files
        .iter()
        .filter_map(|f| {
            let lower = f.to_lowercase();
            let name = lower.rsplit('/').next().unwrap_or(&lower);
            let by_name = score_subsequence(name, &q);
            let by_path = score_subsequence(&lower, &q).map(|s| s + 40);
            let best = match (by_name, by_path) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            best.map(|s| (s, f.as_str()))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, f)| f).collect()
}

/// Pastas que nunca entram no índice.
const SKIP: [&str; 10] = [".git", "node_modules", "target", ".next", "dist", "build", "__pycache__", ".venv", ".obsidian", ".trash"];
pub const MAX_FILES: usize = 25_000;

/// Os arquivos da pasta, com `/`: a lista do git (rastreados e novos não ignorados) quando é um repositório; senão uma
/// varredura que pula as pastas pesadas. Até `MAX_FILES`.
pub fn index_files(root: &Path) -> Vec<String> {
    let mut command = std::process::Command::new("git");
    command
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Ok(out) = crate::local::hidden(&mut command).output()
        && out.status.success()
    {
        let list: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).take(MAX_FILES).map(str::to_string).collect();
        if !list.is_empty() {
            let mut list = crate::servico::ignorar::lista_visivel(root, list);
            list.truncate(MAX_FILES);
            return list;
        }
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if !SKIP.contains(&name.as_str()) {
                    stack.push(path);
                }
            } else if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
                if out.len() >= MAX_FILES {
                    let mut out = crate::servico::ignorar::lista_visivel(root, out);
                    out.truncate(MAX_FILES);
                    return out;
                }
            }
        }
    }
    out.sort();
    let mut out = crate::servico::ignorar::lista_visivel(root, out);
    out.truncate(MAX_FILES);
    out
}

/// `threadLinkMatcher` (T3 #39557): o título casa a consulta em minúsculas ou sem acentos ("cafe" acha "Café").
pub fn casa_titulo_de_conversa(consulta: &str, titulo: &str) -> bool {
    let simples = consulta.trim().to_lowercase();
    if titulo.to_lowercase().contains(&simples) {
        return true;
    }
    let dobrar = |s: &str| super::keys::fold_query(&crate::contratos::navegacao_pastas::nfc(s));
    dobrar(titulo).contains(&dobrar(consulta))
}

/// Conversas cujo título contém a consulta. Consulta vazia não lista nada; a conversa aberta e as arquivadas ficam de fora.
pub fn conversas_para_mencao<'a>(atual: Option<&str>, itens: impl IntoIterator<Item = (&'a str, &'a str, bool)>, consulta: &str) -> Vec<&'a str> {
    let consulta = consulta.trim().to_lowercase();
    if consulta.is_empty() {
        return Vec::new();
    }
    let mut ids = Vec::new();
    for (id, titulo, arquivada) in itens {
        if arquivada || atual == Some(id) {
            continue;
        }
        if casa_titulo_de_conversa(&consulta, titulo) && !ids.contains(&id) {
            ids.push(id);
        }
        if ids.len() == 4 {
            break;
        }
    }
    ids
}

/// Tira uma menção `@caminho` do texto, com a pontuação colada nela, sem juntar as linhas.
pub fn tirar_mencao(texto: &str, caminho: &str) -> String {
    let alvo = format!("@{caminho}");
    let mut saida = String::new();
    let mut resto = texto;
    while let Some(pos) = resto.find(&alvo) {
        let antes_ok = pos == 0 || resto.as_bytes()[pos - 1].is_ascii_whitespace();
        let fim = pos + alvo.len();
        let pontuacao = resto[fim..].chars().next().filter(|c| matches!(c, ',' | '.' | ';' | ':' | ')' | '!' | '?'));
        let limite = fim + pontuacao.map(|c| c.len_utf8()).unwrap_or(0);
        let depois_ok = limite >= resto.len() || resto.as_bytes()[limite].is_ascii_whitespace();
        if !(antes_ok && depois_ok) {
            saida.push_str(&resto[..fim]);
            resto = &resto[fim..];
            continue;
        }
        saida.push_str(&resto[..pos]);
        let mut pular = limite;
        if resto.as_bytes().get(pular) == Some(&b' ') && (pos == 0 || saida.ends_with([' ', '\n'])) {
            pular += 1;
        } else if pos > 0 && resto.as_bytes()[pos - 1] == b' ' && resto.as_bytes().get(limite) == Some(&b' ') {
            saida.pop();
        }
        resto = &resto[pular..];
        if saida.ends_with('\n') && resto.starts_with('\n') {
            resto = &resto[1..];
        }
    }
    saida.push_str(resto);
    saida
}

/// Os caminhos mencionados com `@` no texto (sem repetir, na ordem).
pub fn mentions(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if let Some(path) = word.strip_prefix('@') {
            let path = path.trim_end_matches([',', '.', ';', ':', ')', '!', '?']);
            if !path.is_empty() && !out.iter().any(|p| p == path) {
                out.push(path.to_string());
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------------
// Comandos
// ---------------------------------------------------------------------------------------------------------------------

/// Os comandos do compositor: (nome, argumento, o que faz). Os do Rizoma rodam aqui; `/compactar` vai ao CLI.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("modelo", "nome", "Troca o modelo desta thread (ex.: /modelo sonnet 5.5)"),
    ("esforco", "nível", "Troca o esforço (baixo, médio, alto, muito alto, máximo)"),
    ("conta", "nome", "Escolhe a conta do Claude desta thread"),
    ("planejar", "", "Modo Planejar: só propõe um plano"),
    ("criar", "", "Modo Criar: implementa e confere"),
    ("conversar", "", "Modo Conversar"),
    ("limpar", "", "Sessão nova; as mensagens continuam na tela"),
    ("compactar", "", "Pede ao Claude Code para resumir o contexto (/compact)"),
    ("novo", "", "Thread nova"),
    ("uso", "", "Abre o Uso dentro do Início"),
    ("automacoes", "", "Abre as Automações dentro do Início"),
    ("contexto", "", "Abre o anexo de contexto"),
    ("diff", "", "Mostra ou esconde o diff"),
    ("terminal", "", "Mostra ou esconde o terminal"),
];

/// Os comandos que casam com a consulta, melhor primeiro.
pub fn rank_commands(query: &str) -> Vec<(&'static str, &'static str, &'static str)> {
    let q = crate::t3::keys::fold_query(query.trim());
    let mut list: Vec<(u32, (&str, &str, &str))> =
        COMMANDS.iter().filter_map(|c| score_subsequence(c.0, &q).map(|s| (if c.0.starts_with(&q) { s } else { s + 100 }, *c))).collect();
    list.sort_by_key(|(s, _)| *s);
    list.into_iter().map(|(_, c)| c).collect()
}

/// `/modelo sonnet 5.5` vira `("modelo", "sonnet 5.5")`. Só quando a mensagem inteira é o comando.
pub fn parse_command(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let rest = text.strip_prefix('/')?;
    let (name, arg) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let name = crate::t3::keys::fold_query(name);
    COMMANDS.iter().any(|c| c.0 == name).then(|| (name, arg.trim().to_string()))
}

/// O modelo do catálogo que melhor casa com o texto do `/modelo` (rótulo ou id; `sonnet 5.5`, `opus`, `gpt-6.1`).
pub fn match_model<'a>(models: &'a [crate::t3::models::ModelOption], wanted: &str) -> Option<&'a crate::t3::models::ModelOption> {
    let w = crate::t3::keys::fold_query(wanted.trim()).replace(['.', '-', '_'], " ");
    let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
    if w.is_empty() {
        return None;
    }
    let norm = |s: &str| crate::t3::keys::fold_query(s).replace(['.', '-', '_', '·'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    models
        .iter()
        .find(|m| norm(&m.label) == w || norm(&m.id) == w)
        .or_else(|| models.iter().find(|m| norm(&m.label).starts_with(&w) || norm(&m.id).ends_with(&w)))
        .or_else(|| models.iter().find(|m| norm(&m.label).contains(&w)))
}

/// `/esforco alto` vira `high`.
pub fn match_effort(wanted: &str) -> Option<&'static str> {
    match crate::t3::keys::fold_query(wanted.trim()).as_str() {
        "nenhum" | "none" | "off" => Some("none"),
        "minimo" | "minimal" => Some("minimal"),
        "baixo" | "low" => Some("low"),
        "medio" | "medium" => Some("medium"),
        "alto" | "high" => Some("high"),
        "muito alto" | "xhigh" => Some("xhigh"),
        "maximo" | "max" => Some("max"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // composer-logic.test.ts: "detects slash commands and path mentions at the cursor"
    #[test]
    fn gatilho_de_comando_e_de_caminho_na_palavra_do_cursor() {
        assert_eq!(detect_trigger("/mod", 4), Some(Trigger { kind: TriggerKind::Slash, query: "mod".into(), start: 0, end: 4 }));
        assert_eq!(detect_trigger("leia @src/ma", 12), Some(Trigger { kind: TriggerKind::Path, query: "src/ma".into(), start: 5, end: 12 }));
        assert_eq!(detect_trigger("veja /usr/bin", 13), None, "caminho com barra não é comando");
        assert_eq!(detect_trigger("texto /modelo", 13), None, "comando só no começo");
        assert_eq!(detect_trigger("olá mundo", 9), None);
        assert_eq!(detect_trigger("ção @á", 6).map(|t| t.query), Some("á".into()), "índices em caracteres");
    }

    #[test]
    fn escolher_um_item_troca_a_palavra_e_poe_o_cursor_depois() {
        let t = detect_trigger("leia @rea e diga", 9).unwrap();
        let (text, cursor) = apply_trigger("leia @rea e diga", &t, "@README.md");
        assert_eq!(text, "leia @README.md e diga");
        assert_eq!(cursor, 16);
    }

    // searchRanking.test.ts: scoreSubsequenceMatch
    #[test]
    fn subsequencia_pontua_como_no_t3code() {
        assert_eq!(score_subsequence("main.rs", ""), Some(0));
        // m em 0, r em 5, s em 6: começo 0, buracos 4 (×3), extensão 7−3=4, tamanho 7−3=4
        assert_eq!(score_subsequence("main.rs", "mrs"), Some(0 * 2 + 4 * 3 + 4 + 4));
        assert_eq!(score_subsequence("main.rs", "xyz"), None);
        assert!(score_subsequence("main.rs", "main").unwrap() < score_subsequence("domain.rs", "main").unwrap(), "começo ganha");
    }

    #[test]
    fn arquivos_pelo_nome_primeiro() {
        let files: Vec<String> = ["src/desktop/t3.rs", "src/main.rs", "README.md", "src/t3/models.rs", "assets/main-logo.png"].iter().map(|s| s.to_string()).collect();
        assert_eq!(rank_files(&files, "main", 2), vec!["src/main.rs", "assets/main-logo.png"]);
        assert_eq!(rank_files(&files, "t3/mod", 1), vec!["src/t3/models.rs"]);
        assert_eq!(rank_files(&files, "", 2).len(), 2);
        assert!(rank_files(&files, "zzz", 5).is_empty());
    }

    #[test]
    fn indice_da_pasta_pula_pastas_pesadas() {
        let dir = std::env::temp_dir().join(format!("rizoma-indice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
        std::fs::write(dir.join("src/a.rs"), "").unwrap();
        std::fs::write(dir.join("node_modules/x/b.js"), "").unwrap();
        std::fs::write(dir.join("README.md"), "").unwrap();
        let mut files = index_files(&dir);
        files.sort();
        assert_eq!(files, vec!["README.md".to_string(), "src/a.rs".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mencoes_saem_do_texto_sem_pontuacao_e_sem_repetir() {
        assert_eq!(mentions("leia @src/a.rs, depois @README.md. e @src/a.rs"), vec!["src/a.rs", "README.md"]);
        assert!(mentions("e-mail fulano@x.com").is_empty());
        assert_eq!(tirar_mencao("leia @src/a.rs agora", "src/a.rs"), "leia agora");
        assert_eq!(tirar_mencao("veja @src/a.rs, agora", "src/a.rs"), "veja agora");
        assert_eq!(tirar_mencao("linha\n@src/a.rs\noutra", "src/a.rs"), "linha\noutra");
        assert_eq!(tirar_mencao("fulano@x.com", "x.com"), "fulano@x.com");
        assert_eq!(conversas_para_mencao(Some("a"), [("a", "Alpha", false), ("b", "Beta pronta", false), ("c", "beta antiga", true)], "beta"), vec!["b"]);
        assert!(conversas_para_mencao(None, [("b", "Beta", false)], "").is_empty());
    }

    #[test]
    fn comandos_casam_e_so_valem_inteiros() {
        assert_eq!(rank_commands("mod")[0].0, "modelo");
        assert_eq!(rank_commands("esf")[0].0, "esforco");
        assert_eq!(parse_command("/modelo  sonnet 5.5 "), Some(("modelo".into(), "sonnet 5.5".into())));
        assert_eq!(parse_command("/esforço alto"), Some(("esforco".into(), "alto".into())), "com ou sem acento");
        assert_eq!(parse_command("/inexistente"), None);
        assert_eq!(parse_command("texto /modelo"), None);
    }

    #[test]
    fn modelo_e_esforco_pelo_nome_falado() {
        let m = |id: &str, label: &str| crate::t3::models::ModelOption { id: id.into(), label: label.into(), efforts: vec![], default_effort: None, model_provider: None };
        let list = vec![m("fable", "Fable 5.2"), m("opus", "Opus 5.5"), m("claude-sonnet-5-5", "Sonnet 5.5"), m("sonnet", "Sonnet 5")];
        assert_eq!(match_model(&list, "sonnet 5.5").map(|m| m.id.as_str()), Some("claude-sonnet-5-5"));
        assert_eq!(match_model(&list, "Sonnet-5.5").map(|m| m.id.as_str()), Some("claude-sonnet-5-5"));
        assert_eq!(match_model(&list, "sonnet 5").map(|m| m.id.as_str()), Some("sonnet"));
        assert_eq!(match_model(&list, "opus").map(|m| m.id.as_str()), Some("opus"));
        assert_eq!(match_model(&list, "gpt"), None);
        assert_eq!(match_effort("Muito alto"), Some("xhigh"));
        assert_eq!(match_effort("médio"), Some("medium"));
        assert_eq!(match_effort("turbo"), None);
    }
}
