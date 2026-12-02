//! Testes de interface com cliques de verdade: o app inteiro roda no `egui_kittest`, os botões são achados pelo rótulo
//! de acessibilidade (AccessKit) e clicados com o ponteiro simulado, quadro a quadro. Antes da v0.0.10 a interface só
//! era conferida por capturas de tela.

use super::*;
use crate::ledger::{Prices, Row, Tokens};

#[path = "../../tests/regression/perguntar_varias_perde_a_segunda.rs"]
mod perguntar_varias_perde_a_segunda;
#[path = "../../tests/regression/git_travado_segura_o_turno_seguinte.rs"]
mod git_travado_segura_o_turno_seguinte;
#[path = "../../tests/regression/parar_antes_do_cli_abrir_nao_para.rs"]
mod parar_antes_do_cli_abrir_nao_para;
#[path = "../../tests/regression/turno_espera_o_ponto_de_restauracao_sem_fim.rs"]
mod turno_espera_o_ponto_de_restauracao_sem_fim;
#[path = "../../tests/regression/aviso_do_ponto_de_restauracao_some.rs"]
mod aviso_do_ponto_de_restauracao_some;
#[path = "../../tests/regression/aviso_do_cli_com_titulo_errado.rs"]
mod aviso_do_cli_com_titulo_errado;
#[path = "../../tests/regression/varias_ias_com_t3_json_e_anexos.rs"]
mod varias_ias_com_t3_json_e_anexos;
#[path = "../../tests/regression/continuar_com_esta_deixa_agente_rodando.rs"]
mod continuar_com_esta_deixa_agente_rodando;
#[path = "../../tests/regression/worktree_de_outro_projeto.rs"]
mod worktree_de_outro_projeto;
#[path = "../../tests/regression/digito_no_compositor_marca_opcao.rs"]
mod digito_no_compositor_marca_opcao;
#[path = "../../tests/regression/habilidades_lidas_na_janela.rs"]
mod habilidades_lidas_na_janela;
#[path = "../../tests/regression/leitura_do_git_trava_o_commit.rs"]
mod leitura_do_git_trava_o_commit;
#[path = "../../tests/regression/tarefa_em_segundo_plano_que_cai_trava_a_janela_de_escolha.rs"]
mod tarefa_em_segundo_plano_que_cai_trava_a_janela_de_escolha;
use egui_kittest::{Harness, kittest::Queryable};
use std::time::Duration;

fn app(setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
    app_sized(vec2(1280.0, 850.0), setup)
}

fn app_sized(size: Vec2, setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
    let mut harness = Harness::builder().with_size(size).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    setup(harness.state_mut());
    harness.run_steps(6);
    harness
}

