//! O texto transcrito antes de entrar no rascunho: sem "hã" e "hum", com os termos do dicionário escritos do seu jeito
//! (nomes, siglas, palavras do projeto), tudo por código, sem IA.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `apps/server/src/speech/fillerWords.ts`
//! (`removeSpeechFillerWords`), `customWords.ts` (`makeSpeechTextCorrector`: apelidos exatos, depois aproximação por
//! distância de edição com soundex, até 4 palavras, preservando maiúsculas e o possessivo; `normalizeSpeechCustomWords`)
//! e `packages/shared/src/speech.ts` (`resolveSpeechVocabulary`). O português ganhou as hesitações dele.

use serde::{Deserialize, Serialize};

/// Um termo do dicionário com as grafias erradas que viram ele (`SpeechCustomWords`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Termo {
    pub termo: String,
    #[serde(default)]
    pub apelidos: Vec<String>,
}

const UNIVERSAIS: [&str; 13] = ["uh", "uhm", "umm", "uhh", "uhhh", "ehh", "ehm", "ahm", "hmm", "hm", "mmm", "хм", "ммм"];

fn do_idioma(lingua: &str) -> &'static [&'static str] {
    match lingua {
        "en" => &["um", "ah", "eh"],
        "de" => &["äh", "ähm"],
        "fr" => &["euh"],
        "pt" => &["hã", "ãh", "ãã", "hum", "humm", "éé", "ééé"],
        "es" => &["eh", "este"],
        _ => &[],
    }
}

fn letra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Remove hesitações soltas (e a vírgula ou ponto logo depois), preservando a frase de correção.
pub fn remover_preenchimento(texto: &str, idioma: &str, correcao: &str) -> String {
    let lingua = idioma.split(['-', '_']).next().unwrap_or("").to_lowercase();
    let lista: Vec<String> = UNIVERSAIS.iter().chain(do_idioma(&lingua)).map(|s| s.to_lowercase()).collect();
    let cue: Vec<String> = correcao.split_whitespace().map(str::to_lowercase).collect();
    let chars: Vec<char> = texto.chars().collect();
    let mut saida = String::with_capacity(texto.len());
    let mut i = 0;
    while i < chars.len() {
        if letra(chars[i]) && (i == 0 || !letra(chars[i - 1])) {
            let mut j = i;
            while j < chars.len() && letra(chars[j]) {
                j += 1;
            }
            let palavra: String = chars[i..j].iter().collect::<String>().to_lowercase();
            // A frase de correção inteira fica, mesmo que comece com uma hesitação.
            if !cue.is_empty() && palavra == cue[0] {
                let mut k = i;
                let mut ok = true;
                for (n, parte) in cue.iter().enumerate() {
                    if n > 0 {
                        while k < chars.len() && chars[k].is_whitespace() {
                            k += 1;
                        }
                    }
                    let ini = k;
                    while k < chars.len() && letra(chars[k]) {
                        k += 1;
                    }
                    if chars[ini..k].iter().collect::<String>().to_lowercase() != *parte {
                        ok = false;
                        break;
                    }
                }
                if ok && (k == chars.len() || !letra(chars[k])) {
                    saida.extend(&chars[i..k]);
                    i = k;
                    continue;
                }
            }
            if lista.contains(&palavra) {
                i = j;
                if i < chars.len() && matches!(chars[i], ',' | '.') {
                    i += 1;
                }
                continue;
            }
            saida.extend(&chars[i..j]);
            i = j;
            continue;
        }
        saida.push(chars[i]);
        i += 1;
    }
    // Espaços repetidos viram um; espaços colados a quebras de linha somem.
    let mut limpo = String::with_capacity(saida.len());
    for linha in saida.split('\n') {
        if !limpo.is_empty() || saida.starts_with('\n') {
            limpo.push('\n');
        }
        limpo.push_str(&linha.split([' ', '\t']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" "));
    }
    let limpo = limpo.trim().to_owned();
    // "Bom, , dia" não fica: vírgula órfã no começo some.
    limpo.trim_start_matches([',', '.']).trim_start().to_owned()
}

fn chave(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

fn ascii(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())
}

fn soundex(s: &str) -> String {
    let maiusculas: Vec<char> = s.to_uppercase().chars().collect();
    let Some(&primeira) = maiusculas.first() else { return "0000".into() };
    let codigo = |c: char| match c {
        'B' | 'F' | 'P' | 'V' => '1',
        'C' | 'G' | 'J' | 'K' | 'Q' | 'S' | 'X' | 'Z' => '2',
        'D' | 'T' => '3',
        'L' => '4',
        'M' | 'N' => '5',
        'R' => '6',
        _ => '0',
    };
    let mut anterior = codigo(primeira);
    let mut r = String::from(primeira);
    for &c in &maiusculas[1..] {
        let n = codigo(c);
        if n != '0' && n != anterior {
            r.push(n);
        }
        anterior = n;
    }
    format!("{r}000").chars().take(4).collect()
}

