//! Prévia de RTF como texto: parágrafos, quebras, caracteres especiais, Unicode e as páginas de código do Windows
//! (1252, padrão) e do Mac (Mac Roman, `\mac` ou `\ansicpg10000`, T3 #39846). Grupos de destino (tabelas de fonte e de
//! cor, estilos, informações, imagens, cabeçalhos) não aparecem.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/components/files/
//! extendedDocumentPreview.ts` (`openRtf`).

const LIMITE: usize = 8 * 1024 * 1024;

/// 0x80 a 0xFF no Mac Roman.
pub(crate) const MAC_ROMAN: [char; 128] = [
    'Ä', 'Å', 'Ç', 'É', 'Ñ', 'Ö', 'Ü', 'á', 'à', 'â', 'ä', 'ã', 'å', 'ç', 'é', 'è', //
    'ê', 'ë', 'í', 'ì', 'î', 'ï', 'ñ', 'ó', 'ò', 'ô', 'ö', 'õ', 'ú', 'ù', 'û', 'ü', //
    '†', '°', '¢', '£', '§', '•', '¶', 'ß', '®', '©', '™', '´', '¨', '≠', 'Æ', 'Ø', //
    '∞', '±', '≤', '≥', '¥', 'µ', '∂', '∑', '∏', 'π', '∫', 'ª', 'º', 'Ω', 'æ', 'ø', //
    '¿', '¡', '¬', '√', 'ƒ', '≈', '∆', '«', '»', '…', '\u{a0}', 'À', 'Ã', 'Õ', 'Œ', 'œ', //
    '–', '—', '“', '”', '‘', '’', '÷', '◊', 'ÿ', 'Ÿ', '⁄', '€', '‹', '›', 'ﬁ', 'ﬂ', //
    '‡', '·', '‚', '„', '‰', 'Â', 'Ê', 'Á', 'Ë', 'È', 'Í', 'Î', 'Ï', 'Ì', 'Ó', 'Ô', //
    '\u{f8ff}', 'Ò', 'Ú', 'Û', 'Ù', 'ı', 'ˆ', '˜', '¯', '˘', '˙', '˚', '¸', '˝', '˛', 'ˇ',
];

/// 0x80 a 0x9F no Windows-1252 (o resto é Latin-1).
const CP1252_80: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', //
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pagina {
    Windows1252,
    MacRoman,
    Utf8,
}

fn decodificar(pagina: Pagina, bytes: &[u8]) -> String {
    match pagina {
        Pagina::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Pagina::MacRoman => bytes.iter().map(|&b| if b < 0x80 { b as char } else { MAC_ROMAN[(b - 0x80) as usize] }).collect(),
        Pagina::Windows1252 => bytes.iter().map(|&b| if (0x80..0xa0).contains(&b) { CP1252_80[(b - 0x80) as usize] } else { b as char }).collect(),
    }
}

#[derive(Clone, Copy)]
struct Estado {
    pular: bool,
    uc: usize,
}

const DESTINOS: [&str; 17] = [
    "fonttbl", "colortbl", "stylesheet", "info", "pict", "object", "fldinst", "header", "headerl", "headerr", "headerf", "footer", "footerl",
    "footerr", "footerf", "filetbl", "themedata",
];

/// O texto de um RTF. `Err` quando não é RTF ou passa dos limites do T3.
pub fn rtf_para_texto(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > LIMITE {
        return Err("RTF grande demais para a prévia.".into());
    }
    if !bytes.starts_with(b"{\\rtf") {
        return Err("Não é um arquivo RTF.".into());
    }
    let mut pagina = Pagina::Windows1252;
    let mut estado = Estado { pular: false, uc: 1 };
    let mut pilha: Vec<Estado> = Vec::new();
    let mut saida = String::new();
    let mut pendentes: Vec<u8> = Vec::new();
    let mut ignorar = 0usize;
    let mut i = 0;
    macro_rules! descarregar {
        () => {
            if !pendentes.is_empty() {
                saida.push_str(&decodificar(pagina, &pendentes));
                pendentes.clear();
            }
        };
    }
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        match c {
            b'{' => {
                descarregar!();
                ignorar = 0;
                if pilha.len() > 100 {
                    return Err("RTF aninhado demais.".into());
                }
                pilha.push(estado);
            }
            b'}' => {
                descarregar!();
                ignorar = 0;
                estado = pilha.pop().ok_or("RTF danificado.")?;
            }
            b'\\' => {
                let Some(&prox) = bytes.get(i) else { break };
                if prox == b'\'' {
                    let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                    let Some(b) = hex else { return Err("RTF com byte escapado inválido.".into()) };
                    i += 3;
                    if ignorar > 0 {
                        ignorar -= 1;
                    } else if !estado.pular {
                        pendentes.push(b);
                    }
                    continue;
                }
                descarregar!();
                if matches!(prox, b'\\' | b'{' | b'}') {
                    i += 1;
                    if !estado.pular {
                        saida.push(prox as char);
                    }
                    continue;
                }
                if prox == b'*' {
                    estado.pular = true;
                    i += 1;
                    continue;
                }
                if !prox.is_ascii_alphabetic() {
                    i += 1;
                    if !estado.pular {
                        match prox {
                            b'~' => saida.push('\u{a0}'),
                            b'_' => saida.push('\u{2011}'),
                            b'\n' | b'\r' => saida.push('\n'),
                            _ => {}
                        }
                    }
                    continue;
                }
                let inicio = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let palavra = std::str::from_utf8(&bytes[inicio..i]).unwrap_or("");
                let num_inicio = i;
                if i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let arg: Option<i64> = std::str::from_utf8(&bytes[num_inicio..i]).ok().and_then(|n| n.parse().ok());
                if i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                if palavra == "bin" {
                    i = i.saturating_add(arg.unwrap_or(0).max(0) as usize).min(bytes.len());
                    continue;
                }
                if ignorar > 0 {
                    ignorar -= 1;
                    continue;
                }
                match palavra {
                    p if DESTINOS.contains(&p) => estado.pular = true,
                    "mac" => pagina = Pagina::MacRoman,
                    "ansicpg" => {
                        pagina = match arg {
                            Some(10000) => Pagina::MacRoman,
                            Some(65001) => Pagina::Utf8,
                            _ => Pagina::Windows1252,
                        }
                    }
                    "uc" => estado.uc = arg.unwrap_or(1).max(0) as usize,
                    "u" => {
                        if !estado.pular {
                            let n = arg.unwrap_or(0);
                            let codigo = if n < 0 { (n + 65_536) as u32 } else { n as u32 };
                            saida.push(char::from_u32(codigo).unwrap_or('\u{fffd}'));
                        }
                        ignorar = estado.uc;
                    }
                    _ if estado.pular => {}
                    "par" | "line" | "sect" | "page" => saida.push('\n'),
                    "tab" => saida.push('\t'),
                    "emdash" => saida.push('—'),
                    "endash" => saida.push('–'),
                    "bullet" => saida.push('•'),
                    "lquote" => saida.push('‘'),
                    "rquote" => saida.push('’'),
                    "ldblquote" => saida.push('“'),
                    "rdblquote" => saida.push('”'),
                    _ => {}
                }
            }
            b'\r' | b'\n' => {}
            outro => {
                if ignorar > 0 {
                    ignorar -= 1;
                } else if !estado.pular {
                    pendentes.push(outro);
                }
            }
        }
        if saida.len() > LIMITE {
            return Err("RTF com conteúdo demais para a prévia.".into());
        }
    }
    descarregar!();
    Ok(saida.trim_end().to_owned())
}