fn thread_in(cwd: &str, title: &str) -> Thread {
    let raw = serde_json::json!({
        "id": "t-ui", "title": title, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [{"role": "user", "text": "pedido de teste", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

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

/// Roda quadros até `done` valer, dando tempo às leituras em segundo plano.
fn until(h: &mut Harness<'static, Desktop>, what: &str, mut done: impl FnMut(&mut Harness<'static, Desktop>) -> bool) {
    // Espera pelo estado, não por um número fixo de quadros: com a máquina carregada o git real passa de 60 s.
    let limite = std::time::Instant::now() + Duration::from_secs(180);
    while std::time::Instant::now() < limite {
        h.run_steps(2);
        if done(h) {
            return;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    panic!("a interface não chegou a: {what}");
}

/// Rola a página com a roda do mouse (o ponteiro no meio da janela) até o rótulo ficar inteiro na tela.
fn wheel_until_visible(h: &mut Harness<'static, Desktop>, label: &str) {
    for _ in 0..40 {
        let rect = h.get_by_label(label).rect();
        if rect.min.y > 60.0 && rect.max.y < 790.0 {
            return;
        }
        let down = rect.min.y > 790.0;
        let input = h.input_mut();
        input.events.push(egui::Event::PointerMoved(pos2(640.0, 430.0)));
        input.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, if down { -240.0 } else { 240.0 }), modifiers: Default::default() });
        h.run_steps(3);
    }
    panic!("{label} não ficou visível rolando a página");
}

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn temp_repo() -> std::path::PathBuf {
    // O contador separa dois repositórios criados no mesmo milissegundo (testes em paralelo).
    static SEQUENCIA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let sequencia = SEQUENCIA.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rizoma-ui-git-{}-{}-{sequencia}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    for args in [
        vec!["init", "-q", "-b", "main"],
        vec!["config", "user.email", "teste@rizoma.local"],
        vec!["config", "user.name", "Teste"],
        vec!["config", "commit.gpgsign", "false"],
        vec!["config", "core.hooksPath", if cfg!(windows) { "NUL" } else { "/dev/null" }],
    ] {
        git(&dir, &args);
    }
    std::fs::write(dir.join("a.txt"), "um\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "inicio"]);
    dir
}

/// Repositório cujo `git add` passa pelo filtro `clean` (um `git add` lento ou que falha, de verdade).
fn repo_com_filtro(clean: &str) -> std::path::PathBuf {
    let dir = temp_repo();
    std::fs::write(dir.join("b.dat"), "dois\n").unwrap();
    std::fs::write(dir.join(".gitattributes"), "*.dat filter=teste\n").unwrap();
    git(&dir, &["config", "filter.teste.clean", clean]);
    git(&dir, &["config", "filter.teste.required", "true"]);
    dir
}

/// Filtro que segura o `git add` até o arquivo `liberar` existir (no máximo 2 min).
fn filtro_preso(liberar: &std::path::Path) -> String {
    format!("i=0; while [ ! -f '{}' ] && [ $i -lt 600 ]; do sleep 0.2; i=$((i+1)); done; cat", liberar.to_string_lossy().replace('\\', "/"))
}

/// Conversa de um CLI cujo executável não existe: o turno chega até a abertura do processo e para ali.
fn conversa_cli(id: &str, cwd: &std::path::Path) -> Thread {
    let raw = serde_json::json!({
        "id": id, "title": id, "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"},
        "cwd": cwd.to_string_lossy(), "access": "edit", "mode": "create", "messages": [],
    });
    serde_json::from_value(raw).unwrap()
}

fn cli_falso(label: &str) -> crate::harness::Harness {
    crate::harness::Harness {
        label: label.into(),
        delivery: crate::harness::Delivery::Cli { exe: std::env::temp_dir().join("rizoma-nao-existe.exe"), style: crate::harness::Style::Claude },
    }
}

/// Manda um pedido para a conversa `index` sem passar pelo compositor.
fn despachar(h: &mut Harness<'static, Desktop>, index: usize) {
    let ctx = h.ctx.clone();
    h.state_mut().dispatch_turn(&ctx, index, "responda apenas OK".into(), Vec::new(), Vec::new());
}

#[test]
fn clique_em_commit_e_pr_faz_o_commit_de_verdade() {
    let repo = temp_repo();
    std::fs::write(repo.join("nota.txt"), "nova\n").unwrap();
    let cwd = repo.to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa de teste"));
        app.open_thread("t-ui");
    });
    h.get_by_label("Commit e PR").click();
    until(&mut h, "a lista de alterações", |h| h.query_by_label_contains("Alterações (1)").is_some());
    assert!(h.query_by_label("nota.txt").is_some(), "o arquivo novo aparece na lista");
    h.state_mut().test_git_subject("Adiciona nota de teste");
    h.run_steps(2);
    h.get_by_label("Commit").click();
    until(&mut h, "o commit feito", |h| h.state().test_git_note().contains("feito"));
    assert_eq!(git(&repo, &["log", "-1", "--format=%s"]), "Adiciona nota de teste");
    assert!(git(&repo, &["status", "--porcelain"]).is_empty(), "nada ficou para trás");
    let thread = &h.state().threads[0];
    assert!(thread.messages.last().is_some_and(|m| m.role == crate::threads::Role::Note && m.text.contains("Commit")), "a conversa registra o commit");
    // O app lê o Git da pasta em segundo plano: fecha o app e espera essas leituras soltarem os arquivos.
    drop(h);
    let removed = crate::gitops::remove_tree(&repo, Duration::from_secs(5));
    assert!(!repo.exists(), "a pasta do teste ficou no temp: {removed:?}");
}

#[test]
fn clique_nas_permissoes_desliga_o_mcp_so_desta_conversa() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa MCP"));
        app.open_thread("t-ui");
    });
    // v0.1.4 (pedido do Bernardo): os MCP do usuário vêm ligados; antes o padrão era o modo enxuto.
    assert!(h.state().t3.mcp, "os MCP do usuário vêm ligados");
    h.get_by_label("Só leitura").click();
    h.run_steps(4);
    h.get_by_label("Usar os MCP do Claude").click();
    h.run_steps(4);
    assert!(!h.state().t3.mcp);
    assert!(!h.state().threads[0].mcp, "gravado na conversa");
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
fn matriz_de_uso_mostra_contas_e_abre_a_quebra_do_modelo_por_clique() {
    let today = crate::ledger::local_day(crate::threads::now_ms() as i64, crate::ledger::local_offset_secs());
    let t = |out: u64| Tokens { uncached: 1_000, cache_read: 90_000, cache_write: 9_000, output: out, requests: 3, ..Default::default() };
    let rows = vec![
        Row { day: today.clone(), host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "sdk-cli".into(), tokens: t(2_000) },
        Row { day: today.clone(), host: "PC".into(), account: "Trabalho".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "cli".into(), tokens: t(500) },
        Row { day: today, host: "NOTE".into(), account: "Codex".into(), provider: "codex".into(), model: "gpt-6.2-sol".into(), surface: "codex_exec".into(), tokens: t(100) },
    ];
    let prices = Prices::from_litellm(r#"{"claude-sonnet-5-5":{"input_cost_per_token":0.000003,"output_cost_per_token":0.000015,"cache_read_input_token_cost":0.0000003,"cache_creation_input_token_cost":0.00000375}}"#);
    let mut h = app(|app| {
        app.test_history(rows, prices);
        app.page = Page::Apps;
    });
    h.run_steps(4);
    // v0.2.1 (mudança de propósito): a matriz por conta virou a visão geral do `UsagePage` do T3; as contas do Claude
    // foram para Configurações › Provedores. Continua: modelos com nome amigável, um por linha, e o sem preço é dito.
    let ctx = h.ctx.clone();
    h.state_mut().escolher_metrica_do_uso(&ctx, 0);
    h.run_steps(4);
    assert!(h.query_by_label("Por modelo").is_some());
    assert!(h.query_by_label_contains("Claude Code · US$").is_some() && h.query_by_label_contains("Codex · US$").is_some(), "um provedor por linha");
    assert!(h.query_by_label_contains("Sonnet 5.5 · ").is_some(), "modelo com nome amigável");
    assert!(h.query_by_label_contains("· sem preço").is_some(), "modelo sem preço é dito, não inventado");
}

// ----- v0.0.12 -----

#[test]
fn clique_passa_a_conversa_para_outro_provedor_levando_o_historico() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa para passar");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Fiz a primeira parte.".into(), ok: Some(true), ..Default::default() });
        t.session = Some("sessao-claude".into());
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    let other = h.state().harnesses.iter().map(|x| x.label.clone()).find(|l| l != "Claude Code" && super::inicio::provider_of(l).is_some());
    let Some(other) = other else {
        eprintln!("sem outro CLI instalado: teste de troca não se aplica");
        return;
    };
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Claude Code").click();
    h.run_steps(4);
    h.get_by_label(&other).click();
    h.run_steps(4);
    let t = &h.state().threads[0];
    assert_eq!(t.target.label(), other);
    assert_eq!(t.session, None, "a sessão do provedor anterior não é retomada");
    assert!(t.notice_next.contains("[Pessoa]\npedido de teste") && t.notice_next.contains("Fiz a primeira parte."), "{}", t.notice_next);
    assert!(t.messages.last().is_some_and(|m| m.text.starts_with("Conversa passada de Claude Code")));
}

