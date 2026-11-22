//! Bug (v0.1.6): as telas pintavam com menta, verde-água, coral e âmbar soltos, fora dos papéis de `tema.rs`; o anel de
//! foco e a thread escolhida na barra lateral não seguiam o `foco` nem a `selecao`.

use super::*;
use crate::tema::{contraste, definir_escuro, papeis, papeis_lateral, sidebar, texto_legivel, TRAVA_DE_TESTE};
use egui_kittest::Harness;

fn achatar(shapes: impl IntoIterator<Item = egui::Shape>) -> Vec<egui::Shape> {
    fn achata(shape: egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(v) => v.into_iter().for_each(|s| achata(s, out)),
            outra => out.push(outra),
        }
    }
    let mut out = Vec::new();
    shapes.into_iter().for_each(|s| achata(s, &mut out));
    out
}

#[test]
fn selecao_do_egui_e_o_papel_selecao() {
    for escuro in [false, true] {
        let v = visuals_for(escuro);
        assert_eq!(v.selection.bg_fill, papeis(escuro).selecao, "escuro={escuro}");
        let antiga = mix(if escuro { crate::tema::ESCURA.card } else { crate::tema::CLARA.card }, MINT, if escuro { 0.30 } else { 0.45 });
        assert_ne!(v.selection.bg_fill, antiga, "a mistura com a menta solta saiu");
        assert!(contraste(papeis(escuro).texto, v.selection.bg_fill) >= 4.5, "texto sobre a seleção (escuro={escuro})");
    }
}

#[test]
fn botoes_de_perigo_tem_texto_legivel_nos_dois_temas() {
    let _trava = TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    // O caso do bug: branco sobre o coral solto ficava abaixo de 4,5:1 (parar, remover, gravando).
    assert!(contraste(Color32::WHITE, CORAL) < 4.5, "o caso do bug");
    for escuro in [false, true] {
        definir_escuro(escuro);
        let texto = texto_legivel(Color32::WHITE, c_perigo());
        assert!(contraste(texto, c_perigo()) >= 4.5, "texto sobre o perigo (escuro={escuro})");
        assert_eq!(c_perigo(), papeis(escuro).perigo);
        assert_eq!(c_aviso(), papeis(escuro).aviso);
        assert_eq!(c_sucesso(), papeis(escuro).sucesso);
        assert_eq!(c_foco(), papeis(escuro).foco);
        // v0.1.7: o botão principal é preto e branco (a tinta do tema e o fundo), não mais a menta da Sett.
        assert_eq!((c_destaque(), c_sobre_destaque()), (papeis(escuro).texto, papeis(escuro).sobre_destaque));
        assert!(contraste(c_sobre_destaque(), c_destaque_hover()) >= 4.5, "texto do botão principal no hover");
    }
    definir_escuro(false);
}

#[test]
fn papeis_da_barra_lateral_leem_no_azul_dos_dois_temas() {
    let l = papeis_lateral();
    let papel = PAPER;
    for escuro in [false, true] {
        let fundo = sidebar(escuro);
        assert!(contraste(l.foco, fundo) >= 3.0, "anel de foco na barra (escuro={escuro})");
        assert!(contraste(l.destaque, fundo) >= 3.0, "ponto de não lida/ao vivo (escuro={escuro})");
        for (nome, cor) in [("sucesso", l.sucesso), ("perigo", l.perigo), ("aviso", l.aviso)] {
            assert!(contraste(cor, fundo) >= 4.5, "{nome} na barra (escuro={escuro}) = {:.2}", contraste(cor, fundo));
        }
        // A thread escolhida se distingue da barra e o título continua legível nela.
        assert!(contraste(l.selecao, fundo) >= 1.3, "seleção na barra (escuro={escuro}) = {:.2}", contraste(l.selecao, fundo));
        assert!(contraste(papel, l.selecao) >= 4.5, "título sobre a seleção (escuro={escuro})");
    }
    // O quadro do mapa das esteiras é azul-marinho fixo: o número da fita lê sobre o destaque e o aviso.
    assert!(contraste(crate::tema::ESCURA.ink, l.destaque) < 4.5, "o caso do bug: a tinta do escuro sobre a menta");
    for fundo in [l.destaque, l.aviso] {
        assert!(contraste(crate::tema::SETT_INK, fundo) >= 4.5);
    }
    assert!(contraste(l.destaque, NAVY) >= 3.0 && contraste(l.aviso, NAVY) >= 3.0, "fitas no azul-marinho");
}

