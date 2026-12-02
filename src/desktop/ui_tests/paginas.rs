//! Testes de interface com cliques de verdade: páginas (Uso, Início, Automações) e avisos do rodapé.

use super::*;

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
