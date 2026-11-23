//! Prévia de TIFF na aba Arquivos (`imageDecode.worker.ts` do T3), sem crate de imagem além do PNG:
//! a primeira página, em faixas, sem compressão, LZW (com preditor horizontal) ou PackBits; 8 ou 16 bits;
//! WhiteIsZero, BlackIsZero, RGB e paleta, com alfa.
//! - T3 #41228: o tipo 13 (IFD, das SubIFDs) é um tipo de metadado aceito, de 4 bytes.
//! - T3 #41196: em WhiteIsZero só o cinza inverte; o alfa continua o alfa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

const MAX_LADO: u64 = 16384;
const MAX_PIXELS: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imagem {
    pub largura: usize,
    pub altura: usize,
    /// RGBA sem pré-multiplicar.
    pub rgba: Vec<u8>,
}

struct Leitor<'a> {
    b: &'a [u8],
    le: bool,
}

impl Leitor<'_> {
    fn u16(&self, o: usize) -> Result<u64, &'static str> {
        let s = self.b.get(o..o + 2).ok_or("tiff-metadata-truncated")?;
        Ok(if self.le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) } as u64)
    }
    fn u32(&self, o: usize) -> Result<u64, &'static str> {
        let s = self.b.get(o..o + 4).ok_or("tiff-metadata-truncated")?;
        Ok(if self.le { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) } as u64)
    }
}

/// Largura de cada tipo de metadado (`[0, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8, 4][type]`); 13 = IFD.
pub fn largura_do_tipo(tipo: u64) -> Option<u64> {
    [0u64, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8, 4].get(tipo as usize).copied().filter(|w| *w > 0)
}

/// Os valores inteiros de cada etiqueta da primeira IFD.
fn etiquetas(l: &Leitor) -> Result<Vec<(u64, Vec<u64>)>, &'static str> {
    let ifd = l.u32(4)? as usize;
    if ifd < 8 {
        return Err("tiff-metadata-invalid");
    }
    let n = l.u16(ifd)? as usize;
    if n > 2048 || ifd + 2 + n * 12 + 4 > l.b.len() {
        return Err("tiff-metadata-truncated");
    }
    let mut saida = Vec::new();
    for i in 0..n {
        let e = ifd + 2 + i * 12;
        let (tag, tipo, quantos) = (l.u16(e)?, l.u16(e + 2)?, l.u32(e + 4)?);
        let largura = largura_do_tipo(tipo).ok_or("tiff-metadata-type")?;
        let tamanho = quantos * largura;
        let inicio = if tamanho > 4 { l.u32(e + 8)? as usize } else { e + 8 };
        if inicio as u64 + tamanho > l.b.len() as u64 || quantos > 1 << 20 {
            return Err("tiff-metadata-truncated");
        }
        let valores = (0..quantos as usize)
            .map(|k| match largura {
                1 => Ok(l.b[inicio + k] as u64),
                2 => l.u16(inicio + k * 2),
                4 => l.u32(inicio + k * 4),
                _ => Ok(0),
            })
            .collect::<Result<Vec<_>, _>>()?;
        saida.push((tag, valores));
    }
    Ok(saida)
}

fn lzw(dados: &[u8], limite: usize) -> Result<Vec<u8>, &'static str> {
    let mut tabela: Vec<Vec<u8>> = (0..=255u8).map(|b| vec![b]).collect();
    tabela.push(Vec::new());
    tabela.push(Vec::new());
    let (mut largura, mut bits, mut acumulado) = (9u32, 0u32, 0u64);
    let mut anterior: Option<Vec<u8>> = None;
    let mut saida = Vec::new();
    let mut bytes = dados.iter();
    loop {
        while bits < largura {
            let Some(b) = bytes.next() else { return Ok(saida) };
            acumulado = (acumulado << 8) | *b as u64;
            bits += 8;
        }
        let codigo = ((acumulado >> (bits - largura)) & ((1 << largura) - 1)) as usize;
        bits -= largura;
        if codigo == 256 {
            tabela.truncate(258);
            largura = 9;
            anterior = None;
            continue;
        }
        if codigo == 257 {
            return Ok(saida);
        }
        let entrada = match (&anterior, codigo < tabela.len()) {
            (_, true) => tabela[codigo].clone(),
            (Some(p), false) if codigo == tabela.len() => {
                let mut e = p.clone();
                e.push(p[0]);
                e
            }
            _ => return Err("tiff-lzw-invalid"),
        };
        saida.extend_from_slice(&entrada);
        if saida.len() > limite {
            return Err("tiff-strip-oversized");
        }
        if let Some(mut p) = anterior.take() {
            if tabela.len() < 4096 {
                p.push(entrada[0]);
                tabela.push(p);
            }
        }
        anterior = Some(entrada);
        // A troca antecipada do TIFF: o código cresce um antes de a tabela encher.
        if tabela.len() + 1 >= 1 << largura && largura < 12 {
            largura += 1;
        }
    }
}

fn packbits(dados: &[u8], limite: usize) -> Result<Vec<u8>, &'static str> {
    let mut saida = Vec::new();
    let mut i = 0;
    while i < dados.len() && saida.len() < limite {
        let n = dados[i] as i8;
        i += 1;
        if n >= 0 {
            let fim = i + n as usize + 1;
            saida.extend_from_slice(dados.get(i..fim).ok_or("tiff-strip-truncated")?);
            i = fim;
        } else if n != -128 {
            let b = *dados.get(i).ok_or("tiff-strip-truncated")?;
            saida.extend(std::iter::repeat_n(b, (1 - n as i32) as usize));
            i += 1;
        }
    }
    Ok(saida)
}

