//! Atalhos de teclado e a busca da paleta de comandos, como no t3code.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `packages/shared/src/keybindings.ts` (`DEFAULT_KEYBINDINGS`, `parseKeybindingShortcut`, as condições `when`);
//! - `apps/web/src/keybindings.ts` (`resolveShortcutCommand`: a última regra que vale ganha; `effectiveShortcutsForCommand`;
//!   `formatShortcutLabel` / `formatShortcutKeyLabel`) e `keybindings.test.ts`;
//! - `packages/shared/src/paletteSearch.ts` e `paletteSearch.test.ts` (`foldSearchQuery`, `isWordStart`, `matchToken`,
//!   `matchJoinedWords`, `withinOneEdit`: palavra inteira > começo de palavra > palavras juntas/erro de digitação > meio
//!   de palavra) e `apps/web/src/components/CommandPalette.logic.ts` (a paleta ordena pela pontuação).
//! Ficaram de fora a recência e a frequência de abertura que o t3code soma à pontuação das threads (a tela pode
//! desempatar com `timeline::relative_time`), os campos com peso (projeto, branch) e as escritas chinesa e japonesa.

use std::collections::HashSet;

// ---------------------------------------------------------------------------------------------------------------------
// Atalhos
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    /// `mod+shift+k`: `mod` é Ctrl no Windows (Cmd no Mac).
    pub key: &'static str,
    pub command: &'static str,
    /// Condição: nomes de contexto com `!`, `&&` e `||` (vazio = sempre).
    pub when: &'static str,
    /// O que o comando faz, para a paleta e a ajuda.
    pub label: &'static str,
}

const fn b(key: &'static str, command: &'static str, when: &'static str, label: &'static str) -> Binding {
    Binding { key, command, when, label }
}

