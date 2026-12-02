// Bug: Ctrl+V com uma imagem na área de transferência não anexava nada; Ctrl+C numa imagem do app não a copiava.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn png(dir: &std::path::Path) -> Vec<u8> {
    std::fs::create_dir_all(dir).unwrap();
    let caminho = dir.join("fonte.png");
    image::RgbaImage::from_pixel(4, 3, image::Rgba([200, 10, 20, 255])).save(&caminho).unwrap();
    std::fs::read(caminho).unwrap()
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(3);
    h.state_mut().t3.focus_composer = true;
    h.run_steps(4);
    h
}

/// O que o egui-winit entrega num Ctrl+V sem texto na área de transferência: o apertar do V é engolido e só chega o
/// soltar (`egui-winit/src/lib.rs`, `is_paste_command`).
fn soltar_v(h: &mut Harness<'static, Desktop>, modifiers: Modifiers) {
    h.input_mut().events.push(egui::Event::Key { key: Key::V, physical_key: None, pressed: false, repeat: false, modifiers });
    h.run_steps(1);
    h.run_steps(2);
}

#[test]
fn ctrl_v_anexa_a_imagem_e_ctrl_c_a_copia() {
    let dir = std::env::temp_dir().join(format!("rizoma-ctrl-v-{}", std::process::id()));
    let bytes = png(&dir);
    let mut h = app();
    *crate::anexos::AREA_DE_TESTE.lock().unwrap() = Some(crate::anexos::ConteudoArea { imagem_png: Some(bytes), ..Default::default() });

    soltar_v(&mut h, Modifiers::COMMAND);
    let com_ctrl = h.state().ag.images.clone();
    // Soltar o Ctrl antes do V também é um Ctrl+V (o apertar nunca chegou).
    h.state_mut().ag.images.clear();
    std::thread::sleep(std::time::Duration::from_millis(5)); // o arquivo colado leva o milissegundo no nome
    soltar_v(&mut h, Modifiers::NONE);
    let sem_ctrl = h.state().ag.images.clone();
    // Um "v" digitado (apertar e soltar) não cola.
    h.state_mut().ag.images.clear();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: Key::V, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
    let digitado = h.state().ag.images.clone();
    *crate::anexos::AREA_DE_TESTE.lock().unwrap() = None;

    assert_eq!(com_ctrl.len(), 1, "Ctrl+V anexa a imagem: {com_ctrl:?}");
    assert_eq!(sem_ctrl.len(), 1, "soltando o Ctrl antes: {sem_ctrl:?}");
    assert!(digitado.is_empty(), "digitar v não cola: {digitado:?}");

    // Ctrl+C com o ponteiro na miniatura copia a imagem.
    h.state_mut().ag.images = vec![dir.join("fonte.png").display().to_string()];
    h.run_steps(3);
    let centro = h.get_by_label("Imagem anexada fonte.png").rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(centro));
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Copy);
    h.step();
    let copiada = h.output().platform_output.commands.iter().find_map(|c| match c {
        egui::OutputCommand::CopyImage(i) => Some((i.size, i.pixels[0].to_array())),
        _ => None,
    });
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(copiada, Some(([4, 3], [200, 10, 20, 255])));
}
