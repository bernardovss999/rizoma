//! Testes de interface com cliques de verdade: barra lateral, atalhos de teclado e contas.

use super::*;

#[test]
fn renomeia_thread_pelo_menu_e_projeto_com_duplo_clique() {
    fn click(h: &mut Harness<'static, Desktop>, pos: egui::Pos2, button: egui::PointerButton) {
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos, button, pressed, modifiers: Default::default(),
            });
            h.run_steps(1);
        }
        h.run_steps(2);
    }
    // Dois cliques no mesmo quadro: cada `run_steps` avança o relógio do kittest (1/4 s), mais que o intervalo de duplo clique do egui.
    fn double_click(h: &mut Harness<'static, Desktop>, pos: egui::Pos2) {
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        for pressed in [true, false, true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            });
        }
        h.run_steps(3);
    }
    fn edit(h: &mut Harness<'static, Desktop>, text: &str, key: egui::Key) {
        h.input_mut().events.push(egui::Event::Text(text.into()));
        h.run_steps(1);
        h.input_mut().events.push(egui::Event::Key {
            key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default(),
        });
        h.run_steps(2);
        h.input_mut().events.push(egui::Event::Key {
            key, physical_key: None, pressed: false, repeat: false, modifiers: Default::default(),
        });
        h.run_steps(1);
    }

    let mut h = app(|app| app.threads.push(thread_in("", "Conversa original")));
    let thread = h.get_by_label("Conversa original").rect().center();
    click(&mut h, thread, egui::PointerButton::Secondary);
    h.get_by_label("Renomear").click();
    h.run_steps(3);
    edit(&mut h, "Título cancelado", egui::Key::Escape);
    assert_eq!(h.state().threads[0].title, "Conversa original");

    click(&mut h, thread, egui::PointerButton::Secondary);
    h.get_by_label("Renomear").click();
    h.run_steps(3);
    edit(&mut h, "Conversa renomeada", egui::Key::Enter);
    assert_eq!(h.state().threads[0].title, "Conversa renomeada");
    assert!(h.state().threads[0].titled);

    // "rizoma" aparece no grupo da barra lateral e no cabeçalho da conversa: o projeto é o da barra (mais à esquerda).
    let rect = h.get_all_by_label("rizoma").map(|n| n.rect()).min_by(|a, b| a.left().total_cmp(&b.left())).expect("projeto na barra lateral");
    let name = pos2(rect.left() + 50.0, rect.center().y);
    double_click(&mut h, name);
    assert!(h.state().t3.rename.is_some(), "o duplo clique no projeto não abriu a edição do nome");
    edit(&mut h, "Projeto renovado", egui::Key::Enter);
    assert_eq!(h.state().t3.project_titles.get("rizoma").map(String::as_str), Some("Projeto renovado"), "Enter não gravou o nome do projeto");
    h.get_by_label("Projeto renovado");
    assert_eq!(h.state().threads[0].project, "rizoma");
    assert!(h.state().t3.collapsed.is_empty(), "o duplo clique no projeto não pode recolher o grupo");

    // Duplo clique na thread: abre a edição do título e Enter grava.
    let row = h.get_all_by_label("Conversa renomeada").map(|n| n.rect()).min_by(|a, b| a.left().total_cmp(&b.left())).expect("thread na barra lateral");
    double_click(&mut h, pos2(row.left() + 40.0, row.center().y));
    assert!(h.state().t3.rename.is_some(), "o duplo clique na thread não abriu a edição do título");
    edit(&mut h, "Thread por duplo clique", egui::Key::Enter);
    assert_eq!(h.state().threads[0].title, "Thread por duplo clique");
}

#[test]
fn barra_lateral_abre_conversa_e_nova_thread_por_clique() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa da barra"));
    });
    assert!(h.state().current.is_none());
    h.get_by_label("Conversa da barra").click();
    h.run_steps(4);
    assert_eq!(h.state().current.as_deref(), Some("t-ui"));
    h.get_by_label("Nova thread").click();
    h.run_steps(4);
    assert!(h.state().current.is_none());
}

