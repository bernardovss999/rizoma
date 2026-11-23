//! Textos curtos gerados por código, sem IA: título da conversa, mensagem de commit, título e descrição de PR, resumo
//! para a memória e guia de revisão.
//!
//! Tudo aqui é função pura: recebe texto (o pedido, o `git diff --numstat`, o diff, a lista de commits) e devolve texto.
//! A tela mostra o resultado para a pessoa revisar antes de gravar ou enviar. Nada chama modelo, nada custa token.

/// Uma linha do `git diff --numstat`. Arquivo binário vem com `added` e `deleted` zerados.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub added: u64,
    pub deleted: u64,
}

/// A mensagem de commit proposta.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    pub subject: String,
    pub body: String,
    pub branch: String,
}

/// Uma parada do guia de revisão.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stop {
    pub title: String,
    pub summary: String,
    pub attention: String,
    pub files: Vec<String>,
}

fn take_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Corta em `max` caracteres, preferindo o fim de uma palavra, e põe reticências.
fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let hard = take_chars(text, max.saturating_sub(1));
    let cut = match hard.rfind(' ') {
        Some(i) if hard[..i].chars().count() * 2 >= hard.chars().count() => hard[..i].to_owned(),
        _ => hard,
    };
    format!("{}…", cut.trim_end_matches(|c: char| c.is_whitespace() || ",;:-–—".contains(c)))
}

fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Título da conversa
// ---------------------------------------------------------------------------------------------------------------------

/// Cumprimentos e rodeios que abrem um pedido e não dizem o assunto. Os mais longos vêm antes dos prefixos deles.
const OPENERS: &[&str] = &[
    "bom dia", "boa tarde", "boa noite", "olá", "ola", "oi", "opa", "e aí", "e ai", "hello", "hi", "hey",
    "por favor", "pf", "pfv", "obrigado", "valeu", "então", "entao", "bom", "agora", "ok", "certo",
    "eu gostaria que você", "eu gostaria que voce", "eu gostaria de", "gostaria que você", "gostaria que voce", "gostaria de",
    "eu preciso que você", "eu preciso que voce", "preciso que você", "preciso que voce", "eu preciso", "preciso de", "preciso",
    "eu quero que você", "eu quero que voce", "quero que você", "quero que voce", "eu quero", "quero",
    "eu queria que você", "queria que você", "queria que voce", "eu queria", "queria",
    "você pode", "voce pode", "você consegue", "voce consegue", "poderia", "pode", "consegue",
    "me ajuda a", "me ajude a", "ajuda a", "can you", "could you", "please", "i want you to", "i need you to", "i want to", "i need to",
];

fn strip_openers(sentence: &str) -> String {
    let mut text = sentence.trim().trim_start_matches(|c: char| !c.is_alphanumeric()).to_owned();
    loop {
        let lower = text.to_lowercase();
        // `to_lowercase` pode mudar o tamanho em bytes de certas letras; só cortamos quando coincide.
        if lower.len() != text.len() {
            break;
        }
        let hit = OPENERS.iter().filter(|o| lower.starts_with(**o) && lower[o.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric())).max_by_key(|o| o.len());
        let Some(opener) = hit else { break };
        let rest = &text[opener.len()..];
        text = rest.trim_start_matches(|c: char| !c.is_alphanumeric()).to_owned();
    }
    text
}

/// As sentenças de um texto: ignora cercas de código e marcadores, e quebra em `.`, `?`, `!` seguidos de espaço ou
/// fim de linha (versões como `0.0.12` e nomes como `main.rs` não quebram).
fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || line.is_empty() {
            continue;
        }
        let line = line.trim_start_matches(['#', '-', '*', '>', ' ']).trim();
        let mut current = String::new();
        let chars: Vec<char> = line.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            current.push(c);
            let ends = matches!(c, '.' | '?' | '!') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
            if ends {
                let done = current.trim().to_owned();
                if !done.is_empty() {
                    out.push(done);
                }
                current.clear();
            }
        }
        let rest = current.trim().to_owned();
        if !rest.is_empty() {
            out.push(rest);
        }
    }
    out
}

fn is_url(word: &str) -> bool {
    word.starts_with("http://") || word.starts_with("https://")
}

