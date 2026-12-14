// Atalhos padrão do T3 que faltavam (busca no projeto, guardar rascunho, concluir/desfazer, fila, painéis, número do PR): tecla real no app inteiro.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};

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
    // v0.2.2: a edição abre no balão da fila (como o T3); antes a mensagem ia para o compositor e saía da fila, o que
    // apagava o rascunho e os anexos.
    assert!(h.state().ag.queue_edits.contains_key("t1"), "alt+↑: thread.editQueuedMessage");
    assert!(h.query_by_label("Salvar edição").is_some());
    assert!(h.query_by(|n| n.role() == egui::accesskit::Role::MultilineTextInput && n.value().as_deref() == Some("segunda")).is_some(), "a última da fila é a editada");
    assert!(h.state().composer.is_empty());
    assert_eq!(h.state().threads[0].queue.len(), 2);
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

#[test]
fn teclas_da_previa_mudam_zoom_e_focam_o_endereco() {
    let mut h = app();
    // A prévia só recebe as teclas com o painel direito aberto na aba Prévia e sem campo de texto focado.
    tecla(&mut h, Key::J, mod_mais(Modifiers::SHIFT));
    tirar_foco(&mut h);
    let pasta = h.state().cwd.clone();
    let zoom = |h: &Harness<'static, Desktop>| crate::desktop::paineis::zoom_da_previa(&h.ctx, &pasta);
    assert_eq!(zoom(&h), 100);
    tecla(&mut h, Key::Equals, MOD);
    assert!(zoom(&h) > 100, "mod+=: preview.zoomIn");
    tecla(&mut h, Key::Minus, MOD);
    assert_eq!(zoom(&h), 100, "mod+-: preview.zoomOut");
    tecla(&mut h, Key::Equals, MOD);
    tecla(&mut h, Key::Num0, MOD);
    assert_eq!(zoom(&h), 100, "mod+0: preview.resetZoom");
    tecla(&mut h, Key::L, MOD);
    h.run_steps(2);
    let foco = h.ctx.memory(|m| m.has_focus(egui::Id::new("t3-previa-url")));
    assert!(foco, "mod+l: preview.focusUrl foca o endereço");
}

#[test]
fn nova_thread_sem_projeto_com_mod_alt_n() {
    let mut h = app();
    tecla(&mut h, Key::N, mod_mais(Modifiers::ALT));
    assert!(h.state().current.is_none(), "mod+alt+n: chat.newWithoutProject abre a conversa nova");
    assert!(h.state().project.is_empty(), "sem projeto");
}

#[test]
fn seletor_de_modelo_abre_com_mod_shift_m_e_mod_shift_e() {
    let mut h = app();
    tecla(&mut h, Key::N, MOD); // tela de conversa nova: é onde o seletor existe
    clis(&mut h); // o seletor de modelo só existe com um CLI de agente, e o runner do CI não tem nenhum instalado
    h.run_steps(3);
    assert!(!egui::Popup::is_any_open(&h.ctx));
    tecla(&mut h, Key::M, mod_mais(Modifiers::SHIFT));
    assert!(egui::Popup::is_any_open(&h.ctx), "mod+shift+m: modelPicker.toggle abre o seletor");
}

fn catalogo(ids: &[&str]) -> crate::t3::models::Catalog {
    crate::t3::models::Catalog {
        provider: crate::sessions::Provider::ClaudeCode,
        models: ids.iter().map(|i| crate::t3::models::ModelOption { id: (*i).into(), label: (*i).into(), efforts: vec![], default_effort: None, model_provider: None }).collect(),
        default_model: None,
        default_effort: None,
        efforts: vec![],
        source: "teste".into(),
    }
}

