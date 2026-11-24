//! Limites da prévia de ZIP do T3:
//! - `packages/client-runtime/src/zip/zipError.ts` e `zipErrorMessages.ts` (códigos e textos);
//! - `packages/client-runtime/src/zip/zipDirectory.ts` (rejeita diretório grande ou danificado antes de abrir);
//! - `packages/client-runtime/src/zip/boundedZip.ts` (limites de tamanho, entradas, caminho e razão de expansão).
//!
//! O T3 descompacta com JSZip; sem crate de zip no Rizoma, a expansão fica num contador
//! (`ContadorExpansao`) que quem descompacta alimenta pedaço a pedaço.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipErrorCode {
    FileTooLarge,
    ArchiveTooManyEntries,
    ArchivePathTooLong,
    ArchiveExpandedTooLarge,
    ZipUnreadable,
    Zip64Unsupported,
    Zip64Damaged,
    ZipDirectoryDamaged,
}

impl ZipErrorCode {

}

/// Texto traduzido mostrado na prévia.
pub fn zip_error_text(code: ZipErrorCode) -> &'static str {
    match code {
        ZipErrorCode::FileTooLarge => "A prévia vale só para arquivos com menos de 50 MB.",
        ZipErrorCode::ArchiveTooManyEntries => "Este arquivo compactado tem mais de 2.048 entradas.",
        ZipErrorCode::ArchivePathTooLong => "Um caminho dentro do arquivo é longo demais para a prévia.",
        ZipErrorCode::ArchiveExpandedTooLarge => "O arquivo expandido passa do limite de tamanho ou de taxa de compressão da prévia.",
        ZipErrorCode::ZipUnreadable => "Este não é um arquivo ZIP legível.",
        ZipErrorCode::Zip64Unsupported => "Diretório ZIP64 não suportado.",
        ZipErrorCode::Zip64Damaged => "Este diretório ZIP64 é grande demais ou está danificado.",
        ZipErrorCode::ZipDirectoryDamaged => "Este diretório ZIP está danificado.",
    }
}

pub const ARCHIVE_MAX_ENTRIES: u64 = 2048;
pub const ARCHIVE_PATH_MAX: usize = 1024;

fn u16le(b: &[u8], o: usize) -> u64 {
    u16::from_le_bytes([b[o], b[o + 1]]) as u64
}
fn u32le(b: &[u8], o: usize) -> u64 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as u64
}
fn u64le(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}
fn u32_em(b: &[u8], o: i64) -> Option<u64> {
    (o >= 0 && (o as usize) + 4 <= b.len()).then(|| u32le(b, o as usize))
}

/// `checkZipDirectory`: confere o fim do diretório central (e o ZIP64) antes de descompactar.
pub fn check_zip_directory(b: &[u8], limite: u64) -> Result<(), ZipErrorCode> {
    use ZipErrorCode::*;
    let n = b.len() as i64;
    let mut fim_dir: i64 = -1;
    let mut tam_dir: u64 = 0;
    let mut off = n - 22;
    let piso = (n - 65557).max(0);
    while off >= piso {
        let o = off as usize;
        if u32le(b, o) != 0x0605_4b50 {
            off -= 1;
            continue;
        }
        if off + 22 + u16le(b, o + 20) as i64 != n {
            return Err(ZipUnreadable);
        }
        let mut quantos = u16le(b, o + 10);
        tam_dir = u32le(b, o + 12);
        let mut inicio_dir = u32le(b, o + 16);
        fim_dir = off;
        if [4, 6, 8, 10].iter().any(|f| u16le(b, o + f) == 0xffff) || tam_dir == 0xffff_ffff || inicio_dir == 0xffff_ffff {
            let localizador = off - 20;
            let registro = localizador - 56;
            let mut c = n - 4;
            while c > localizador {
                if u32_em(b, c) == Some(0x0706_4b50) {
                    return Err(Zip64Unsupported);
                }
                c -= 1;
            }
            if registro < 0
                || u32_em(b, localizador) != Some(0x0706_4b50)
                || u32_em(b, registro) != Some(0x0606_4b50)
            {
                return Err(Zip64Unsupported);
            }
            let (l, r) = (localizador as usize, registro as usize);
            if u64le(b, r + 4) != 44
                || u32le(b, r + 16) != 0
                || u32le(b, r + 20) != 0
                || u32le(b, l + 4) != 0
                || u32le(b, l + 16) != 1
                || u64le(b, l + 8) != registro as u64
            {
                return Err(Zip64Unsupported);
            }
            let registros = u64le(b, r + 32);
            let tam = u64le(b, r + 40);
            let ini = u64le(b, r + 48);
            if registros > limite
                || tam > registro as u64
                || ini > registro as u64
                || u64le(b, l + 8) != ini + tam
                || u64le(b, r + 24) != registros
            {
                return Err(Zip64Damaged);
            }
            quantos = registros;
            tam_dir = tam;
            inicio_dir = ini;
            fim_dir = registro;
        }
        if quantos > limite {
            return Err(ArchiveTooManyEntries);
        }
        if (inicio_dir as i64) > fim_dir - tam_dir as i64 {
            return Err(ZipDirectoryDamaged);
        }
        break;
    }
    if fim_dir < 0 || tam_dir as i64 > fim_dir {
        return Err(ZipUnreadable);
    }
    let mut registros = 0u64;
    let mut o = fim_dir - tam_dir as i64;
    while o < fim_dir {
        if o + 46 > fim_dir || u32_em(b, o) != Some(0x0201_4b50) {
            return Err(ZipDirectoryDamaged);
        }
        registros += 1;
        if registros > limite {
            return Err(ArchiveTooManyEntries);
        }
        let u = o as usize;
        let nome = u16le(b, u + 28);
        if nome as usize > ARCHIVE_PATH_MAX {
            return Err(ArchivePathTooLong);
        }
        o += (46 + nome + u16le(b, u + 30) + u16le(b, u + 32)) as i64;
        if o > fim_dir {
            return Err(ZipDirectoryDamaged);
        }
    }
    Ok(())
}