#[test]
fn arquivar_tira_da_lista_e_a_secao_arquivadas_devolve_por_clique() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa para arquivar"));
    });
    assert!(h.query_by_label("Conversa para arquivar").is_some());
    h.state_mut().mark_thread("t-ui", "fixar");
    h.run_steps(3);
    assert!(h.state().threads[0].pinned);
    h.state_mut().mark_thread("t-ui", "arquivar");
    h.run_steps(3);
    assert!(h.state().threads[0].archived && !h.state().threads[0].pinned, "arquivar desfixa");
    assert!(h.query_by_label("Conversa para arquivar").is_none(), "fora da lista lateral");
    h.get_by_label("Arquivadas").click();
    h.run_steps(3);
    assert!(h.query_by_label("Conversa para arquivar").is_some(), "dentro da seção Arquivadas");
    h.state_mut().mark_thread("t-ui", "desarquivar");
    h.run_steps(3);
    assert!(!h.state().threads[0].archived);
}

#[test]
fn trocar_atalho_pela_janela_vale_na_hora_e_recusa_conflito() {
    let mut h = app(|_| {});
    h.state_mut().t3.keys_open = true;
    h.run_steps(3);
    assert!(h.state().t3.keys_open, "a janela abre");
    h.get_all_by_label("Mudar").next().unwrap().click();
    h.run_steps(3);
    assert_eq!(h.state().t3.keys_capture.as_deref(), Some("commandPalette.toggle"));
    let key = |key: egui::Key, shift: bool| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers { ctrl: true, command: true, shift, ..Default::default() },
    };
    // Ctrl+N é da "Nova thread": recusa e continua esperando.
    h.input_mut().events.push(key(egui::Key::N, false));
    h.run_steps(3);
    assert!(h.state().t3.keys_note.contains("Nova thread"), "{}", h.state().t3.keys_note);
    assert!(h.state().t3.keys_capture.is_some());
    h.input_mut().events.push(key(egui::Key::Y, true));
    h.run_steps(3);
    assert!(h.state().t3.keys_capture.is_none());
    assert_eq!(h.state().t3.keys.key_for("commandPalette.toggle"), "mod+shift+y");
    // A tecla nova abre a paleta; a antiga (Ctrl+K) já não.
    h.state_mut().t3.keys_open = false;
    h.run_steps(2);
    h.input_mut().events.push(key(egui::Key::K, false));
    h.run_steps(3);
    assert!(!h.state().test_palette_open(), "o atalho antigo deixou de valer");
    h.input_mut().events.push(key(egui::Key::Y, true));
    h.run_steps(3);
    assert!(h.state().test_palette_open(), "o novo atalho abre a paleta");
}

#[test]
fn ctrl_u_abre_o_uso_como_no_t3_code() {
    let mut h = app(|_| {});
    assert!(matches!(h.state().page, Page::Home));
    h.input_mut().events.push(egui::Event::Key { key: egui::Key::U, physical_key: Some(egui::Key::U), pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(4);
    assert!(matches!(h.state().page, Page::Apps), "Ctrl+U leva ao Uso");
}

/// v0.2.7: o item "Uso" da barra lateral abre a gaveta à direita (não a página); "Ver detalhes" abre a página inteira.
#[test]
fn item_uso_da_barra_abre_a_gaveta_e_ver_detalhes_abre_a_pagina() {
    let mut h = app(|_| {});
    let uso = |h: &Harness<'static, Desktop>| h.get_all_by_label("Uso").map(|n| n.rect()).min_by(|a, b| a.left().total_cmp(&b.left())).expect("item Uso na barra");
    h.get_all_by_label("Uso").min_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(6);
    assert!(matches!(h.state().page, Page::Home), "clicar em Uso não leva direto para a página");
    assert_eq!(h.state().ag.overlay, Some(super::agentico::Overlay::Uso), "a gaveta de Uso abriu");
    let gaveta = h.get_by_label("Ver detalhes").rect();
    assert!(gaveta.left() > 640.0, "a gaveta fica à direita da janela");
    // Esc fecha.
    h.input_mut().events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: Some(egui::Key::Escape), pressed: true, repeat: false, modifiers: Default::default() });
    h.run_steps(4);
    assert!(h.state().ag.overlay.is_none(), "Esc fecha a gaveta");
    // De novo; o X fecha.
    let _ = uso(&h);
    h.get_all_by_label("Uso").min_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(6);
    assert!(h.state().ag.overlay.is_some());
    h.get_by_label("Fechar").click();
    h.run_steps(6);
    assert!(h.state().ag.overlay.is_none(), "o X fecha a gaveta");
    // "Ver detalhes" leva à página inteira e fecha a gaveta.
    h.get_all_by_label("Uso").min_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
    h.run_steps(6);
    h.get_by_label("Ver detalhes").click();
    h.run_steps(6);
    assert!(matches!(h.state().page, Page::Apps), "Ver detalhes abre a página de Uso");
    assert!(h.state().ag.overlay.is_none());
}

