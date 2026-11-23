//! A logo do Rizoma (R branco no quadrado preto, v0.1.6): o único ponto de carga da marca no código. A janela, a barra
//! de tarefas, o ícone do `.exe` (`build.rs`, recurso do Windows), a abertura (`desktop::entrada::imagens`) e o card de
//! boas-vindas leem daqui. v0.1.9: imutável em tempo de execução: nenhuma configuração, tema, projeto ou conta troca
//! o ícone (não há API para isso, e `logo-icone-imutavel-da-janela-e-do-exe.rs` barra qualquer caminho novo).
//!
//! - `assets/logos/rizoma.ico`: o ícone com todos os tamanhos (16, 32, 48, 64, 128 e 256), para o executável e atalhos.
//! - `assets/logos/rizoma.png`: o maior quadro do `.ico` (256×256), de onde saem o ícone da janela e a logo da abertura.
//!   `assets/entrada/logo.png` é uma cópia byte a byte dele, só para quem gera as imagens da abertura achar a logo junto
//!   das outras; o app não a lê.

use eframe::egui::{self, ColorImage, IconData, TextureHandle, TextureOptions};

/// O `.ico` com todos os tamanhos.
#[cfg_attr(not(test), allow(dead_code))]
pub const ICO: &[u8] = include_bytes!("../assets/logos/rizoma.ico");

/// O maior quadro do `.ico`, em PNG.
pub const PNG: &[u8] = include_bytes!("../assets/logos/rizoma.png");

/// O ícone da janela e da barra de tarefas. Sem ele o eframe põe o ícone padrão do egui.
pub fn icone_janela() -> Option<IconData> {
    let rgba = image::load_from_memory(PNG).ok()?.into_rgba8();
    let (width, height) = rgba.dimensions();
    Some(IconData { rgba: rgba.into_raw(), width, height })
}

/// A logo como textura, para desenhar dentro do app (card de boas-vindas). Carrega uma vez e guarda no contexto.
pub fn textura(ctx: &egui::Context) -> Option<TextureHandle> {
    let id = egui::Id::new("marca-rizoma-textura");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let rgba = image::load_from_memory(PNG).ok()?.into_rgba8();
    let tamanho = [rgba.width() as usize, rgba.height() as usize];
    let textura = ctx.load_texture("marca-rizoma", ColorImage::from_rgba_unmultiplied(tamanho, rgba.as_raw()), TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR });
    ctx.data_mut(|d| d.insert_temp(id, textura.clone()));
    Some(textura)
}

#[cfg(test)]
#[path = "../tests/regression/logo-nova-nao-aparecia-dentro-do-app.rs"]
mod logo_nova_nao_aparecia_dentro_do_app;

#[cfg(test)]
#[path = "../tests/regression/logo-icone-imutavel-da-janela-e-do-exe.rs"]
mod logo_icone_imutavel_da_janela_e_do_exe;