fn clis(h: &mut Harness<'static, Desktop>) {
    let cli = |l: &str| crate::harness::Harness { label: l.into(), delivery: crate::harness::Delivery::Cli { exe: "x".into(), style: crate::harness::Style::Claude } };
    h.state_mut().harnesses = vec![cli("Claude Code"), cli("Codex")];
    h.state_mut().target = Some(Target::Cli { label: "Claude Code".into() });
    h.state_mut().t3.inserir_catalogo("Claude Code", catalogo(&["alfa", "beta", "gama"]));
    h.state_mut().t3.inserir_catalogo("Codex", catalogo(&["delta"]));
}

// modelPicker.jump.N: com o seletor aberto, mod+2 escolhe o segundo modelo (e não pula para a thread 2).
#[test]
fn mod_2_no_seletor_aberto_escolhe_o_segundo_modelo() {
    let mut h = app();
    tecla(&mut h, Key::N, MOD);
    clis(&mut h);
    h.run_steps(3);
    tecla(&mut h, Key::M, mod_mais(Modifiers::SHIFT));
    assert!(egui::Popup::is_any_open(&h.ctx));
    tecla(&mut h, Key::Num2, MOD);
    assert_eq!(h.state().t3.model, "beta");
    assert!(h.state().current.is_none(), "não saltou para a thread 2");
}

// modelPicker.nextProvider / previousProvider: mod+shift+↓/↑ com o seletor aberto trocam o CLI da conversa nova.
#[test]
fn mod_shift_setas_no_seletor_trocam_de_provedor() {
    let mut h = app();
    tecla(&mut h, Key::N, MOD);
    clis(&mut h);
    h.run_steps(3);
    tecla(&mut h, Key::M, mod_mais(Modifiers::SHIFT));
    tecla(&mut h, Key::ArrowDown, mod_mais(Modifiers::SHIFT));
    assert!(matches!(&h.state().target, Some(Target::Cli { label }) if label == "Codex"));
    tecla(&mut h, Key::ArrowUp, mod_mais(Modifiers::SHIFT));
    assert!(matches!(&h.state().target, Some(Target::Cli { label }) if label == "Claude Code"));
}

// useProactivePanels / useOpenPanelPullRequestUrl: ao ligar um PR à conversa aberta o painel direito abre no PR; uma conversa já ligada ao abrir não abre sozinha; fechado pela pessoa, fica fechado.
#[test]
fn painel_abre_sozinho_quando_a_conversa_ganha_um_pr() {
    let mut h = app();
    h.run_steps(3);
    assert!(!h.state().t3.diff_open);
    h.state_mut().threads[0].watch_pr = "https://github.com/o/r/pull/42".into();
    h.run_steps(4);
    assert!(h.state().t3.diff_open, "abriu o painel");
    let aba: Option<crate::desktop::paineis::AbaDireita> = h.ctx.data(|d| d.get_temp(egui::Id::new("t3-aba-direita")));
    assert_eq!(aba, Some(crate::desktop::paineis::AbaDireita::Prs));
    let estado = crate::desktop::paineis::estado_pr_para_teste(&h.ctx);
    assert_eq!(estado, Some(42), "o detalhe do PR 42 está selecionado");
    h.state_mut().t3.diff_open = false;
    h.run_steps(4);
    assert!(!h.state().t3.diff_open, "fechado pela pessoa, não reabre");
}

#[test]
fn conversa_ja_ligada_a_um_pr_nao_abre_o_painel_ao_ser_aberta() {
    let mut h = app();
    h.state_mut().threads[1].watch_pr = "https://github.com/o/r/pull/7".into();
    h.state_mut().open_thread("t2");
    h.run_steps(4);
    assert!(!h.state().t3.diff_open);
}

fn com_turno_rodando(h: &mut Harness<'static, Desktop>) -> std::sync::mpsc::Sender<crate::sessions::Event> {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session: None, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.run_steps(2);
    tx
}