/// O título de uma conversa: a primeira frase útil do pedido, sem cumprimentos nem rodeios, sem ponto final e em até
/// 60 caracteres. `None` quando o pedido não diz o assunto (só um cumprimento, só um link).
pub fn derive_title(message: &str) -> Option<String> {
    for sentence in sentences(message) {
        let words: Vec<&str> = sentence.split_whitespace().filter(|w| !is_url(w)).collect();
        let cleaned = strip_openers(&words.join(" "));
        let cleaned = cleaned.trim().trim_matches(|c: char| matches!(c, '"' | '\'' | '“' | '”' | '`' | '*' | '_')).trim();
        let cleaned = cleaned.trim_end_matches(['.', '!', '?', ';', ':', ',']).trim();
        if cleaned.chars().filter(|c| c.is_alphanumeric()).count() < 4 {
            continue;
        }
        // Caminhos do macOS citados no pedido podem vir em NFD; o título mostra a forma composta (T3 #39610).
        return Some(clip(&upper_first(&crate::contratos::navegacao_pastas::nfc(cleaned)), 60));
    }
    None
}

// ---------------------------------------------------------------------------------------------------------------------
// Leitura do git
// ---------------------------------------------------------------------------------------------------------------------

/// O caminho novo de uma linha de renomeação do numstat (`a => b` ou `dir/{a => b}/f`).
fn renamed_path(raw: &str) -> String {
    if let (Some(open), Some(close)) = (raw.find('{'), raw.find('}'))
        && open < close
        && let Some((_, new)) = raw[open + 1..close].split_once(" => ")
    {
        let joined = format!("{}{}{}", &raw[..open], new, &raw[close + 1..]);
        return joined.replace("//", "/");
    }
    match raw.split_once(" => ") {
        Some((_, new)) => new.to_owned(),
        None => raw.to_owned(),
    }
}

/// Lê o `git diff --numstat` (`adicionadas<TAB>removidas<TAB>caminho`).
pub fn parse_numstat(raw: &str) -> Vec<Change> {
    raw.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (added, deleted, path) = (parts.next()?, parts.next()?, parts.next()?.trim());
            if path.is_empty() {
                return None;
            }
            Some(Change { path: renamed_path(path).trim_matches('"').to_owned(), added: added.parse().unwrap_or(0), deleted: deleted.parse().unwrap_or(0) })
        })
        .collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_lock(path: &str) -> bool {
    matches!(file_name(path), "Cargo.lock" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "poetry.lock" | "Gemfile.lock" | "composer.lock")
}

fn is_doc(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = file_name(&lower);
    lower.starts_with("docs/")
        || [".md", ".mdx", ".rst", ".txt"].iter().any(|e| name.ends_with(e))
        || ["readme", "license", "changelog", "licence"].iter().any(|n| name.starts_with(n))
}

fn is_test(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = file_name(&lower);
    lower.starts_with("tests/")
        || lower.starts_with("test/")
        || lower.contains("/tests/")
        || lower.contains("/test/")
        || lower.contains("__tests__")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.starts_with("test_")
        || name.ends_with("_test.rs")
        || name.ends_with("_test.py")
        || name.ends_with("_tests.rs")
}

fn is_config(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = file_name(&lower);
    is_lock(path)
        || lower.starts_with(".github/")
        || name.starts_with('.')
        || ["toml", "json", "yml", "yaml", "ini", "cfg", "conf", "env"].iter().any(|e| name.ends_with(&format!(".{e}")))
        || matches!(name, "dockerfile" | "makefile")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Feat,
    Fix,
    Docs,
    Test,
    Refactor,
    Chore,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Feat => "feat",
            Kind::Fix => "fix",
            Kind::Docs => "docs",
            Kind::Test => "test",
            Kind::Refactor => "refactor",
            Kind::Chore => "chore",
        }
    }
}

fn kind_from_branch(branch: &str) -> Option<Kind> {
    let (prefix, _) = branch.split_once('/')?;
    Some(match prefix.to_lowercase().as_str() {
        "feat" | "feature" => Kind::Feat,
        "fix" | "bugfix" | "hotfix" => Kind::Fix,
        "docs" | "doc" => Kind::Docs,
        "test" | "tests" => Kind::Test,
        "refactor" => Kind::Refactor,
        "chore" => Kind::Chore,
        _ => return None,
    })
}

