//! Editor do compositor em texto (o Tiptap do T3, sem o navegador): atalhos de marcação, listas,
//! direção, desfazer por tipo de mudança, gatilhos `$` e `#`, rodapé e envio.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origem: `composer-list-continuation.ts`, `composer-text-direction.ts`, `textDirection.ts`,
//! `composer-undo-grouping.ts`, `composer-logic.ts`, `composerFooterLayout.ts`, `composerSend.logic.ts`,
//! `composerPlaceholder.ts`, `composer-code-languages.ts`, `markdown-clipboard.ts`, `composerTrigger.ts`.

pub const PLACEHOLDER: &str = "Pergunte o que quiser. @ arquivos, $ habilidades, / comandos";
pub const ATRASO_DESFAZER_MS: u64 = 1000;
const FOLGA_RODAPE: f32 = 1.0;
const COMPACTO: f32 = 620.0;
const COMPACTO_LARGO: f32 = 780.0;

pub const LINGUAGENS: &[(&str, &str)] = &[
    ("", "Texto"),
    ("bash", "Bash"),
    ("css", "CSS"),
    ("html", "HTML"),
    ("javascript", "JavaScript"),
    ("json", "JSON"),
    ("markdown", "Markdown"),
    ("python", "Python"),
    ("rust", "Rust"),
    ("sql", "SQL"),
    ("toml", "TOML"),
    ("typescript", "TypeScript"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direcao {
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gatilho {
    Comando,
    Caminho,
    Habilidade,
    PullRequest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaixaGatilho {
    pub tipo: Gatilho,
    pub consulta: String,
    pub inicio: usize,
    pub fim: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoMudanca {
    Inserir,
    Apagar,
    Outra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntencaoEnvio {
    /// Enter: envia ou põe na fila.
    Primeiro,
    /// Ctrl+Enter com turno rodando: outra mensagem na fila.
    Alternativo,
    /// Ctrl+Enter numa conversa nova: envia e segue.
    Fundo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edicao {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    pub cursor_after: usize,
}

pub fn aplicar(valor: &str, edicao: &Edicao) -> String {
    let mut out = String::new();
    out.push_str(&valor[..edicao.start.min(valor.len())]);
    out.push_str(&edicao.replacement);
    out.push_str(&valor[edicao.end.min(valor.len())..]);
    out
}

pub fn bytes_no_caractere(texto: &str, caracteres: usize) -> usize {
    texto.char_indices().nth(caracteres).map(|(i, _)| i).unwrap_or(texto.len())
}

/// Negrito, itálico ou código em volta da seleção (índices em caracteres).
pub fn envolver(texto: &str, inicio: usize, fim: usize, marca: &str) -> (String, usize, usize) {
    let chars: Vec<char> = texto.chars().collect();
    let inicio = inicio.min(chars.len());
    let fim = fim.max(inicio).min(chars.len());
    let miolo: String = chars[inicio..fim].iter().collect();
    let antes: String = chars[..inicio].iter().collect();
    let depois: String = chars[fim..].iter().collect();
    if miolo.starts_with(marca) && miolo.ends_with(marca) && miolo.chars().count() >= marca.chars().count() * 2 {
        let n = marca.chars().count();
        let limpo: String = miolo.chars().skip(n).take(miolo.chars().count() - 2 * n).collect();
        let cursor = antes.chars().count() + limpo.chars().count();
        return (format!("{antes}{limpo}{depois}"), inicio, cursor);
    }
    let novo = format!("{antes}{marca}{miolo}{marca}{depois}");
    let a = antes.chars().count() + marca.chars().count();
    let b = a + miolo.chars().count();
    (novo, a, b)
}

pub fn bloco_de_codigo(texto: &str, inicio: usize, fim: usize, linguagem: &str) -> (String, usize) {
    let chars: Vec<char> = texto.chars().collect();
    let inicio = inicio.min(chars.len());
    let fim = fim.max(inicio).min(chars.len());
    let miolo: String = chars[inicio..fim].iter().collect();
    let antes: String = chars[..inicio].iter().collect();
    let depois: String = chars[fim..].iter().collect();
    let corpo = if miolo.is_empty() { "\n".into() } else { format!("\n{miolo}\n") };
    let bloco = format!("```{linguagem}{corpo}```\n");
    let cursor = antes.chars().count() + linguagem.chars().count() + 4;
    (format!("{antes}{bloco}{depois}"), cursor)
}

pub fn cerca_de_codigo(fonte: &str, linguagem: &str) -> String {
    let codigo = fonte.strip_suffix('\n').unwrap_or(fonte);
    let mut maior = 0usize;
    let mut corrida = 0usize;
    for ch in codigo.chars() {
        if ch == '`' {
            corrida += 1;
            maior = maior.max(corrida);
        } else {
            corrida = 0;
        }
    }
    let cerca = "`".repeat(if maior >= 3 { maior + 1 } else { 3 });
    format!("{cerca}{linguagem}\n{codigo}\n{cerca}\n\n")
}

/// Agrupa desfazer: inserção seguida de apagar (ou cola) fecha o grupo.
pub fn agrupar_desfazer(anterior: Option<TipoMudanca>, agora: TipoMudanca) -> (Option<TipoMudanca>, bool) {
    let fecha = anterior.is_some_and(|antes| antes != agora || agora == TipoMudanca::Outra);
    (Some(agora), fecha)
}

pub fn tipo_da_troca(antes: &str, depois: &str) -> TipoMudanca {
    if depois.starts_with(antes) && depois.len() > antes.len() {
        TipoMudanca::Inserir
    } else if antes.starts_with(depois) && antes.len() > depois.len() {
        TipoMudanca::Apagar
    } else {
        TipoMudanca::Outra
    }
}

/// O nome da primeira linguagem conhecida num bloco cercado. Sem nome, ou nome fora da lista, não marca.
pub fn linguagem_do_bloco(texto: &str) -> Option<&'static str> {
    let mut resto = texto;
    while let Some(pos) = resto.find("```") {
        let depois = &resto[pos + 3..];
        let linha = depois.lines().next().unwrap_or("");
        if let Some((_, rotulo)) = LINGUAGENS.iter().find(|(id, _)| !id.is_empty() && *id == linha.trim()) {
            return Some(rotulo);
        }
        resto = if depois.is_empty() { "" } else { &depois[1.min(depois.len())..] };
        if resto.is_empty() {
            break;
        }
    }
    None
}

pub fn rodape_compacto(largura: f32, acoes_largas: bool) -> bool {
    largura < if acoes_largas { COMPACTO_LARGO } else { COMPACTO }
}

pub fn intencao_de_envio(enter: bool, shift: bool, ctrl: bool, alt: bool, rodando: bool, conversa_nova: bool) -> Option<IntencaoEnvio> {
    if !enter || shift || alt {
        return None;
    }
    if ctrl && rodando {
        return Some(IntencaoEnvio::Alternativo);
    }
    if ctrl && conversa_nova {
        return Some(IntencaoEnvio::Fundo);
    }
    if ctrl {
        return Some(IntencaoEnvio::Primeiro);
    }
    Some(IntencaoEnvio::Primeiro)
}

fn eh_moeda(c: char) -> bool {
    matches!(
        c,
        '$' | '€' | '£' | '¥' | '₹' | '₽' | '₩' | '฿' | '¢' | '¤' | '₱' | '₦' | '₪' | '₫' | '₭' | '₮' | '₲' | '₴' | '₵'
            | '₸' | '₺' | '₼' | '₾' | '₿'
    ) || ('\u{20A0}'..='\u{20CF}').contains(&c)
        || ('\u{11FC0}'..='\u{11FFF}').contains(&c)
}

fn eh_abertura(c: char) -> bool {
    matches!(c, '(' | '[' | '{' | '<' | '«' | '【' | '〔')
}

/// `$10` e `€9.99` são dinheiro, não habilidade.
pub fn e_valor(consulta: &str) -> bool {
    let mut chars = consulta.chars().peekable();
    if chars.peek() == Some(&'.') {
        chars.next();
    }
    let Some(primeiro) = chars.next() else { return false };
    if !primeiro.is_ascii_digit() {
        return false;
    }
    let mut resto: String = chars.collect();
    while resto.chars().last().is_some_and(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')')) {
        resto.pop();
    }
    if let Some(sufixo) = resto.chars().last()
        && matches!(sufixo, 'k' | 'K' | 'm' | 'M' | 'b' | 'B' | 't' | 'T')
    {
        resto.pop();
    } else if resto.len() >= 2 {
        let b = resto.as_bytes();
        if matches!(b[b.len() - 2], b'e' | b'E') && b[b.len() - 1].is_ascii_digit() {
            resto.truncate(resto.len() - 2);
        }
    }
    resto.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '_'))
}

pub fn gatilho_no_cursor(texto: &str, cursor: usize) -> Option<FaixaGatilho> {
    let chars: Vec<char> = texto.chars().collect();
    let cursor = cursor.min(chars.len());
    let mut inicio = cursor;
    while inicio > 0 && !chars[inicio - 1].is_whitespace() {
        inicio -= 1;
    }
    let token: String = chars[inicio..cursor].iter().collect();
    if token.starts_with('/') {
        let palavra: String = chars[inicio..].iter().take_while(|c| !c.is_whitespace()).collect();
        if palavra[1..].contains('/') || palavra[1..].contains('\\') {
            return None;
        }
        return Some(FaixaGatilho { tipo: Gatilho::Comando, consulta: token[1..].to_owned(), inicio, fim: cursor });
    }
    if let Some(hash) = token.rfind('#') {
        let antes = token[..hash].chars().last();
        if antes.is_none_or(eh_abertura) && !token.starts_with('@') && token.chars().next().is_none_or(|c| !eh_moeda(c)) {
            let consulta = &token[hash + 1..];
            if consulta.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
                return Some(FaixaGatilho {
                    tipo: Gatilho::PullRequest,
                    consulta: consulta.to_owned(),
                    inicio: inicio + hash,
                    fim: cursor,
                });
            }
        }
    }
    if let Some(moeda) = token.chars().next()
        && eh_moeda(moeda)
    {
        let consulta: String = token.chars().skip(1).collect();
        if e_valor(&consulta) {
            return None;
        }
        return Some(FaixaGatilho { tipo: Gatilho::Habilidade, consulta, inicio, fim: cursor });
    }
    token.strip_prefix('@').map(|consulta| FaixaGatilho {
        tipo: Gatilho::Caminho,
        consulta: consulta.to_owned(),
        inicio,
        fim: cursor,
    })
}

fn letra_rtl(c: char) -> bool {
    ('\u{0590}'..='\u{08FF}').contains(&c)
        || ('\u{FB1D}'..='\u{FDFF}').contains(&c)
        || ('\u{FE70}'..='\u{FEFF}').contains(&c)
        || ('\u{10800}'..='\u{10FFF}').contains(&c)
        || ('\u{1E800}'..='\u{1EFFF}').contains(&c)
}

pub fn direcao_do_texto(texto: &str) -> Option<Direcao> {
    let limpo = texto.chars().filter(|c| !matches!(c, '`' | '~')).collect::<String>();
    if !limpo.chars().any(letra_rtl) {
        return limpo.chars().any(|c| c.is_alphabetic()).then_some(Direcao::Ltr);
    }
    let mut rtl = 0;
    let mut ltr = 0;
    for palavra in limpo.split_whitespace() {
        let Some(letra) = palavra.chars().find(|c| c.is_alphabetic()) else { continue };
        if letra_rtl(letra) { rtl += 1 } else { ltr += 1 }
    }
    if rtl == 0 && ltr == 0 {
        None
    } else if rtl >= ltr {
        Some(Direcao::Rtl)
    } else {
        Some(Direcao::Ltr)
    }
}

fn largura_recuo(linha: &str) -> usize {
    let mut coluna = 0usize;
    for ch in linha.chars() {
        if ch == ' ' {
            coluna += 1;
        } else if ch == '\t' {
            coluna += 4 - (coluna % 4);
        } else {
            break;
        }
    }
    coluna
}

#[derive(Clone, Debug)]
struct Marcador {
    recuo: String,
    tipo: TipoLista,
    fim: usize,
    coluna_conteudo: usize,
}

#[derive(Clone, Debug)]
enum TipoLista {
    Ordenada { numero: String, delim: char },
    Tarefa,
    Marca { bala: char },
}

fn espacos(s: &str) -> usize {
    s.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| c.len_utf8()).sum()
}

fn ler_marcador(linha: &str) -> Option<Marcador> {
    let recuo_bytes = espacos(linha);
    let recuo = linha[..recuo_bytes].to_owned();
    let resto = &linha[recuo_bytes..];
    let bytes = resto.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i < bytes.len() && (bytes[i] == b'.' || bytes[i] == b')') {
        let espaco = espacos(&resto[i + 1..]);
        if espaco > 0 || i + 1 == resto.len() {
            if espaco == 0 {
                return None;
            }
            let numero = resto[..i].to_owned();
            let delim = bytes[i] as char;
            return Some(Marcador {
                recuo,
                tipo: TipoLista::Ordenada { numero, delim },
                fim: recuo_bytes + i + 1 + espaco,
                coluna_conteudo: 0,
            });
        }
    }
    if let Some(depois_traco) = resto.strip_prefix("- ")
        && (depois_traco.starts_with("[ ]") || depois_traco.starts_with("[x]") || depois_traco.starts_with("[X]"))
    {
        let apos = &depois_traco[3..];
        let espaco = espacos(apos);
        if espaco > 0 || apos.is_empty() {
            return Some(Marcador {
                recuo,
                tipo: TipoLista::Tarefa,
                fim: recuo_bytes + 2 + 3 + espaco,
                coluna_conteudo: 0,
            });
        }
    }
    if let Some(bala) = resto.chars().next()
        && matches!(bala, '-' | '*' | '+')
    {
        let espaco = espacos(&resto[bala.len_utf8()..]);
        if espaco > 0 {
            return Some(Marcador {
                recuo,
                tipo: TipoLista::Marca { bala },
                fim: recuo_bytes + bala.len_utf8() + espaco,
                coluna_conteudo: 0,
            });
        }
    }
    None
}

fn proximo_numero(numero: &str, delim: char) -> String {
    let valor = numero.parse::<u64>().unwrap_or(0);
    let prox = (valor + 1).to_string();
    let texto = if numero.starts_with('0') { format!("{prox:0>width$}", width = numero.len()) } else { prox };
    format!("{texto}{delim}")
}

fn texto_marcador(m: &Marcador) -> String {
    match &m.tipo {
        TipoLista::Ordenada { numero, delim } => format!("{}{} ", m.recuo, proximo_numero(numero, *delim)),
        TipoLista::Tarefa => format!("{}- [ ] ", m.recuo),
        TipoLista::Marca { bala } => format!("{}{bala} ", m.recuo),
    }
}

fn dentro_de_ficha(valor: &str, cursor: usize) -> bool {
    let bytes = valor.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = valor[i..].chars().next().unwrap();
        let w = ch.len_utf8();
        if ch == '@' || eh_moeda(ch) {
            let start = i;
            i += w;
            while i < bytes.len() {
                let c = valor[i..].chars().next().unwrap();
                if c.is_whitespace() {
                    break;
                }
                i += c.len_utf8();
            }
            if cursor > start && cursor < i {
                return true;
            }
            continue;
        }
        i += w;
    }
    false
}

