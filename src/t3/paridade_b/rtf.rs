//! Prévia de RTF. Origem: apps/web/src/components/files/extendedDocumentPreview.ts `openRtf`, com as correções
//! T3 #40783 (texto oculto `\v`), #40468 (quebra suave do TextEdit, U+2028), #40437 (quebras de seção e de coluna
//! sem juntar texto nem criar linha em branco) e #40264 (exclusões rastreadas `\deleted` somem).
//! Saída: páginas de trechos com negrito/itálico/sublinhado; `\n` é quebra de linha.
//! Páginas de código: windows-1252 e UTF-8 decodificadas de verdade; as demais caem em Latin-1 (sem crate de
//! codificação no Rizoma).

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trecho {
    pub texto: String,
    pub negrito: bool,
    pub italico: bool,
    pub sublinhado: bool,
}

pub type Pagina = Vec<Trecho>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErroRtf {
    Grande,
    Invalido,
    Danificado,
    Fundo,
    Byte,
    Binario,
    MuitasPaginas,
    MuitoConteudo,
}

impl ErroRtf {
    pub fn mensagem(self) -> &'static str {
        match self {
            ErroRtf::Grande => "Este RTF passa de 8 MB e não abre na prévia.",
            ErroRtf::Invalido => "Este arquivo não é um RTF válido.",
            ErroRtf::Danificado => "Este RTF está danificado.",
            ErroRtf::Fundo => "Este RTF tem grupos aninhados demais.",
            ErroRtf::Byte => "Este RTF tem um byte escapado inválido.",
            ErroRtf::Binario => "Este RTF tem dados binários inválidos.",
            ErroRtf::MuitasPaginas => "Este RTF tem páginas demais para a prévia.",
            ErroRtf::MuitoConteudo => "Este RTF tem conteúdo demais para a prévia.",
        }
    }
}

const LIMITE: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Codificacao {
    W1252,
    Utf8,
    Latin1,
}

#[derive(Clone, Copy)]
struct Estado {
    pular: bool,
    excluido: bool,
    oculto: bool,
    negrito: bool,
    italico: bool,
    sublinhado: bool,
    uc: usize,
    fonte: i64,
    tabela_fontes: bool,
    cod: Codificacao,
}

impl Estado {
    fn escondido(&self) -> bool {
        self.pular || self.excluido || self.oculto
    }
}

fn caractere_rtf(palavra: &str) -> Option<&'static str> {
    Some(match palavra {
        "~" => "\u{a0}",
        "_" => "\u{2011}",
        "-" => "\u{ad}",
        "tab" => "\t",
        "endash" => "–",
        "emdash" => "—",
        "bullet" => "•",
        "lquote" => "‘",
        "rquote" => "’",
        "ldblquote" => "“",
        "rdblquote" => "”",
        "enspace" => "\u{2002}",
        "emspace" => "\u{2003}",
        "qmspace" => "\u{2005}",
        "zwbo" => "\u{200b}",
        "zwnj" => "\u{200c}",
        "zwj" => "\u{200d}",
        "ltrmark" => "\u{200e}",
        "rtlmark" => "\u{200f}",
        _ => return None,
    })
}

const W1252_80: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn decodificar(bytes: &[u8], cod: Codificacao) -> String {
    match cod {
        Codificacao::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Codificacao::W1252 => bytes.iter().map(|&b| if (0x80..0xa0).contains(&b) { W1252_80[(b - 0x80) as usize] } else { b as char }).collect(),
        Codificacao::Latin1 => bytes.iter().map(|&b| b as char).collect(),
    }
}

fn codificacao_da_pagina(n: i64) -> Codificacao {
    match n {
        0 | 1252 => Codificacao::W1252,
        65001 => Codificacao::Utf8,
        _ => Codificacao::Latin1,
    }
}

struct Saida {
    paginas: Vec<Pagina>,
    atual: Pagina,
    tamanho: usize,
    run: String,
    bytes: Vec<u8>,
}

impl Saida {
    fn tamanho_total(&self) -> usize {
        self.tamanho + self.run.len()
    }

    fn quebra(&mut self) {
        self.atual.push(Trecho { texto: "\n".into(), ..Default::default() });
        self.tamanho += 1;
    }

    fn termina_em_quebra(&self) -> bool {
        self.atual.last().is_some_and(|t| t.texto.ends_with('\n'))
    }