fn totals(changes: &[Change]) -> (u64, u64) {
    changes.iter().fold((0, 0), |(a, d), c| (a + c.added, d + c.deleted))
}

/// O tipo da mudança: o prefixo do ramo manda; depois os arquivos; depois as palavras do pedido (`hint`); por fim a
/// proporção de linhas removidas.
pub fn classify(branch: Option<&str>, changes: &[Change], hint: &str) -> Kind {
    if let Some(kind) = branch.and_then(kind_from_branch) {
        return kind;
    }
    let real: Vec<&Change> = changes.iter().filter(|c| !is_lock(&c.path)).collect();
    if !real.is_empty() {
        if real.iter().all(|c| is_doc(&c.path)) {
            return Kind::Docs;
        }
        if real.iter().all(|c| is_test(&c.path)) {
            return Kind::Test;
        }
        if real.iter().all(|c| is_config(&c.path) || is_doc(&c.path)) {
            return Kind::Chore;
        }
    } else if !changes.is_empty() {
        return Kind::Chore;
    }
    let hint = hint.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| hint.contains(w));
    if has(&["corrij", "corrig", "conserta", "consert", "arrum", "bug", "erro ", "falha", "quebr", "não funciona", "nao funciona", "fix"]) {
        return Kind::Fix;
    }
    if has(&["refator", "reorganiz", "limpa", "simplific", "renomei", "refactor"]) {
        return Kind::Refactor;
    }
    let (added, deleted) = totals(changes);
    if deleted > 10 && deleted >= added * 2 {
        return Kind::Refactor;
    }
    Kind::Feat
}

/// O escopo do commit: a pasta comum (sem `src`/`app`/`lib` na frente) ou, com um arquivo só, o nome dele.
fn scope_of(changes: &[Change]) -> Option<String> {
    let source: Vec<&Change> = changes.iter().filter(|c| !is_lock(&c.path)).collect();
    let code: Vec<&Change> = source.iter().copied().filter(|c| !is_doc(&c.path)).collect();
    let pool = if code.is_empty() { source } else { code };
    let first = pool.first()?;
    let mut common: Vec<&str> = first.path.split('/').collect();
    common.pop();
    for c in &pool[1..] {
        let mut dirs: Vec<&str> = c.path.split('/').collect();
        dirs.pop();
        let n = common.iter().zip(&dirs).take_while(|(a, b)| a == b).count();
        common.truncate(n);
    }
    while common.first().is_some_and(|d| matches!(*d, "src" | "app" | "lib" | "apps" | "packages")) {
        common.remove(0);
    }
    if let Some(last) = common.last() {
        return Some((*last).to_owned());
    }
    if pool.len() == 1 {
        let name = file_name(&pool[0].path);
        return Some(name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_owned()).filter(|s| !s.is_empty());
    }
    None
}

fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} e {}", init.join(", "), last),
    }
}

fn files_label(changes: &[Change], max_chars: usize) -> String {
    let names: Vec<String> = changes.iter().filter(|c| !is_lock(&c.path)).map(|c| file_name(&c.path).to_owned()).collect();
    let names = if names.is_empty() { changes.iter().map(|c| file_name(&c.path).to_owned()).collect() } else { names };
    for shown in (1..=names.len().min(3)).rev() {
        let rest = names.len() - shown;
        let label = if rest == 0 { join_names(&names[..shown]) } else { format!("{} e mais {rest}", names[..shown].join(", ")) };
        if label.chars().count() <= max_chars {
            return label;
        }
    }
    format!("{} arquivo(s)", names.len())
}

// ---------------------------------------------------------------------------------------------------------------------
// Commit
// ---------------------------------------------------------------------------------------------------------------------

fn verb(kind: Kind, changes: &[Change]) -> &'static str {
    match kind {
        Kind::Fix => "corrige",
        Kind::Refactor => "refatora",
        _ if changes.iter().all(|c| c.deleted == 0) => "adiciona",
        _ => "atualiza",
    }
}

