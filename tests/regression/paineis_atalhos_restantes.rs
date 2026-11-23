// Atalhos padrão do T3 que faltavam (busca no projeto, guardar rascunho, concluir/desfazer, fila, painéis, número do PR): tecla real no app inteiro.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::Harness;

fn thread(id: &str, titulo: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1", "Alfa conversa"));
        app.threads.push(thread("t2", "Beta conversa"));
        app.open_thread("t1");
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

const MOD: Modifiers = Modifiers::COMMAND;

fn mod_mais(extra: Modifiers) -> Modifiers {
    Modifiers::COMMAND | extra
}

fn focar_compositor(h: &mut Harness<'static, Desktop>) {
    let id = egui::Id::new(crate::desktop::agentico::COMPOSER_ID);
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(2);
}

fn tirar_foco(h: &mut Harness<'static, Desktop>) {
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    h.run_steps(2);
}

#[test]
fn busca_no_projeto_abre_a_paleta_em_modo_conteudo() {
    let mut h = app();
    tecla(&mut h, Key::F, mod_mais(Modifiers::SHIFT));
    assert_eq!(h.state().t3.palette.as_ref().map(|p| p.query.as_str()), Some("?"), "mod+shift+f: projectSearch.toggle");
}

#[test]
fn guardar_rascunho_com_mod_s_e_recuperar_com_o_campo_vazio() {
    let mut h = app();
    h.state_mut().composer = "texto a guardar".into();
    tecla(&mut h, Key::S, MOD);
    assert!(h.state().composer.is_empty(), "mod+s guarda e limpa o campo");
    tecla(&mut h, Key::S, MOD);
    assert_eq!(h.state().composer, "texto a guardar", "mod+s com o campo vazio traz o rascunho de volta");
}

#[test]
fn concluir_a_thread_com_mod_shift_s_e_desfazer_com_mod_z() {
    let mut h = app();
    assert!(!h.state().threads.iter().find(|t| t.id == "t1").unwrap().settled);
    tecla(&mut h, Key::S, mod_mais(Modifiers::SHIFT));
    assert!(h.state().threads.iter().find(|t| t.id == "t1").unwrap().settled, "mod+shift+s: thread.settle");
    tirar_foco(&mut h);
    tecla(&mut h, Key::Z, MOD);
    assert!(!h.state().threads.iter().find(|t| t.id == "t1").unwrap().settled, "mod+z: thread.undo");
}

#[test]
fn mod_z_nao_desfaz_enquanto_se_digita_num_campo() {
    let mut h = app();
    tecla(&mut h, Key::S, mod_mais(Modifiers::SHIFT));
    focar_compositor(&mut h);
    tecla(&mut h, Key::Z, MOD);
    assert!(h.state().threads.iter().find(|t| t.id == "t1").unwrap().settled, "com foco no campo, mod+z é do campo (editableFocus)");
}

#[test]
fn editar_a_ultima_mensagem_da_fila_com_alt_seta_para_cima() {
    let mut h = app();
    h.state_mut().threads[0].queue.push(crate::threads::Queued { text: "primeira".into(), ..Default::default() });
    h.state_mut().threads[0].queue.push(crate::threads::Queued { text: "segunda".into(), ..Default::default() });
    h.state_mut().composer.clear();
    focar_compositor(&mut h);
    tecla(&mut h, Key::ArrowUp, Modifiers::ALT);
    assert_eq!(h.state().composer, "segunda", "alt+↑: thread.editQueuedMessage");
    assert_eq!(h.state().threads[0].queue.len(), 1);
}

#[test]
fn painel_da_thread_nova_aba_e_worktree_pelo_teclado() {
    let mut h = app();
    tecla(&mut h, Key::B, mod_mais(Modifiers::SHIFT));
    assert!(h.state().t3.diff_open, "mod+shift+b: threadPanel.toggle");
    tecla(&mut h, Key::B, mod_mais(Modifiers::SHIFT));
    assert!(!h.state().t3.diff_open);
    tecla(&mut h, Key::T, MOD);
    assert!(!h.state().t3.diff_open, "mod+t só vale com o painel direito aberto");
    h.state_mut().t3.diff_open = true;
    h.run_steps(2);
    let id = egui::Id::new("t3-aba-direita");
    let antes: Option<crate::desktop::paineis::AbaDireita> = h.ctx.data(|d| d.get_temp(id));
    tecla(&mut h, Key::T, MOD);
    let depois: Option<crate::desktop::paineis::AbaDireita> = h.ctx.data(|d| d.get_temp(id));
    assert_ne!(antes, depois, "mod+t: rightPanel.new passa para outra aba");
    let wt = h.state().t3.new_worktree;
    tecla(&mut h, Key::X, mod_mais(Modifiers::SHIFT));
    assert_ne!(h.state().t3.new_worktree, wt, "mod+shift+x: composer.workspace");
    h.state_mut().t3.diff_open = false;
    tecla(&mut h, Key::G, mod_mais(Modifiers::SHIFT));
    assert!(h.state().t3.diff_open, "mod+shift+g: composer.branch abre o painel de git");
    let aba: Option<crate::desktop::paineis::AbaDireita> = h.ctx.data(|d| d.get_temp(id));
    assert_eq!(aba, Some(crate::desktop::paineis::AbaDireita::Git));
}

#[test]
fn numero_do_pr_vem_do_endereco_da_thread() {
    assert_eq!(crate::desktop::atalhos_extra::numero_do_pr("https://github.com/x/y/pull/42"), Some(42));
    assert_eq!(crate::desktop::atalhos_extra::numero_do_pr("x/y#7"), Some(7));
    assert_eq!(crate::desktop::atalhos_extra::numero_do_pr(""), None);
    let mut h = app();
    h.state_mut().threads[0].watch_pr = "https://github.com/x/y/pull/42".into();
    tecla(&mut h, Key::K, mod_mais(Modifiers::SHIFT));
    let copiado: Option<String> = h.ctx.data(|d| d.get_temp(egui::Id::new("t3-ultimo-copiado")));
    assert_eq!(copiado.as_deref(), Some("42"), "mod+shift+k: pullRequest.copyNumber copia 42");
}

#[test]
fn terminal_dividir_na_vertical_com_mod_shift_d() {
    let mut h = app();
    h.state_mut().t3.term_open = true;
    h.state_mut().t3.abas.add(".");
    crate::desktop::atalhos_extra::marcar_terminal_focado(&h.ctx, true);
    tecla(&mut h, Key::D, mod_mais(Modifiers::SHIFT));
    assert!(h.state().t3.abas.split.is_some(), "mod+shift+d no terminal: terminal.splitVertical");
}
