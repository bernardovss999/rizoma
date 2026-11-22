//! Largura e altura de PNG, GIF, WebP e JPEG, com EXIF que troca os eixos (`imageDimensions.ts`).

pub const IMAGE_DIMENSIONS_HEADER_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageDimensions {
    pub width: u32,
    pub height: u32,
}

pub fn read_image_dimensions(bytes: &[u8]) -> Option<ImageDimensions> {
    let dimensions = read_png(bytes).or_else(|| read_gif(bytes)).or_else(|| read_webp(bytes)).or_else(|| read_jpeg(bytes))?;
    if dimensions.width > 0 && dimensions.height > 0 { Some(dimensions) } else { None }
}

fn u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?))
}

fn u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(offset..offset + 2)?.try_into().ok()?))
}

fn u16_at(bytes: &[u8], offset: usize, little: bool) -> Option<u16> {
    let raw = bytes.get(offset..offset + 2)?;
    Some(if little { u16::from_le_bytes([raw[0], raw[1]]) } else { u16::from_be_bytes([raw[0], raw[1]]) })
}

fn u32_at(bytes: &[u8], offset: usize, little: bool) -> Option<u32> {
    let raw = bytes.get(offset..offset + 4)?;
    Some(if little {
        u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])
    } else {
        u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]])
    })
}

fn read_png(bytes: &[u8]) -> Option<ImageDimensions> {
    if bytes.len() < 24 || bytes[0] != 0x89 || bytes[1..4] != *b"PNG" || bytes[12..16] != *b"IHDR" {
        return None;
    }
    Some(ImageDimensions { width: u32_be(bytes, 16)?, height: u32_be(bytes, 20)? })
}

fn read_gif(bytes: &[u8]) -> Option<ImageDimensions> {
    if bytes.len() < 10 || bytes[0..3] != *b"GIF" || bytes[3] != b'8' {
        return None;
    }
    Some(ImageDimensions { width: u16_at(bytes, 6, true)? as u32, height: u16_at(bytes, 8, true)? as u32 })
}

fn read_webp(bytes: &[u8]) -> Option<ImageDimensions> {
    if bytes.len() < 16 || bytes[0..4] != *b"RIFF" || bytes[8..12] != *b"WEBP" {
        return None;
    }
    match &bytes[12..16] {
        b"VP8 " => {
            if bytes.len() < 30 { return None; }
            Some(ImageDimensions {
                width: (u16_at(bytes, 26, true)? & 0x3fff) as u32,
                height: (u16_at(bytes, 28, true)? & 0x3fff) as u32,
            })
        }
        b"VP8L" => {
            if bytes.len() < 25 { return None; }
            let packed = u32_at(bytes, 21, true)?;
            Some(ImageDimensions { width: (packed & 0x3fff) + 1, height: ((packed >> 14) & 0x3fff) + 1 })
        }
        b"VP8X" => {
            if bytes.len() < 30 { return None; }
            Some(ImageDimensions {
                width: (bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16)) + 1,
                height: (bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16)) + 1,
            })
        }
        _ => None,
    }
}

fn exif_swaps(bytes: &[u8], start: usize, mut end: usize) -> bool {
    end = end.min(bytes.len());
    if end < start + 14 || bytes.get(start..start + 4) != Some(b"Exif") {
        return false;
    }
    let tiff = start + 6;
    let little = bytes.get(tiff) == Some(&b'I') && bytes.get(tiff + 1) == Some(&b'I');
    if !little && !(bytes.get(tiff) == Some(&b'M') && bytes.get(tiff + 1) == Some(&b'M')) {
        return false;
    }
    let Some(offset) = u32_at(bytes, tiff + 4, little) else { return false };
    let ifd = tiff + offset as usize;
    if ifd + 2 > end { return false; }
    let Some(entries) = u16_at(bytes, ifd, little) else { return false };
    for i in 0..entries {
        let entry = ifd + 2 + i as usize * 12;
        if entry + 12 > end { return false; }
        if u16_at(bytes, entry, little) == Some(0x0112) {
            let orientation = u16_at(bytes, entry + 8, little).unwrap_or(0);
            return (5..=8).contains(&orientation);
        }
    }
    false
}

fn read_jpeg(bytes: &[u8]) -> Option<ImageDimensions> {
    if bytes.len() < 4 || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return None;
    }
    let mut offset = 2usize;
    let mut rotated = false;
    while offset + 9 <= bytes.len() {
        if bytes[offset] != 0xff { return None; }
        let marker = bytes[offset + 1];
        if marker == 0xff {
            offset += 1;
            continue;
        }
        if (0xc0..=0xcf).contains(&marker) && marker != 0xc4 && marker != 0xc8 && marker != 0xcc {
            let height = u16_be(bytes, offset + 5)? as u32;
            let width = u16_be(bytes, offset + 7)? as u32;
            return Some(if rotated { ImageDimensions { width: height, height: width } } else { ImageDimensions { width, height } });
        }
        if marker == 0xd9 || marker == 0xda { return None; }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            offset += 2;
            continue;
        }
        let length = u16_be(bytes, offset + 2)? as usize;
        if marker == 0xe1 && !rotated {
            rotated = exif_swaps(bytes, offset + 4, offset + 2 + length);
        }
        offset = offset.saturating_add(2 + length);
    }
    None
}