#[test]
fn sugestao_de_guardar_aparece_depois_de_entrega_e_some_com_agora_nao() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa com entrega");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Mudei o menu.".into(), ok: Some(true), files: vec!["menu.css".into()], ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    assert!(h.query_by_label("Guardar o resultado desta conversa na memória do projeto?").is_some());
    h.get_by_label("Agora não").click();
    h.run_steps(4);
    assert!(h.query_by_label("Guardar o resultado desta conversa na memória do projeto?").is_none());
}

#[test]
fn notas_relacionadas_aparecem_ao_digitar_e_o_clique_anexa() {
    let root = std::env::temp_dir().join(format!("rizoma-ui-busca-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(root.join("vault")).unwrap();
    std::fs::create_dir_all(root.join("mem")).unwrap();
    std::fs::write(root.join("vault/padaria.md"), "# Padaria Sabor\nSite da padaria com pedidos pelo WhatsApp e integração com WhatsApp Business.").unwrap();
    std::fs::write(root.join("vault/oficina.md"), "# Oficina\nRevisões e peças.").unwrap();
    let index = crate::busca::Index::build(None, &[(crate::busca::Origin::Obsidian, root.join("vault")), (crate::busca::Origin::Memory, root.join("mem"))], &mut |_, _| {});
    let mut h = app(|app| {
        app.cb.index = Some(std::sync::Arc::new(index));
        app.composer = "Melhore a integração do WhatsApp no site da padaria".into();
    });
    h.run_steps(60);
    let chip = h.get_by_label("+ Padaria Sabor");
    chip.click();
    // A nota é lida em segundo plano: o contexto chega alguns quadros depois do clique.
    until(&mut h, "a nota virar contexto", |h| !h.state().contexts.is_empty());
    assert!(h.state().contexts.iter().any(|c| c.title == "Padaria Sabor" && c.text.contains("WhatsApp Business")), "a nota virou contexto do pedido");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn configurar_o_projeto_por_clique_vale_para_a_conversa_nova() {
    let mut h = app(|app| {
        app.project = "rizoma".into();
    });
    h.state_mut().open_project_settings(&egui::Context::default(), "rizoma");
    h.run_steps(4);
    assert!(h.query_by_label("Configurar o projeto").is_some());
    wheel_until_visible(&mut h, "Carregar os MCP do usuário");
    h.get_by_label("Carregar os MCP do usuário").click();
    h.run_steps(2);
    wheel_until_visible(&mut h, "Salvar");
    h.get_by_label("Salvar").click();
    h.run_steps(6);
    // v0.1.4: os MCP vêm ligados; o clique desliga no projeto (antes ligava a partir do modo enxuto).
    assert_eq!(h.state().project_config("rizoma").mcp, Some(false));
    assert!(!h.state().t3.mcp, "a conversa nova já nasce com a configuração do projeto");
}

#[test]
fn previa_sem_index_html_explica_o_que_configurar() {
    let cwd = std::env::temp_dir().join(format!("rizoma-ui-previa-{}", std::process::id()));
    std::fs::create_dir_all(&cwd).unwrap();
    let dir = cwd.to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&dir, "Site sem index"));
        app.open_thread("t-ui");
    });
    // Desde 19/11 a Prévia fica no menu "…" do cabeçalho, como no T3.
    h.get_by_label("Mais ações").click();
    h.run_steps(4);
    h.get_by_label("Prévia").click();
    until(&mut h, "o aviso da prévia", |h| h.query_by_label_contains("Não achei index.html").is_some());
    drop(h);
    let _ = std::fs::remove_dir_all(&cwd);
}

