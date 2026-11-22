//! Notas de rodapé `[^id]` do markdown (remark-gfm): referências viram números e as notas vão ao fim.

/// Troca `[^id]` por `[n]` (n na ordem de uso), tira as definições `[^id]: texto` e as anexa como lista "Notas".
pub fn aplicar(text: &str) -> String {
    if !text.contains("[^") {
        return text.to_owned();
    }
    let mut defs: Vec<(String, String)> = Vec::new();
    let mut corpo: Vec<&str> = Vec::new();
    let mut em_cerca = false;
    for line in text.split('\n') {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            em_cerca = !em_cerca;
        }
        if !em_cerca {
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
    for line in corpo {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            em_cerca = !em_cerca;
        }
        if em_cerca || !line.contains("[^") {
            saida.push(line.to_owned());
            continue;
        }
        let mut novo = String::new();
        let mut resto = line;
        while let Some(i) = resto.find("[^") {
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
