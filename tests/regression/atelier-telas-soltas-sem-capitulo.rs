//! Regressão v0.1.6: as telas eram soltas, sem a história da abertura (`../HISTORIA.md`); cada tela do casco é um
//! capítulo da mesma obra, com o número e o nome no fólio do rodapé, o capítulo no título da página, a escada no fim de
//! um turno e as nuvens no ócio, na mesma folha. Na largura curta, a legenda encolhe e nunca toma o lugar do estado do
//! Vault (a primeira versão esquecia o espaço entre itens e roubava 8 px dele).

use super::testes::*;
use super::*;
use egui_kittest::kittest::{NodeT, Queryable};

#[test]
fn regressao_v016_cada_tela_do_casco_e_o_capitulo_da_tabela() {
    // A tabela da HISTORIA.md, na ordem: número, nome e placa de gravura.
    let tabela = [
        (Semente, "I", "A semente", "busto"),
        (Conversa, "II", "A conversa", "olhos"),
        (Olhar, "III", "O olhar", "olhos"),
        (Rede, "IV", "A rede", "rede"),
        (Maos, "V", "As mãos", "maos"),
        (Portal, "VI", "O portal", "portal"),
        (Arquivo, "VII", "O arquivo", "moldura"),
        (Oficina, "VIII", "A oficina", "oficina-gravura"),
        (Escada, "IX", "A escada", "escada"),
        (Nuvens, "", "Nuvens", "nuvens-gravura"),
    ];
    assert_eq!(Capitulo::TODOS.to_vec(), tabela.iter().map(|t| t.0).collect::<Vec<_>>());
    for (capitulo, numero, nome, gravura) in tabela {
        assert_eq!((capitulo.numero(), capitulo.nome(), capitulo.gravura()), (numero, nome, gravura), "{capitulo:?}");
    }
    // Cada página e cada janela por cima no seu capítulo.
    let paginas = [
        (Page::Home, false, Semente),
        (Page::Home, true, Conversa),
        (Page::Graph, false, Rede),
        (Page::Auto, false, Maos),
        (Page::Apps, false, Portal),
        (Page::Memory, false, Arquivo),
        (Page::Settings, false, Oficina),
    ];
    for (page, conversa, esperado) in paginas {
        assert_eq!(capitulo_da_pagina(page, conversa), esperado, "página {}", page as u8);
    }
    assert_eq!(capitulo_da_pagina(Page::Memory, true), Arquivo, "a conversa aberta só conta no Início");
    use agentico::Overlay;
    let janelas = [
        (Overlay::Uso, Some(Portal)),
        (Overlay::Automacao, Some(Maos)),
        (Overlay::Git, Some(Oficina)),
        (Overlay::Projeto, Some(Oficina)),
        (Overlay::Previa, Some(Oficina)),
        (Overlay::Anexo, None),
        (Overlay::Captura, None),
    ];
    for (janela, esperado) in janelas {
        assert_eq!(capitulo_da_janela(janela), esperado, "{janela:?}");
    }
}

#[test]
fn epigrafes_sao_uma_linha_curta_e_cada_capitulo_tem_a_sua() {
    let mut vistas = std::collections::HashSet::new();
    for capitulo in Capitulo::TODOS {
        let e = capitulo.epigrafe();
        assert!(!e.contains('\n') && e.ends_with('.') && e.chars().count() <= 56, "{capitulo:?}: \"{e}\"");
        assert!(e.chars().next().is_some_and(char::is_uppercase), "{capitulo:?}: \"{e}\"");
        assert!(vistas.insert(e), "epígrafe repetida: {e}");
        assert_eq!(capitulo.no_titulo().to_lowercase(), capitulo.nome().to_lowercase());
        assert!(capitulo.no_titulo().chars().next().is_some_and(char::is_lowercase), "{capitulo:?}");
    }
}