fn change_line(c: &Change) -> String {
    if c.added == 0 && c.deleted == 0 { format!("- {}", c.path) } else { format!("- {} (+{} −{})", c.path, c.added, c.deleted) }
}

/// A mensagem do commit: assunto `tipo(escopo): verbo arquivos` em até 72 caracteres e, no corpo, os arquivos com as
/// contagens. `hint` é o pedido da conversa (ajuda a separar correção de recurso novo).
pub fn commit_message(branch: Option<&str>, changes: &[Change], hint: &str) -> Commit {
    if changes.is_empty() {
        return Commit::default();
    }
    let kind = classify(branch, changes, hint);
    let scope = scope_of(changes);
    let head = match &scope {
        Some(s) => format!("{}({s}): ", kind.tag()),
        None => format!("{}: ", kind.tag()),
    };
    let lead = format!("{head}{} ", verb(kind, changes));
    let room = 72usize.saturating_sub(lead.chars().count());
    let subject = format!("{lead}{}", files_label(changes, room));
    let mut body: Vec<String> = changes.iter().take(15).map(change_line).collect();
    if changes.len() > 15 {
        body.push(format!("- … e mais {} arquivo(s)", changes.len() - 15));
    }
    let (added, deleted) = totals(changes);
    body.push(String::new());
    body.push(format!("{} arquivo(s), +{added} −{deleted}", changes.len()));
    let slug = scope.unwrap_or_else(|| file_name(&changes[0].path).split('.').next().unwrap_or("mudancas").to_owned());
    Commit { subject: clip(&subject, 72), body: body.join("\n"), branch: crate::gitops::sanitize_branch(&format!("{}/{slug}", kind.tag())) }
}

// ---------------------------------------------------------------------------------------------------------------------
// Pull request
// ---------------------------------------------------------------------------------------------------------------------

/// Os assuntos do `git log --oneline` (sem o hash), do mais novo para o mais antigo.
fn commit_subjects(commits: &str) -> Vec<String> {
    commits
        .lines()
        .filter_map(|l| {
            let (_, subject) = l.trim().split_once(' ')?;
            Some(subject.trim().to_owned()).filter(|s| !s.is_empty())
        })
        .collect()
}

fn humanize_branch(head: &str) -> Option<String> {
    let name = head.rsplit('/').next().unwrap_or(head);
    let words = name.replace(['-', '_'], " ");
    let words = words.trim();
    (words.chars().filter(|c| c.is_alphabetic()).count() >= 4).then(|| upper_first(words))
}

/// Título e descrição do PR. Título: o assunto do commit quando há um só; com vários, o pedido da conversa; sem isso,
/// o nome do ramo. Descrição com `## Summary` e `## Testing`; só afirma o que o diff mostra.
pub fn pr_content(base: &str, head: &str, commits: &str, changes: &[Change], request: &str) -> (String, String) {
    let subjects = commit_subjects(commits);
    let title = match subjects.as_slice() {
        [one] => one.clone(),
        _ => derive_title(request).or_else(|| humanize_branch(head)).or_else(|| subjects.first().cloned()).unwrap_or_else(|| format!("Alterações de {head}")),
    };
    let mut body = vec!["## Summary".to_owned()];
    if subjects.is_empty() {
        body.push(format!("- Mudanças de {head} contra {base}."));
    }
    for s in subjects.iter().rev().take(10) {
        body.push(format!("- {s}"));
    }
    if subjects.len() > 10 {
        body.push(format!("- … e mais {} commit(s)", subjects.len() - 10));
    }
    if !changes.is_empty() {
        let (added, deleted) = totals(changes);
        body.push(format!("- {} arquivo(s) alterado(s), +{added} −{deleted}: {}.", changes.len(), files_label(changes, 90)));
    }
    body.push(String::new());
    body.push("## Testing".to_owned());
    let tests: Vec<&str> = changes.iter().filter(|c| is_test(&c.path)).map(|c| c.path.as_str()).collect();
    if tests.is_empty() {
        body.push("- Não executado: nenhum arquivo de teste mudou neste PR.".into());
    } else {
        body.push(format!("- Testes alterados ou adicionados: {}.", tests.iter().take(6).copied().collect::<Vec<_>>().join(", ")));
        body.push("- Resultado da execução: preencha antes de enviar.".into());
    }
    (clip(&title, 100), body.join("\n"))
}

