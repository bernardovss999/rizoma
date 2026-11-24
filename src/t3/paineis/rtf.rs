//! Prévia de RTF (`openRtf` de `extendedDocumentPreview.ts`): texto com negrito, itálico e sublinhado,
//! quebras de parágrafo e páginas; tabelas de fonte, cores, estilos, imagens e texto oculto/apagado ficam fora.
//! T3 #41277: `\ansicpg0` lê como windows-1252 e `\ansicpg866` como IBM866.
//!
//! Sem crate de codificação: windows-1252, IBM866 e UTF-8 têm tabela aqui; outra página de código cai em
//! windows-1252 (o ASCII sai igual).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trecho {
    pub texto: String,
    pub negrito: bool,
    pub italico: bool,
    pub sublinhado: bool,
}

/// Uma página: trechos em ordem; `\n` dentro do texto é quebra de linha.
pub type Pagina = Vec<Trecho>;

const LIMITE: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codificacao {
    Windows1252,
    Ibm866,
    Utf8,
    /// `\mac` ou `nsicpg10000` (T3 #39846; tabela de `contratos::rtf_texto`).
    MacRoman,
}

/// `\ansicpgN` → codificação (a tabela do T3, com 0 e 866 de T3 #41277).
pub fn codificacao_da_pagina(n: i64) -> Codificacao {
    match n {
        866 => Codificacao::Ibm866,
        10000 => Codificacao::MacRoman,
        65001 => Codificacao::Utf8,
        _ => Codificacao::Windows1252,
    }
}

const W1252_80: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™',
    'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];
const IBM866_B0: &str = "░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀";
const IBM866_F0: &str = "ЁёЄєЇїЎў°∙·√№¤■\u{a0}";

fn decodificar(bytes: &[u8], cod: Codificacao) -> String {
    match cod {
        Codificacao::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Codificacao::MacRoman => bytes.iter().map(|&b| if b < 0x80 { b as char } else { crate::contratos::rtf_texto::MAC_ROMAN[(b - 0x80) as usize] }).collect(),
        Codificacao::Windows1252 => bytes.iter().map(|&b| if (0x80..0xa0).contains(&b) { W1252_80[(b - 0x80) as usize] } else { b as char }).collect(),
        Codificacao::Ibm866 => bytes
            .iter()
            .map(|&b| match b {
                0..=0x7f => b as char,
                0x80..=0xaf => char::from_u32(0x410 + (b - 0x80) as u32).unwrap_or('?'),
                0xb0..=0xdf => IBM866_B0.chars().nth((b - 0xb0) as usize).unwrap_or('?'),
                0xe0..=0xef => char::from_u32(0x440 + (b - 0xe0) as u32).unwrap_or('?'),
                _ => IBM866_F0.chars().nth((b - 0xf0) as usize).unwrap_or('?'),
            })
            .collect(),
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

const PULAR: &[&str] = &[
    "colortbl", "stylesheet", "info", "pict", "object", "fldinst", "header", "headerl", "headerr", "headerf", "footer", "footerl", "footerr", "footerf", "filetbl",
    "datastore", "themedata",
];

#[derive(Clone, Copy)]
struct Estado {
    pular: bool,
    apagado: bool,
    oculto: bool,
    negrito: bool,
    italico: bool,
    sublinhado: bool,
    uc: i64,
    fonte: i64,
    tabela_fontes: bool,
    cod: Codificacao,
}

struct Saida {
    paginas: Vec<Pagina>,
    atual: Pagina,
    bytes: Vec<u8>,
    total: usize,
}

impl Saida {
    fn texto(&mut self, e: &Estado, t: &str) -> Result<(), &'static str> {
        if t.is_empty() {
            return Ok(());
        }
        self.total += t.len();
        if self.total > LIMITE {
            return Err("rtf-too-much-content");
        }
        match self.atual.last_mut() {
            Some(u) if (u.negrito, u.italico, u.sublinhado) == (e.negrito, e.italico, e.sublinhado) => u.texto.push_str(t),
            _ => self.atual.push(Trecho { texto: t.to_string(), negrito: e.negrito, italico: e.italico, sublinhado: e.sublinhado }),
        }
        Ok(())
    }

    fn descarregar(&mut self, e: &Estado, fontes: &[(i64, Codificacao)]) -> Result<(), &'static str> {
        if self.bytes.is_empty() {
            return Ok(());
        }
        let cod = fontes.iter().rev().find(|(f, _)| *f == e.fonte).map(|(_, c)| *c).unwrap_or(e.cod);
        let t = decodificar(&std::mem::take(&mut self.bytes), cod);
        self.texto(e, &t)
    }

    fn quebra(&mut self) {
        self.atual.push(Trecho { texto: "\n".into(), ..Default::default() });
    }
}

