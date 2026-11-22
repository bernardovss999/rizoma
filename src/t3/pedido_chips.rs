//! Menções no pedido do usuário (`UserMessageContextChips.tsx`, `SkillInlineText.tsx`): `@arquivo` e `/skill` viram chips.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/SkillInlineText.tsx).

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trecho {
    Texto(String),
    /// `@caminho`: guarda o caminho inteiro; o chip mostra só o nome do arquivo.
    Arquivo(String),
    /// `/nome` no começo do pedido.
    Skill(String),
}

impl Trecho {
    /// O que o chip mostra.
    pub fn rotulo(&self) -> String {
        match self {
            Trecho::Texto(t) => t.clone(),
            Trecho::Arquivo(p) => p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p).to_string(),
            Trecho::Skill(n) => format!("/{n}"),
        }
    }
}

fn caractere_de_caminho(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '/' | '\\' | '_' | '-' | '~' | ':')
}

/// Separa o pedido em texto e chips. `@` só vale no começo ou depois de espaço (e-mails ficam texto).
pub fn dividir(texto: &str) -> Vec<Trecho> {
    let c: Vec<char> = texto.chars().collect();
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    while i < c.len() {
        let inicio_de_palavra = i == 0 || c[i - 1].is_whitespace();
        if c[i] == '@' && inicio_de_palavra {
            let mut j = i + 1;
            while j < c.len() && caractere_de_caminho(c[j]) {
                j += 1;
            }
            // pontuação de frase não faz parte do caminho
            while j > i + 1 && matches!(c[j - 1], '.' | ':' | '-') {
                j -= 1;
            }
            if j > i + 1 {
                if !buf.is_empty() {
                    out.push(Trecho::Texto(std::mem::take(&mut buf)));
                }
                out.push(Trecho::Arquivo(c[i + 1..j].iter().collect()));
                i = j;
                continue;
            }
        }
        if c[i] == '/' && i == 0 {
            let mut j = 1;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '-' || c[j] == '_') {
                j += 1;
            }
            let acaba = j == c.len() || c[j].is_whitespace();
            if j > 1 && acaba && c[1].is_ascii_alphabetic() {
                out.push(Trecho::Skill(c[1..j].iter().collect()));
                i = j;
                continue;
            }
        }
        buf.push(c[i]);
        i += 1;
    }
    if !buf.is_empty() {
        out.push(Trecho::Texto(buf));
    }
    out
}

/// O pedido tem algum chip? (sem chip, a bolha usa o texto direto)
pub fn tem_chip(texto: &str) -> bool {
    dividir(texto).iter().any(|t| !matches!(t, Trecho::Texto(_)))
}