/// Os atalhos padrão do t3code que valem para o Início do Rizoma, na ordem do t3code (a última regra que vale ganha).
/// `composer.focus` é acréscimo do Rizoma: o t3code não tem atalho padrão para focar o compositor.
pub const DEFAULTS: &[Binding] = &[
    b("mod+b", "sidebar.toggle", "", "Mostrar ou esconder a barra lateral"),
    b("mod+[", "navigation.back", "!terminalFocus", "Voltar"),
    b("mod+]", "navigation.forward", "!terminalFocus", "Avançar"),
    b("mod+j", "terminal.toggle", "", "Abrir ou fechar o terminal"),
    b("mod+d", "terminal.split", "terminalFocus", "Dividir o terminal"),
    b("mod+n", "terminal.new", "terminalFocus", "Novo terminal"),
    b("mod+w", "terminal.close", "terminalFocus", "Fechar o terminal"),
    b("mod+shift+d", "composer.dictate", "!terminalFocus", "Ditar por voz"),
    b("mod+d", "diff.toggle", "!terminalFocus", "Mostrar ou esconder o diff"),
    b("mod+k", "commandPalette.toggle", "!terminalFocus", "Paleta de comandos"),
    b("mod+p", "filePicker.toggle", "!terminalFocus", "Abrir arquivo"),
    b("mod+u", "usage.open", "!terminalFocus", "Uso e limites"),
    b("mod+enter", "composer.sendAlternate", "composerFocus && turnRunning", "Pôr na fila enquanto o agente trabalha"),
    b("mod+n", "chat.new", "!terminalFocus", "Nova thread"),
    b("mod+shift+o", "chat.new", "!terminalFocus", "Nova thread"),
    b("mod+f", "chat.find", "!terminalFocus", "Buscar na conversa"),
    b("mod+shift+m", "modelPicker.toggle", "!terminalFocus", "Escolher modelo"),
    b("mod+shift+arrowup", "modelPicker.previousProvider", "modelPickerOpen", "Provedor anterior no seletor"),
    b("mod+shift+arrowdown", "modelPicker.nextProvider", "modelPickerOpen", "Próximo provedor no seletor"),
    b("mod+shift+1", "usage.period.day", "usagePageOpen", "Uso: últimas 24 h"),
    b("mod+shift+2", "usage.period.week", "usagePageOpen", "Uso: 7 dias"),
    b("mod+shift+3", "usage.period.month", "usagePageOpen", "Uso: 30 dias"),
    b("mod+shift+4", "usage.period.quarter", "usagePageOpen", "Uso: 90 dias"),
    b("mod+shift+e", "composer.effort", "!terminalFocus", "Escolher esforço"),
    b("mod+shift+a", "composer.mode", "!terminalFocus", "Alternar o modo Planejar"),
    b("mod+shift+[", "thread.previous", "", "Thread anterior"),
    b("mod+shift+]", "thread.next", "", "Próxima thread"),
    b("mod+shift+c", "thread.copyReference", "!terminalFocus", "Copiar referência da thread"),
    b("mod+shift+p", "thread.pin", "!terminalFocus", "Fixar a thread"),
    b("f2", "thread.rename", "!terminalFocus", "Renomear a thread"),
    b("shift+f10", "thread.menu", "!terminalFocus", "Abrir o menu da thread"),
    b("mod+1", "thread.jump.1", "!modelPickerOpen", "Ir para a thread 1"),
    b("mod+2", "thread.jump.2", "!modelPickerOpen", "Ir para a thread 2"),
    b("mod+3", "thread.jump.3", "!modelPickerOpen", "Ir para a thread 3"),
    b("mod+4", "thread.jump.4", "!modelPickerOpen", "Ir para a thread 4"),
    b("mod+5", "thread.jump.5", "!modelPickerOpen", "Ir para a thread 5"),
    b("mod+6", "thread.jump.6", "!modelPickerOpen", "Ir para a thread 6"),
    b("mod+7", "thread.jump.7", "!modelPickerOpen", "Ir para a thread 7"),
    b("mod+8", "thread.jump.8", "!modelPickerOpen", "Ir para a thread 8"),
    b("mod+9", "thread.jump.9", "!modelPickerOpen", "Ir para a thread 9"),
    b("mod+l", "composer.focus", "!terminalFocus", "Focar o compositor"),
    b("mod+shift+t", "view.reopenClosed", "", "Reabrir a última visão fechada"),
    b("mod+shift+n", "chat.newLocal", "!terminalFocus", "Nova thread neste projeto"),
    b("mod+alt+n", "chat.newWithoutProject", "!terminalFocus", "Nova thread sem projeto"),
    b("f6", "workspace.focusNext", "", "Próxima área da tela"),
    b("shift+f6", "workspace.focusPrevious", "", "Área anterior da tela"),
    b("mod+alt+b", "rightPanel.toggle", "", "Mostrar ou esconder o painel direito"),
    b("mod+w", "rightPanel.close", "!terminalFocus", "Fechar o painel direito"),
    b("mod+shift+d", "terminal.splitVertical", "terminalFocus", "Dividir o terminal na vertical"),
    b("mod+shift+j", "preview.toggle", "", "Mostrar ou esconder a prévia"),
    b("mod+r", "preview.refresh", "previewFocus", "Recarregar a prévia"),
    b("mod+l", "preview.focusUrl", "previewFocus", "Focar o endereço da prévia"),
    b("mod+=", "preview.zoomIn", "previewFocus", "Aumentar o zoom da prévia"),
    b("mod+-", "preview.zoomOut", "previewFocus", "Diminuir o zoom da prévia"),
    b("mod+0", "preview.resetZoom", "previewFocus", "Zoom da prévia em 100%"),
    b("mod+o", "editor.openFavorite", "", "Abrir a pasta no editor"),
    b("mod+shift+b", "threadPanel.toggle", "!terminalFocus", "Mostrar ou esconder o painel da thread"),
    b("mod+t", "rightPanel.new", "rightPanelOpen && !terminalFocus", "Nova aba no painel direito"),
    b("mod+shift+f", "projectSearch.toggle", "!terminalFocus", "Buscar no projeto"),
    b("mod+s", "composer.stash", "!terminalFocus", "Guardar o rascunho"),
    b("mod+shift+enter", "thread.steerQueuedMessage", "!terminalFocus", "Orientar com a mensagem da fila"),
    b("alt+arrowup", "thread.editQueuedMessage", "composerFocus", "Editar a última mensagem da fila"),
    b("mod+alt+enter", "composer.sendBackground", "composerFocus && draftThreadRoute", "Enviar e seguir em nova thread"),
    b("mod+alt+enter", "composer.sendAndNewThread", "composerFocus && !draftThreadRoute", "Enviar e abrir nova thread"),
    b("mod+shift+x", "composer.workspace", "!terminalFocus", "Usar worktree nesta conversa"),
    b("mod+shift+g", "composer.branch", "!terminalFocus", "Ramo"),
    b("mod+shift+l", "composer.previousWorktree", "!terminalFocus", "Worktrees anteriores"),
    b("mod+shift+k", "pullRequest.copyNumber", "!terminalFocus", "Copiar o número do pull request"),
    b("mod+shift+s", "thread.settle", "!terminalFocus", "Concluir a thread"),
    b("mod+z", "thread.undo", "!terminalFocus && !editableFocus", "Desfazer concluir ou arquivar"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shortcut {
    /// `mod`: Ctrl no Windows e no Linux, Cmd no Mac.
    pub modifier: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
    pub alt: bool,
    /// Tecla em minúsculas: `k`, `enter`, `arrowup`, `[`, `+`, `f6`, `escape`, ` ` (espaço).
    pub key: String,
}

/// `parseKeybindingShortcut`: `mod+shift+k`, `ctrl+alt+enter`, `mod++` (a tecla `+`), `esc`, `space`.
pub fn parse_shortcut(value: &str) -> Option<Shortcut> {
    if value.trim().is_empty() {
        return None;
    }
    let lower = value.to_lowercase();
    let mut tokens: Vec<&str> = lower.split('+').map(str::trim).collect();
    let mut trailing = 0;
    while tokens.last() == Some(&"") {
        trailing += 1;
        tokens.pop();
    }
    // `mod+` e `mod+a+++` são inválidos: só `++` no fim quer dizer a tecla `+` (T3 #41231).
    if trailing == 2 {
        tokens.push("+");
    } else if trailing != 0 {
        return None;
    }
    if tokens.is_empty() || tokens.iter().any(|t| t.is_empty()) {
        return None;
    }
    let mut shortcut = Shortcut::default();
    let (key, modifiers) = tokens.split_last()?;
    for m in modifiers {
        match *m {
            "mod" => shortcut.modifier = true,
            "ctrl" | "control" => shortcut.ctrl = true,
            "cmd" | "meta" | "super" => shortcut.meta = true,
            "shift" => shortcut.shift = true,
            "alt" | "option" => shortcut.alt = true,
            _ => return None,
        }
    }
    shortcut.key = match *key {
        "space" => " ".into(),
        "esc" => "escape".into(),
        other => other.into(),
    };
    Some(shortcut)
}

/// Uma tecla apertada, já com o `mod` resolvido pela plataforma.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

fn matches(shortcut: &Shortcut, pressed: &Pressed, mac: bool) -> bool {
    let ctrl = shortcut.ctrl || (shortcut.modifier && !mac);
    let meta = shortcut.meta || (shortcut.modifier && mac);
    ctrl == pressed.ctrl && meta == pressed.meta && shortcut.shift == pressed.shift && shortcut.alt == pressed.alt && shortcut.key == pressed.key.to_lowercase()
}

/// Avalia a condição `when` com os contextos ligados (`terminalFocus`, `composerFocus`, `turnRunning`…).
/// Aceita `!`, `&&`, `||` e parênteses.
pub fn when_matches(when: &str, context: &HashSet<&str>) -> bool {
    let tokens: Vec<String> = {
        let mut out = Vec::new();
        let mut word = String::new();
        let mut chars = when.chars().peekable();
        while let Some(c) = chars.next() {
            let two = |c2: char, chars: &mut std::iter::Peekable<std::str::Chars>| {
                if chars.peek() == Some(&c2) {
                    chars.next();
                    true
                } else {
                    false
                }
            };
            match c {
                '&' if two('&', &mut chars) => out.extend([std::mem::take(&mut word), "&&".into()]),
                '|' if two('|', &mut chars) => out.extend([std::mem::take(&mut word), "||".into()]),
                '!' | '(' | ')' => out.extend([std::mem::take(&mut word), c.to_string()]),
                c if c.is_whitespace() => out.push(std::mem::take(&mut word)),
                c => word.push(c),
            }
        }
        out.push(word);
        out.into_iter().filter(|t| !t.is_empty()).collect()
    };
    if tokens.is_empty() {
        return true;
    }
    fn or(t: &[String], i: &mut usize, ctx: &HashSet<&str>) -> bool {
        let mut v = and(t, i, ctx);
        while t.get(*i).map(String::as_str) == Some("||") {
            *i += 1;
            v |= and(t, i, ctx);
        }
        v
    }
    fn and(t: &[String], i: &mut usize, ctx: &HashSet<&str>) -> bool {
        let mut v = not(t, i, ctx);
        while t.get(*i).map(String::as_str) == Some("&&") {
            *i += 1;
            v &= not(t, i, ctx);
        }
        v
    }
    fn not(t: &[String], i: &mut usize, ctx: &HashSet<&str>) -> bool {
        match t.get(*i).map(String::as_str) {
            Some("!") => {
                *i += 1;
                !not(t, i, ctx)
            }
            Some("(") => {
                *i += 1;
                let v = or(t, i, ctx);
                if t.get(*i).map(String::as_str) == Some(")") {
                    *i += 1;
                }
                v
            }
            Some(name) => {
                *i += 1;
                ctx.contains(name)
            }
            None => false,
        }
    }
    let mut i = 0;
    or(&tokens, &mut i, context)
}

/// O comando da tecla apertada (`resolveShortcutCommand`): a última regra cuja condição vale e cujo atalho bate.
pub fn resolve(bindings: &[Binding], pressed: &Pressed, context: &HashSet<&str>, mac: bool) -> Option<&'static str> {
    bindings
        .iter()
        .rev()
        .filter(|b| when_matches(b.when, context))
        .find(|b| parse_shortcut(b.key).is_some_and(|s| matches(&s, pressed, mac)))
        .map(|b| b.command)
}

/// O atalho que de fato abre o comando agora (a regra mais nova que não foi tomada por outra com a mesma tecla).
pub fn shortcut_for(bindings: &[Binding], command: &str, context: &HashSet<&str>) -> Option<Shortcut> {
    let mut claimed: HashSet<String> = HashSet::new();
    for binding in bindings.iter().rev() {
        if !when_matches(binding.when, context) {
            continue;
        }
        let Some(s) = parse_shortcut(binding.key) else { continue };
        let conflict = format!("{}|{}|{}|{}|{}|{}", s.key, s.modifier, s.ctrl, s.meta, s.shift, s.alt);
        if !claimed.insert(conflict) {
            continue;
        }
        if binding.command == command {
            return Some(s);
        }
    }
    None
}

/// `formatShortcutKeyLabel`.
pub fn key_label(key: &str) -> String {
    match key {
        " " => "Espaço".into(),
        "escape" => "Esc".into(),
        "arrowup" => "↑".into(),
        "arrowdown" => "↓".into(),
        "arrowleft" => "←".into(),
        "arrowright" => "→".into(),
        "enter" => "Enter".into(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        k => {
            let mut c = k.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

/// `formatShortcutLabel`: `Ctrl+Shift+K` no Windows; `⇧⌘K` no Mac.
/// `shortcutToKeybindingParts`: as partes do atalho em ordem; a tecla `+` é uma parte própria (T3 #40808).
pub fn shortcut_parts(shortcut: &Shortcut) -> Vec<String> {
    let mut parts = Vec::new();
    for (on, name) in [(shortcut.modifier, "mod"), (shortcut.ctrl, "ctrl"), (shortcut.meta, "meta"), (shortcut.alt, "alt"), (shortcut.shift, "shift")] {
        if on {
            parts.push(name.to_owned());
        }
    }
    parts.push(match shortcut.key.as_str() {
        " " => "space".to_owned(),
        other => other.to_owned(),
    });
    parts
}

pub fn shortcut_label(shortcut: &Shortcut, mac: bool) -> String {
    let key = key_label(&shortcut.key);
    let ctrl = shortcut.ctrl || (shortcut.modifier && !mac);
    let meta = shortcut.meta || (shortcut.modifier && mac);
    if mac {
        return format!(
            "{}{}{}{}{key}",
            if ctrl { "⌃" } else { "" },
            if shortcut.alt { "⌥" } else { "" },
            if shortcut.shift { "⇧" } else { "" },
            if meta { "⌘" } else { "" }
        );
    }
    let mut parts = Vec::new();
    if ctrl {
        parts.push("Ctrl".to_string());
    }
    if shortcut.alt {
        parts.push("Alt".into());
    }
    if shortcut.shift {
        parts.push("Shift".into());
    }
    if meta {
        parts.push("Win".into());
    }
    parts.push(key);
    parts.join("+")
}

// ---------------------------------------------------------------------------------------------------------------------
// Busca da paleta
// ---------------------------------------------------------------------------------------------------------------------

const WHOLE_WORD: f64 = 1.0;
const WHOLE_NAME: f64 = 1.5;
const MID_WORD: f64 = 0.3;
const TYPO: f64 = 0.45;
const JOINED_WORDS: f64 = 0.6;

pub(crate) fn fold(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        '‘' | '’' => '\'',
        other => other,
    }
}

fn alnum(c: char) -> bool {
    c.is_alphanumeric()
}

/// `isWordStart`: depois de algo que não é letra nem número, na troca camelCase, na última maiúscula de uma sigla
/// (`JSONSchema`), na troca entre letra e número; nunca depois de apóstrofo de posse.
fn word_starts(chars: &[char]) -> Vec<bool> {
    (0..chars.len())
        .map(|i| {
            let c = chars[i];
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let before_prev = if i > 1 { Some(chars[i - 2]) } else { None };
            let next = chars.get(i + 1).copied();
            let after_apostrophe = prev.is_some_and(|p| p == '\'' || p == '’') && before_prev.is_some_and(alnum);
            if !alnum(c) || after_apostrophe {
                return false;
            }
            match prev {
                None => true,
                Some(p) if !alnum(p) => true,
                Some(p) => {
                    (p.is_lowercase() && c.is_uppercase())
                        || (p.is_uppercase() && c.is_uppercase() && next.is_some_and(char::is_lowercase))
                        || (p.is_numeric() != c.is_numeric())
                }
            }
        })
        .collect()
}

struct Field {
    text: Vec<char>,
    starts: Vec<bool>,
}

fn field(source: &str) -> Field {
    let chars: Vec<char> = source.chars().collect();
    Field { starts: word_starts(&chars), text: chars.iter().map(|c| fold(*c)).collect() }
}

/// Consulta normalizada (`foldSearchQuery`): sem aspas em volta, minúsculas, sem acentos, espaços simples.
pub fn fold_query(query: &str) -> String {
    let q = query.trim().trim_matches(['"', '\'', '`', '“', '”', '‘', '’']);
    q.split_whitespace().map(|w| w.chars().map(fold).collect::<String>()).collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Debug, PartialEq)]
struct TokenMatch {
    score: f64,
    ranges: Vec<(usize, usize)>,
}

fn find_from(text: &[char], token: &[char], from: usize) -> Option<usize> {
    if token.is_empty() || token.len() > text.len() {
        return None;
    }
    (from..=text.len() - token.len()).find(|i| &text[*i..*i + token.len()] == token)
}

fn word_end(f: &Field, index: usize) -> usize {
    let mut end = index + 1;
    while end < f.text.len() && !f.starts[end] && alnum(f.text[end]) {
        end += 1;
    }
    end
}

/// Uma troca, inclusão, exclusão ou inversão de vizinhos; com `swap_only`, só a inversão.
fn within_one_edit(left: &[char], right: &[char], swap_only: bool) -> bool {
    if left.len().abs_diff(right.len()) > if swap_only { 0 } else { 1 } {
        return false;
    }
    let mut i = 0;
    while i < left.len() && i < right.len() && left[i] == right[i] {
        i += 1;
    }
    let (l, r) = (&left[i..], &right[i..]);
    let swapped = l.len() > 1 && r.len() > 1 && l[0] == r[1] && l[1] == r[0] && l[2..] == r[2..];
    if swap_only {
        return swapped;
    }
    swapped
        || l == r
        || (!l.is_empty() && !r.is_empty() && l[1..] == r[1..])
        || (!l.is_empty() && l[1..] == *r)
        || (!r.is_empty() && *l == r[1..])
}

fn match_joined(f: &Field, token: &[char]) -> Option<TokenMatch> {
    let first_start = f.starts.iter().position(|s| *s);
    let mut start = 0;
    while let Some(s) = find_from(&f.text, &token[..1], start) {
        start = s + 1;
        if !f.starts[s] {
            continue;
        }
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut at = s;
        let mut rest: &[char] = token;
        while !rest.is_empty() && at < f.text.len() {
            let end = word_end(f, at);
            if rest.len() <= end - at && f.text[at..].starts_with(rest) {
                runs.push((at, at + rest.len()));
                rest = &[];
            } else if rest.starts_with(&f.text[at..end]) {
                runs.push((at, end));
                rest = &rest[end - at..];
                at = end;
                while at < f.text.len() && !f.starts[at] {
                    at += 1;
                }
            } else {
                break;
            }
        }
        let Some(&(ls, le)) = runs.last() else { continue };
        if !rest.is_empty() || runs.len() < 2 {
            continue;
        }
        if le == word_end(f, ls) || le - ls >= 3 || Some(s) == first_start || runs[..runs.len() - 1].iter().all(|(a, z)| z - a >= 3) {
            return Some(TokenMatch { score: JOINED_WORDS, ranges: runs });
        }
    }
    None
}

/// `matchToken` do t3code para um campo: palavra inteira (1), começo de palavra (0,7 a 0,9), palavras juntas
/// ("vscode" em "VS Code", 0,6), erro de digitação (0,45, mantendo a primeira letra) e meio de palavra (0,3, só com
/// 4 letras ou mais). Números nunca casam com erro de digitação.
fn match_token(f: &Field, token: &[char]) -> Option<TokenMatch> {
    if token.is_empty() {
        return None;
    }
    let own_boundary = !alnum(token[0]);
    let mut best: Option<TokenMatch> = None;
    let mut from = 0;
    while let Some(i) = find_from(&f.text, token, from) {
        from = i + 1;
        if f.starts[i] || own_boundary {
            let end = i + token.len();
            let whole = end >= f.text.len() || f.starts[end] || !alnum(f.text[end]);
            let mut run_end = end;
            while run_end < f.text.len() && alnum(f.text[run_end]) {
                run_end += 1;
            }
            let score = if whole { WHOLE_WORD } else { 0.7 + 0.2 * token.len() as f64 / (run_end - i) as f64 };
            if best.as_ref().is_none_or(|b| score > b.score) {
                best = Some(TokenMatch { score, ranges: vec![(i, end)] });
            }
            if score == WHOLE_WORD {
                return best;
            }
        } else if token.len() >= 4 && best.is_none() {
            best = Some(TokenMatch { score: MID_WORD, ranges: vec![(i, i + token.len())] });
        }
    }
    if best.as_ref().is_none_or(|b| b.score <= MID_WORD) {
        if let Some(joined) = match_joined(f, token) {
            return Some(joined);
        }
    }
    if best.as_ref().is_some_and(|b| b.score > MID_WORD) || token.len() < 3 || !token.iter().any(|c| c.is_alphabetic()) {
        return best;
    }
    for i in 0..f.text.len() {
        if !f.starts[i] {
            continue;
        }
        let first = f.text[i];
        let kept = first == token[0] || (token.len() > 3 && first == token[1] && f.text.get(i + 1) == Some(&token[0]));
        if !kept {
            continue;
        }
        let mut run_end = i + 1;
        while run_end < f.text.len() && alnum(f.text[run_end]) {
            run_end += 1;
        }
        let word = &f.text[i..run_end];
        let short = token.len() <= 4;
        let lengths: Vec<usize> = if short { vec![token.len(), token.len() + 1] } else { vec![token.len(), token.len() - 1, token.len() + 1] };
        for len in lengths {
            if len > word.len() {
                continue;
            }
            if within_one_edit(token, &word[..len], short && len == token.len()) {
                return Some(TokenMatch { score: TYPO, ranges: vec![(i, i + len)] });
            }
        }
    }
    best
}

/// Pontua um candidato da paleta: cada palavra da busca tem de casar. `None` quando não casa. Devolve a pontuação
/// (maior é melhor; ×100 da escala do t3code) e as posições (em caracteres) que casaram, para destacar.
pub fn score(query: &str, candidate: &str) -> Option<(u32, Vec<usize>)> {
    let q = fold_query(query);
    if q.is_empty() {
        return None;
    }
    let f = field(candidate);
    let mut total = 0.0;
    let mut positions: Vec<usize> = Vec::new();
    let tokens: Vec<Vec<char>> = q.split(' ').map(|t| t.chars().collect()).collect();
    for token in &tokens {
        let m = match_token(&f, token)?;
        total += m.score;
        for (a, z) in m.ranges {
            positions.extend(a..z);
        }
    }
    total /= tokens.len() as f64;
    // o nome inteiro igual à busca sobe acima de uma palavra inteira
    let whole_name: String = f.text.iter().collect::<String>();
    if whole_name.split_whitespace().collect::<Vec<_>>().join(" ") == q {
        total = total.max(WHOLE_NAME);
    }
    positions.sort_unstable();
    positions.dedup();
    Some(((total * 100.0).round() as u32, positions))
}

/// Ordena os candidatos que casam, do melhor para o pior (empate: a ordem de entrada). Devolve (índice, pontos,
/// posições).
pub fn rank(query: &str, candidates: &[&str]) -> Vec<(usize, u32, Vec<usize>)> {
    let mut out: Vec<(usize, u32, Vec<usize>)> =
        candidates.iter().enumerate().filter_map(|(i, c)| score(query, c).map(|(s, p)| (i, s, p))).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

// ---------------------------------------------------------------------------------------------------------------------
// Foco do teclado (docs/user/keyboard-focus.md): F6 troca de área; setas andam pela lista de threads.
// ---------------------------------------------------------------------------------------------------------------------

/// As áreas por onde F6 passa, na ordem do T3 (threads, conversa, campo de mensagem, painéis).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Sidebar,
    Conversation,
    Composer,
    Diff,
    Terminal,
}

pub const AREAS: [Area; 5] = [Area::Sidebar, Area::Conversation, Area::Composer, Area::Diff, Area::Terminal];

/// A próxima área visível (F6) ou a anterior (Shift+F6), dando a volta. Área escondida é pulada; sem área atual
/// (foco fora de todas), F6 vai para a primeira e Shift+F6 para a última.
pub fn next_area(current: Option<Area>, visible: &[Area], backwards: bool) -> Option<Area> {
    let ordered: Vec<Area> = AREAS.iter().copied().filter(|a| visible.contains(a)).collect();
    if ordered.is_empty() {
        return None;
    }
    let position = current.and_then(|c| ordered.iter().position(|a| *a == c));
    let index = match (position, backwards) {
        (Some(i), false) => (i + 1) % ordered.len(),
        (Some(i), true) => (i + ordered.len() - 1) % ordered.len(),
        (None, false) => 0,
        (None, true) => ordered.len() - 1,
    };
    Some(ordered[index])
}

/// Para onde vai o cursor da lista com Cima/Baixo: não dá a volta (como a lista de threads do T3) e sem cursor
/// começa no primeiro (Baixo) ou no último (Cima). Lista vazia: `None`.
pub fn step_cursor(len: usize, current: Option<usize>, down: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (current, down) {
        (Some(i), true) => (i + 1).min(len - 1),
        (Some(i), false) => i.saturating_sub(1).min(len - 1),
        (None, true) => 0,
        (None, false) => len - 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(items: &[&'static str]) -> HashSet<&'static str> {
        items.iter().copied().collect()
    }

    fn tecla(key: &str, ctrl: bool, shift: bool) -> Pressed {
        Pressed { ctrl, shift, key: key.into(), ..Default::default() }
    }

    #[test]
    fn todos_os_atalhos_padrao_sao_validos_e_sem_comando_repetido_na_mesma_condicao() {
        let mut vistos = HashSet::new();
        for binding in DEFAULTS {
            assert!(parse_shortcut(binding.key).is_some(), "{}", binding.key);
            assert!(vistos.insert((binding.key, binding.when)), "repetido: {} {}", binding.key, binding.when);
            assert!(!binding.label.is_empty());
        }
    }

    // keybindings.test.ts: parseKeybindingShortcut
    #[test]
    fn le_atalhos_com_mod_tecla_mais_esc_e_espaco() {
        assert_eq!(parse_shortcut("mod+shift+k"), Some(Shortcut { modifier: true, shift: true, key: "k".into(), ..Default::default() }));
        assert_eq!(parse_shortcut("mod++").map(|s| s.key), Some("+".into()));
        assert_eq!(parse_shortcut("esc").map(|s| s.key), Some("escape".into()));
        assert_eq!(parse_shortcut("ctrl+space").map(|s| (s.ctrl, s.key)), Some((true, " ".into())));
        assert_eq!(parse_shortcut("mod+shift+["), Some(Shortcut { modifier: true, shift: true, key: "[".into(), ..Default::default() }));
        assert_eq!(parse_shortcut(""), None);
        assert_eq!(parse_shortcut("hyper+k"), None);
        assert_eq!(parse_shortcut("mod++k"), None);
    }

    #[test]
    fn condicoes_com_nao_e_ou_e_parenteses() {
        let c = ctx(&["composerFocus", "turnRunning"]);
        assert!(when_matches("", &c));
        assert!(when_matches("!terminalFocus", &c));
        assert!(when_matches("composerFocus && turnRunning", &c));
        assert!(!when_matches("composerFocus && !turnRunning", &c));
        assert!(when_matches("terminalFocus || turnRunning", &c));
        assert!(when_matches("!(terminalFocus || previewFocus) && composerFocus", &c));
        assert!(!when_matches("!(composerFocus || previewFocus)", &c));
    }

    #[test]
    fn mesma_tecla_muda_de_comando_com_o_foco_no_terminal() {
        let nada = ctx(&[]);
        let terminal = ctx(&["terminalFocus"]);
        assert_eq!(resolve(DEFAULTS, &tecla("d", true, false), &nada, false), Some("diff.toggle"));
        assert_eq!(resolve(DEFAULTS, &tecla("d", true, false), &terminal, false), Some("terminal.split"));
        assert_eq!(resolve(DEFAULTS, &tecla("n", true, false), &nada, false), Some("chat.new"));
        assert_eq!(resolve(DEFAULTS, &tecla("n", true, false), &terminal, false), Some("terminal.new"));
        assert_eq!(resolve(DEFAULTS, &tecla("k", true, false), &terminal, false), None, "a paleta não abre de dentro do terminal");
        assert_eq!(resolve(DEFAULTS, &tecla("j", true, false), &terminal, false), Some("terminal.toggle"));
        assert_eq!(resolve(DEFAULTS, &tecla("[", true, true), &nada, false), Some("thread.previous"));
        assert_eq!(resolve(DEFAULTS, &tecla("3", true, false), &nada, false), Some("thread.jump.3"));
        assert_eq!(resolve(DEFAULTS, &tecla("k", false, false), &nada, false), None, "sem Ctrl não é atalho");
    }

    #[test]
    fn mod_e_cmd_no_mac_e_ctrl_no_windows() {
        let cmd_k = Pressed { meta: true, key: "k".into(), ..Default::default() };
        assert_eq!(resolve(DEFAULTS, &cmd_k, &ctx(&[]), true), Some("commandPalette.toggle"));
        assert_eq!(resolve(DEFAULTS, &cmd_k, &ctx(&[]), false), None);
    }

    #[test]
    fn rotulo_do_atalho_no_windows_e_no_mac() {
        let s = parse_shortcut("mod+shift+k").unwrap();
        assert_eq!(shortcut_label(&s, false), "Ctrl+Shift+K");
        assert_eq!(shortcut_label(&s, true), "⇧⌘K");
        assert_eq!(shortcut_label(&parse_shortcut("mod+enter").unwrap(), false), "Ctrl+Enter");
        assert_eq!(shortcut_label(&parse_shortcut("alt+arrowup").unwrap(), false), "Alt+↑");
    }

    #[test]
    fn atalho_efetivo_do_comando_respeita_o_contexto() {
        assert_eq!(shortcut_for(DEFAULTS, "chat.new", &ctx(&[])).map(|s| shortcut_label(&s, false)), Some("Ctrl+Shift+O".into()));
        assert_eq!(shortcut_for(DEFAULTS, "diff.toggle", &ctx(&["terminalFocus"])), None);
        assert_eq!(shortcut_for(DEFAULTS, "terminal.split", &ctx(&["terminalFocus"])).map(|s| s.key), Some("d".into()));
    }

    fn inicios(texto: &str, busca: &str) -> Vec<(usize, usize)> {
        let f = field(texto);
        let t: Vec<char> = fold_query(busca).chars().collect();
        match_token(&f, &t).map(|m| m.ranges).unwrap_or_default()
    }

    // paletteSearch.test.ts: "treats camelCase, kebab, path, and digit boundaries as word starts"
    #[test]
    fn camelcase_hifen_caminho_e_numero_comecam_palavra() {
        assert_eq!(inicios("useThreadSearch hook", "search"), vec![(9, 15)]);
        assert_eq!(inicios("fix/sidebar-perf", "perf"), vec![(12, 16)]);
        assert_eq!(inicios("Upgrade to pnpm12", "12"), vec![(15, 17)]);
        assert_eq!(inicios("Fix JSONSchema parsing", "sch"), vec![(8, 11)]);
        assert_eq!(inicios("Fix HTTPServer crash", "ser"), vec![(8, 11)]);
        assert_eq!(inicios("Rename index.ts", ".ts"), vec![(12, 15)]);
    }

    // paletteSearch.test.ts: "ranks whole words over prefixes over newer mid-word matches" e o ".ts"
    #[test]
    fn palavra_inteira_vence_comeco_que_vence_meio_de_palavra() {
        let ordem = rank("deploy", &["Redeployment notes", "Deployment checklist", "Deploy timeout"]);
        assert_eq!(ordem.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 1, 0]);
        let ts = rank(".ts", &["Fix parser.tsx", "Rename index.ts"]);
        assert_eq!(ts.iter().map(|r| r.0).collect::<Vec<_>>(), vec![1, 0]);
    }

    // paletteSearch.test.ts: "ci" não acha "Decision log" (meio de palavra precisa de 4 letras)
    #[test]
    fn busca_curta_nao_casa_no_meio_da_palavra() {
        assert_eq!(score("ci", "Decision log"), None);
        assert!(score("cisi", "Decision log").is_some());
    }

    #[test]
    fn erro_de_digitacao_e_palavras_juntas() {
        let (pontos, pos) = score("githbu", "GitHub actions").unwrap();
        assert_eq!(pontos, 45);
        assert_eq!(pos, (0..6).collect::<Vec<_>>());
        assert!(score("vscode", "Open in VS Code").map(|s| s.0) == Some(60));
        assert_eq!(score("1234", "PR 1243"), None, "números não perdoam erro");
        assert_eq!(score("xithub", "GitHub"), None, "a primeira letra tem de bater");
    }

    #[test]
    fn todas_as_palavras_da_busca_tem_de_casar_sem_acento_nem_maiuscula() {
        assert!(score("nova thr", "Nova thread").is_some());
        assert_eq!(score("nova xyz", "Nova thread"), None);
        let (_, pos) = score("acao", "Configurar Ação").unwrap();
        assert_eq!(pos, (11..15).collect::<Vec<_>>());
        assert_eq!(score("  ", "qualquer"), None);
        assert_eq!(score("\"diff\"", "Mostrar diff").map(|s| s.0), Some(100));
    }

    #[test]
    fn nome_igual_a_busca_vence_palavra_inteira() {
        let ordem = rank("deploy", &["Deploy timeout on Railway", "Deploy"]);
        assert_eq!(ordem[0].0, 1);
        assert_eq!(ordem[0].1, 150);
    }

    #[test]
    fn f6_anda_pelas_areas_visiveis_e_da_a_volta() {
        use Area::*;
        let todas = [Sidebar, Conversation, Composer, Diff, Terminal];
        assert_eq!(next_area(Some(Sidebar), &todas, false), Some(Conversation));
        assert_eq!(next_area(Some(Terminal), &todas, false), Some(Sidebar));
        assert_eq!(next_area(Some(Sidebar), &todas, true), Some(Terminal));
        // Área escondida é pulada.
        let sem_painel = [Sidebar, Conversation, Composer];
        assert_eq!(next_area(Some(Composer), &sem_painel, false), Some(Sidebar));
        assert_eq!(next_area(Some(Diff), &sem_painel, false), Some(Sidebar), "a área atual sumiu: recomeça");
        assert_eq!(next_area(None, &sem_painel, true), Some(Composer));
        assert_eq!(next_area(Some(Composer), &[], false), None);
        assert_eq!(next_area(Some(Composer), &[Composer], false), Some(Composer));
    }

    #[test]
    fn cursor_da_lista_de_threads_nao_da_a_volta() {
        assert_eq!(step_cursor(0, None, true), None);
        assert_eq!(step_cursor(3, None, true), Some(0));
        assert_eq!(step_cursor(3, None, false), Some(2));
        assert_eq!(step_cursor(3, Some(2), true), Some(2));
        assert_eq!(step_cursor(3, Some(0), false), Some(0));
        assert_eq!(step_cursor(3, Some(1), true), Some(2));
        assert_eq!(step_cursor(2, Some(9), true), Some(1), "cursor velho depois de apagar threads");
    }
}