/// `openRtf`: páginas de trechos, ou o código de erro do T3 (`rtf-invalid`, `rtf-damaged`…).
pub fn abrir_rtf(bytes: &[u8]) -> Result<Vec<Pagina>, &'static str> {
    if bytes.len() > LIMITE {
        return Err("rtf-too-large");
    }
    if !bytes.starts_with(b"{\\rtf") {
        return Err("rtf-invalid");
    }
    let mut e = Estado { pular: false, apagado: false, oculto: false, negrito: false, italico: false, sublinhado: false, uc: 1, fonte: 0, tabela_fontes: false, cod: Codificacao::Windows1252 };
    let mut fontes: Vec<(i64, Codificacao)> = Vec::new();
    let mut fonte_padrao = 0;
    let mut pilha: Vec<Estado> = Vec::new();
    let mut s = Saida { paginas: Vec::new(), atual: Vec::new(), bytes: Vec::new(), total: 0 };
    let mut reserva: i64 = 0;
    let escondido = |e: &Estado| e.pular || e.apagado || e.oculto;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        match c {
            b'{' => {
                s.descarregar(&e, &fontes)?;
                reserva = 0;
                if pilha.len() > 100 {
                    return Err("rtf-too-deep");
                }
                pilha.push(e);
            }
            b'}' => {
                s.descarregar(&e, &fontes)?;
                reserva = 0;
                e = pilha.pop().ok_or("rtf-damaged")?;
            }
            b'\\' => {
                let prox = bytes.get(i).copied().unwrap_or(0);
                if prox == b'\'' {
                    let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or("rtf-byte-escape")?;
                    i += 3;
                    if reserva > 0 {
                        reserva -= 1;
                    } else if !escondido(&e) {
                        s.bytes.push(hex);
                    }
                    continue;
                }
                s.descarregar(&e, &fontes)?;
                if matches!(prox, b'\\' | b'{' | b'}') {
                    i += 1;
                    if reserva > 0 {
                        reserva -= 1;
                    } else if !escondido(&e) {
                        s.texto(&e, &(prox as char).to_string())?;
                    }
                    continue;
                }
                if prox == b'*' {
                    e.pular = true;
                    i += 1;
                    continue;
                }
                let inicio = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if i == inicio {
                    // Símbolo de controle (`\~`, `\-`) ou barra antes da quebra de linha (= `\par`).
                    if let Some(ch) = caractere_rtf(&(prox as char).to_string()) {
                        if !escondido(&e) {
                            s.texto(&e, ch)?;
                        }
                    } else if matches!(prox, b'\n' | b'\r') && !escondido(&e) {
                        s.quebra();
                    }
                    i += 1;
                    continue;
                }
                let palavra = std::str::from_utf8(&bytes[inicio..i]).unwrap_or("");
                let num_inicio = i;
                if bytes.get(i) == Some(&b'-') {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let arg: Option<i64> = std::str::from_utf8(&bytes[num_inicio..i]).ok().and_then(|n| n.parse().ok());
                if bytes.get(i) == Some(&b' ') {
                    i += 1;
                }
                let n = arg.unwrap_or(1);
                if palavra == "bin" {
                    if n < 0 || n as usize > bytes.len() - i {
                        return Err("rtf-binary-data");
                    }
                    i += n as usize;
                }
                if reserva > 0 {
                    reserva -= 1;
                    continue;
                }
                match palavra {
                    "fonttbl" => {
                        e.tabela_fontes = true;
                        e.pular = true;
                    }
                    "deff" => {
                        fonte_padrao = n;
                        e.fonte = n;
                    }
                    "f" => e.fonte = n,
                    "fcharset" if e.tabela_fontes => {
                        let cod = match n {
                            0 | 1 => Some(e.cod),
                            255 => Some(Codificacao::Ibm866),
                            _ => None,
                        };
                        if let Some(cod) = cod {
                            fontes.push((e.fonte, cod));
                        }
                    }
                    p if PULAR.contains(&p) => e.pular = true,
                    "ansicpg" => e.cod = codificacao_da_pagina(n),
                    "mac" => e.cod = Codificacao::MacRoman,
                    "b" => e.negrito = n != 0,
                    "i" => e.italico = n != 0,
                    "ul" => e.sublinhado = n != 0,
                    "ulnone" => e.sublinhado = false,
                    "deleted" => e.apagado = n != 0,
                    "v" => e.oculto = n != 0,
                    "plain" => {
                        e.apagado = false;
                        e.oculto = false;
                        e.negrito = false;
                        e.italico = false;
                        e.sublinhado = false;
                        e.fonte = fonte_padrao;
                    }
                    "uc" => e.uc = n.clamp(0, 10),
                    "u" => {
                        let codigo = if n < 0 { n + 65536 } else { n };
                        if !escondido(&e) {
                            if codigo == 0x2028 {
                                s.quebra();
                            } else if let Some(ch) = char::from_u32(codigo as u32) {
                                s.texto(&e, &ch.to_string())?;
                            }
                        }
                        reserva = e.uc;
                    }
                    "page" if !escondido(&e) => {
                        if s.paginas.len() >= 500 {
                            return Err("rtf-too-many-pages");
                        }
                        s.paginas.push(std::mem::take(&mut s.atual));
                    }
                    "cell" if !e.pular => s.texto(&e, "\t")?,
                    "row" if !e.pular => s.quebra(),
                    "par" | "line" if !escondido(&e) => s.quebra(),
                    "sect" | "column" if !escondido(&e) => {
                        if s.atual.last().is_some_and(|t| !t.texto.ends_with('\n')) {
                            s.quebra();
                        }
                    }
                    p => {
                        if let Some(ch) = caractere_rtf(p)
                            && !escondido(&e)
                        {
                            s.texto(&e, ch)?;
                        }
                    }
                }
            }
            b'\r' | b'\n' => {}
            b => {
                if reserva > 0 {
                    reserva -= 1;
                } else if !escondido(&e) {
                    s.bytes.push(b);
                }
            }
        }
    }
    if !pilha.is_empty() {
        return Err("rtf-damaged");
    }
    s.descarregar(&e, &fontes)?;
    if !s.atual.is_empty() || s.paginas.is_empty() {
        s.paginas.push(std::mem::take(&mut s.atual));
    }
    Ok(s.paginas)
}

/// Texto puro de uma página (para buscar e testar).
pub fn texto_da_pagina(p: &Pagina) -> String {
    p.iter().map(|t| t.texto.as_str()).collect()
}

/// Mensagens de `previewFailureMessages.ts`.
pub fn mensagem_de_erro(codigo: &str) -> &'static str {
    match codigo {
        "rtf-invalid" => "Este não é um documento RTF válido.",
        "rtf-damaged" => "Este documento RTF está danificado.",
        "rtf-too-large" => "O documento RTF é grande demais para a prévia.",
        "rtf-too-much-content" => "O documento RTF tem conteúdo demais para a prévia.",
        "rtf-too-many-pages" => "O documento RTF tem páginas demais para a prévia.",
        "rtf-too-deep" => "O documento RTF tem grupos aninhados demais.",
        "rtf-byte-escape" => "O documento RTF tem um byte escapado inválido.",
        "rtf-binary-data" => "O documento RTF tem dados binários danificados.",
        _ => "Não consegui abrir este documento RTF.",
    }
}