#[test]
fn previa_interativa_sem_index_html_explica_o_que_configurar() {
    let cwd = std::env::temp_dir().join(format!("rizoma-ui-previa-interativa-{}", std::process::id()));
    std::fs::create_dir_all(&cwd).unwrap();
    let dir = cwd.to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&dir, "Site sem index"));
        app.open_thread("t-ui");
    });
    // Desde 19/11 a Abrir interativa fica no menu "…" do cabeçalho, como no T3.
    h.get_by_label("Mais ações").click();
    h.run_steps(4);
    h.get_by_label("Abrir interativa").click();
    until(&mut h, "mensagem da prévia interativa", |h| h.query_by_label_contains("Não achei index.html").is_some());
    drop(h);
    // Limpeza: no Windows um vigia em segundo plano ainda pode segurar a pasta ("arquivo em uso", código 32); tenta de novo
    // por até 5 s e, se ainda assim não soltar, deixa a pasta temporária para o sistema (a asserção do teste já passou).
    for _ in 0..50 {
        if std::fs::remove_dir_all(&cwd).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ----- loop de 19/11: bifurcar, fixar e arquivar -----

#[test]
fn clique_em_bifurcar_abre_conversa_nova_com_o_historico_ate_a_mensagem() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa para bifurcar");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Primeira entrega.".into(), ok: Some(true), ..Default::default() });
        t.messages.push(crate::threads::Message { role: crate::threads::Role::User, text: "segundo pedido".into(), ok: Some(true), ..Default::default() });
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Segunda entrega.".into(), ok: Some(true), ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    // Os botões "Bifurcar" aparecem um por resposta; o primeiro é o da "Primeira entrega".
    h.get_all_by_label("Bifurcar").next().unwrap().click();
    h.run_steps(4);
    assert_eq!(h.state().threads.len(), 2, "a original fica e nasce uma nova");
    let fork = &h.state().threads[1];
    assert_eq!(h.state().current.as_deref(), Some(fork.id.as_str()), "a nova conversa fica aberta");
    assert_eq!(fork.forked_from, "t-ui");
    assert!(fork.notice_next.contains("Primeira entrega.") && !fork.notice_next.contains("Segunda entrega."));
    assert_eq!(h.state().threads[0].messages.len(), 4, "a original não muda");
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

/// A nota do Google Drive era lida na thread da janela ao clicar (AppHang de 19/11/2026 08:40): agora a leitura lenta
/// não segura o clique nem os quadros, e o contexto chega depois.
#[test]
fn nota_lenta_do_drive_nao_trava_a_janela() {
    let mut h = app(|_| {});
    let ctx = h.ctx.clone();
    let found = crate::busca::Found { origin: crate::busca::Origin::Memory, rel: "lenta.md".into(), path: "G:/lenta.md".into(), title: "Lenta".into(), score: 1.0, matched: 1 };
    // A leitura só termina quando o teste libera; sem medir tempo de parede (oscila sob carga). Se o clique ou os
    // quadros esperassem o disco, a espera de 20 s estouraria e o contexto já existiria no `assert` abaixo.
    let (liberar, espera) = std::sync::mpsc::channel::<()>();
    h.state_mut().attach_note_with(&ctx, found, "", move |found| {
        let _ = espera.recv_timeout(Duration::from_secs(20));
        Some(Context { title: found.title.clone(), source: "AI Memory / lenta.md".into(), text: "texto".into() })
    });
    h.run_steps(3);
    assert!(h.state().contexts.is_empty(), "a nota ainda não foi lida (o clique e os quadros não esperam o disco)");
    liberar.send(()).unwrap();
    until(&mut h, "a nota lenta virar contexto", |h| !h.state().contexts.is_empty());
}