    fn flush(&mut self, e: &Estado, fontes: &std::collections::HashMap<i64, Codificacao>) -> Result<(), ErroRtf> {
        if !self.bytes.is_empty() {
            let cod = fontes.get(&e.fonte).copied().unwrap_or(e.cod);
            let s = decodificar(&self.bytes, cod);
            self.run.push_str(&s);
            self.bytes.clear();
        }
        if self.tamanho_total() > LIMITE {
            return Err(ErroRtf::MuitoConteudo);
        }
        if self.run.is_empty() {
            return Ok(());
        }
        self.tamanho += self.run.len();
        let texto = std::mem::take(&mut self.run);
        match self.atual.last_mut() {
            Some(t) if t.negrito == e.negrito && t.italico == e.italico && t.sublinhado == e.sublinhado && !t.texto.ends_with('\n') => t.texto.push_str(&texto),
            _ => self.atual.push(Trecho { texto, negrito: e.negrito, italico: e.italico, sublinhado: e.sublinhado }),
        }
        Ok(())
    }

    fn fecha_pagina(&mut self) -> Result<(), ErroRtf> {
        if self.paginas.len() >= 500 {
            return Err(ErroRtf::MuitasPaginas);
        }
        self.paginas.push(std::mem::take(&mut self.atual));
        Ok(())
    }
}