fn distancia(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut anterior: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() {
        let mut atual = vec![i + 1];
        for j in 0..b.len() {
            atual.push((atual[j] + 1).min(anterior[j + 1] + 1).min(anterior[j] + usize::from(a[i] != b[j])));
        }
        anterior = atual;
    }
    anterior[b.len()]
}

fn preservar_caixa(original: &str, troca: &str) -> String {
    let letras: Vec<char> = original.chars().filter(|c| c.is_alphabetic()).collect();
    if letras.len() > 1 && letras.iter().all(|c| c.is_uppercase()) {
        return troca.to_uppercase();
    }
    if letras.first().is_some_and(|c| c.is_uppercase()) {
        let mut cs = troca.chars();
        return cs.next().map(|p| p.to_uppercase().collect::<String>() + cs.as_str()).unwrap_or_default();
    }
    troca.to_owned()
}

/// Troca as grafias do dicionário (termo e apelidos, inteiros, sem diferenciar maiúsculas) pelo termo.
fn aplicar_apelidos(texto: &str, dicionario: &[Termo]) -> String {
    let mut grafias: Vec<(String, &str)> = dicionario.iter().flat_map(|t| std::iter::once(&t.termo).chain(&t.apelidos).map(move |g| (g.to_lowercase(), t.termo.as_str()))).filter(|(g, _)| !g.is_empty()).collect();
    grafias.sort_by_key(|(g, _)| std::cmp::Reverse(g.chars().count()));
    let chars: Vec<char> = texto.chars().collect();
    let baixo: Vec<char> = texto.to_lowercase().chars().collect();
    if baixo.len() != chars.len() {
        return texto.to_owned();
    }
    let mut saida = String::with_capacity(texto.len());
    let mut i = 0;
    'fora: while i < chars.len() {
        if i == 0 || !letra(chars[i - 1]) {
            for (g, termo) in &grafias {
                let gc: Vec<char> = g.chars().collect();
                let fim = i + gc.len();
                if fim <= baixo.len() && baixo[i..fim] == gc[..] && (fim == chars.len() || !letra(chars[fim])) {
                    saida.push_str(termo);
                    i = fim;
                    continue 'fora;
                }
            }
        }
        saida.push(chars[i]);
        i += 1;
    }
    saida
}

/// Aproxima palavras faladas dos termos preferidos (até 4 palavras seguidas) e troca pelos termos.
fn aproximar(texto: &str, termos: &[String]) -> String {
    let chaves: Vec<(&str, String)> = termos.iter().filter_map(|t| {
        let k = chave(t);
        // Um termo que perde os símbolos e vira uma letra (C# → c) tomaria toda letra solta.
        let perdeu = k != t.split_whitespace().collect::<String>().to_lowercase();
        (ascii(&k) && !(k.chars().count() < 2 && perdeu)).then_some((t.as_str(), k))
    }).collect();
    if chaves.is_empty() {
        return texto.to_owned();
    }
    let chars: Vec<char> = texto.chars().collect();
    let mut tokens: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphanumeric() {
            let ini = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '\'' | '’' | '-')) {
                i += 1;
            }
            let mut fim = i;
            while fim > ini && !chars[fim - 1].is_alphanumeric() {
                fim -= 1;
            }
            tokens.push((ini, fim));
        } else {
            i += 1;
        }
    }
    let trecho = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    let mut saida = String::new();
    let mut cursor = 0;
    let mut t = 0;
    while t < tokens.len() {
        let mut melhor: Option<(f64, usize, &str)> = None;
        for n in (1..=4.min(tokens.len() - t)).rev() {
            let fatia = &tokens[t..t + n];
            if fatia.windows(2).any(|w| !chars[w[0].1..w[1].0].iter().all(|c| *c == ' ' || *c == '\t')) {
                continue;
            }
            // Juntar palavras serve para nome partido ("kuber netes"); um artigo curto ao lado ("o rizoma", "de
            // configuração") não pode ser engolido pelo termo.
            if n > 1 && fatia.iter().any(|&(a, b)| chave(&trecho(a, b)).chars().count() < 3) {
                continue;
            }
            let frase = trecho(fatia[0].0, fatia[n - 1].1);
            let k = chave(&frase);
            if !ascii(&k) || k.chars().count() > 50 {
                continue;
            }
            for (termo, kt) in &chaves {
                let (lk, lt) = (k.chars().count(), kt.chars().count());
                if lk.min(lt) < 4 && k != *kt {
                    continue;
                }
                let maior = lk.max(lt);
                if (lk as f64 - lt as f64).abs() > (maior as f64 * 0.25).max(2.0) {
                    continue;
                }
                let d = distancia(&k, kt) as f64 / maior as f64;
                let fonetico = k.chars().all(|c| c.is_ascii_alphabetic()) && kt.chars().all(|c| c.is_ascii_alphabetic());
                let nota = if fonetico && soundex(&k) == soundex(kt) { d * 0.3 } else { d };
                if nota < 0.18 && melhor.is_none_or(|(m, mn, _)| nota < m || (nota == m && n < mn)) {
                    melhor = Some((nota, n, termo));
                }
            }
        }
        match melhor {
            Some((_, n, termo)) => {
                let primeiro = tokens[t];
                saida.push_str(&trecho(cursor, primeiro.0));
                saida.push_str(&preservar_caixa(&trecho(primeiro.0, primeiro.1), termo));
                cursor = tokens[t + n - 1].1;
                t += n;
            }
            None => t += 1,
        }
    }
    saida.push_str(&trecho(cursor, chars.len()));
    saida
}