/// X4 (T3 `Sidebar.tsx`): F2 renomeia a thread aberta e Shift+F10 abre o menu dela, sem mouse.
#[test]
fn f2_renomeia_e_shift_f10_abre_o_menu_da_thread_aberta() {
    fn tecla(h: &mut Harness<'static, Desktop>, key: egui::Key, modifiers: egui::Modifiers) {
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
            h.run_steps(2);
        }
        h.run_steps(2);
    }
    let mut h = app(|app| {
        app.threads.push(thread_in("", "Conversa do teclado"));
        app.open_thread("t-ui");
    });
    assert!(h.state().t3.rename.is_none());
    tecla(&mut h, egui::Key::F2, egui::Modifiers::NONE);
    assert!(h.state().t3.rename.is_some(), "F2 não abriu a edição do nome da thread aberta");
    tecla(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().t3.rename.is_none());
    assert!(h.query_by_label("Fixar no topo do projeto").is_none(), "o menu não estava aberto");
    tecla(&mut h, egui::Key::F10, egui::Modifiers::SHIFT);
    h.run_steps(3);
    h.get_by_label("Fixar no topo do projeto");
    h.get_by_label("Renomear");
}

#[test]
fn f2_sem_thread_aberta_nao_faz_nada() {
    let mut h = app(|app| app.threads.push(thread_in("", "Fechada")));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: egui::Key::F2, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    assert!(h.state().t3.rename.is_none());
}

// Bug original (image-7): trocar de conta era um seletor escondido com "~/.claude" e e-mail mascarado; não havia remover.
#[test]
fn contas_do_claude_trocam_com_um_clique_adicionam_em_passos_e_removem_com_confirmacao() {
    let mut h = app(|app| {
        app.ag.accounts = crate::contas::normalize(vec![crate::contas::Account { id: "trabalho".into(), name: "Trabalho".into(), dir: "C:/rizoma-teste/trabalho".into() }]);
        app.ag.overlay = Some(super::agentico::Overlay::Uso);
    });
    h.run_steps(4);
    assert!(h.query_by_label_contains("~/.claude").is_none(), "o caminho cru não aparece");
    h.get_by_label("Conta Principal");
    h.get_by_label("Conta Trabalho").click();
    h.run_steps(4);
    assert_eq!(h.state().ag.account, "trabalho", "um clique troca a conta");
    // Adicionar conta: passo 1 (nome) e passo 2 (como paga), com voltar e cancelar.
    h.get_by_label("Adicionar conta").click();
    h.run_steps(3);
    h.get_by_label_contains("passo 1 de 3");
    h.input_mut().events.push(egui::Event::Text("Pessoal".into()));
    h.run_steps(2);
    h.get_by_label("Continuar").click();
    h.run_steps(3);
    h.get_by_label_contains("passo 2 de 3");
    h.get_by_label("Assinatura (Pro ou Max)");
    h.get_by_label("Voltar").click();
    h.run_steps(3);
    h.get_by_label_contains("passo 1 de 3");
    h.get_by_label("Cancelar").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("passo 1 de 3").is_none(), "cancelar fecha o passo a passo");
    // Remover: volta para a Principal, passa o mouse na Trabalho, Remover e confirma.
    h.get_by_label("Conta Principal").click();
    h.run_steps(3);
    assert_eq!(h.state().ag.account, "padrao");
    h.get_by_label("Conta Trabalho").hover();
    h.run_steps(2);
    h.get_by_label("Remover").click();
    h.run_steps(3);
    h.get_by_label_contains("Remover “Trabalho” do Rizoma?");
    assert_eq!(h.state().ag.accounts.len(), 2, "nada sai antes de confirmar");
    h.get_all_by_label("Remover").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(h.state().ag.accounts.len(), 1, "só a Principal fica");
}
