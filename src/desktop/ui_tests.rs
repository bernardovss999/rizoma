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
#[path = "../../tests/regression/varias_ias_no_mesmo_chat.rs"]
mod varias_ias_no_mesmo_chat;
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

mod lateral;
mod git_e_projeto;
mod conversa;
mod paginas;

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
