//! Matriz e somatório além da linha Unicode de `t3::formulas`.
//! O desenho (grade e limites empilhados) fica na tela; aqui só a leitura do TeX.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matriz {
    pub abre: &'static str,
    pub fecha: &'static str,
    pub linhas: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Somatorio {
    pub antes: String,
    pub inferior: String,
    pub superior: String,
    pub depois: String,
}

pub fn matriz(tex: &str) -> Option<Matriz> {
    let inicio = tex.find("\\begin{")?;
    let depois = &tex[inicio + 7..];
    let fim_nome = depois.find('}')?;
    let nome = &depois[..fim_nome];
    let (abre, fecha) = match nome {
        "matrix" => ("", ""),
        "pmatrix" => ("(", ")"),
        "bmatrix" => ("[", "]"),
        "Bmatrix" => ("{", "}"),
        "vmatrix" => ("|", "|"),
        "Vmatrix" => ("‖", "‖"),
        _ => return None,
    };
    let corpo_em = inicio + 7 + fim_nome + 1;
    let fecha_tag = format!("\\end{{{nome}}}");
    let fim = tex[corpo_em..].find(&fecha_tag)?;
    let corpo = tex[corpo_em..corpo_em + fim].trim();
    let linhas = corpo
        .split("\\\\")
        .map(|linha| linha.split('&').map(|c| crate::t3::formulas::to_unicode(c.trim())).collect::<Vec<_>>())
        .filter(|linha| !(linha.len() == 1 && linha[0].is_empty()))
        .collect::<Vec<_>>();
    (!linhas.is_empty()).then_some(Matriz { abre, fecha, linhas })
}

/// O primeiro `\sum`, com limites em qualquer ordem (`_{}` antes ou depois de `^{}`).
pub fn somatorio(tex: &str) -> Option<Somatorio> {
    let inicio = tex.find("\\sum")?;
    let antes = crate::t3::formulas::to_unicode(tex[..inicio].trim_end());
    let mut resto = &tex[inicio + 4..];
    let mut inferior = String::new();
    let mut superior = String::new();
    for _ in 0..2 {
        resto = resto.trim_start();
        if let Some(r) = resto.strip_prefix('_') {
            let (a, r) = argumento(r);
            inferior = crate::t3::formulas::to_unicode(&a);
            resto = r;
        } else if let Some(r) = resto.strip_prefix('^') {
            let (a, r) = argumento(r);
            superior = crate::t3::formulas::to_unicode(&a);
            resto = r;
        }
    }
    let depois = crate::t3::formulas::to_unicode(resto.trim_start());
    Some(Somatorio { antes, inferior, superior, depois })
}

fn argumento(s: &str) -> (String, &str) {
    let s = s.trim_start();
    if let Some(resto) = s.strip_prefix('{') {
        let mut profundidade = 1;
        for (i, c) in resto.char_indices() {
            match c {
                '{' => profundidade += 1,
                '}' => {
                    profundidade -= 1;
                    if profundidade == 0 {
                        return (resto[..i].to_owned(), &resto[i + 1..]);
                    }
                }
                _ => {}
            }
        }
        return (resto.to_owned(), "");
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => (c.to_string(), chars.as_str()),
        None => (String::new(), ""),
    }
}