fn momento(agora: f64, pagina: Capitulo) -> Momento {
    Momento { agora, pagina, por_cima: None, conversa: Some(Id::new("c1")), trabalhando: false, rodando: false, gesto: true }
}

#[test]
fn livro_sobe_a_escada_no_fim_do_turno_e_passa_as_nuvens_no_ocio() {
    let mut livro = Livro::default();
    // A primeira folha chega assentada.
    assert_eq!(livro.virar(momento(0.0, Conversa)), Conversa);
    assert_eq!(livro.virou_em, f64::NEG_INFINITY);
    // A conversa aberta trabalha e para: a escada fica ESCADA segundos e a folha volta à conversa.
    assert_eq!(livro.virar(Momento { trabalhando: true, rodando: true, ..momento(1.0, Conversa) }), Conversa);
    assert_eq!(livro.virar(momento(5.0, Conversa)), Escada);
    assert_eq!(livro.virou_em, 5.0, "a página virou agora");
    assert_eq!(livro.virar(momento(5.0 + ESCADA - 0.1, Conversa)), Escada);
    assert_eq!(livro.virar(momento(5.0 + ESCADA, Conversa)), Conversa);
    // Trocar de conversa no meio de um turno não é fim de tarefa.
    livro.virar(Momento { trabalhando: true, rodando: true, ..momento(20.0, Conversa) });
    assert_eq!(livro.virar(Momento { conversa: Some(Id::new("c2")), rodando: true, ..momento(21.0, Conversa) }), Conversa);
    // A janela por cima vale para a folha, não para o título da página.
    assert_eq!(livro.virar(Momento { por_cima: Some(Portal), ..momento(30.0, Semente) }), Portal);
    assert_eq!(livro.pagina, Some(Semente));
    // Ócio: sem gesto e nada rodando por OCIO segundos, nuvens; um gesto traz o capítulo de volta.
    let quieto = |agora: f64| Momento { gesto: false, ..momento(agora, Arquivo) };
    assert_eq!(livro.virar(quieto(40.0)), Arquivo);
    assert_eq!(livro.virar(quieto(30.0 + OCIO - 1.0)), Arquivo);
    assert_eq!(livro.virar(quieto(30.0 + OCIO)), Nuvens);
    assert_eq!(livro.pagina, Some(Arquivo), "o título continua o da página");
    assert_eq!(livro.virar(Momento { rodando: true, ..quieto(30.0 + OCIO + 1.0) }), Arquivo, "com turno rodando não há ócio");
    assert_eq!(livro.virar(quieto(30.0 + OCIO + 2.0)), Nuvens);
    assert_eq!(livro.virar(momento(30.0 + OCIO + 3.0, Arquivo)), Arquivo);
}

// v0.2.1 (mudança de propósito): o rodapé perdeu a legenda do capítulo com epígrafe ("VI · O portal — Cada conta é uma
// porta…"), que o Bernardo achou "AI slop". O rodapé é só a barra de estado, e o estado do Vault continua à vista.
#[test]
fn rodape_sem_legenda_de_capitulo_e_com_o_estado_do_vault() {
    let mut falhas = Vec::new();
    for page in PAGINAS {
        let h = folha_do_app(page, vec2(1280.0, 850.0));
        let capitulo = capitulo_da_pagina(page, false);
        let folio = format!("{} · {}", capitulo.numero(), capitulo.nome());
        if !capitulo.numero().is_empty() && h.query_by_label_contains(&folio).is_some() {
            falhas.push(format!("página {}: a legenda \"{folio}\" voltou ao rodapé", page as u8));
        }
        if h.query_by_label("Vault a verificar").is_none() {
            falhas.push(format!("página {}: sem o estado do Vault no rodapé", page as u8));
        }
    }
    assert!(falhas.is_empty(), "{}", falhas.join("\n"));
}

