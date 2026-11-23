//! Leitura mínima de ZIP (diretório central, entradas guardadas ou comprimidas com DEFLATE), sem crate nova.
//! Usada pela prévia de documentos OpenDocument (o T3 usa JSZip em extendedDocumentPreview.ts/officeArchive.ts).
//! Limites: 64 MB descomprimidos por entrada e razão de expansão de até 1000×, como o `boundedZip` do T3.

const LIMITE_ENTRADA: usize = 64 * 1024 * 1024;

fn u16le(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn u32le(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// O conteúdo da entrada `nome` do ZIP, descomprimido. `None` se não existe ou está danificada.
pub fn ler_entrada(zip: &[u8], nome: &str) -> Option<Vec<u8>> {
    // Fim do diretório central: assinatura 0x06054b50 nos últimos 64 KB + 22 bytes.
    let inicio_busca = zip.len().saturating_sub(65_557);
    let fim = (inicio_busca..zip.len().saturating_sub(21)).rev().find(|&i| zip[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])?;
    let total = u16le(zip, fim + 10)?;
    let mut p = u32le(zip, fim + 16)?;
    for _ in 0..total {
        if zip.get(p..p + 4)? != [0x50, 0x4b, 0x01, 0x02] {
            return None;
        }
        let metodo = u16le(zip, p + 10)?;
        let comprimido = u32le(zip, p + 20)?;
        let tamanho = u32le(zip, p + 24)?;
        let (n_nome, n_extra, n_coment) = (u16le(zip, p + 28)?, u16le(zip, p + 30)?, u16le(zip, p + 32)?);
        let local = u32le(zip, p + 42)?;
        let este = zip.get(p + 46..p + 46 + n_nome)?;
        p += 46 + n_nome + n_extra + n_coment;
        if este != nome.as_bytes() {
            continue;
        }
        if tamanho > LIMITE_ENTRADA || (comprimido > 0 && tamanho / comprimido.max(1) > 1000) {
            return None;
        }
        if zip.get(local..local + 4)? != [0x50, 0x4b, 0x03, 0x04] {
            return None;
        }
        let dados_ini = local + 30 + u16le(zip, local + 26)? + u16le(zip, local + 28)?;
        let dados = zip.get(dados_ini..dados_ini + comprimido)?;
        return match metodo {
            0 => Some(dados.to_vec()),
            8 => inflar(dados, tamanho).filter(|d| d.len() == tamanho),
            _ => None,
        };
    }
    None
}

struct Bits<'a> {
    b: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let byte = *self.b.get(self.pos / 8)?;
        let v = (byte >> (self.pos % 8)) & 1;
        self.pos += 1;
        Some(v as u32)
    }

    fn bits(&mut self, n: u32) -> Option<u32> {
        let mut v = 0;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Some(v)
    }
}

/// Tabela de Huffman canônica: (contagem por comprimento, símbolos em ordem).
struct Huffman {
    contagem: [u16; 16],
    simbolos: Vec<u16>,
}

impl Huffman {
    fn novo(comprimentos: &[u8]) -> Huffman {
        let mut contagem = [0u16; 16];
        for &c in comprimentos {
            contagem[c as usize] += 1;
        }
        contagem[0] = 0;
        let mut desloc = [0u16; 16];
        for i in 1..16 {
            desloc[i] = desloc[i - 1] + contagem[i - 1];
        }
        let mut simbolos = vec![0u16; comprimentos.len()];
        for (s, &c) in comprimentos.iter().enumerate() {
            if c != 0 {
                simbolos[desloc[c as usize] as usize] = s as u16;
                desloc[c as usize] += 1;
            }
        }
        Huffman { contagem, simbolos }
    }

    fn decodificar(&self, bits: &mut Bits) -> Option<u16> {
        let (mut codigo, mut primeiro, mut indice) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            codigo |= bits.bit()? as i32;
            let n = self.contagem[len] as i32;
            if codigo - n < primeiro {
                return self.simbolos.get((indice + codigo - primeiro) as usize).copied();
            }
            indice += n;
            primeiro += n;
            primeiro <<= 1;
            codigo <<= 1;
        }
        None
    }
}

const BASE_COMP: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const EXTRA_COMP: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const BASE_DIST: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const EXTRA_DIST: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// DEFLATE cru (RFC 1951): blocos guardados, Huffman fixo e dinâmico. Para em `limite` bytes.
pub fn inflar(dados: &[u8], limite: usize) -> Option<Vec<u8>> {
    let mut bits = Bits { b: dados, pos: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(limite.min(LIMITE_ENTRADA));
    loop {
        let ultimo = bits.bit()?;
        match bits.bits(2)? {
            0 => {
                bits.pos = bits.pos.div_ceil(8) * 8;
                let i = bits.pos / 8;
                let len = u16le(dados, i)?;
                let dados_bloco = dados.get(i + 4..i + 4 + len)?;
                out.extend_from_slice(dados_bloco);
                bits.pos = (i + 4 + len) * 8;
            }
            t @ (1 | 2) => {
                let (lit, dist) = if t == 1 {
                    let mut c = [0u8; 288];
                    c[..144].fill(8);
                    c[144..256].fill(9);
                    c[256..280].fill(7);
                    c[280..].fill(8);
                    (Huffman::novo(&c), Huffman::novo(&[5u8; 30]))
                } else {
                    let hlit = bits.bits(5)? as usize + 257;
                    let hdist = bits.bits(5)? as usize + 1;
                    let hclen = bits.bits(4)? as usize + 4;
                    const ORDEM: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cc = [0u8; 19];
                    for &o in ORDEM.iter().take(hclen) {
                        cc[o] = bits.bits(3)? as u8;
                    }
                    let tabela = Huffman::novo(&cc);
                    let mut comps: Vec<u8> = Vec::with_capacity(hlit + hdist);
                    while comps.len() < hlit + hdist {
                        match tabela.decodificar(&mut bits)? {
                            s @ 0..=15 => comps.push(s as u8),
                            16 => {
                                let anterior = *comps.last()?;
                                for _ in 0..3 + bits.bits(2)? {
                                    comps.push(anterior);
                                }
                            }
                            17 => comps.extend(std::iter::repeat_n(0, 3 + bits.bits(3)? as usize)),
                            _ => comps.extend(std::iter::repeat_n(0, 11 + bits.bits(7)? as usize)),
                        }
                    }
                    if comps.len() > hlit + hdist {
                        return None;
                    }
                    (Huffman::novo(&comps[..hlit]), Huffman::novo(&comps[hlit..]))
                };
                loop {
                    let s = lit.decodificar(&mut bits)? as usize;
                    if s < 256 {
                        out.push(s as u8);
                    } else if s == 256 {
                        break;
                    } else {
                        let k = s - 257;
                        let len = *BASE_COMP.get(k)? as usize + bits.bits(*EXTRA_COMP.get(k)? as u32)? as usize;
                        let d = dist.decodificar(&mut bits)? as usize;
                        let dist_v = *BASE_DIST.get(d)? as usize + bits.bits(*EXTRA_DIST.get(d)? as u32)? as usize;
                        if dist_v > out.len() {
                            return None;
                        }
                        let ini = out.len() - dist_v;
                        for j in 0..len {
                            out.push(out[ini + j]);
                        }
                    }
                    if out.len() > limite {
                        return None;
                    }
                }
            }
            _ => return None,
        }
        if out.len() > limite {
            return None;
        }
        if ultimo == 1 {
            return Some(out);
        }
    }
}