/// `openRtf`: lê o RTF em páginas de trechos formatados.
pub fn abrir_rtf(bytes: &[u8]) -> Result<Vec<Pagina>, ErroRtf> {
    if bytes.len() > LIMITE {
        return Err(ErroRtf::Grande);
    }
    if !bytes.starts_with(b"{\\rtf") {
        return Err(ErroRtf::Invalido);
    }
    let mut e = Estado { pular: false, excluido: false, oculto: false, negrito: false, italico: false, sublinhado: false, uc: 1, fonte: 0, tabela_fontes: false, cod: Codificacao::W1252 };
    let mut fontes: std::collections::HashMap<i64, Codificacao> = std::collections::HashMap::new();
    let mut fonte_padrao = 0i64;
    let mut pilha: Vec<Estado> = Vec::new();
    let mut s = Saida { paginas: Vec::new(), atual: Vec::new(), tamanho: 0, run: String::new(), bytes: Vec::new() };
    let mut sobra = 0usize; // `fallback`: bytes/caracteres que seguem um `\u` e não aparecem.
    let mut i = 0usize;
    // Emite texto já decodificado.
    macro_rules! emite {
        ($v:expr, $pular:expr) => {{
            if sobra > 0 {
                #[allow(unused_assignments)] // em alguns pontos de uso o contador é zerado logo depois
                {
                    sobra -= 1;
                }
            } else if !$pular {
                let bytes_pendentes = std::mem::take(&mut s.bytes);
                if !bytes_pendentes.is_empty() {
                    let cod = fontes.get(&e.fonte).copied().unwrap_or(e.cod);
                    s.run.push_str(&decodificar(&bytes_pendentes, cod));
                }
                s.run.push_str($v);
                if s.tamanho_total() > LIMITE {
                    return Err(ErroRtf::MuitoConteudo);
                }
            }
        }};
    }
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        match c {
            b'{' => {
                s.flush(&e, &fontes)?;
                sobra = 0;
                if pilha.len() > 100 {
                    return Err(ErroRtf::Fundo);
                }
                pilha.push(e);
            }
            b'}' => {
                s.flush(&e, &fontes)?;
                sobra = 0;
                e = pilha.pop().ok_or(ErroRtf::Danificado)?;
            }
            b'\\' => {
                let prox = bytes.get(i).copied();
                if prox == Some(b'\'') {
                    let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or(ErroRtf::Byte)?;
                    i += 3;
                    if sobra > 0 {
                        sobra -= 1;
                    } else if !e.escondido() {
                        s.bytes.push(hex);
                    }
                    continue;
                }
                s.flush(&e, &fontes)?;
                if let Some(p @ (b'\\' | b'{' | b'}')) = prox {
                    i += 1;
                    let t = (p as char).to_string();
                    emite!(&t, e.escondido());
                    continue;
                }
                if prox == Some(b'*') {
                    e.pular = true;
                    i += 1;
                    continue;
                }
                // Palavra de controle: letras, número opcional (com sinal) e um espaço opcional.
                let ini = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if i == ini {
                    let simbolo = prox.map(|p| (p as char).to_string()).unwrap_or_default();
                    if let Some(ch) = caractere_rtf(&simbolo) {
                        emite!(ch, e.escondido());
                    } else if matches!(prox, Some(b'\n' | b'\r')) && !e.escondido() {
                        // Barra antes da quebra de linha é `\par`: o TextEdit termina parágrafos assim.
                        s.quebra();
                    }
                    i += 1;
                    continue;
                }
                let palavra = std::str::from_utf8(&bytes[ini..i]).unwrap_or("").to_owned();
                let num_ini = i;
                if i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let arg: Option<i64> = if i > num_ini { std::str::from_utf8(&bytes[num_ini..i]).ok().and_then(|n| n.parse().ok()) } else { None };
                if i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                let a = arg.unwrap_or(1);
                if palavra == "bin" {
                    if a < 0 || a as usize > bytes.len() - i {
                        return Err(ErroRtf::Binario);
                    }
                    i += a as usize;
                }
                if sobra > 0 {
                    sobra -= 1;
                    continue;
                }
                match palavra.as_str() {
                    "fonttbl" => {
                        e.tabela_fontes = true;
                        e.pular = true;
                    }
                    "deff" => {
                        e.fonte = a;
                        fonte_padrao = a;
                    }
                    "f" => e.fonte = a,
                    "fcharset" if e.tabela_fontes => {
                        let cod = match a {
                            0 | 1 => Some(e.cod),
                            _ => Some(Codificacao::Latin1),
                        };
                        if let Some(cod) = cod {
                            fontes.insert(e.fonte, cod);
                        }
                    }
                    "colortbl" | "stylesheet" | "info" | "pict" | "object" | "fldinst" | "header" | "headerl" | "headerr" | "headerf" | "footer" | "footerl" | "footerr" | "footerf" | "filetbl" | "datastore" | "themedata" => e.pular = true,
                    "mac" => e.cod = Codificacao::Latin1,
                    "ansicpg" => e.cod = codificacao_da_pagina(a),
                    "b" => e.negrito = a != 0,
                    "i" => e.italico = a != 0,
                    "ul" => e.sublinhado = a != 0,
                    "ulnone" => e.sublinhado = false,
                    "deleted" => e.excluido = a != 0,
                    "v" => e.oculto = a != 0,
                    "plain" => {
                        e.excluido = false;
                        e.oculto = false;
                        e.negrito = false;
                        e.italico = false;
                        e.sublinhado = false;
                        e.fonte = fonte_padrao;
                    }
                    "uc" => e.uc = a.clamp(0, 10) as usize,
                    "u" => {
                        sobra = 0;
                        // O TextEdit grava a quebra suave como U+2028: vira quebra de linha.
                        if a != 0x2028 {
                            let cp = if a < 0 { a + 65536 } else { a };
                            let ch = char::from_u32(cp as u32).unwrap_or('\u{fffd}').to_string();
                            emite!(&ch, e.escondido());
                        } else if !e.escondido() {
                            s.quebra();
                        }
                        sobra = e.uc;
                    }
                    "page" if !e.escondido() => s.fecha_pagina()?,
                    "cell" => emite!("\t", e.pular),
                    "row" if !e.pular => s.quebra(),
                    "par" | "line" if !e.escondido() => s.quebra(),
                    // Quem escreve costuma fechar o parágrafo antes destas quebras; outra quebra criaria linha em branco.
                    "sect" | "column" if !e.escondido() => {
                        if !s.atual.is_empty() && !s.termina_em_quebra() {
                            s.quebra();
                        }
                    }
                    outra => {
                        if let Some(ch) = caractere_rtf(outra) {
                            emite!(ch, e.escondido());
                        }
                    }
                }
            }
            b'\r' | b'\n' => {}
            _ => {
                if sobra > 0 {
                    sobra -= 1;
                } else if !e.escondido() {
                    s.bytes.push(c);
                }
            }
        }
    }
    if !pilha.is_empty() {
        return Err(ErroRtf::Danificado);
    }
    s.flush(&e, &fontes)?;
    if !s.atual.is_empty() || s.paginas.is_empty() {
        s.fecha_pagina()?;
    }
    Ok(s.paginas)
}

/// Texto simples de uma página (para testes e para copiar).
pub fn texto_da_pagina(p: &Pagina) -> String {
    p.iter().map(|t| t.texto.as_str()).collect()
}