#[allow(dead_code)]
fn toda_folha_mostrava_o_capitulo_no_rodape_v020() {
    let mut falhas = Vec::new();
    // Na janela larga a epígrafe entra; na mínima, entra se couber (a regra de largura está no teste abaixo).
    for (tamanho, com_epigrafe) in [(vec2(1280.0, 850.0), Some(true)), (vec2(860.0, 620.0), None)] {
        for page in PAGINAS {
            let h = folha_do_app(page, tamanho);
            let capitulo = capitulo_da_pagina(page, false);
            let folio = format!("{} · {}", capitulo.numero(), capitulo.nome());
            let nome = format!("página {} em {tamanho:?}", page as u8);
            let Some(no) = h.query_by_label_contains(&folio) else {
                falhas.push(format!("{nome}: sem a legenda \"{folio}\" no rodapé"));
                continue;
            };
            // Um rótulo do egui leva o texto no valor do nó acessível.
            let texto = no.accesskit_node().label().filter(|l| !l.is_empty()).or_else(|| no.value()).unwrap_or_default();
            if com_epigrafe.is_some_and(|com| texto.contains(capitulo.epigrafe()) != com) {
                falhas.push(format!("{nome}: epígrafe faltando na legenda \"{texto}\""));
            }
            let (legenda, estado) = (no.rect(), h.get_by_label("Vault a verificar").rect());
            if legenda.bottom() < tamanho.y - 30.0 {
                falhas.push(format!("{nome}: a legenda não está no rodapé: {legenda:?}"));
            }
            if legenda.left() < estado.right() + 8.0 {
                falhas.push(format!("{nome}: a legenda cobre o estado do Vault: {legenda:?} x {estado:?}"));
            }
        }
    }
    assert!(falhas.is_empty(), "{}", falhas.join("\n"));
}

#[test]
fn legenda_encolhe_para_o_capitulo_e_some_sem_deixar_o_estado_sem_lugar() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let folga = 260.0;
    let (mut com, mut sem) = (0.0, 0.0);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        virar_pagina(ctx, momento(0.0, Portal));
        let c = cores();
        com = ctx.fonts(|f| f.layout_job(job_legenda(Portal, true, &c, 1.0))).size().x;
        sem = ctx.fonts(|f| f.layout_job(job_legenda(Portal, false, &c, 1.0))).size().x;
    });
    assert!(sem < com);
    // Cada rótulo da linha leva também o espaço entre itens.
    let entre = ctx.style().spacing.item_spacing.x;
    // Largura do rodapé que sobra → o que a legenda mostra.
    for (largura, esperado) in [(com + entre + folga + 1.0, Some(true)), (com + entre + folga - 1.0, Some(false)), (sem + entre + folga + 1.0, Some(false)), (sem + entre + folga - 1.0, None)] {
        let mut usado = 0.0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            virar_pagina(ctx, momento(1.0, Portal));
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(largura, 30.0), |ui| {
                    ui.horizontal(|ui| {
                        let antes = ui.available_width();
                        legenda(ui, folga);
                        usado = antes - ui.available_width();
                    });
                });
            });
        });
        let mostrou = if usado <= 0.5 { None } else { Some(usado > sem + entre + 1.0) };
        assert_eq!(mostrou, esperado, "largura {largura}: usou {usado} (com epígrafe {com}, só o capítulo {sem})");
        assert!(largura - usado >= folga - 0.5, "largura {largura}: sobrou {} para o estado", largura - usado);
    }
}

// v0.2.1 (mudança de propósito): o Uso é uma página só, a do T3; pedir a janela de Uso abre a página.
#[test]
fn pedir_a_janela_de_uso_abre_a_pagina_uso() {
    let mut h = folha_do_app(Page::Home, vec2(1280.0, 850.0));
    let ctx = h.ctx.clone();
    h.state_mut().open_overlay(&ctx, agentico::Overlay::Uso);
    h.run_steps(2);
    assert!(h.state().page == Page::Apps, "abriu a página Uso");
    assert!(h.state().ag.overlay.is_none(), "sem a gaveta antiga por cima do Início");
}