/// Pasta num caminho de rede que não responde: conferir `is_dir` na thread da janela segurava cada quadro por segundos.
#[test]
fn pasta_de_rede_que_nao_responde_nao_trava_os_quadros() {
    let slow = String::from("\\\\10.255.255.1\\pasta-que-nao-responde");
    let mut h = app(|app| {
        let mut configs = crate::projetos::Configs::new();
        configs.insert("rizoma".into(), crate::projetos::Config { cwd: slow.clone(), ..Default::default() });
        app.of.configs = Some(configs);
        app.project = "rizoma".into();
    });
    h.state_mut().new_thread();
    // Com o bug, TODO quadro esperava segundos pelo disco; sob carga um quadro isolado pode demorar por outro motivo,
    // então vale a mediana dos quadros (o defeito a derruba tanto quanto o máximo).
    let mut tempos = Vec::new();
    for _ in 0..10 {
        let started = std::time::Instant::now();
        h.run_steps(1);
        tempos.push(started.elapsed());
    }
    tempos.sort();
    let mediana = tempos[tempos.len() / 2];
    assert!(mediana < Duration::from_millis(700), "os quadros esperaram o disco: mediana {mediana:?}, todos {tempos:?}");
}

/// A pasta do projeto, conferida em segundo plano, vira a pasta da conversa nova assim que a checagem volta.
#[test]
fn pasta_do_projeto_vale_para_a_conversa_nova_depois_da_checagem() {
    let dir = std::env::temp_dir().join(format!("rizoma-ui-pasta-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut configs = crate::projetos::Configs::new();
        configs.insert("rizoma".into(), crate::projetos::Config { cwd: path.clone(), ..Default::default() });
        app.of.configs = Some(configs);
        app.project = "rizoma".into();
    });
    h.state_mut().new_thread();
    until(&mut h, "a pasta do projeto virar a da conversa", |h| h.state().cwd == path);
    let _ = std::fs::remove_dir_all(&dir);
}

fn thread_with_steps(cwd: &str) -> Thread {
    let raw = serde_json::json!({
        "id": "t-ui", "title": "Conversa com passos", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [
            {"role": "user", "text": "pedido de teste", "ok": true},
            {"role": "agent", "text": "Resposta final pronta.", "ok": true, "secs": 5.0, "tools": ["Read a.rs", "Edit b.rs"]},
        ],
    });
    serde_json::from_value(raw).unwrap()
}

#[test]
fn trocar_o_modo_das_chamadas_de_ferramenta_mantem_a_resposta() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_with_steps(&cwd));
        app.open_thread("t-ui");
    });
    // O grupo é desenhado com o pincel (sem rótulo de acessibilidade): aqui se confere que cada modo desenha a
    // conversa inteira sem quebrar e que a resposta final continua na tela; quem decide o grupo é `shows_group`.
    for mode in crate::t3::atividade::ToolCalls::ALL {
        h.state_mut().t3.rec.tools = mode;
        h.run_steps(4);
        assert!(h.query_by_label_contains("Resposta final pronta").is_some(), "a resposta continua no modo {mode:?}");
    }
}

#[test]
fn link_de_prompt_colado_no_compositor_vira_rascunho_sem_enviar() {
    let mut h = app(|app| {
        app.composer = "rizoma://novo?prompt=Corrija%20o%20bot%C3%A3o%20de%20envio".into();
    });
    h.run_steps(4);
    assert_eq!(h.state().composer, "Corrija o botão de envio");
    assert!(h.state().threads.is_empty(), "o link nunca envia");
}

#[test]
fn passar_de_120_mil_caracteres_avisa_no_compositor() {
    let mut h = app(|_| {});
    h.state_mut().composer = "x".repeat(crate::t3::rascunho::MAX_MESSAGE_CHARS + 5);
    h.run_steps(4);
    assert!(h.query_by_label_contains("a mais que o limite").is_some());
}

#[test]
fn clique_em_citar_poe_a_resposta_como_citacao_no_compositor() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_with_steps(&cwd));
        app.open_thread("t-ui");
    });
    h.get_by_label("Citar").click();
    h.run_steps(4);
    assert_eq!(h.state().composer, "> Resposta final pronta.\n\n");
}

#[test]
fn boas_vindas_aparece_sem_conversas_e_some_com_entendi() {
    let mut h = app(|_| {});
    assert!(h.query_by_label("Entendi").is_some(), "sem conversas a página de boas-vindas aparece");
    h.get_by_label("Entendi").click();
    h.run_steps(4);
    assert!(h.query_by_label("Entendi").is_none(), "depois de dispensar ela some");
}

#[test]
fn boas_vindas_nao_aparece_com_conversas() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let h = app(|app| {
        app.threads.push(thread_in(&cwd, "Já tenho conversa"));
    });
    assert!(h.query_by_label("Entendi").is_none());
}

