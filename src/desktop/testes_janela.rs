//! Testes da janela principal (`desktop.rs`): cartões, botões, cabeçalho e símbolos da interface.

use super::*;

#[test]
fn aviso_ao_vivo_nomeia_o_arquivo_que_mudou() {
    assert_eq!(describe_path("C:/Users/x/.codex/config.toml"), "config do Codex");
    assert_eq!(describe_path("C:/Users/x/.local/share/opencode/opencode.db-wal"), "uso do OpenCode");
    assert_eq!(describe_path("C:/Users/x/AppData/Local/hermes/config.yaml"), "config do Hermes");
    assert_eq!(describe_path("C:/x/outro.txt"), "outro.txt");
}

/// Bug da v0.0.3 em teste: dentro de `ui.columns` o texto quebrado dos cartões saía justificado, com letras espaçadas.
#[test]
fn texto_dos_cartoes_nao_fica_justificado() {
    let ctx = egui::Context::default();
    let mut checked = 0;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.columns(2, |columns| {
                assert!(columns[0].layout().horizontal_justify(), "as colunas do egui são justificadas");
                card(&mut columns[0], |ui| {
                    assert!(!ui.layout().horizontal_justify(), "dentro do cartão o texto não é justificado");
                    checked += 1;
                });
            });
        });
    });
    assert_eq!(checked, 1);
}

/// Bug visto nas capturas: um cartão numa linha que quebra ocupava a linha toda e empurrava a página para
/// fora da janela.
#[test]
fn cartoes_lado_a_lado_nao_estouram_a_largura() {
    let ctx = egui::Context::default();
    let mut widths = Vec::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.allocate_ui(vec2(900.0, 400.0), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for _ in 0..3 {
                        widths.push(
                            fixed_card(ui, 196.0, |ui| {
                                ui.label("antigravity");
                                ui.label("versão 1.5.9");
                            })
                            .rect
                            .size(),
                        );
                    }
                });
            });
        });
    });
    assert_eq!(widths.len(), 3);
    assert!(widths.iter().all(|s| s.x <= 197.0), "largura {widths:?}");
    assert!(widths.iter().all(|s| s.y <= 120.0), "altura só do conteúdo {widths:?}");
}

/// Bug visto nas capturas: a seta “→” virava um quadrado, porque a fonte não tem o caractere.
/// Todo símbolo usado na interface precisa existir nas fontes do app.
#[test]
fn simbolos_da_interface_existem_nas_fontes() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |_| {});
    let symbols = ARROW.chars().chain("↗↑−○…—–·“”•›×".chars()).filter(|c| !c.is_whitespace());
    let mut missing = Vec::new();
    for symbol in symbols {
        for family in [font(14.0, "dm-bold"), font(14.0, "dm"), FontId::proportional(14.0)] {
            if !ctx.fonts(|fonts| fonts.has_glyph(&family, symbol)) {
                missing.push((symbol, family.family.to_string()));
            }
        }
    }
    assert!(missing.is_empty(), "sem glifo: {missing:?}");
}

/// A aba Passagens saiu na v0.0.3: o envio passou para o Início.
#[test]
fn navegacao_tem_automacoes_e_nao_tem_passagens() {
    let labels: Vec<_> = NAV.iter().map(|(_, label)| *label).collect();
    assert_eq!(labels, ["Início", "Memória", "Bots e automações", "Uso"]);
}

/// Defeito de layout visto nas capturas: `small_button` saía cinza, chapado e com 17 px, e dentro de uma linha que
/// quebra o botão encolhia para a sobra da linha (letras empilhadas). Agora tem 28 px e a largura do texto.
#[test]
fn botoes_pequenos_tem_a_mesma_altura_e_nao_encolhem_na_linha_que_quebra() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut sizes = Vec::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.allocate_ui(vec2(280.0, 300.0), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for label in ["Ficha do projeto", "+ Memória", "+ Projeto", "+ Nota no Obsidian"] {
                        sizes.push(small_btn(ui, label).rect.size());
                    }
                });
            });
        });
    });
    assert_eq!(sizes.len(), 4);
    assert!(sizes.iter().all(|s| (s.y - SMALL_BUTTON_HEIGHT).abs() < 1.0), "alturas {sizes:?}");
    assert!(sizes.iter().all(|s| s.x > 60.0 && s.x <= 280.0), "larguras {sizes:?}");
}

/// Defeito: cartões lado a lado ficavam de alturas diferentes (Início e Automações). Depois de dois quadros, todos
/// os cartões do mesmo grupo têm a altura do maior.
#[test]
fn cartoes_do_mesmo_grupo_ficam_com_a_mesma_altura() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut heights = Vec::new();
    for _ in 0..3 {
        heights.clear();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.columns(3, |cols| {
                    for (i, lines) in [1, 4, 2].into_iter().enumerate() {
                        let before = cols[i].cursor().top();
                        card_equal(&mut cols[i], "teste-altura", |ui| {
                            for n in 0..lines {
                                ui.label(format!("linha {n}"));
                            }
                        });
                        heights.push(cols[i].cursor().top() - before);
                    }
                });
            });
        });
    }
    assert!(heights.iter().all(|h| (h - heights[0]).abs() < 0.5), "alturas {heights:?}");
    assert!(heights[0] > 80.0, "pelo menos a altura do maior {heights:?}");
}

/// Defeito: com o diff aberto numa janela de 860 px a conversa ficava com ~100 px. A conversa nunca cai de
/// `CHAT_MIN_WIDTH` quando cabe, e a barra lateral recua nas janelas estreitas.
#[test]
fn diff_aberto_deixa_largura_para_a_conversa() {
    for window in [860.0_f32, 1000.0, 1280.0, 1920.0] {
        let side = if t3::sidebar_yields_to_diff(window, true) { 0.0 } else { 284.0 };
        let (min, max) = t3::diff_width_range(window - side);
        assert!(min <= max, "faixa invertida em {window}");
        assert!(window - side - max >= t3::CHAT_MIN_WIDTH - 0.5, "conversa só com {} px em {window}", window - side - max);
    }
    assert!(!t3::sidebar_yields_to_diff(860.0, false), "sem diff a barra fica");
    assert!(!t3::sidebar_yields_to_diff(1280.0, true), "em janela larga a barra fica");
}

/// Defeitos antigos: em 860 px o pictograma e a onda do topo ficavam por cima do título, e a onda atravessava o
/// título da página Uso em 1280 e 1024 px. Na v0.1.2 (D1, visual do t3code) o cabeçalho deixou de ter enfeite:
/// agora é uma faixa compacta de título + subtítulo que cabe sem cortar em qualquer largura do app.
#[test]
fn cabecalho_da_pagina_e_compacto_e_sem_enfeite() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut seen = Vec::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            for window in [780.0_f32, 1200.0, 1840.0] {
                ui.allocate_ui(vec2(window, 400.0), |ui| {
                    let top = ui.cursor().top();
                    masthead(ui, "Uso", "contas, bots e ferramentas", "Contas, bots e ferramentas lidos ao vivo.", 2);
                    seen.push((window, ui.cursor().top() - top, ui.min_rect().width()));
                });
            }
        });
    });
    for (window, height, used) in &seen {
        assert!(*height <= 72.0, "cabeçalho alto demais em {window}: {height}");
        assert!(*used <= window + 0.5, "cabeçalho saiu da largura em {window}: {used}");
    }
    assert_eq!(masthead_title("Bots e", "automações").0, "Bots e automações");
    assert_eq!(masthead_title("Uso", "contas, bots e ferramentas"), ("Uso".into(), "contas, bots e ferramentas".into()));
}