/// O corretor do dicionário: apelidos exatos e depois a aproximação pelos termos.
pub fn corrigir(texto: &str, dicionario: &[Termo]) -> String {
    if dicionario.is_empty() {
        return texto.to_owned();
    }
    let termos: Vec<String> = dicionario.iter().map(|t| t.termo.clone()).collect();
    aproximar(&aplicar_apelidos(texto, dicionario), &termos)
}

fn chave_vocabulario(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Normaliza o dicionário: sem vazios, sem repetidos, até 50 letras, 8 apelidos e 100 termos.
pub fn normalizar(dicionario: &[Termo]) -> Vec<Termo> {
    let mut vistos = std::collections::HashSet::new();
    let limpar = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    dicionario
        .iter()
        .filter_map(|t| {
            let termo = limpar(&t.termo);
            if termo.is_empty() || termo.chars().count() > 50 || !vistos.insert(termo.to_lowercase()) {
                return None;
            }
            let apelidos: Vec<String> = t.apelidos.iter().map(|a| limpar(a)).filter(|a| !a.is_empty() && a.chars().count() <= 50 && vistos.insert(a.to_lowercase())).take(8).collect();
            Some(Termo { termo, apelidos })
        })
        .take(100)
        .collect()
}

/// O vocabulário de uma gravação: dicas primeiro (nome do projeto, frase de correção), depois o do projeto e o seu.
pub fn vocabulario(pessoal: &[Termo], projeto: &[Termo], dicas: &[&str]) -> Vec<Termo> {
    let conhecidos: std::collections::HashSet<String> = projeto.iter().chain(pessoal).flat_map(|t| std::iter::once(&t.termo).chain(&t.apelidos)).map(|s| chave_vocabulario(s)).collect();
    let dicas: Vec<Termo> = dicas
        .iter()
        .map(|d| d.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|d| !d.is_empty() && d.chars().count() <= 50 && !conhecidos.contains(&chave_vocabulario(d)))
        .map(|termo| Termo { termo, apelidos: Vec::new() })
        .collect();
    let mut vistos = std::collections::HashSet::new();
    dicas
        .iter()
        .chain(projeto)
        .chain(pessoal)
        .filter_map(|t| {
            if !vistos.insert(chave_vocabulario(&t.termo)) {
                return None;
            }
            let apelidos = t.apelidos.iter().filter(|a| vistos.insert(chave_vocabulario(a))).cloned().collect();
            Some(Termo { termo: t.termo.clone(), apelidos })
        })
        .take(100)
        .collect()
}

/// Pontuação falada (frase → sinal), por idioma; as mais longas primeiro.
fn pontuacao_falada(lingua: &str) -> &'static [(&'static str, &'static str)] {
    match lingua {
        "en" => &[("new paragraph", "\n\n"), ("question mark", "?"), ("exclamation mark", "!"), ("new line", "\n"), ("full stop", "."), ("semicolon", ";"), ("period", "."), ("comma", ","), ("colon", ":")],
        _ => &[
            ("ponto de interrogação", "?"),
            ("ponto de exclamação", "!"),
            ("ponto e vírgula", ";"),
            ("novo parágrafo", "\n\n"),
            ("ponto final", "."),
            ("nova linha", "\n"),
            ("dois pontos", ":"),
            ("vírgula", ","),
        ],
    }
}

