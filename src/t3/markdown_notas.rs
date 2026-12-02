//! Notas de rodapé `[^id]` do markdown (remark-gfm): referências viram números e as notas vão ao fim.

fn recuo_de_codigo(line: &str) -> bool {
    line.starts_with("    ") || line.starts_with('\t') || (1..=3).any(|n| line.starts_with(&format!("{}\t", " ".repeat(n))))
}

fn inicio_de_item(line: &str) -> bool {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return false;
    }
    let digitos = t.chars().take_while(char::is_ascii_digit).count();
    let resto = if digitos > 0 && digitos <= 9 { t[digitos..].strip_prefix(['.', ')']) } else { t.strip_prefix(['-', '*', '+']) };
    resto.is_some_and(|r| r.is_empty() || r.starts_with([' ', '\t']))
}

/// Quais linhas são código recuado: recuo de código depois de linha em branco (ou de outro código), fora de lista.
/// Recuo que continua parágrafo ou item de lista é texto.
fn linhas_de_codigo(lines: &[&str]) -> Vec<bool> {
    let mut saida = Vec::with_capacity(lines.len());
    let (mut anterior_vazia, mut em_lista, mut anterior_codigo) = (true, false, false);
    for line in lines {
        let vazia = line.trim().is_empty();
        let codigo = !vazia && recuo_de_codigo(line) && !em_lista && (anterior_vazia || anterior_codigo);
        if !vazia && !codigo && !recuo_de_codigo(line) {
            em_lista = inicio_de_item(line) || (em_lista && !anterior_vazia);
        }
        saida.push(codigo);
        anterior_codigo = codigo || (vazia && anterior_codigo);
        anterior_vazia = vazia;
    }
    saida
}

/// Faixas (bytes) dos trechos entre crases da linha; uma sequência fecha com outra do mesmo tamanho.
fn faixas_de_crase(line: &str) -> Vec<(usize, usize)> {
    let b = line.as_bytes();
    let mut faixas = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let ini = i;
        while i < b.len() && b[i] == b'`' {
            i += 1;
        }
        let n = i - ini;
        let mut j = i;
        let mut fecho = None;
        while j < b.len() {
            if b[j] == b'`' {
                let k = j;
                while j < b.len() && b[j] == b'`' {
                    j += 1;
                }
                if j - k == n {
                    fecho = Some(j);
                    break;
                }
            } else {
                j += 1;
            }
        }
        if let Some(f) = fecho {
            faixas.push((ini, f));
            i = f;
        }
    }
    faixas
}

/// Troca `[^id]` por `[n]` (n na ordem de uso), tira as definições `[^id]: texto` e as anexa como lista "Notas".
pub fn aplicar(text: &str) -> String {
    if !text.contains("[^") {
        return text.to_owned();
    }
    let mut defs: Vec<(String, String)> = Vec::new();
    let mut corpo: Vec<&str> = Vec::new();
    let mut em_cerca = false;
    let originais: Vec<&str> = text.split('\n').collect();
    let codigo = linhas_de_codigo(&originais);
    for (n, line) in originais.iter().copied().enumerate() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            em_cerca = !em_cerca;
        }
        if !em_cerca && !codigo[n] {
            if let Some(rest) = line.strip_prefix("[^") {
                if let Some((id, texto)) = rest.split_once("]:") {
                    if !id.is_empty() && !id.contains(char::is_whitespace) {
                        defs.push((id.to_owned(), texto.trim().to_owned()));
                        continue;
                    }
                }
            }
        }
        corpo.push(line);
    }
    if defs.is_empty() {
        return text.to_owned();
    }
    let mut usados: Vec<String> = Vec::new();
    let mut saida = Vec::with_capacity(corpo.len());
    let mut em_cerca = false;
    let codigo = linhas_de_codigo(&corpo);
    for (n, line) in corpo.into_iter().enumerate() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            em_cerca = !em_cerca;
        }
        if em_cerca || codigo[n] || !line.contains("[^") {
            saida.push(line.to_owned());
            continue;
        }
        let mut novo = String::new();
        let mut resto = line;
        let crases = faixas_de_crase(line);
        while let Some(i) = resto.find("[^") {
            let abs = line.len() - resto.len() + i;
            if crases.iter().any(|(a, f)| abs >= *a && abs < *f) {
                // Entre crases a referência é literal.
                novo.push_str(&resto[..i + 2]);
                resto = &resto[i + 2..];
                continue;
            }
            novo.push_str(&resto[..i]);
            let apos = &resto[i + 2..];
            match apos.find(']') {
                Some(f) if defs.iter().any(|(id, _)| id == &apos[..f]) => {
                    let id = &apos[..f];
                    let n = match usados.iter().position(|u| u == id) {
                        Some(p) => p + 1,
                        None => {
                            usados.push(id.to_owned());
                            usados.len()
                        }
                    };
                    novo.push_str(&format!("[{n}]"));
                    resto = &apos[f + 1..];
                }
                _ => {
                    novo.push_str("[^");
                    resto = apos;
                }
            }
        }
        novo.push_str(resto);
        saida.push(novo);
    }
    let mut fim = String::from(saida.join("\n").trim_end());
    if !usados.is_empty() {
        fim.push_str("\n\n---\n\n");
        for (n, id) in usados.iter().enumerate() {
            if let Some((_, texto)) = defs.iter().find(|(d, _)| d == id) {
                fim.push_str(&format!("{}. {}\n", n + 1, texto));
            }
        }
    }
    fim
}

#[cfg(test)]
mod testes {
    use super::aplicar;

    #[test]
    fn numera_na_ordem_de_uso() {
        let r = aplicar("a[^b] e c[^a] e d[^b]\n\n[^a]: Nota A\n[^b]: Nota B");
        assert!(r.starts_with("a[1] e c[2] e d[1]"));
        assert!(r.contains("1. Nota B\n2. Nota A"));
        assert!(!r.contains("[^"));
    }

    #[test]
    fn sem_definicao_fica_literal() {
        assert_eq!(aplicar("texto[^x]"), "texto[^x]");
    }

    #[test]
    fn ignora_cerca_de_codigo() {
        let t = "```\n[^a]: x\n```\n\n[^a]: Nota";
        assert!(aplicar(t).contains("[^a]: x"));
    }
}

#[cfg(test)]
#[path = "../../tests/regression/notas-de-rodape-em-codigo-recuado-ou-em-crase.rs"]
mod codigo_recuado;
