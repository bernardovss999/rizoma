//! Prévia de texto OpenDocument (.odt). Origem: apps/web/src/components/files/extendedDocumentPreview.ts
//! (`openDocument` e `odfHtml`), com a correção T3 #40509: as fontes de índice que o LibreOffice grava antes do índice
//! pronto (`text:*-index-source`, com o modelo do título e os separadores das entradas) não aparecem; o título do índice
//! sai uma vez só. Pula também anotações, notas de apresentação, alterações rastreadas, scripts e objetos.
use super::rtf::{Pagina, Trecho};

const PULAR: &[&str] = &[
    "office:annotation",
    "presentation:notes",
    "svg:title",
    "svg:desc",
    "text:tracked-changes",
    "office:scripts",
    "draw:object",
    "draw:object-ole",
    "text:table-of-content-source",
    "text:illustration-index-source",
    "text:table-index-source",
    "text:object-index-source",
    "text:user-index-source",
    "text:alphabetical-index-source",
    "text:bibliography-source",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErroOdt {
    NaoAbre,
    SemConteudo,
    Paginas,
}

impl ErroOdt {
    pub fn mensagem(self) -> &'static str {
        match self {
            ErroOdt::NaoAbre => "Não consegui abrir este documento (ZIP danificado ou grande demais).",
            ErroOdt::SemConteudo => "Este documento não tem conteúdo (content.xml).",
            ErroOdt::Paginas => "Este documento não tem páginas para mostrar.",
        }
    }
}

fn desescapar(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::new();
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        out.push_str(&resto[..i]);
        let depois = &resto[i..];
        let Some(fim) = depois.find(';').filter(|&f| f <= 10) else {
            out.push('&');
            resto = &depois[1..];
            continue;
        };
        let ent = &depois[1..fim];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                resto = &depois[fim + 1..];
            }
            None => {
                out.push('&');
                resto = &depois[1..];
            }
        }
    }
    out.push_str(resto);
    out
}

fn atributo(tag: &str, nome: &str) -> Option<String> {
    let i = tag.find(&format!("{nome}=\""))? + nome.len() + 2;
    let f = tag[i..].find('"')? + i;
    Some(desescapar(&tag[i..f]))
}

fn repetir(valor: Option<String>, max: usize) -> usize {
    valor.and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, max)
}

struct Escrita {
    paginas: Vec<Pagina>,
    atual: Pagina,
    negrito: usize,
}

impl Escrita {
    fn texto(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        let negrito = self.negrito > 0;
        match self.atual.last_mut() {
            Some(u) if u.negrito == negrito && !u.texto.ends_with('\n') => u.texto.push_str(t),
            _ => self.atual.push(Trecho { texto: t.to_owned(), negrito, ..Default::default() }),
        }
    }

    fn quebra(&mut self) {
        self.atual.push(Trecho { texto: "\n".into(), ..Default::default() });
    }
}

/// Lê o `content.xml` de um .odt em páginas (uma por `office:text`).
pub fn paginas_do_conteudo(xml: &str) -> Result<Vec<Pagina>, ErroOdt> {
    let mut e = Escrita { paginas: Vec::new(), atual: Vec::new(), negrito: 0 };
    let mut pilha: Vec<String> = Vec::new();
    let mut pulando: Option<usize> = None; // profundidade onde começou o trecho pulado
    let mut dentro_do_texto = 0usize;
    let mut i = 0;
    while i < xml.len() {
        let Some(rel) = xml[i..].find('<') else {
            if pulando.is_none() && dentro_do_texto > 0 {
                e.texto(&desescapar(&xml[i..]));
            }
            break;
        };
        if rel > 0 && pulando.is_none() && dentro_do_texto > 0 {
            e.texto(&desescapar(&xml[i..i + rel]));
        }
        let ini = i + rel;
        let Some(fim_rel) = xml[ini..].find('>') else { break };
        let tag = &xml[ini + 1..ini + fim_rel];
        i = ini + fim_rel + 1;
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if let Some(nome) = tag.strip_prefix('/') {
            let nome = nome.trim();
            pilha.pop();
            if pulando.is_some_and(|d| pilha.len() == d) {
                pulando = None;
                continue;
            }
            if pulando.is_some() {
                continue;
            }
            match nome {
                "office:text" => {
                    dentro_do_texto = dentro_do_texto.saturating_sub(1);
                    let p = std::mem::take(&mut e.atual);
                    e.paginas.push(p);
                }
                "text:p" => e.quebra(),
                "text:h" => {
                    e.negrito = e.negrito.saturating_sub(1);
                    e.quebra();
                }
                "table:table-cell" => e.texto("\t"),
                "table:table-row" => e.quebra(),
                _ => {}
            }
            continue;
        }
        let vazio = tag.ends_with('/');
        let corpo = tag.trim_end_matches('/');
        let nome = corpo.split_whitespace().next().unwrap_or("").to_owned();
        if pulando.is_none() {
            if PULAR.contains(&nome.as_str()) {
                if !vazio {
                    pulando = Some(pilha.len());
                    pilha.push(nome);
                }
                continue;
            }
            match nome.as_str() {
                "office:text" if !vazio => dentro_do_texto += 1,
                "text:h" if !vazio => e.negrito += 1,
                "text:list-item" => e.texto("• "),
                "text:s" => e.texto(&" ".repeat(repetir(atributo(corpo, "text:c"), 100))),
                "text:tab" => e.texto("\t"),
                "text:line-break" => e.quebra(),
                _ => {}
            }
        }
        if !vazio {
            pilha.push(nome);
        }
    }
    if e.paginas.is_empty() {
        return Err(ErroOdt::Paginas);
    }
    if e.paginas.len() > 500 {
        return Err(ErroOdt::Paginas);
    }
    Ok(e.paginas)
}

/// Abre um .odt (ZIP) e lê as páginas do `content.xml`.
pub fn abrir_odt(bytes: &[u8]) -> Result<Vec<Pagina>, ErroOdt> {
    if !bytes.starts_with(b"PK") {
        return Err(ErroOdt::NaoAbre);
    }
    let conteudo = super::zip_leitura::ler_entrada(bytes, "content.xml").ok_or(ErroOdt::SemConteudo)?;
    paginas_do_conteudo(&String::from_utf8_lossy(&conteudo))
}