// ---------------------------------------------------------------------------------------------------------------------
// Guia de revisão
// ---------------------------------------------------------------------------------------------------------------------

/// As linhas adicionadas de cada arquivo do diff unificado: `(caminho, linhas)`.
fn added_lines(patch: &str) -> Vec<(String, Vec<String>)> {
    let mut files: Vec<(String, Vec<String>)> = Vec::new();
    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest.rsplit_once(" b/").map_or(rest, |(_, b)| b).trim().to_owned();
            files.push((path, Vec::new()));
        } else if line.starts_with("+++ ") || line.starts_with("--- ") {
            continue;
        } else if let Some(added) = line.strip_prefix('+')
            && let Some(last) = files.last_mut()
        {
            last.1.push(added.to_owned());
        }
    }
    files
}

/// Marcas que pedem decisão de quem revisa, contadas nas linhas adicionadas de um arquivo.
fn risk_marks(lines: &[String]) -> Vec<String> {
    let count = |needles: &[&str]| lines.iter().filter(|l| needles.iter().any(|n| l.contains(n))).count();
    let mut marks = Vec::new();
    for (label, needles) in [
        ("TODO/FIXME", &["TODO", "FIXME", "XXX"][..]),
        ("unwrap()/expect() que pode quebrar", &[".unwrap()", ".expect("][..]),
        ("bloco unsafe", &["unsafe {", "unsafe fn", "unsafe impl"][..]),
        ("panic!/unreachable!", &["panic!(", "unreachable!(", "todo!(", "unimplemented!("][..]),
        ("#[allow(...)]", &["#[allow(", "#![allow("][..]),
        ("segredo ou senha no texto", &["password =", "secret =", "api_key =", "token ="][..]),
    ] {
        let n = count(needles);
        if n > 0 {
            marks.push(format!("{label} ({n}×)"));
        }
    }
    marks
}

fn review_rank(path: &str) -> u8 {
    if is_lock(path) {
        1
    } else if is_config(path) {
        0
    } else if is_test(path) {
        4
    } else if is_doc(path) {
        3
    } else {
        2
    }
}

/// O guia de revisão: uma parada por arquivo, na ordem de leitura (configuração, código, documentação, testes por
/// último; lockfiles juntos numa parada só). Linhas com TODO, `unwrap()`, `unsafe` e afins viram "pede decisão".
pub fn review_guide(changes: &[Change], patch: &str) -> Vec<Stop> {
    let marks_by_file: std::collections::HashMap<String, Vec<String>> = added_lines(patch).into_iter().map(|(p, l)| (p, risk_marks(&l))).collect();
    let mut ordered: Vec<&Change> = changes.iter().collect();
    ordered.sort_by_key(|c| review_rank(&c.path));
    let mut stops = Vec::new();
    let locks: Vec<Change> = ordered.iter().filter(|c| is_lock(&c.path)).map(|c| (*c).clone()).collect();
    for c in ordered.iter().filter(|c| !is_lock(&c.path)) {
        let marks = marks_by_file.get(&c.path).cloned().unwrap_or_default();
        let role = match review_rank(&c.path) {
            0 => "Configuração",
            3 => "Documentação",
            4 => "Teste",
            _ => "Código",
        };
        stops.push(Stop {
            title: format!("{role}: {}", c.path),
            summary: if c.added == 0 && c.deleted == 0 { "Arquivo binário ou sem linhas contáveis.".into() } else { format!("+{} linha(s) e −{} linha(s).", c.added, c.deleted) },
            attention: if marks.is_empty() { String::new() } else { format!("Pede decisão: {}.", marks.join("; ")) },
            files: vec![c.path.clone()],
        });
    }
    if !locks.is_empty() {
        let (a, d) = totals(&locks);
        let at = stops.iter().position(|s| review_rank(&s.files[0]) >= 2).unwrap_or(stops.len());
        stops.insert(
            at,
            Stop {
                title: "Arquivos gerados (lockfiles)".into(),
                summary: format!("Atualização mecânica das dependências: +{a} −{d}."),
                attention: String::new(),
                files: locks.iter().map(|c| c.path.clone()).collect(),
            },
        );
    }
    if stops.len() > 40 {
        let rest: Vec<Stop> = stops.split_off(39);
        stops.push(Stop {
            title: format!("Demais {} paradas", rest.len()),
            summary: "Agrupadas para o guia caber numa tela.".into(),
            attention: rest.iter().filter(|s| !s.attention.is_empty()).map(|s| format!("{} {}", s.files.join(","), s.attention)).collect::<Vec<_>>().join(" "),
            files: rest.into_iter().flat_map(|s| s.files).collect(),
        });
    }
    stops
}