/// A limpeza local do texto (a "Cleanup" do T3, sem IA): resolve a frase de correção ("mande amanhã, apaga isso,
/// mande hoje" → "Mande hoje."), troca a pontuação falada pelo sinal, põe maiúscula no começo das frases e o ponto
/// final de uma frase completa.
pub fn arrumar(texto: &str, frase_correcao: &str, idioma: &str) -> String {
    let lingua = idioma.split(['-', '_']).next().unwrap_or("").to_lowercase();
    let mut t = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    // 1. Correção falada: some a oração anterior à frase e a própria frase.
    let cue = frase_correcao.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if !cue.is_empty() {
        loop {
            let baixo = t.to_lowercase();
            let Some(pos) = encontrar_palavras(&baixo, &cue) else { break };
            // A oração corrigida é a que vem logo antes da frase, sem a vírgula que a separa dela.
            let antes = t[..pos].trim_end().trim_end_matches([',', ';']);
            let inicio = antes.rfind(['.', '!', '?', ';', ',', '\n']).map(|i| i + 1).unwrap_or(0);
            let mut fim = pos + cue.len();
            while fim < t.len() && matches!(t.as_bytes()[fim], b',' | b'.' | b' ' | b';') {
                fim += 1;
            }
            t = format!("{}{}{}", &t[..inicio], if inicio > 0 { " " } else { "" }, &t[fim..]);
        }
    }
    // 2. Pontuação falada.
    for (frase, sinal) in pontuacao_falada(&lingua) {
        loop {
            let baixo = t.to_lowercase();
            let Some(pos) = encontrar_palavras(&baixo, frase) else { break };
            let antes = t[..pos].trim_end().trim_end_matches(',').to_owned();
            let depois = t[pos + frase.len()..].trim_start_matches([',', ' ']).to_owned();
            let quebra = sinal.starts_with('\n');
            t = format!("{antes}{sinal}{}{depois}", if quebra || depois.is_empty() { "" } else { " " });
        }
    }
    // 3. Maiúscula no começo e depois de fim de frase.
    let mut saida = String::with_capacity(t.len());
    let mut maiuscula = true;
    for c in t.trim().chars() {
        if maiuscula && c.is_alphabetic() {
            saida.extend(c.to_uppercase());
            maiuscula = false;
            continue;
        }
        if matches!(c, '.' | '!' | '?' | '\n') {
            maiuscula = true;
        } else if !c.is_whitespace() {
            maiuscula = false;
        }
        saida.push(c);
    }
    // 4. Ponto final numa frase completa (quatro palavras ou mais) que termina em letra ou número.
    if saida.split_whitespace().count() >= 4 && saida.chars().last().is_some_and(|c| c.is_alphanumeric()) {
        saida.push('.');
    }
    saida
}

/// Posição (em bytes) de `alvo` como palavras inteiras em `texto` (os dois já em minúsculas).
fn encontrar_palavras(texto: &str, alvo: &str) -> Option<usize> {
    let mut inicio = 0;
    while let Some(i) = texto[inicio..].find(alvo) {
        let pos = inicio + i;
        let antes_ok = texto[..pos].chars().last().is_none_or(|c| !letra(c));
        let depois_ok = texto[pos + alvo.len()..].chars().next().is_none_or(|c| !letra(c));
        if antes_ok && depois_ok {
            return Some(pos);
        }
        inicio = pos + alvo.len().max(1);
        while !texto.is_char_boundary(inicio) {
            inicio += 1;
        }
    }
    None
}

