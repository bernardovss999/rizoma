//! Token e flags de linha de comando.
//! Espelha `packages/shared/src/cliArgs.ts`.
//! Aspas e barra invertida fora de aspas só comem espaço e aspas. `--` encerra as flags.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedCli {
    pub flags: Vec<(String, Option<String>)>,
    pub positionals: Vec<String>,
}

pub fn tokenize_cli_args(args: &str) -> Vec<String> {
    if args.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = args.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut quoted = false;
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if let Some(mark) = quote {
            if ch == mark {
                quote = None;
                quoted = true;
            } else if ch == '\\' && mark == '"' {
                let next = chars.get(index + 1).copied();
                if matches!(next, Some('"' | '\\' | '$' | '`')) {
                    current.push(next.unwrap());
                    index += 1;
                } else {
                    current.push(ch);
                }
            } else {
                current.push(ch);
            }
            index += 1;
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            quoted = true;
        } else if matches!(ch, ' ' | '\t' | '\n' | '\r' | '\u{000C}' | '\u{000B}') {
            if !current.is_empty() || quoted {
                tokens.push(std::mem::take(&mut current));
                quoted = false;
            }
        } else if ch == '\\' {
            let next = chars.get(index + 1).copied();
            if next.is_some_and(escape_outside) {
                current.push(next.unwrap());
                index += 1;
            } else {
                current.push(ch);
            }
        } else {
            current.push(ch);
        }
        index += 1;
    }
    if !current.is_empty() || quoted {
        tokens.push(current);
    }
    tokens
}

fn escape_outside(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\r' | '\u{000C}' | '\u{000B}' | '\'' | '"')
        || ('\u{2000}'..='\u{200A}').contains(&ch)
        || matches!(ch, '\u{00A0}' | '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

pub fn parse_cli_args(args: CliArgs<'_>, boolean_flags: &[&str], value_flags: &[&str]) -> ParsedCli {
    let tokens = match args {
        CliArgs::Text(text) => tokenize_cli_args(text),
        CliArgs::Tokens(tokens) => tokens.iter().map(|token| (*token).to_owned()).collect(),
    };
    let mut flags = Vec::new();
    let mut positionals = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        if token == "--" {
            positionals.extend(tokens[index + 1..].iter().cloned());
            break;
        }
        if let Some(rest) = token.strip_prefix("--") {
            if let Some((key, value)) = rest.split_once('=') {
                flags.push((key.to_owned(), Some(value.to_owned())));
            } else if boolean_flags.contains(&rest) {
                flags.push((rest.to_owned(), None));
            } else {
                let next = tokens.get(index + 1);
                if next.is_some_and(|next| value_flags.contains(&rest) || !next.starts_with("--")) {
                    flags.push((rest.to_owned(), Some(next.unwrap().clone())));
                    index += 1;
                } else {
                    flags.push((rest.to_owned(), None));
                }
            }
        } else {
            positionals.push(token.clone());
        }
        index += 1;
    }
    ParsedCli { flags, positionals }
}

pub enum CliArgs<'a> {
    Text(&'a str),
    Tokens(&'a [&'a str]),
}
