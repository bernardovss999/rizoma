//! Testes de layout da conversa (cabeçalho, timeline, compositor) com o app inteiro no `egui_kittest`.
//! Um teste por defeito visto nas capturas do Bernardo (rodada de 19/11).

use super::*;
use egui_kittest::{Harness, kittest::Queryable};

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

const PASSAGEM: &str = "Conversa passada de Hermes Agent para OpenCode CLI. A próxima mensagem leva o pedido original e as mensagens recentes.";

fn conversa(cwd: &str) -> Thread {
    let raw = serde_json::json!({
        "id": "t-ui", "title": "ola", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [
            {"role": "user", "text": "pedido de teste", "ok": true},
            {"role": "agent", "text": "Resposta curta.", "ok": true},
            {"role": "note", "text": PASSAGEM},
        ],
    });
    serde_json::from_value(raw).unwrap()
}

fn janela(size: Vec2) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), size)
}

/// Captura 07: "Conversa passada de X para Y" não quebrava a linha e saía pela direita da janela.
#[test]
fn aviso_de_conversa_passada_quebra_a_linha_dentro_da_janela() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    for size in [vec2(1280.0, 850.0), vec2(860.0, 620.0), vec2(700.0, 600.0)] {
        let mut h = app_sized(size, |app| {
            app.threads.push(conversa(&cwd));
            app.open_thread("t-ui");
        });
        h.run_steps(4);
        let rect = h.get_by_label(PASSAGEM).rect();
        assert!(rect.right() <= size.x, "aviso sai da janela em {size:?}: {rect:?}");
    }
}

/// Captura 07: os sete botões do cabeçalho não cabiam ao lado do título. Agora as ações principais ficam em pílula e o
/// resto vai para o menu "…" (como o `ChatHeader` do T3); nenhuma pílula sai da janela nem cobre o título.
#[test]
fn cabecalho_recolhe_botoes_no_menu_mais_acoes() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    for (size, diff) in [(vec2(1280.0, 850.0), false), (vec2(1280.0, 850.0), true), (vec2(1024.0, 700.0), false), (vec2(860.0, 620.0), false), (vec2(860.0, 620.0), true)] {
        let mut h = app_sized(size, |app| {
            app.threads.push(conversa(&cwd));
            app.open_thread("t-ui");
            app.t3.diff_open = diff;
        });
        h.run_steps(6);
        let title = h.get_all_by_label("ola").map(|n| n.rect()).max_by(|a, b| a.min.x.total_cmp(&b.min.x)).unwrap();
        let more = h.get_by_label("Mais ações").rect();
        assert!(janela(size).contains_rect(more), "… fora da janela {size:?} diff={diff}: {more:?}");
        let mut visible = 0;
        for label in ["Diff", "Terminal", "Commit e PR", "Abrir em"] {
            if let Some(node) = h.query_by_label(label) {
                let rect = node.rect();
                visible += 1;
                assert!(janela(size).contains_rect(rect), "{label} fora da janela {size:?} diff={diff}: {rect:?}");
                assert!(!rect.intersects(title), "{label} cobre o título {size:?} diff={diff}");
                assert!((rect.center().y - title.center().y).abs() < 30.0, "{label} desceu para outra linha {size:?}");
            }
        }
        assert!(visible >= 1, "ao menos o Diff fica à mostra em {size:?}");
        // O que não está à mostra aparece no menu "…".
        // Com o painel direito aberto, "Prévia" também é uma aba (RightPanel do T3); sem painel ela fica só no menu.
        if !diff {
            assert!(h.query_by_label("Prévia").is_none(), "Prévia fica no menu");
        }
        h.get_by_label("Mais ações").click();
        h.run_steps(4);
        for label in ["Prévia", "Abrir interativa", "Guardar"] {
            assert!(h.query_all_by_label(label).next().is_some(), "{label} no menu … em {size:?} diff={diff}");
        }
    }
}

