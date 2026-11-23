// Atalhos padrão do T3 que não faziam nada (painel direito, prévia, terminal dividir/novo/fechar, modo): tecla real no app inteiro.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::Harness;

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(6);
    h
}

fn tecla(h: &mut Harness<'static, Desktop>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn cmd(extra: Modifiers) -> Modifiers {
    Modifiers::COMMAND | extra
}

#[test]
fn painel_direito_e_previa_pelo_teclado() {
    let mut h = app();
    assert!(!h.state().t3.diff_open);
    tecla(&mut h, Key::B, cmd(Modifiers::ALT));
    assert!(h.state().t3.diff_open, "mod+alt+b abre o painel direito");
    tecla(&mut h, Key::W, cmd(Modifiers::NONE));
    assert!(!h.state().t3.diff_open, "mod+w fecha o painel direito");
    tecla(&mut h, Key::J, cmd(Modifiers::SHIFT));
    assert!(h.state().t3.diff_open, "mod+shift+j abre a prévia");
    let aba: Option<crate::desktop::paineis::AbaDireita> = h.ctx.data(|d| d.get_temp(egui::Id::new("t3-aba-direita")));
    assert_eq!(aba, Some(crate::desktop::paineis::AbaDireita::Previa));
    tecla(&mut h, Key::J, cmd(Modifiers::SHIFT));
    assert!(!h.state().t3.diff_open, "mod+shift+j de novo fecha");
}

#[test]
fn modo_planejar_alterna_com_mod_shift_a() {
    let mut h = app();
    let antes = h.state().t3.mode.clone();
    tecla(&mut h, Key::A, cmd(Modifiers::SHIFT));
    assert_ne!(h.state().t3.mode, antes);
    tecla(&mut h, Key::A, cmd(Modifiers::SHIFT));
    assert_eq!(h.state().t3.mode, antes);
}

#[test]
fn terminal_dividir_novo_e_fechar_so_com_o_terminal_focado() {
    let mut h = app();
    // Sem foco no terminal, mod+d é o diff do T3.
    tecla(&mut h, Key::D, cmd(Modifiers::NONE));
    assert!(h.state().t3.diff_open, "mod+d fora do terminal mostra o diff");
    tecla(&mut h, Key::D, cmd(Modifiers::NONE));
    assert!(!h.state().t3.diff_open);
    // Com o terminal aberto e focado, mod+d divide, mod+n abre aba e mod+w fecha.
    h.state_mut().t3.term_open = true;
    h.state_mut().t3.abas.add(".");
    let marcar = |h: &Harness<'static, Desktop>| crate::desktop::atalhos_extra::marcar_terminal_focado(&h.ctx, true);
    marcar(&h);
    tecla(&mut h, Key::D, cmd(Modifiers::NONE));
    assert!(h.state().t3.abas.split.is_some(), "mod+d no terminal divide");
    assert_eq!(h.state().t3.abas.tabs.len(), 2);
    assert!(!h.state().t3.diff_open, "e não mexe no diff");
    marcar(&h);
    tecla(&mut h, Key::N, cmd(Modifiers::NONE));
    assert_eq!(h.state().t3.abas.tabs.len(), 3, "mod+n no terminal abre uma aba");
    marcar(&h);
    tecla(&mut h, Key::W, cmd(Modifiers::NONE));
    assert_eq!(h.state().t3.abas.tabs.len(), 2, "mod+w no terminal fecha a aba");
}