fn linha_atual(valor: &str, cursor: usize) -> (usize, usize, &str) {
    let inicio = valor[..cursor].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let fim = valor[cursor..].find('\n').map(|i| cursor + i).unwrap_or(valor.len());
    (inicio, fim, &valor[inicio..fim])
}

/// Continua a lista no Enter (Shift+Enter no campo). Índices em bytes.
pub fn continuar_lista(valor: &str, cursor: usize) -> Option<Edicao> {
    if cursor > valor.len() || !valor.is_char_boundary(cursor) {
        return None;
    }
    let (inicio, fim, linha) = linha_atual(valor, cursor);
    let marcador = ler_marcador(linha)?;
    let fim_marca = inicio + marcador.fim;
    if cursor < fim_marca || dentro_de_ficha(valor, cursor) {
        return None;
    }
    let vazio = valor[fim_marca..fim].trim().is_empty();
    if vazio {
        let pai = pai_acima(valor, inicio, &marcador);
        let replacement = pai.as_ref().map(texto_marcador).unwrap_or_default();
        let cursor_after = inicio + replacement.len();
        return Some(Edicao { start: inicio, end: fim.max(cursor), replacement, cursor_after });
    }
    let insercao = format!("\n{}", texto_marcador(&marcador));
    Some(Edicao {
        start: cursor,
        end: cursor,
        replacement: insercao.clone(),
        cursor_after: cursor + insercao.len(),
    })
}