#[test]
fn ctrl_u_abre_o_uso_como_no_t3_code() {
    let mut h = app(|_| {});
    assert!(matches!(h.state().page, Page::Home));
    h.input_mut().events.push(egui::Event::Key { key: egui::Key::U, physical_key: Some(egui::Key::U), pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(4);
    assert!(matches!(h.state().page, Page::Apps), "Ctrl+U leva ao Uso");
}

/// Defeito visto nas capturas: na janela de 860x620 (e com o diff aberto) os botões da conversa passavam por cima
/// do título e saíam da janela. Agora descem para uma linha própria, todos dentro da janela e sem cobrir o título.
#[test]
fn cabecalho_da_conversa_cabe_em_860_com_e_sem_diff() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    for diff in [false, true] {
        let mut h = app_sized(vec2(860.0, 620.0), |app| {
            app.threads.push(thread_in(&cwd, "Conversa estreita"));
            app.open_thread("t-ui");
            app.t3.diff_open = diff;
        });
        h.run_steps(6);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(860.0, 620.0));
        // O mesmo texto também aparece na barra lateral: o título é o que está mais à direita.
        let title = h.get_all_by_label("Conversa estreita").map(|n| n.rect()).max_by(|a, b| a.min.x.total_cmp(&b.min.x)).unwrap();
        // Desde a rodada de 19/11 as ações secundárias (Prévia, Guardar, …) ficam no menu "…", como no T3; aqui valem as
        // que estão à mostra e o próprio "…".
        for label in ["Abrir em", "Commit e PR", "Terminal", "Diff", "Mais ações"] {
            let Some(node) = h.query_by_label(label) else { continue };
            let rect = node.rect();
            assert!(window.contains_rect(rect), "{label} fora da janela (diff={diff}): {rect:?}");
            assert!(!rect.intersects(title), "{label} cobre o título (diff={diff}): {rect:?} x {title:?}");
        }
    }
}

/// Pedido do Bernardo (19/11): a conversa nova nasce em Criar, Acesso total e esforço Médio.
#[test]
fn conversa_nova_nasce_em_criar_com_acesso_total() {
    let h = app(|_| {});
    assert_eq!(h.state().t3.mode, "create");
    assert_eq!(h.state().access, "full");
    assert!(h.state().edit);
    assert_eq!(h.state().t3.effort, "medium");
}

/// Defeito da captura 05: o aviso "Da última vez o Rizoma caiu…" passava por cima de "ao vivo" e da versão no rodapé.
/// Agora é elidido, fica à esquerda da versão, tem "Abrir log" e "Dispensar" (que o remove).
#[test]
fn aviso_de_queda_no_rodape_nao_cobre_a_versao_e_pode_ser_dispensado() {
    for size in [vec2(860.0, 620.0), vec2(1280.0, 850.0)] {
        let mut h = app_sized(size, |app| {
            app.incident = Some(("Da última vez o Rizoma caiu por um erro interno.".into(), std::path::PathBuf::from(r"C:\Users\berrr\AppData\Local\Rizoma\desktop\falhas.log")));
            app.feedback = "Pasta um/caminho/muito/comprido/que/ocupa/o/rodape/inteiro/e/passa/da/largura/da/janela/estreita/de/oitocentos/e/sessenta".into();
        });
        h.run_steps(4);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let version = h.get_by_label_contains("Rizoma v").rect();
        let warn = h.get_by_label_contains("Da última vez").rect();
        assert!(window.contains_rect(version), "versão fora da janela {size:?}: {version:?}");
        assert!(warn.max.x <= version.min.x + 0.5, "aviso cobre a versão em {size:?}: {warn:?} x {version:?}");
        for label in ["Abrir log", "Dispensar"] {
            let r = h.get_by_label(label).rect();
            assert!(r.max.x <= version.min.x + 0.5 && window.contains_rect(r), "{label} mal posto em {size:?}: {r:?}");
        }
        h.get_by_label("Dispensar").click();
        h.run_steps(4);
        assert!(h.query_by_label("Dispensar").is_none(), "Dispensar não removeu o aviso");
        assert!(h.state().incident.is_none());
    }
}

/// Defeito do `travamentos.log` (19/11, etapa "apps"): a página Uso lia os arquivos de configuração das CLIs
/// a cada quadro, na thread da janela. Agora a leitura é em segundo plano e a janela só usa a cópia.
#[test]
fn pagina_uso_nao_le_configuracao_das_clis_por_quadro() {
    let mut h = app(|app| app.page = Page::Apps);
    let before = crate::ecosystem::CLI_MODELS_CALLS.with(|c| c.get());
    h.run_steps(12);
    let after = crate::ecosystem::CLI_MODELS_CALLS.with(|c| c.get());
    assert_eq!(after, before, "a janela leu a configuração das CLIs {} vez(es) em 12 quadros", after - before);
}

/// Adaptação de tamanho: em 860x620 e 1024x700 nenhuma página passa da borda direita da janela e o rodapé fica dentro.
#[test]
fn nenhuma_pagina_passa_da_largura_da_janela_pequena() {
    let mut falhas = Vec::new();
    for size in [vec2(860.0, 620.0), vec2(1024.0, 700.0)] {
        for page in [Page::Home, Page::Graph, Page::Memory, Page::Auto, Page::Apps] {
            let mut h = app_sized(size, |app| app.page = page);
            h.run_steps(4);
            let used = h.ctx.used_rect();
            if used.max.x > size.x + 1.0 {
                falhas.push(format!("página {} em {size:?}: conteúdo vai até x={:.0}", page as u8, used.max.x));
            }
            let footer = h.get_by_label("Vault a verificar").rect();
            if footer.max.y > size.y || footer.min.y < 0.0 {
                falhas.push(format!("página {} em {size:?}: rodapé fora da janela {footer:?}", page as u8));
            }
        }
    }
    assert!(falhas.is_empty(), "{}", falhas.join("\n"));
}