// thread.steerQueuedMessage (mod+shift+enter): com o turno rodando, a próxima da fila orienta o agente.
#[test]
fn mod_shift_enter_pega_a_proxima_da_fila_para_orientar() {
    let mut h = app();
    let _tx = com_turno_rodando(&mut h);
    // v0.2.2: a mensagem não passa mais pelo compositor (apagava o rascunho) e só sai da fila se for enviada, por isso
    // o turno precisa de uma sessão que aceite orientação.
    let pasta = std::env::temp_dir().join(format!("rizoma-atalho-orientar-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("estado.json"), r#"{"approval":null,"can_steer":true,"done":false}"#).unwrap();
    let session = crate::runner::attach(&pasta, || {});
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !session.can_steer() && std::time::Instant::now() < limite {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.state_mut().runs.get_mut("t1").unwrap().session = Some(session);
    h.state_mut().threads[0].messages.push(crate::threads::Message { role: crate::threads::Role::Agent, ..Default::default() });
    h.state_mut().threads[0].queue.push(crate::threads::Queued { text: "primeira".into(), ..Default::default() });
    h.state_mut().threads[0].queue.push(crate::threads::Queued { text: "segunda".into(), ..Default::default() });
    h.state_mut().composer.clear();
    tecla(&mut h, Key::Enter, mod_mais(Modifiers::SHIFT));
    let orientacao = h.state().threads[0].messages.last().unwrap().pending_orientation.clone();
    let (composer, restantes) = (h.state().composer.clone(), h.state().threads[0].queue.len());
    drop(h);
    let _ = std::fs::remove_dir_all(&pasta);
    assert_eq!(orientacao.as_deref(), Some("primeira"));
    assert!(composer.is_empty());
    assert_eq!(restantes, 1);
}

// composer.sendAlternate (mod+enter): só vale com o compositor focado e o turno rodando; sem turno, a tecla não orienta.
#[test]
fn mod_enter_com_turno_rodando_orienta_e_sem_turno_nao() {
    let mut h = app();
    let _tx = com_turno_rodando(&mut h);
    h.state_mut().composer = "mude o rumo".into();
    focar_compositor(&mut h);
    let ctx = h.state().contexto_de_atalhos(&h.ctx);
    assert!(ctx.contains("turnRunning") && ctx.contains("composerFocus"));
    h.state_mut().runs.clear();
    h.run_steps(3);
    focar_compositor(&mut h);
    let ctx = h.state().contexto_de_atalhos(&h.ctx);
    assert!(!ctx.contains("turnRunning"), "sem turno rodando o atalho não casa");
}

// usage.period.* (mod+shift+1-4) na página de uso: troca o período do histórico; fora da página não faz nada.
#[test]
fn mod_shift_1_a_4_trocam_o_periodo_na_pagina_de_uso() {
    let mut h = app();
    tecla(&mut h, Key::Num3, mod_mais(Modifiers::SHIFT));
    assert_eq!(h.state().ex.period, 1usize, "fora da página de uso nada muda");
    tecla(&mut h, Key::U, MOD);
    tirar_foco(&mut h);
    assert!(matches!(h.state().page, Page::Apps));
    for (tecla_n, esperado) in [(Key::Num1, 0), (Key::Num2, 1), (Key::Num3, 2), (Key::Num4, 3)] {
        tecla(&mut h, tecla_n, mod_mais(Modifiers::SHIFT));
        assert_eq!(h.state().ex.period, esperado);
    }
}

#[test]
fn f6_e_shift_f6_andam_pelas_areas_da_tela() {
    let mut h = app();
    tirar_foco(&mut h);
    tecla(&mut h, Key::F6, Modifiers::NONE);
    let primeira = h.state().t3.foco.area;
    assert!(primeira.is_some(), "F6 entra numa área");
    tecla(&mut h, Key::F6, Modifiers::NONE);
    let segunda = h.state().t3.foco.area;
    assert_ne!(primeira, segunda, "F6 de novo muda de área");
    tecla(&mut h, Key::F6, Modifiers::SHIFT);
    assert_eq!(h.state().t3.foco.area, primeira, "Shift+F6 volta");
}