/// Decodifica a primeira página. Erros com os códigos do T3 (`tiff-metadata-type`, `tiff-compression`…).
pub fn decodificar(bytes: &[u8]) -> Result<Imagem, &'static str> {
    if bytes.len() < 8 {
        return Err("tiff-metadata-invalid");
    }
    let le = match &bytes[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("tiff-metadata-invalid"),
    };
    let l = Leitor { b: bytes, le };
    if l.u16(2)? != 42 {
        return Err("tiff-metadata-invalid");
    }
    let tags = etiquetas(&l)?;
    let um = |tag: u64, padrao: u64| tags.iter().find(|(t, _)| *t == tag).and_then(|(_, v)| v.first().copied()).unwrap_or(padrao);
    let todos = |tag: u64| tags.iter().find(|(t, _)| *t == tag).map(|(_, v)| v.clone()).unwrap_or_default();
    let (largura, altura) = (um(256, 0), um(257, 0));
    if largura == 0 || altura == 0 || largura > MAX_LADO || altura > MAX_LADO || largura * altura > MAX_PIXELS {
        return Err("image-too-large");
    }
    if tags.iter().any(|(t, _)| *t == 322 || *t == 324) {
        return Err("tiff-tiles");
    }
    let amostras = um(277, 1) as usize;
    let bits = um(258, 8);
    let foto = um(262, 1);
    let compressao = um(259, 1);
    if !(bits == 8 || bits == 16) || um(284, 1) != 1 || !(1..=4).contains(&amostras) || !matches!(foto, 0..=3) {
        return Err("tiff-color-format");
    }
    let por_amostra = (bits / 8) as usize;
    let alfa = !todos(338).is_empty() && (amostras == 2 || amostras == 4);
    let linhas_por_faixa = um(278, altura).min(altura) as usize;
    let (offsets, contagens) = (todos(273), todos(279));
    if offsets.is_empty() || offsets.len() > 2048 || offsets.len() != contagens.len() {
        return Err("tiff-strip-layout");
    }
    let linha = largura as usize * amostras * por_amostra;
    let limite_faixa = linha * linhas_por_faixa;
    let mut dados: Vec<u8> = Vec::with_capacity(linha * altura as usize);
    for (o, c) in offsets.iter().zip(&contagens) {
        let faixa = bytes.get(*o as usize..(*o + *c) as usize).filter(|_| *c > 0).ok_or("tiff-strip-invalid")?;
        let mut cru = match compressao {
            1 => faixa.to_vec(),
            5 => lzw(faixa, limite_faixa)?,
            32773 => packbits(faixa, limite_faixa)?,
            _ => return Err("tiff-compression"),
        };
        cru.truncate(limite_faixa);
        if um(317, 1) == 2 && por_amostra == 1 {
            for l in cru.chunks_mut(linha) {
                for i in amostras..l.len() {
                    l[i] = l[i].wrapping_add(l[i - amostras]);
                }
            }
        }
        dados.extend_from_slice(&cru);
    }
    let pixels = (largura * altura) as usize;
    if dados.len() < pixels * amostras * por_amostra {
        return Err("tiff-strip-truncated");
    }
    let amostra = |i: usize| -> u8 { if por_amostra == 2 { if le { dados[i * 2 + 1] } else { dados[i * 2] } } else { dados[i] } };
    let paleta = todos(320);
    let mut rgba = vec![0u8; pixels * 4];
    for p in 0..pixels {
        let base = p * amostras;
        let cor: [u8; 3] = match foto {
            3 => {
                let n = paleta.len() / 3;
                let k = amostra(base) as usize;
                if k >= n {
                    [0, 0, 0]
                } else {
                    [(paleta[k] / 257) as u8, (paleta[n + k] / 257) as u8, (paleta[2 * n + k] / 257) as u8]
                }
            }
            2 if amostras >= 3 => [amostra(base), amostra(base + 1), amostra(base + 2)],
            // WhiteIsZero inverte só o cinza (T3 #41196).
            0 => [255 - amostra(base); 3],
            _ => [amostra(base); 3],
        };
        rgba[p * 4..p * 4 + 3].copy_from_slice(&cor);
        rgba[p * 4 + 3] = if alfa { amostra(base + amostras - 1) } else { 255 };
    }
    Ok(Imagem { largura: largura as usize, altura: altura as usize, rgba })
}

/// Mensagens de `previewFailureMessages.ts` para TIFF.
pub fn mensagem_de_erro(codigo: &str) -> &'static str {
    match codigo {
        "tiff-metadata-type" => "Este TIFF usa um tipo de metadado desconhecido.",
        "tiff-compression" => "Esta compressão de TIFF não tem prévia.",
        "tiff-color-format" => "Este formato de cor de TIFF não tem prévia.",
        "tiff-tiles" => "TIFF em ladrilhos não tem prévia aqui: abra no sistema.",
        "image-too-large" => "A imagem é grande demais para a prévia.",
        _ => "Este TIFF está danificado ou incompleto.",
    }
}