/// Defeito: com o Uso aberto, `ledger::matrix` varria todo o histórico a cada quadro. Agora fica memorizada.
#[test]
fn uso_nao_recalcula_a_matriz_do_historico_por_quadro() {
    let today = crate::ledger::local_day(crate::threads::now_ms() as i64, crate::ledger::local_offset_secs());
    let t = Tokens { uncached: 1_000, cache_read: 90_000, cache_write: 9_000, output: 500, requests: 3, ..Default::default() };
    let rows = vec![Row { day: today, host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "sdk-cli".into(), tokens: t }];
    let mut h = app(|app| {
        app.test_history(rows, Prices::default());
        app.page = Page::Apps;
    });
    let before = h.state().ex.matrix_runs.get();
    h.run_steps(15);
    let runs = h.state().ex.matrix_runs.get() - before;
    assert!(runs <= 1, "a matriz foi recalculada {runs} vezes em 15 quadros");
}

/// P2 (t3code): "Perguntar a várias IAs" manda o mesmo pedido para dois agentes, uma conversa para cada, no mesmo grupo,
/// e as abas no topo trocam entre elas. Os executáveis não existem: o turno falha sem rodar nada de verdade.
#[test]
fn perguntar_a_varias_ias_cria_uma_conversa_por_agente_no_mesmo_grupo() {
    let fake = |label: &str| crate::harness::Harness {
        label: label.into(),
        delivery: crate::harness::Delivery::Cli { exe: std::env::temp_dir().join("rizoma-nao-existe.exe"), style: crate::harness::Style::Claude },
    };
    let mut h = app(|app| {
        app.harnesses = vec![fake("Agente A"), fake("Agente B")];
        app.target = Some(Target::Cli { label: "Agente A".into() });
        app.t3.varias = vec!["Agente A".into(), "Agente B".into()];
        app.composer = "Explique o projeto".into();
    });
    h.run_steps(2);
    let names: Vec<String> = h.state().harnesses.iter().map(|x| x.label.clone()).collect();
    // v0.2.2: o chip do vídeo diz "Várias IAs · 2" (antes "2 IAs").
    assert!(h.query_by_label("Várias IAs · 2").is_some(), "botão não achado; harnesses={names:?} current={:?}", h.state().current);
    h.get_by_label("Enviar").click();
    h.run_steps(6);
    let threads = &h.state().threads;
    assert_eq!(threads.len(), 2, "uma conversa por agente");
    assert!(!threads[0].group.is_empty() && threads[0].group == threads[1].group, "as duas no mesmo grupo");
    let labels: Vec<String> = threads.iter().map(|t| t.target.label().to_string()).collect();
    assert_eq!(labels, ["Agente A", "Agente B"]);
    assert!(threads.iter().all(|t| t.messages.first().is_some_and(|m| m.text.contains("Explique o projeto"))));
    assert!(h.state().t3.varias.is_empty(), "a escolha vale só para este pedido");
    h.get_by_label_contains("Agente B ·").click();
    h.run_steps(3);
    assert_eq!(h.state().current.as_deref(), Some(h.state().threads[1].id.as_str()), "a aba abre a outra resposta");
}

/// P3 (t3code): "Editar" num pedido anterior põe o texto no compositor; ao enviar, a conversa volta para antes dele
/// (as respostas seguintes saem) e o pedido editado vai como mensagem nova. O agente é falso: nada roda de verdade.
#[test]
fn editar_um_pedido_anterior_refaz_a_conversa_dali() {
    let raw = serde_json::json!({
        "id": "t-edit", "title": "Editar", "project": "rizoma", "target": {"kind": "cli", "label": "Agente falso"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "primeiro pedido", "ok": true},
            {"role": "agent", "text": "resposta um", "ok": true},
            {"role": "user", "text": "segundo pedido", "ok": true},
            {"role": "agent", "text": "resposta dois", "ok": true},
        ],
    });
    let mut h = app(|app| {
        app.harnesses = vec![crate::harness::Harness {
            label: "Agente falso".into(),
            delivery: crate::harness::Delivery::Cli { exe: std::env::temp_dir().join("rizoma-nao-existe.exe"), style: crate::harness::Style::Claude },
        }];
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-edit");
    });
    h.run_steps(2);
    let edits: Vec<_> = h.get_all_by_label("Editar este pedido").map(|n| n.rect()).collect();
    assert_eq!(edits.len(), 2, "um Editar por pedido");
    let second = edits.iter().max_by(|a, b| a.top().total_cmp(&b.top())).unwrap().center();
    h.input_mut().events.push(egui::Event::PointerMoved(second));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos: second, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(h.state().composer, "segundo pedido");
    h.get_by_label_contains("Editando o pedido 3");
    h.state_mut().composer = "segundo pedido, agora melhor".into();
    h.run_steps(1);
    h.get_by_label("Enviar").click();
    h.run_steps(4);
    let texts: Vec<String> = h.state().threads[0].messages.iter().map(|m| m.text.clone()).collect();
    assert!(!texts.iter().any(|t| t == "resposta dois" || t == "segundo pedido"), "o que vinha depois saiu: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("resposta um")), "o que vinha antes ficou: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("segundo pedido, agora melhor")), "o pedido editado foi enviado: {texts:?}");
    assert!(h.state().t3.editing.is_none());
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