/// O texto do vocabulário para o `initial_prompt`/`hotwords` do Whisper (os termos, separados por vírgula).
pub fn dica_para_o_modelo(vocabulario: &[Termo]) -> String {
    vocabulario.iter().map(|t| t.termo.as_str()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn termo(t: &str, apelidos: &[&str]) -> Termo {
        Termo { termo: t.into(), apelidos: apelidos.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn hesitacoes_soltas_saem_e_o_resto_fica() {
        assert_eq!(remover_preenchimento("Um, I think uh we should ship it.", "en-US", ""), "I think we should ship it.");
        assert_eq!(remover_preenchimento("Hã, vamos hum revisar o menu", "pt-BR", ""), "vamos revisar o menu");
        assert_eq!(remover_preenchimento("Humberto disse hmm que sim", "pt", ""), "Humberto disse que sim", "hesitação só como palavra inteira");
        assert_eq!(remover_preenchimento("primeira linha uh\n  uh segunda", "en", ""), "primeira linha\nsegunda");
        assert_eq!(remover_preenchimento("um dois três", "pt", ""), "um dois três", "o \"um\" é hesitação só em inglês");
        assert_eq!(remover_preenchimento("ähm also gut", "de", ""), "also gut");
        assert_eq!(remover_preenchimento("uh scratch that, use 24", "en", "uh scratch that"), "uh scratch that, use 24", "a frase de correção fica inteira");
    }

    #[test]
    fn apelidos_viram_o_termo_e_aproximacao_corrige_nomes() {
        let dic = vec![termo("Rizoma", &["risoma", "rizzoma"]), termo("Kubernetes", &[]), termo("OpenAI", &["open ai"]), termo("C#", &[])];
        assert_eq!(corrigir("abra o risoma e o open ai", &dic), "abra o Rizoma e o OpenAI");
        assert_eq!(corrigir("deploy no kubernetis amanhã", &dic), "deploy no Kubernetes amanhã");
        assert_eq!(corrigir("Kubernets", &dic), "Kubernetes", "maiúscula preservada");
        assert_eq!(corrigir("o c ficou", &dic), "o c ficou", "C# não toma letra solta");
        assert_eq!(corrigir("nada a ver", &dic), "nada a ver");
        assert_eq!(corrigir("abra o rizzomma agora", &dic), "abra o Rizoma agora", "o artigo antes do termo fica");
        assert_eq!(corrigir("o kuber netes caiu", &dic), "o Kubernetes caiu", "nome partido em duas palavras volta a ser um");
        assert_eq!(corrigir("RISOMA", &dic), "Rizoma", "apelido exato vira o termo como está escrito");
        assert_eq!(corrigir("texto", &[]), "texto");
    }

    #[test]
    fn limpeza_local_resolve_correcao_pontuacao_e_maiusculas() {
        assert_eq!(arrumar("mande amanhã, apaga isso, mande hoje", "apaga isso", "pt-BR"), "Mande hoje");
        assert_eq!(arrumar("revise o menu. troque o ícone azul apaga isso o ícone cinza", "apaga isso", "pt"), "Revise o menu. O ícone cinza.");
        assert_eq!(arrumar("abra o arquivo vírgula revise o texto ponto final depois rode os testes", "", "pt"), "Abra o arquivo, revise o texto. Depois rode os testes.");
        assert_eq!(arrumar("tudo certo ponto de interrogação", "", "pt"), "Tudo certo?");
        assert_eq!(arrumar("primeira parte nova linha segunda parte", "", "pt"), "Primeira parte\nSegunda parte.");
        assert_eq!(arrumar("send it today comma please", "", "en"), "Send it today, please.");
        assert_eq!(arrumar("ok", "", "pt"), "Ok", "frase curta não ganha ponto");
        assert_eq!(arrumar("a vírgulada não é pontuação", "", "pt"), "A vírgulada não é pontuação.", "só palavra inteira vira sinal");
    }

    #[test]
    fn soundex_e_distancia() {
        assert_eq!(soundex("Robert"), "R163");
        assert_eq!(soundex("Rupert"), "R163");
        assert_eq!(distancia("kitten", "sitting"), 3);
        assert_eq!(distancia("", "abc"), 3);
    }

    #[test]
    fn dicionario_normalizado_e_vocabulario_com_dicas_primeiro() {
        let sujo = vec![termo("  Rizoma  ", &["risoma", "", "Rizoma"]), termo("rizoma", &[]), termo("", &["x"]), termo(&"a".repeat(51), &[])];
        assert_eq!(normalizar(&sujo), vec![termo("Rizoma", &["risoma"])]);
        let pessoal = vec![termo("Sett", &["set"]), termo("Rizoma", &[])];
        let projeto = vec![termo("Rizoma", &["rizzoma"])];
        let v = vocabulario(&pessoal, &projeto, &["Projeto Faro", "rizoma", ""]);
        assert_eq!(v, vec![termo("Projeto Faro", &[]), termo("Rizoma", &["rizzoma"]), termo("Sett", &["set"])], "a grafia do projeto vence a pessoal");
        assert_eq!(dica_para_o_modelo(&v), "Projeto Faro, Rizoma, Sett");
    }
}

/// O vocabulário do corretor do texto (`speechCustomWords` do T3 #39884): os dicionários do projeto e o pessoal, sem
/// as dicas (nome do projeto, frase de correção), que só ajudam o reconhecimento e trocariam a caixa de palavras comuns.
pub fn vocabulario_para_corrigir(pessoal: &[Termo], projeto: &[Termo]) -> Vec<Termo> {
    vocabulario(pessoal, projeto, &[])
}