#[test]
fn chave_com_foco_desenha_o_anel_no_papel_foco() {
    let _trava = TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    for escuro in [false, true] {
        definir_escuro(escuro);
        let ctx = egui::Context::default();
        let raw = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))), ..Default::default() };
        let mut id = None;
        let mut ligada = true;
        let _ = ctx.run(raw(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| id = Some(ajustes::chave(ui, &mut ligada, "teste").id));
        });
        ctx.memory_mut(|m| m.request_focus(id.unwrap()));
        let saida = ctx.run(raw(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ajustes::chave(ui, &mut ligada, "teste");
            });
        });
        let formas = achatar(saida.shapes.into_iter().map(|c| c.shape));
        assert!(
            formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.color == c_foco() && r.stroke.width == 2.0)),
            "o anel de foco da chave é o papel `foco` (escuro={escuro})"
        );
        assert!(formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == c_destaque())), "trilho ligado no destaque");
        assert!(!formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.color == MINT)), "a menta solta saiu");
    }
    definir_escuro(false);
}

#[test]
fn thread_escolhida_e_marcada_usam_selecao_e_foco_da_barra() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let raw = serde_json::json!({
        "id": "t-cor", "title": "Thread da cor", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [{"role": "user", "text": "pedido de teste", "ok": true}],
    });
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    {
        let app = h.state_mut();
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.current = Some("t-cor".into());
        app.t3.foco.area = Some(crate::t3::keys::Area::Sidebar);
        app.t3.foco.thread = Some("t-cor".into());
    }
    h.run_steps(6);
    let formas = achatar(h.output().shapes.iter().map(|c| c.shape.clone()));
    let l = papeis_lateral();
    assert!(formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == l.selecao)), "a thread escolhida pinta a `selecao`");
    assert!(formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.color == l.foco && r.stroke.width == 1.5)), "a thread marcada pelo teclado tem o anel `foco`");
    assert!(!formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.stroke.color == MINT)), "a menta solta saiu do anel");
}

/// As telas não voltam a pintar com as cores soltas: nem os nomes antigos, nem os valores, fora das definições de teste.
#[test]
fn telas_nao_pintam_com_cores_soltas() {
    fn arquivos(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n == "entrada") {
                    continue; // a abertura é P&B e não é desta mudança
                }
                arquivos(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.file_name().is_some_and(|n| n == "atelier.rs") {
                out.push(p);
            }
        }
    }
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut lista = vec![raiz.join("desktop.rs"), raiz.join("ecosystem.rs")];
    arquivos(&raiz.join("desktop"), &mut lista);
    let nomes = ["MINT", "TEAL", "CORAL", "AMBER", "MINT_LIGHT", "ADD_SIDE", "DEL_SIDE"];
    let valores = ["98, 242, 221", "38, 170, 152", "214, 92, 70", "214, 160, 40", "158, 250, 236", "255, 120, 100", "255, 170, 150", "255, 196, 120", "92, 230, 160", "255, 150, 130"];
    let mut achados = Vec::new();
    for arquivo in &lista {
        let texto = std::fs::read_to_string(arquivo).unwrap();
        let linhas: Vec<&str> = texto.lines().collect();
        for (i, linha) in linhas.iter().enumerate() {
            let definicao_de_teste = linha.trim_start().starts_with("const ") && i > 0 && linhas[i - 1].trim() == "#[cfg(test)]";
            if definicao_de_teste || linha.trim_start().starts_with("//") {
                continue;
            }
            let ecosystem = arquivo.ends_with("ecosystem.rs");
            let nome_solto = nomes.iter().any(|n| {
                // No grafo, `MINT` é um apelido de `SETT_CYAN`; o valor solto é que não pode voltar.
                !(ecosystem && *n == "MINT")
                    && linha.match_indices(n).any(|(p, _)| {
                        let antes = linha[..p].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                        let depois = linha[p + n.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                        antes && depois
                    })
            });
            if nome_solto || valores.iter().any(|v| linha.contains(&format!("from_rgb({v})"))) {
                achados.push(format!("{}:{}: {}", arquivo.display(), i + 1, linha.trim()));
            }
        }
    }
    assert!(achados.is_empty(), "cores soltas nas telas:\n{}", achados.join("\n"));
}