#[test]
fn pilulas_do_cabecalho_cabem_por_prioridade() {
    let widths = [70.0, 105.0, 130.0, 105.0];
    assert_eq!(header_fit(2000.0, &widths), 4);
    assert_eq!(header_fit(HEADER_MORE + 8.0 + 70.0, &widths), 1);
    assert_eq!(header_fit(HEADER_MORE + 8.0 + 69.0, &widths), 0);
    assert_eq!(header_fit(0.0, &widths), 0);
}

/// Auditoria de 19/11 (inicio-conversa-1024x700, diff-1024x700): na linha de controles do compositor o anel de contexto e
/// o clipe cobriam o seletor "Só leitura". Nenhum controle da linha pode sobrepor outro, em 1024, 860 e com o diff aberto.
#[test]
fn controles_do_compositor_nao_se_sobrepoem() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    for (size, diff) in [(vec2(1024.0, 700.0), false), (vec2(1024.0, 700.0), true), (vec2(860.0, 620.0), false), (vec2(860.0, 620.0), true), (vec2(1280.0, 850.0), true)] {
        let mut h = app_sized(size, |app| {
            app.threads.push(conversa(&cwd));
            app.open_thread("t-ui");
            app.t3.diff_open = diff;
        });
        h.run_steps(8);
        let clip = h.get_by_label("Anexar contexto").rect();
        let mut row: Vec<Rect> = h
            .get_all_by_role(egui::accesskit::Role::Button)
            .map(|n| n.rect())
            .filter(|r| (r.center().y - clip.center().y).abs() < 22.0 && r.width() > 4.0)
            .collect();
        row.sort_by(|a, b| a.left().total_cmp(&b.left()));
        assert!(row.len() >= 5, "a linha tem os seletores, o clipe e o enviar ({size:?}): {row:?}");
        for pair in row.windows(2) {
            assert!(pair[0].right() <= pair[1].left() + 0.5, "controles sobrepostos em {size:?} diff={diff}: {:?} x {:?}", pair[0], pair[1]);
        }
    }
}

/// Bug da captura image.png (20/11): mesmo em janela larga os seletores do compositor ficavam só com ícone e seta, porque
/// a medida da linha usava o `min_rect` do lado direito (que ocupava a sobra) e sempre passava da largura livre.
#[test]
fn seletores_do_compositor_mostram_o_nome_em_janela_larga() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app_sized(vec2(1280.0, 850.0), |app| {
        app.threads.push(conversa(&cwd));
        app.open_thread("t-ui");
    });
    h.run_steps(8);
    let clip = h.get_by_label("Anexar contexto").rect();
    let mut achados = 0;
    for nome in ["Só leitura", "Pode editar", "Pedir aprovação", "Acesso total", "Criar", "Planejar", "Conversar"] {
        if let Some(node) = h.query_by_label(nome) {
            let rect = node.rect();
            if (rect.center().y - clip.center().y).abs() < 22.0 {
                achados += 1;
                assert!(rect.width() > 70.0, "o seletor “{nome}” está só com ícone em 1280 px: {rect:?}");
            }
        }
    }
    assert!(achados >= 2, "modo e acesso estão na linha do compositor");
}

/// Auditoria de 19/11 (terminal-860x620): com o terminal aberto em 860×620 a gaveta cobria os seletores e o botão de enviar.
#[test]
fn terminal_aberto_nao_cobre_o_compositor() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    for size in [vec2(860.0, 620.0), vec2(1024.0, 700.0)] {
        let mut h = app_sized(size, |app| {
            app.threads.push(conversa(&cwd));
            app.open_thread("t-ui");
            app.t3.term_open = true;
        });
        h.run_steps(8);
        let send = h.get_by_label("Enviar").rect();
        // A aba da gaveta ("Terminal 1" desde o terminal com abas; o mais baixo, o outro é a pílula do cabeçalho)
        // fica ~10 px abaixo do topo dela.
        let drawer = h.get_all_by_label_contains("Terminal").map(|n| n.rect()).max_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap();
        assert!(send.bottom() < drawer.top() - 12.0, "terminal cobre o enviar em {size:?}: {send:?} x {drawer:?}");
    }
}