fn pai_acima(valor: &str, mut linha_inicio: usize, marcador: &Marcador) -> Option<Marcador> {
    let largura = largura_recuo(&marcador.recuo);
    if largura == 0 {
        return None;
    }
    while linha_inicio > 0 {
        let fim = linha_inicio - 1;
        let inicio = valor[..fim].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let linha = &valor[inicio..fim];
        let acima = ler_marcador(linha)?;
        if largura_recuo(&acima.recuo) < largura {
            return Some(acima);
        }
        linha_inicio = inicio;
    }
    None
}

/// Tab aninha o item; Shift+Tab sobe um nível. `aninha` verdadeiro é Tab.
pub fn recuar_lista(valor: &str, cursor: usize, aninha: bool) -> Option<Edicao> {
    if cursor > valor.len() || !valor.is_char_boundary(cursor) || dentro_de_ficha(valor, cursor) {
        return None;
    }
    let (inicio, _fim, linha) = linha_atual(valor, cursor);
    let marcador = ler_marcador(linha)?;
    if aninha {
        let pai = pai_acima(valor, inicio, &marcador);
        let extra = if pai.is_some() { "   " } else { "  " };
        // Só acrescenta recuo na frente.
        return Some(Edicao {
            start: inicio,
            end: inicio,
            replacement: extra.into(),
            cursor_after: cursor + extra.len(),
        });
    }
    if marcador.recuo.is_empty() {
        return None;
    }
    let tira = if marcador.recuo.ends_with('\t') { 1 } else { marcador.recuo.len().min(2) };
    Some(Edicao {
        start: inicio,
        end: inicio + tira,
        replacement: String::new(),
        cursor_after: cursor.saturating_sub(tira),
    })
}