/// X3 (T3 question-attachments): a pergunta do agente aparece com as opções, só pergunta de resposta livre oferece
/// anexos, e a resposta só pode ser enviada depois de respondida.
#[test]
fn pergunta_do_agente_oferece_anexos_so_quando_aceita_resposta_livre() {
    let mut h = app(|app| {
        let mut t = thread_in("", "Conversa com pergunta");
        let perguntas = serde_json::json!([
            {"id": "q1", "header": "Banco", "question": "Qual banco usar?", "options": [{"label": "SQLite", "description": "local"}]},
            {"id": "q2", "header": "Modo", "question": "Qual modo?", "options": [{"label": "Rápido"}], "allow_custom_answer": false}
        ]);
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Preciso saber:".into(), ok: Some(true), questions: serde_json::from_value(perguntas).unwrap(), ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    h.get_by_label("Qual banco usar?");
    assert!(h.query_by_label("Anexar arquivos").is_some(), "pergunta de resposta livre oferece anexos");
    assert!(h.query_by_label_contains("Enviar respostas").is_some());
    h.get_by_label_contains("SQLite").click();
    h.run_steps(3);
    h.get_by_label("Próxima").click();
    h.run_steps(3);
    h.get_by_label("Qual modo?");
    assert!(h.query_by_label("Anexar arquivos").is_none(), "pergunta só de opções não oferece anexos");
}

/// P5 (t3code, timeline virtualizada): uma conversa longa desenhava todas as mensagens (e copiava a thread inteira)
/// a cada quadro. Agora só as perto da área visível são desenhadas, e a última continua na tela.
#[test]
fn conversa_longa_so_desenha_o_que_esta_perto_da_tela() {
    let messages: Vec<serde_json::Value> = (0..300)
        .map(|i| {
            let role = if i % 2 == 0 { "user" } else { "agent" };
            serde_json::json!({"role": role, "text": format!("mensagem {i}: {}", "texto comprido ".repeat(20)), "ok": true})
        })
        .collect();
    let raw = serde_json::json!({
        "id": "t-longa", "title": "Longa", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": messages,
    });
    let mut h = app(|app| {
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-longa");
    });
    h.run_steps(20);
    let drawn = h.state().t3.drawn;
    assert!(drawn < 60, "desenhou {drawn} de 300 mensagens num quadro");
    assert!(h.query_by_label_contains("mensagem 299:").is_some(), "a última mensagem continua visível");
}

/// P6: o painel de diff lia o diff guardado (`parse_unified`), o total e a árvore na thread da janela a cada quadro.
/// Agora lê em segundo plano, uma vez por versão; o painel mostra os arquivos e o total quando a leitura chega.
#[test]
fn painel_de_diff_le_o_diff_guardado_em_segundo_plano() {
    let diff = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,1 +1,2 @@\n linha\n+nova\n";
    let raw = serde_json::json!({
        "id": "t-diff", "title": "Diff", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "edite", "ok": true},
            {"role": "agent", "text": "feito", "ok": true, "diff": diff},
        ],
    });
    let mut h = app(|app| {
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-diff");
        app.t3.diff_open = true;
    });
    // v0.2.2: o arquivo aparece na árvore e na aba do cartão do diff (desenho do vídeo); basta achar um.
    until(&mut h, "o arquivo do diff no painel", |h| h.query_all_by_label_contains("a.rs").next().is_some() && h.state().t3.diff_total().additions == 1);
}

// ----- v0.1.4 (opus-paineis) -----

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

// Bug original: a aba Bots e automações abria com números e textos; o que fazer (criar, rodando, falhas) vinha depois.
#[test]
fn aba_automacoes_comeca_pelo_que_fazer() {
    // v0.2.1: a aba virou lista + detalhe (Workflows do T3); o que fazer ("Nova rotina") fica na barra do alto, e os
    // agentes moram na outra seção.
    let mut h = app(|app| app.page = Page::Auto);
    h.run_steps(4);
    let criar = h.get_all_by_label("Nova rotina").map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top())).expect("Nova rotina");
    assert!(criar.top() < 110.0, "criar fica no alto: {criar:?}");
    assert!(h.query_by_label("Agentes do Rizoma").is_none(), "os agentes ficam na seção Agentes");
}
