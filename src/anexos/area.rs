//! Leitura da área de transferência: arquivos copiados no Explorer e imagem.
//! No Windows usa a API do sistema, sem crate nova. Nos outros sistemas devolve vazio
//! e o campo recebe o texto que o egui já cola.

use super::ConteudoArea;

#[cfg(not(windows))]
pub fn ler() -> ConteudoArea {
    ConteudoArea::default()
}

#[cfg(windows)]
pub fn ler() -> ConteudoArea {
    ler_windows()
}

#[cfg(windows)]
fn ler_windows() -> ConteudoArea {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    const CF_DIB: u32 = 8;
    const CF_UNICODETEXT: u32 = 13;
    const CF_HDROP: u32 = 15;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn EnumClipboardFormats(format: u32) -> u32;
        fn GetClipboardFormatNameW(format: u32, nome: *mut u16, tam: i32) -> i32;
        fn RegisterClipboardFormatW(nome: *const u16) -> u32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragQueryFileW(drop: *mut c_void, indice: u32, buf: *mut u16, tam: u32) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalSize(mem: *mut c_void) -> usize;
    }

    struct Fecha;
    impl Drop for Fecha {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    unsafe {
    if OpenClipboard(std::ptr::null_mut()) == 0 {
        return ConteudoArea::default();
    }
    let _fecha = Fecha;
    let mut conteudo = ConteudoArea::default();

    if IsClipboardFormatAvailable(CF_HDROP) != 0 {
        let handle = GetClipboardData(CF_HDROP);
        if !handle.is_null() {
            let drop = GlobalLock(handle);
            if !drop.is_null() {
                let n = DragQueryFileW(drop, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
                for i in 0..n {
                    let tam = DragQueryFileW(drop, i, std::ptr::null_mut(), 0);
                    let mut buf = vec![0u16; tam as usize + 1];
                    DragQueryFileW(drop, i, buf.as_mut_ptr(), tam + 1);
                    buf.truncate(tam as usize);
                    let caminho = std::ffi::OsString::from_wide(&buf);
                    conteudo.caminhos.push(std::path::PathBuf::from(caminho));
                }
                GlobalUnlock(handle);
            }
        }
    }

    if IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut n = 0usize;
                while *ptr.add(n) != 0 && n < 2_000_000 {
                    n += 1;
                }
                conteudo.texto = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, n));
                GlobalUnlock(handle);
            }
        }
    }

    // T3 #40909: o HTML diz se a imagem veio junto do texto de uma mensagem (ou só como imagem).
    let nome_html: Vec<u16> = "HTML Format".encode_utf16().chain(std::iter::once(0)).collect();
    let cf_html = RegisterClipboardFormatW(nome_html.as_ptr());
    if cf_html != 0 && IsClipboardFormatAvailable(cf_html) != 0 {
        let handle = GetClipboardData(cf_html);
        if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u8;
            let tam = GlobalSize(handle);
            if !ptr.is_null() && tam < 8 * 1024 * 1024 {
                let bytes = std::slice::from_raw_parts(ptr, tam);
                let fim = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
                conteudo.html = String::from_utf8_lossy(&bytes[..fim]).into_owned();
            }
            GlobalUnlock(handle);
        }
    }

    if conteudo.caminhos.is_empty() {
        let mut formato = 0u32;
        let mut png: Option<Vec<u8>> = None;
        loop {
            formato = EnumClipboardFormats(formato);
            if formato == 0 {
                break;
            }
            let mut nome = [0u16; 64];
            let lido = GetClipboardFormatNameW(formato, nome.as_mut_ptr(), nome.len() as i32);
            if lido <= 0 {
                continue;
            }
            let nome = String::from_utf16_lossy(&nome[..lido as usize]);
            if nome.eq_ignore_ascii_case("HTML Format") && conteudo.html.is_empty() {
                // T3 #40686: o HTML diz se o texto veio de um editor (Word) ou se é só uma imagem copiada.
                let handle = GetClipboardData(formato);
                if !handle.is_null() {
                    let ptr = GlobalLock(handle) as *const u8;
                    let tam = GlobalSize(handle);
                    if !ptr.is_null() && tam < 8 * 1024 * 1024 {
                        let bytes = std::slice::from_raw_parts(ptr, tam);
                        let fim = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                        conteudo.html = String::from_utf8_lossy(&bytes[..fim]).into_owned();
                    }
                    GlobalUnlock(handle);
                }
                continue;
            }
            if nome.eq_ignore_ascii_case("PNG") && png.is_none() {
                let handle = GetClipboardData(formato);
                if !handle.is_null() {
                    let ptr = GlobalLock(handle) as *const u8;
                    let tam = GlobalSize(handle);
                    if !ptr.is_null() && tam > 8 && tam < 32 * 1024 * 1024 {
                        png = Some(std::slice::from_raw_parts(ptr, tam).to_vec());
                    }
                    GlobalUnlock(handle);
                }
                // Sem `break`: o "HTML Format" pode vir depois do PNG na lista de formatos.
            }
        }
        if let Some(bytes) = png {
            conteudo.imagem_png = Some(bytes);
        } else if IsClipboardFormatAvailable(CF_DIB) != 0 {
            let handle = GetClipboardData(CF_DIB);
            if !handle.is_null() {
                let ptr = GlobalLock(handle) as *const u8;
                let tam = GlobalSize(handle);
                // Uma tela 4K em 32 bits passa de 32 MiB sem compressão.
                if !ptr.is_null() && tam > 40 && tam < 160 * 1024 * 1024 {
                    let dib = std::slice::from_raw_parts(ptr, tam);
                    conteudo.imagem_png = dib_para_png(dib);
                }
                GlobalUnlock(handle);
            }
        }
    }
    conteudo
    }
}