// ---------------------------------------------------------------------------------------------------------------------
// Memória
// ---------------------------------------------------------------------------------------------------------------------

/// As primeiras `n` sentenças úteis (sem cumprimentos soltos), até `max` caracteres.
pub fn first_sentences(text: &str, n: usize, max: usize) -> String {
    let useful = sentences(text).into_iter().filter(|s| strip_openers(s).chars().filter(|c| c.is_alphanumeric()).count() >= 4);
    let joined = useful.take(n).collect::<Vec<_>>().join(" ");
    clip(&joined, max)
}

/// O tipo da nota por palavras-chave do pedido e da resposta: `decision`, `rule`, `gotcha` ou `fact` (o padrão).
pub fn memory_kind(text: &str) -> &'static str {
    let t = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["decidi", "decidimos", "escolhi", "escolhemos", "optei", "optamos", "em vez de", "ao invés de", "ao inves de", "passa a ", "passamos a", "trocamos", "trocou"]) {
        "decision"
    } else if has(&["sempre ", "nunca ", "regra", "convenção", "convencao", "padrão do projeto", "não use", "nao use", "deve ser", "devem ser", "obrigatório", "obrigatorio"]) {
        "rule"
    } else if has(&["cuidado", "armadilha", "pegadinha", "causa raiz", "a causa", "travou", "travamento", "quebrava", "vazamento", "regressão", "regressao", "falhava", "bug "]) {
        "gotcha"
    } else {
        "fact"
    }
}

