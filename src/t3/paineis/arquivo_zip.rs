//! Conteúdo de um arquivo `.zip` na aba Arquivos (`BinaryViewer.tsx`): lista o diretório central, sem
//! descompactar, e monta as linhas de uma pasta. T3 #41301: pastas com barras à esquerda ou repetidas
//! mostram o nome; `/a.txt` e `a.txt` continuam duas linhas.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
use crate::contratos::zip_previa::{ARCHIVE_MAX_ENTRIES, ZipErrorCode, check_zip_directory};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntradaZip {
    pub path: String,
    pub directory: bool,
    pub size: u64,
    pub modified: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filho {
    /// Caminho mostrado (normalizado).
    pub path: String,
    /// Nome cru da entrada, o que abre o arquivo.
    pub entry_path: String,
    pub directory: bool,
    pub size: u64,
    pub modified: Option<String>,
}

fn u16le(b: &[u8], o: usize) -> u64 {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as u64).unwrap_or(0)
}

fn u32le(b: &[u8], o: usize) -> u64 {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as u64).unwrap_or(0)
}

fn data_dos(data: u64, hora: u64) -> Option<String> {
    let (ano, mes, dia) = (((data >> 9) & 0x7f) + 1980, (data >> 5) & 0xf, data & 0x1f);
    if mes == 0 || dia == 0 {
        return None;
    }
    Some(format!("{ano:04}-{mes:02}-{dia:02} {:02}:{:02}", hora >> 11, (hora >> 5) & 0x3f))
}

/// As entradas do diretório central (depois de `check_zip_directory`, que recusa o que está danificado).
pub fn listar(bytes: &[u8]) -> Result<Vec<EntradaZip>, ZipErrorCode> {
    check_zip_directory(bytes, ARCHIVE_MAX_ENTRIES)?;
    let n = bytes.len();
    let eocd = (n.saturating_sub(65557)..=n.saturating_sub(22))
        .rev()
        .find(|&o| u32le(bytes, o) == 0x0605_4b50)
        .ok_or(ZipErrorCode::ZipUnreadable)?;
    let (tamanho, inicio) = (u32le(bytes, eocd + 12), u32le(bytes, eocd + 16));
    if tamanho == 0xffff_ffff || inicio == 0xffff_ffff {
        return Err(ZipErrorCode::Zip64Unsupported);
    }
    let mut o = inicio as usize;
    let fim = (inicio + tamanho) as usize;
    let mut entradas = Vec::new();
    while o + 46 <= fim && u32le(bytes, o) == 0x0201_4b50 {
        let (flags, hora, data) = (u16le(bytes, o + 8), u16le(bytes, o + 12), u16le(bytes, o + 14));
        let size = u32le(bytes, o + 24);
        let (nome, extra, comentario) = (u16le(bytes, o + 28) as usize, u16le(bytes, o + 30) as usize, u16le(bytes, o + 32) as usize);
        let cru = bytes.get(o + 46..o + 46 + nome).ok_or(ZipErrorCode::ZipDirectoryDamaged)?;
        // Bit 11: nome em UTF-8; sem ele, o ASCII do CP437 lê igual.
        let path: String = if flags & 0x800 != 0 {
            String::from_utf8_lossy(cru).into_owned()
        } else {
            cru.iter().map(|&b| if b < 0x80 { b as char } else { '\u{fffd}' }).collect()
        };
        let directory = path.ends_with('/') || path.ends_with('\\');
        entradas.push(EntradaZip { path: path.replace('\\', "/"), directory, size, modified: data_dos(data, hora) });
        o += 46 + nome + extra + comentario;
    }
    Ok(entradas)
}

/// Nome sem barras nas pontas e sem barras repetidas (`/a//b/` → `a/b`).
fn normalizar(path: &str) -> String {
    path.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/")
}

/// As linhas de uma pasta (`pasta` vazia = a raiz, senão termina em `/`): pastas somam o tamanho do que contêm.
pub fn filhos(entradas: &[EntradaZip], pasta: &str) -> Vec<Filho> {
    let mut linhas: Vec<(String, Filho)> = Vec::new();
    for item in entradas {
        let nome = normalizar(&item.path);
        let Some(resto) = nome.strip_prefix(pasta) else { continue };
        if resto.is_empty() {
            continue;
        }
        let barra = resto.find('/');
        let path = match barra {
            None => nome.clone(),
            Some(i) => format!("{pasta}{}", &resto[..i]),
        };
        let directory = barra.is_some() || item.directory;
        // Arquivos ficam pela entrada crua: `/a.txt` e `a.txt` são duas linhas que abrem.
        let chave = if directory { format!("d:{path}") } else { format!("f:{}", item.path) };
        if directory && let Some((_, anterior)) = linhas.iter_mut().find(|(k, _)| *k == chave) {
            anterior.size += item.size;
            continue;
        }
        linhas.retain(|(k, _)| *k != chave);
        linhas.push((chave, Filho { path, entry_path: item.path.clone(), directory, size: item.size, modified: item.modified.clone() }));
    }
    let mut filhos: Vec<Filho> = linhas.into_iter().map(|(_, f)| f).collect();
    filhos.sort_by(|a, b| b.directory.cmp(&a.directory).then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase())));
    filhos
}

/// Monta um `.zip` sem compressão (`(nome, conteúdo)`), como os testes precisam.
pub fn zip_guardado(arquivos: &[(&str, &[u8])]) -> Vec<u8> {
    let mut saida = Vec::new();
    let mut central = Vec::new();
    for (nome, dados) in arquivos {
        let deslocamento = saida.len() as u32;
        let tam = (dados.len() as u32).to_le_bytes();
        let comum = |v: &mut Vec<u8>| {
            v.extend_from_slice(&0x800u16.to_le_bytes()); // nome em UTF-8
            v.extend_from_slice(&0u16.to_le_bytes()); // guardado, sem compressão
            v.extend_from_slice(&0u16.to_le_bytes()); // hora
            v.extend_from_slice(&0x5b77u16.to_le_bytes()); // 2025-11-23
            v.extend_from_slice(&0u32.to_le_bytes()); // crc (não conferido na listagem)
            v.extend_from_slice(&tam);
            v.extend_from_slice(&tam);
            v.extend_from_slice(&(nome.len() as u16).to_le_bytes());
        };
        saida.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        saida.extend_from_slice(&20u16.to_le_bytes());
        comum(&mut saida);
        saida.extend_from_slice(&0u16.to_le_bytes());
        saida.extend_from_slice(nome.as_bytes());
        saida.extend_from_slice(dados);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        comum(&mut central);
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&deslocamento.to_le_bytes());
        central.extend_from_slice(nome.as_bytes());
    }
    let inicio = saida.len() as u32;
    saida.extend_from_slice(&central);
    saida.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    saida.extend_from_slice(&[0; 4]);
    saida.extend_from_slice(&(arquivos.len() as u16).to_le_bytes());
    saida.extend_from_slice(&(arquivos.len() as u16).to_le_bytes());
    saida.extend_from_slice(&(central.len() as u32).to_le_bytes());
    saida.extend_from_slice(&inicio.to_le_bytes());
    saida.extend_from_slice(&0u16.to_le_bytes());
    saida
}