#[cfg(windows)]
fn dib_para_png(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let bi_size = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
    if bi_size < 40 || dib.len() < bi_size {
        return None;
    }
    let largura = i32::from_le_bytes(dib[4..8].try_into().ok()?);
    let altura_bruta = i32::from_le_bytes(dib[8..12].try_into().ok()?);
    let planos = u16::from_le_bytes(dib[12..14].try_into().ok()?);
    let bits = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compressao = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    // 3 = BI_BITFIELDS, o bitmap de muitas capturas de tela: só nas máscaras comuns (BGRA).
    let bitfields = compressao == 3 && bits == 32;
    if planos != 1 || !(compressao == 0 || bitfields) || !(bits == 24 || bits == 32) || largura <= 0 {
        return None;
    }
    if bitfields {
        let mascara = |i: usize| dib.get(40 + i * 4..44 + i * 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
        if (mascara(0), mascara(1), mascara(2)) != (Some(0x00FF_0000), Some(0x0000_FF00), Some(0x0000_00FF)) {
            return None;
        }
    }
    let de_baixo = altura_bruta > 0;
    let altura = altura_bruta.unsigned_abs();
    let largura = largura as u32;
    if largura > 8000 || altura > 8000 {
        return None;
    }
    // Com o cabeçalho de 40 bytes, as três máscaras ficam entre ele e os pixels.
    let mascaras = if bitfields && bi_size == 40 { 12 } else { 0 };
    let pixels = dib.get(bi_size + mascaras..)?;
    let linha = ((largura as usize * bits as usize + 31) / 32) * 4;
    if pixels.len() < linha * altura as usize {
        return None;
    }
    let mut rgba = vec![0u8; (largura * altura * 4) as usize];
    for y in 0..altura as usize {
        let src_y = if de_baixo { altura as usize - 1 - y } else { y };
        let linha_src = &pixels[src_y * linha..];
        for x in 0..largura as usize {
            let i = (y * largura as usize + x) * 4;
            let s = x * (bits as usize / 8);
            rgba[i] = linha_src[s + 2];
            rgba[i + 1] = linha_src[s + 1];
            rgba[i + 2] = linha_src[s];
            rgba[i + 3] = if bits == 32 { linha_src[s + 3] } else { 255 };
        }
    }
    // Alfa zerado em todos os pontos é o byte sem uso do bitmap, não uma imagem invisível.
    if rgba.chunks_exact(4).all(|ponto| ponto[3] == 0) {
        rgba.chunks_exact_mut(4).for_each(|ponto| ponto[3] = 255);
    }
    let imagem = image::RgbaImage::from_raw(largura, altura, rgba)?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(imagem)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

#[cfg(all(test, windows))]
#[path = "../../tests/regression/imagem_da_area_em_bitfields_nao_cola.rs"]
mod bitfields;