/// A nota para a memória do projeto: `(título, tipo, corpo)`. O corpo traz o pedido, as primeiras frases da resposta
/// final, os arquivos alterados e o resultado da verificação (`verification`, já em texto), nada além disso.
pub fn memory_note(request: &str, answer: &str, files: &[String], verification: Option<&str>) -> (String, String, String) {
    let title = derive_title(request).unwrap_or_else(|| "Resultado da conversa".to_owned());
    let kind = memory_kind(&format!("{request}\n{answer}")).to_owned();
    let mut body = Vec::new();
    let asked = first_sentences(request, 2, 320);
    if !asked.is_empty() {
        body.push(format!("**Pedido:** {asked}"));
    }
    let result = first_sentences(answer, 3, 600);
    if !result.is_empty() {
        body.push(format!("**Resultado:** {result}"));
    }
    if !files.is_empty() {
        let shown: Vec<&str> = files.iter().take(12).map(String::as_str).collect();
        let extra = if files.len() > 12 { format!(" e mais {}", files.len() - 12) } else { String::new() };
        body.push(format!("**Arquivos alterados:** {}{extra}", shown.join(", ")));
    }
    if let Some(v) = verification.filter(|v| !v.trim().is_empty()) {
        body.push(format!("**Verificação:** {v}"));
    }
    (title, kind, body.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(path: &str, added: u64, deleted: u64) -> Change {
        Change { path: path.into(), added, deleted }
    }

    #[test]
    fn titulo_tira_cumprimento_e_rodeio() {
        assert_eq!(derive_title("Oi, bom dia! Preciso que você corrija o login que falha no celular.").unwrap(), "Corrija o login que falha no celular");
        assert_eq!(derive_title("Olá. Pode por favor ajustar o espaçamento do menu?").unwrap(), "Ajustar o espaçamento do menu");
        assert_eq!(derive_title("Eu quero que você crie uma página de preços para a padaria").unwrap(), "Crie uma página de preços para a padaria");
    }

    #[test]
    fn titulo_pula_link_cerca_de_codigo_e_so_cumprimento() {
        assert_eq!(derive_title("oi!"), None);
        assert_eq!(derive_title("https://exemplo.com/x"), None);
        assert_eq!(derive_title("```\nlet x = 1;\n```\nRefatore o módulo de contas"), Some("Refatore o módulo de contas".into()));
        assert_eq!(derive_title("Bom dia.\nQuero revisar o PR 12 do site v0.0.12."), Some("Revisar o PR 12 do site v0.0.12".into()));
    }

    #[test]
    fn titulo_tem_no_maximo_60_caracteres_sem_cortar_palavra() {
        let t = derive_title("Atualize a documentação de instalação do aplicativo para incluir os passos do Windows e do macOS").unwrap();
        assert!(t.chars().count() <= 60, "{t}");
        assert!(t.ends_with('…') && !t.contains("  "));
        assert!(!t.trim_end_matches('…').ends_with("macO"), "{t}");
    }

    #[test]
    fn numstat_le_binarios_e_renomeacoes() {
        let raw = "10\t2\tsrc/a.rs\n-\t-\timg/logo.png\n3\t0\tsrc/{velho => novo}/b.rs\n1\t1\tx.rs => y.rs\n";
        let c = parse_numstat(raw);
        assert_eq!(c[0], ch("src/a.rs", 10, 2));
        assert_eq!(c[1], ch("img/logo.png", 0, 0));
        assert_eq!(c[2].path, "src/novo/b.rs");
        assert_eq!(c[3].path, "y.rs");
    }

    #[test]
    fn commit_de_varios_arquivos_na_mesma_pasta_usa_a_pasta_como_escopo() {
        let changes = [ch("src/desktop/extras.rs", 40, 12), ch("src/desktop/inicio.rs", 3, 1), ch("src/desktop/cerebro.rs", 9, 9), ch("src/desktop/oficina.rs", 2, 2)];
        let c = commit_message(Some("main"), &changes, "");
        assert_eq!(c.subject, "feat(desktop): atualiza extras.rs, inicio.rs, cerebro.rs e mais 1");
        assert!(c.subject.chars().count() <= 72);
        assert!(c.body.contains("- src/desktop/extras.rs (+40 −12)") && c.body.contains("4 arquivo(s), +54 −24"));
        assert_eq!(c.branch, "feat/desktop");
    }

    #[test]
    fn commit_tipos_por_arquivo_ramo_e_pedido() {
        assert!(commit_message(None, &[ch("README.md", 3, 1)], "").subject.starts_with("docs"));
        assert!(commit_message(None, &[ch("tests/regression/a.rs", 30, 0), ch("tests/regression/mod.rs", 1, 0)], "").subject.starts_with("test(regression)"));
        assert!(commit_message(None, &[ch("Cargo.toml", 1, 1), ch("Cargo.lock", 20, 4)], "").subject.starts_with("chore"));
        assert!(commit_message(None, &[ch("src/login.rs", 5, 2)], "Conserte o login que falha").subject.starts_with("fix(login): corrige login.rs"));
        assert!(commit_message(Some("fix/menu"), &[ch("src/a.rs", 5, 2), ch("src/b.rs", 1, 1)], "").subject.starts_with("fix:"));
        assert!(commit_message(None, &[ch("src/velho.rs", 2, 80)], "").subject.starts_with("refactor"));
        assert_eq!(commit_message(None, &[ch("src/novo.rs", 80, 0)], "").subject, "feat(novo): adiciona novo.rs");
        assert_eq!(commit_message(None, &[], ""), Commit::default());
    }

    #[test]
    fn commit_com_nomes_enormes_continua_em_72_caracteres() {
        let a = "a".repeat(40);
        let changes = [ch(&format!("{a}.rs"), 1, 1), ch(&format!("{a}2.rs"), 1, 1)];
        let c = commit_message(None, &changes, "");
        assert!(c.subject.chars().count() <= 72, "{}", c.subject);
    }

    #[test]
    fn pr_com_um_commit_usa_o_assunto_dele() {
        let changes = [ch("src/a.rs", 5, 1), ch("tests/a_test.rs", 9, 0)];
        let (title, body) = pr_content("main", "feat/menu", "abc1234 feat(menu): adiciona menu\n", &changes, "oi, faça o menu");
        assert_eq!(title, "feat(menu): adiciona menu");
        assert!(body.starts_with("## Summary\n- feat(menu): adiciona menu"));
        assert!(body.contains("## Testing") && body.contains("tests/a_test.rs"));
    }

    #[test]
    fn pr_com_varios_commits_usa_o_pedido_e_sem_teste_diz_que_nao_rodou() {
        let commits = "c3 terceiro\nb2 segundo\na1 primeiro\n";
        let (title, body) = pr_content("main", "feat/x", commits, &[ch("src/a.rs", 1, 0)], "Bom dia. Adicione login com Google");
        assert_eq!(title, "Adicione login com Google");
        let primeiro = body.find("- primeiro").unwrap();
        assert!(primeiro < body.find("- terceiro").unwrap(), "do mais antigo para o mais novo");
        assert!(body.contains("Não executado"));
        let (sem_pedido, _) = pr_content("main", "feat/menu-mobile", commits, &[], "");
        assert_eq!(sem_pedido, "Menu mobile");
        let (so_ramo, body) = pr_content("main", "x1", "", &[], "");
        assert_eq!(so_ramo, "Alterações de x1");
        assert!(body.contains("Mudanças de x1 contra main"));
    }

    #[test]
    fn guia_ordena_config_primeiro_testes_por_ultimo_e_marca_riscos() {
        let changes = [ch("tests/a_test.rs", 20, 0), ch("src/a.rs", 10, 2), ch("Cargo.toml", 1, 0), ch("Cargo.lock", 9, 3), ch("docs/guia.md", 4, 0)];
        let patch = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1,3 @@\n+let x = f().unwrap();\n+// TODO tratar erro\n+unsafe { g() }\n-velho\ndiff --git a/tests/a_test.rs b/tests/a_test.rs\n";
        let stops = review_guide(&changes, patch);
        let titles: Vec<&str> = stops.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Configuração: Cargo.toml", "Arquivos gerados (lockfiles)", "Código: src/a.rs", "Documentação: docs/guia.md", "Teste: tests/a_test.rs"]);
        let code = &stops[2];
        assert!(code.summary.contains("+10") && code.summary.contains("−2"));
        assert!(code.attention.contains("TODO/FIXME (1×)") && code.attention.contains("unwrap()") && code.attention.contains("unsafe"));
        assert!(stops[4].attention.is_empty());
        assert_eq!(stops.iter().flat_map(|s| &s.files).count(), changes.len(), "todo arquivo aparece uma vez");
    }

    #[test]
    fn guia_agrupa_o_excesso_de_arquivos() {
        let changes: Vec<Change> = (0..60).map(|i| ch(&format!("src/f{i}.rs"), 1, 0)).collect();
        let stops = review_guide(&changes, "");
        assert_eq!(stops.len(), 40);
        assert_eq!(stops.iter().map(|s| s.files.len()).sum::<usize>(), 60);
    }

    #[test]
    fn memoria_classifica_por_palavra_chave() {
        assert_eq!(memory_kind("Decidimos usar SQLite em vez de JSON"), "decision");
        assert_eq!(memory_kind("Sempre rode os testes antes do commit"), "rule");
        assert_eq!(memory_kind("Cuidado: o Drive travava a janela"), "gotcha");
        assert_eq!(memory_kind("Criei a página de preços"), "fact");
    }

    #[test]
    fn nota_de_memoria_traz_pedido_resposta_arquivos_e_verificacao() {
        let (title, kind, body) = memory_note(
            "Oi! Conserte o menu mobile que não fecha. Ele fica preso.",
            "Corrigi o menu. A causa era o overflow no body. Testes passaram.",
            &["menu.js".into(), "menu.css".into()],
            Some("testes passaram"),
        );
        assert_eq!(title, "Conserte o menu mobile que não fecha");
        assert_eq!(kind, "gotcha");
        assert!(body.contains("**Pedido:** Conserte o menu mobile que não fecha. Ele fica preso."));
        assert!(body.contains("**Resultado:** Corrigi o menu. A causa era o overflow no body. Testes passaram."));
        assert!(body.contains("menu.js, menu.css") && body.ends_with("**Verificação:** testes passaram"));
        let (_, _, vazio) = memory_note("", "", &[], None);
        assert!(vazio.is_empty());
    }
}