/// Por que um envio com vários modelos não começa. Sem servidor, o primeiro caso não se aplica.
pub fn bloqueio_varios_modelos(quantos: usize, e_conversa_nova: bool, e_git: bool, tem_branch: bool) -> Option<&'static str> {
    if quantos == 0 || !e_conversa_nova || !e_git || !tem_branch {
        return Some("needs-new-git-thread");
    }
    None
}

pub fn aviso_de_aprovacao(rascunho_mudou: bool, recusou: bool, respondendo: bool, chegou_outra: bool) -> Option<&'static str> {
    if rascunho_mudou {
        return Some(if recusou {
            "Aprovação recusada. A mensagem mudou, então não foi enviada."
        } else {
            "A mensagem mudou, então não foi enviada."
        });
    }
    if respondendo {
        return Some("Já há uma aprovação sendo respondida, então a mensagem não foi enviada.");
    }
    if recusou && chegou_outra {
        return Some("Chegou outra aprovação, então a mensagem não foi enviada.");
    }
    None
}

/// Mede o rodapé: esconde controles da direita até caber (`resolveRestingComposerControlsLayout`, o passo de ícone).
pub fn esconder_controles(larguras: &[f32], largura_fixa: f32, folga: f32, largura_host: f32, largura_extra: f32) -> usize {
    let mut escondidos = 0;
    while escondidos < larguras.len() {
        let visiveis = larguras.len() - escondidos;
        let soma: f32 = larguras.iter().take(visiveis).sum();
        let extra = if escondidos > 0 { largura_extra } else { 0.0 };
        let total = largura_fixa + soma + extra + folga * (visiveis + usize::from(escondidos > 0)) as f32;
        if total <= largura_host + if escondidos > 0 { 0.0 } else { FOLGA_RODAPE } {
            break;
        }
        escondidos += 1;
    }
    escondidos
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segue(valor: &str, cursor: usize) -> String {
        aplicar(valor, &continuar_lista(valor, cursor).unwrap())
    }

    #[test]
    fn listas_continuam_e_saem_no_item_vazio() {
        assert_eq!(segue("- foo", 5), "- foo\n- ");
        assert_eq!(segue("  * foo", 7), "  * foo\n  * ");
        assert_eq!(segue("- [x] done", 10), "- [x] done\n- [ ] ");
        assert_eq!(segue("1. foobar", 5), "1. fo\n2. obar");
        assert_eq!(segue("1. foo\n2. ", 10), "1. foo\n");
        assert_eq!(segue("- ", 2), "");
        assert_eq!(segue("- [ ] ", 6), "");
        assert!(continuar_lista("1. @README.md go", "1. @README.md go".find("README").unwrap() + 2).is_none());
    }

    #[test]
    fn marca_negrito_bloco_e_direcao() {
        let (texto, a, b) = envolver("olá mundo", 4, 9, "**");
        assert_eq!(texto, "olá **mundo**");
        assert_eq!(&texto[bytes_no_caractere(&texto, a)..bytes_no_caractere(&texto, b)], "mundo");
        let (texto, _) = bloco_de_codigo("x", 1, 1, "rust");
        assert!(texto.contains("```rust"));
        assert_eq!(direcao_do_texto("hello"), Some(Direcao::Ltr));
        assert_eq!(direcao_do_texto("مرحبا"), Some(Direcao::Rtl));
        assert_eq!(direcao_do_texto(""), None);
        assert!(cerca_de_codigo("a\n", "rs").starts_with("```rs\n"));
    }

    #[test]
    fn habilidade_dinheiro_pr_envio_e_desfazer() {
        assert_eq!(gatilho_no_cursor("$revisar", 8).unwrap().tipo, Gatilho::Habilidade);
        assert!(gatilho_no_cursor("$10", 3).is_none());
        assert!(gatilho_no_cursor("€9.99", 5).is_none());
        assert_eq!(gatilho_no_cursor("veja #12", 8).unwrap().tipo, Gatilho::PullRequest);
        assert_eq!(intencao_de_envio(true, true, false, false, false, false), None);
        assert_eq!(intencao_de_envio(true, false, true, false, true, false), Some(IntencaoEnvio::Alternativo));
        assert_eq!(intencao_de_envio(true, false, false, false, false, true), Some(IntencaoEnvio::Primeiro));
        assert_eq!(agrupar_desfazer(Some(TipoMudanca::Inserir), TipoMudanca::Apagar).1, true);
        assert!(!agrupar_desfazer(Some(TipoMudanca::Inserir), TipoMudanca::Inserir).1);
        assert!(rodape_compacto(500.0, false));
        assert!(!rodape_compacto(700.0, false));
        assert!(rodape_compacto(700.0, true));
        assert_eq!(esconder_controles(&[40.0, 40.0, 40.0], 20.0, 4.0, 100.0, 16.0) > 0, true);
        assert_eq!(aviso_de_aprovacao(true, false, false, false), Some("A mensagem mudou, então não foi enviada."));
        assert_eq!(bloqueio_varios_modelos(2, false, true, true), Some("needs-new-git-thread"));
        assert_eq!(bloqueio_varios_modelos(2, true, true, true), None);
        assert_eq!(LINGUAGENS.iter().find(|(id, _)| *id == "rust").unwrap().1, "Rust");
        assert_eq!(linguagem_do_bloco("antes\n```rust\nfn main() {}\n```"), Some("Rust"));
        assert_eq!(linguagem_do_bloco("```\nsem nome\n```"), None);
        assert_eq!(PLACEHOLDER.contains("$"), true);
        assert_eq!(ATRASO_DESFAZER_MS, 1000);
    }

    #[test]
    fn tab_recua_o_item() {
        let v = "1. parent\n2. child";
        let cursor = v.len() - 3;
        let ed = recuar_lista(v, cursor, true).unwrap();
        assert!(aplicar(v, &ed).contains("\n  2. child") || aplicar(v, &ed).contains("\n   2. child"));
    }
}
