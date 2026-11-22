//! Teste dos cartões "Seus bots" com os textos longos de bots reais (nomes e rotinas sem espaços, links).

use super::*;
use crate::fontes::{BotInfo, Fontes, Routine, Usage};

fn fontes_reais() -> Fontes {
    let mut fontes = Fontes::default();
    for n in 0..7 {
        fontes.bots.push(BotInfo {
            id: format!("b{n}"),
            name: format!("sett-bot-publicador-de-conteudo-instagram-linkedin-google-meu-negocio-{n}"),
            title: "https://sett.company.example/painel/operacoes/publicacao/automatica/semanal/relatorio-completo-de-resultados".into(),
            provider: "claude-code-runtime-com-nome-comprido".into(),
            model: "claude-sonnet-5-5".into(),
            effort: "high".into(),
            access: String::new(),
        });
        for r in 0..3 {
            fontes.routines.push(Routine {
                id: format!("r{n}-{r}"),
                agent_id: format!("b{n}"),
                name: "agendar_post_google_17h_a_partir_do_instagram_segunda_quarta_sexta_12h30_revisado_pelo_time".into(),
                active: r == 0,
                schedule: serde_json::json!({"kind": "weekdays", "time": "09:00"}),
                ..Default::default()
            });
        }
        fontes.usage.push(Usage { agent_id: format!("b{n}"), provider: "claude".into(), model: "claude-sonnet-5-5".into(), ..Default::default() });
    }
    fontes
}

pub(crate) fn cartoes_de_bots_com_texto_longo() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    use egui_kittest::kittest::Queryable;
    for (w, h) in [(1920.0_f32, 1000.0_f32), (1600.0, 900.0), (1280.0, 850.0), (1024.0, 700.0), (860.0, 620.0)] {
        for dark in [false, true] {
            crate::tema::definir_escuro(dark);
            let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(|cc| {
                let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
                app.motion_on = false;
                app.page = Page::Apps;
                app.fontes = Some(fontes_reais());
                app
            });
            harness.run_steps(8);
            let mut rects = Vec::new();
            for fragment in ["sett-bot-publicador", "agendar_post_google", "https://sett", "30 dias", "runtime", "Conversar no Início"] {
                rects.extend(harness.query_all_by_label_contains(fragment).map(|n| (fragment, n.rect())));
            }
            assert!(!rects.is_empty());
            for (fragment, r) in &rects {
                assert!(r.max.x <= w - 16.0 && r.min.x >= 0.0, "“{fragment}” passa da janela de {w}x{h}: {r:?}");
            }
        }
    }
    crate::tema::definir_escuro(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Seus bots" parecia cortado: cada cartão tinha a altura do próprio texto e a linha ficava serrilhada. Agora os
    /// cartões da mesma linha dividem a altura do maior (grupo `seus-bots-N`, `card_equal`).
    #[test]
    fn seus_bots_da_mesma_linha_dividem_a_altura() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(false);
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Apps;
            app.fontes = Some(fontes_reais());
            app
        });
        harness.run_steps(8);
        let altura = |grupo: &str| harness.ctx.data(|d| d.get_temp::<(u64, f32, f32)>(egui::Id::new(("card-igual", grupo))));
        let (_, agora, antes) = altura("seus-bots-0").expect("os cartões dos bots usam o grupo de altura igual");
        assert!(agora > 40.0 && (agora - antes).abs() < 0.5, "a altura da linha estabilizou: {agora} / {antes}");
    }

    /// A página Uso mostra tokens, mensagens e sessões do Grok lidos de `~/.grok`, junto do plano.
    #[test]
    fn uso_mostra_os_tokens_do_grok() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        use egui_kittest::kittest::Queryable;
        crate::tema::definir_escuro(false);
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Apps;
            let mut fontes = fontes_reais();
            fontes.subs.grok = Some(crate::fontes::Grok { plan: "SuperGrok Plus".into(), ..Default::default() });
            app.fontes = Some(fontes);
            app.grok_uso = Some(crate::grok::Uso { sessoes: 4, mensagens: 31, entrada: 12_400, saida: 950, modelos: vec![], ultimo: String::new() });
            app
        });
        harness.run_steps(8);
        let node = harness.get_by_label_contains("de entrada · 950 de saída · 31 mensagens em 4 sessões");
        assert!(node.rect().max.x <= 1280.0);
    }
}
