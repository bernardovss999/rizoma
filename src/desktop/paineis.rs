//! Automações (bots, rotinas e esteiras), IAs locais (ferramentas de texto, assinaturas e uso) e o painel
//! de detalhes do grafo de ferramentas. Tudo vem de [`Fontes`], lido ao vivo e só para leitura.

use super::inicio::plan_name;
use super::*;
mod painel_ferramenta;
mod uso_assinaturas;
mod automacoes_pagina;
mod terminal_links;
mod diff_extra;
mod painel_direito;
mod ajuda_scripts;
pub(in crate::desktop) mod ajuda_largura;
mod ajuda_fechar;
mod ajuda_pr_url;
mod ajuda_metadados;
mod ajuda_anuncio;
pub(in crate::desktop) mod ajuda_ajustes;
#[cfg(test)]
pub(in crate::desktop) use ajuda_ajustes::usar_arquivo as usar_arquivo_de_ajustes_do_painel;
#[cfg(test)]
pub(in crate::desktop) use ajuda_fechar::ROTULO as ROTULO_FECHAR_PAINEL;
#[cfg(test)]
pub(in crate::desktop) use ajuda_largura::guardada as largura_guardada_do_painel;
#[cfg(test)]
pub(in crate::desktop) use ajuda_scripts::AVISO_INVALIDO as AVISO_T3_INVALIDO;
pub(in crate::desktop) use painel_direito::abrir_no_sistema;
pub(in crate::desktop) use painel_direito::invalidar_pasta;
#[cfg(test)]
pub(in crate::desktop) use arquivos_extra::{salvar_script, scripts_personalizados};
#[cfg(test)]
pub(in crate::desktop) use painel_direito::scripts_do_projeto;
mod diff_lado;
mod arquivos_extra;
mod pr_painel;
mod forja_tela; // ENCAIXE v021-bugs: telas de pull requests e issues
pub(in crate::desktop) use forja_tela::{Forja, PedidoDeConversa, Tela, falha_da_gh, frase_com_acao};
mod arquivos_visualizador;
mod previa_aba;
pub(in crate::desktop) use previa_aba::{abrir_link_na_previa, comando_da_previa, link_local, zoom_da_previa};
pub(in crate::desktop) use painel_direito::AbaDireita;
pub(in crate::desktop) use pr_painel::abrir_pr_no_painel;
#[cfg(test)]
pub(in crate::desktop) use pr_painel::url_no_painel as url_do_pr_no_painel;
#[cfg(test)] // ENCAIXE integração: paridade-d (desenhar_prs) e paridade-c (desenhar_pr)
pub(in crate::desktop) use pr_painel::{EstadoPr, desenhar as desenhar_prs, desenhar as desenhar_pr};
/// Só para os testes: o estado do painel direito de PRs.
#[cfg(test)]
pub(in crate::desktop) use pr_painel::estado_pr as estado_do_painel_de_prs;
/// Só para os testes: o PR selecionado no painel de PRs.
#[cfg(test)]
pub(in crate::desktop) fn estado_pr_para_teste(ctx: &egui::Context) -> Option<u64> {
    pr_painel::estado_pr(ctx).lock().unwrap_or_else(|x| x.into_inner()).selecionado
}
pub(in crate::desktop) use diff_extra::visible_with_hide_tests;
pub(in crate::desktop) use terminal_links::{abrir_link, is_activation, link_na_coluna};
pub(in crate::desktop) use diff_lado::{caixa_de_comentario, linhas_lado_a_lado};
use crate::fontes::{BotInfo, Totals, UsageSum, describe_schedule, human_tokens, money, status_ok, status_pt};

fn stat(ui: &mut Ui, value: &str, label: &str, note: &str) {
    card_equal(ui, "stat", |ui| {
        // Número grande do T3 (`UsageLimitsPooled`): o maior texto do cartão, acima do rótulo.
        ui.label(bold(value, tipo::TITULO_PAGINA, c_ink()));
        ui.label(bold(label, tipo::CORPO, c_ink()));
        if !note.is_empty() {
            ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(c_muted()));
        }
    });
}

/// Título de seção de uma página (`SettingsSection` do T3): 16 px em negrito, abaixo dos 20 px do título da página,
/// com a nota em cinza logo embaixo e 16 px de folga em cima.
pub(super) fn section_title(ui: &mut Ui, title: &str, note: &str) {
    ui.add_space(espaco::L);
    ui.label(display(title, tipo::TITULO_SECAO, c_ink()));
    if !note.is_empty() {
        ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(c_muted()));
    }
    ui.add_space(espaco::XS);
}

fn status_tag(ui: &mut Ui, status: &str) {
    let (fill, text) = match status_ok(status) {
        Some(true) => (c_destaque().gamma_multiply(0.55), DEEP),
        Some(false) => (c_perigo().gamma_multiply(0.28), DEEP),
        None if status.is_empty() => (c_line().gamma_multiply(0.6), c_muted()),
        None => (c_aviso().gamma_multiply(0.3), DEEP),
    };
    tag(ui, status_pt(status), fill, text);
}

fn usage_line(sum: &UsageSum) -> String {
    format!(
        "{} turnos · {} de entrada · {} em cache · {} de saída · {} estimados",
        sum.turns,
        human_tokens(sum.input),
        human_tokens(sum.cached),
        human_tokens(sum.output),
        money(sum.cost)
    )
}

fn totals_lines(ui: &mut Ui, totals: &Totals) {
    ui.label(RichText::new(format!("{} sessões nos últimos 30 dias", totals.sessions)).size(tipo::CORPO));
    ui.label(
        RichText::new(format!(
            "{} de entrada · {} de saída · custo registrado {}",
            human_tokens(totals.input),
            human_tokens(totals.output),
            money(totals.cost)
        ))
        .size(tipo::CONTROLE)
        .color(c_muted()),
    );
    if !totals.models.is_empty() {
        let names = model_names(&totals.models);
        ui.label(RichText::new(format!("Modelos: {}", names.join(", "))).size(tipo::SECUNDARIO).color(c_muted()));
    }
    if !totals.providers.is_empty() {
        ui.label(RichText::new(format!("Cobrança por: {}", totals.providers.join(", "))).size(tipo::SECUNDARIO).color(c_muted()));
    }
    if !totals.last_at.is_empty() {
        ui.label(RichText::new(format!("Último uso: {}", totals.last_at)).size(tipo::SECUNDARIO).color(c_muted()));
    }
}

/// Os nomes de modelo para mostrar. O OpenCode grava o modelo como objeto (`{"id":"big Pickle","providerID":"opencode"}`)
/// e ele chegava cru na tela; aqui vale só o `id`, sem repetir o que já saiu.
fn model_names(raw: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for item in raw {
        let id = match serde_json::from_str::<serde_json::Value>(item.trim()) {
            Ok(value) if value.is_object() => value["id"].as_str().map(str::to_owned),
            _ => Some(item.clone()),
        };
        let Some(id) = id.filter(|id| !id.trim().is_empty()) else { continue };
        let name = crate::ecosystem::pretty(&id);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn billing_name(billing: &str) -> String {
    match billing {
        "google_play_subscription" => "assinatura pelo Google Play".into(),
        "apple_subscription" | "app_store_subscription" => "assinatura pela App Store".into(),
        "stripe_subscription" => "assinatura no site (cartão)".into(),
        "" => "sem dado".into(),
        other => other.replace('_', " "),
    }
}

impl Desktop {
    fn open_harness(&mut self, ctx: &egui::Context, label: &str) {
        let Some(harness) = self.harnesses.iter().find(|h| h.label == label).cloned() else {
            return;
        };
        let local = self.local.clone();
        let label = label.to_owned();
        // A pasta do cofre fica no Drive: abrir o processo nela é feito fora da thread da janela.
        self.background(ctx, move || {
            let result = match &harness.delivery {
                harness::Delivery::OpenBot => local.as_ref().ok_or_else(|| "Rizoma indisponível.".into()).and_then(Local::open_openbot),
                harness::Delivery::Cli { exe, .. } => {
                    let dir = local.as_ref().map(|l| l.vault().to_path_buf()).unwrap_or_default();
                    harness::open_cli(exe, &dir)
                }
                harness::Delivery::App(open) => harness::launch_app(open),
            };
            result.map_err(|e| e.to_string())
        }, move |d, result| match result {
            Ok(()) => d.notice(format!("{label} abrindo."), false),
            Err(error) => d.notice(error, true),
        });
    }

    /// Leva o harness para o compositor do Início.
    fn talk_to(&mut self, target: Target) {
        self.target = Some(target);
        self.current = None;
        self.page = Page::Home;
    }

    /// `group`: os cartões de uma mesma linha acompanham o mais alto (ver `card_equal`); `None` deixa cada um com o seu tamanho.
    fn bot_row(&mut self, ui: &mut Ui, fontes: &Fontes, bot: &BotInfo, group: Option<&str>) {
        card_with(ui, group, |ui| {
            ui.horizontal(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                let logo = crate::ecosystem::vendor(&bot.model).1;
                crate::ecosystem::draw_logo(ui.painter(), &self.logos, logo, tile, 1.0);
                ui.vertical(|ui| {
                    ui.label(bold(&bot.name, tipo::CORPO, c_ink()));
                    let mut line = vec![crate::ecosystem::pretty(&bot.model)];
                    if !bot.effort.is_empty() {
                        line.push(format!("esforço {}", bot.effort));
                    }
                    if !bot.provider.is_empty() {
                        line.push(format!("runtime {}", bot.provider));
                    }
                    ui.label(RichText::new(line.join(" · ")).size(tipo::SECUNDARIO).color(c_muted()));
                });
            });
            if !bot.title.is_empty() {
                ui.label(RichText::new(&bot.title).size(tipo::SECUNDARIO).color(c_muted()));
            }
            let routines = fontes.routines_of(&bot.id);
            if !routines.is_empty() {
                let active = routines.iter().filter(|r| r.active).count();
                ui.label(RichText::new(format!("{} rotinas, {active} ativas", routines.len())).size(tipo::SECUNDARIO).strong());
                for routine in routines.iter().take(5) {
                    ui.label(
                        RichText::new(format!(
                            "{} · {}{}",
                            routine.name,
                            describe_schedule(&routine.schedule),
                            if routine.active { "" } else { " · pausada" }
                        ))
                        .size(tipo::SECUNDARIO)
                        .color(c_muted()),
                    );
                }
            }
            if let Some((_, sum)) = fontes.usage_by_bot().into_iter().find(|(id, _)| *id == bot.id) {
                ui.label(RichText::new(format!("30 dias: {}", usage_line(&sum))).size(tipo::SECUNDARIO).color(c_muted()));
            }
            if small_btn(ui, "Conversar no Início").clicked() {
                self.talk_to(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
            }
        });
    }

}

/// As contas que têm dado real neste computador, na ordem da tela. Uma conta sem plano e sem uso não entra.
fn real_accounts(fontes: &Fontes) -> Vec<(&'static str, Option<&'static str>, crate::ecosystem::Logo)> {
    use crate::ecosystem::Logo;
    let used = |runtime: &str| fontes.usage.iter().any(|u| u.provider == runtime);
    let mut list = Vec::new();
    if fontes.subs.claude.is_some() {
        list.push(("Claude (Claude Code e Desktop)", Some("claude"), Logo::Claude));
    }
    if fontes.subs.codex.is_some() {
        list.push(("ChatGPT / Codex", Some("codex"), Logo::OpenAi));
    }
    if fontes.subs.grok.is_some() || used("grok") {
        list.push(("Grok", Some("grok"), Logo::Xai));
    }
    if !fontes.bots.is_empty() {
        list.push(("OpenBot", None, Logo::OpenBot));
    }
    if fontes.subs.hermes.is_some() {
        list.push(("Hermes Agent", Some("hermes"), Logo::Hermes));
    }
    if fontes.subs.opencode.is_some() {
        list.push(("OpenCode", Some("opencode"), Logo::OpenCode));
    }
    if used("antigravity") {
        list.push(("Google Antigravity / Gemini", Some("antigravity"), Logo::Antigravity));
    }
    list
}

/// Como conseguir o dado quando o app não grava plano nem uso em arquivo local.
fn no_data_hint(label: &str) -> String {
    let lower = label.to_lowercase();
    let what = if lower.contains("grok bot") {
        "O app Grok Bot não registra conta nem uso neste computador. A conta Grok (plano e uso) está no cartão Grok, em IAs locais."
    } else if lower.contains("grok") || lower.contains("xai") {
        "O Grok Bot e o runtime grok não gravam plano nem uso em arquivo local legível. O plano aparece nas configurações da conta no grok.com; o uso de API, no console da xAI."
    } else if lower.contains("antigravity") || lower.contains("gemini") {
        "O Antigravity não grava plano nem uso em arquivo local legível. O plano do Google aparece em one.google.com, na conta Google usada."
    } else if lower.contains("deepseek") || lower.contains("copilot") {
        "Esses apps não gravam plano nem uso em arquivo local legível. Consulte a página da conta de cada um."
    } else {
        "Nenhum arquivo local deste app registra plano ou uso."
    };
    format!("{what} Para trazer ao Rizoma, uma chave de leitura teria de entrar pelo Vault do OpenBot, nunca pelo chat.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A página Uso mostrava o JSON cru do modelo do OpenCode (`{"id":"big Pickle","providerID":"opencode"}`).
    #[test]
    fn modelo_do_opencode_em_json_mostra_so_o_nome() {
        let raw: Vec<String> = [
            r#"{"id":"big Pickle","providerID":"opencode"}"#,
            r#"{"id":"glm 5.3 Flash Free","providerID":"opencode","variant":"high"}"#,
            r#"{"id":"big Pickle","providerID":"opencode","variant":"max"}"#,
            "gpt-6.1-sol",
            "{sem fechar",
        ]
        .map(String::from)
        .into();
        let names = model_names(&raw);
        assert!(names.iter().all(|n| !n.contains("providerID") && !n.contains('{') || n == "{sem fechar"), "{names:?}");
        assert_eq!(names.iter().filter(|n| n.to_lowercase().contains("big pickle")).count(), 1, "sem repetir: {names:?}");
        assert!(names.len() == 4, "{names:?}");
    }

    #[test]
    fn cobranca_e_dica_sem_dado_em_portugues() {
        assert_eq!(billing_name("google_play_subscription"), "assinatura pelo Google Play");
        assert_eq!(billing_name(""), "sem dado");
        assert!(no_data_hint("Grok / xAI").contains("grok.com"));
        assert!(no_data_hint("Google Antigravity / Gemini").contains("one.google.com"));
        assert!(no_data_hint("x").contains("Vault"));
    }

    /// Pedido do Bernardo: só as contas com dado real; o Grok normal entra, o Grok Bot e os sem dado não.
    #[test]
    fn so_contas_com_dado_real_entram_nas_assinaturas() {
        let mut fontes = Fontes::default();
        assert!(real_accounts(&fontes).is_empty(), "sem fonte, nenhum cartão");
        fontes.subs.grok = Some(crate::fontes::Grok { plan: "SuperGrok Plus".into(), ..Default::default() });
        fontes.subs.claude = Some(Default::default());
        fontes.usage.push(crate::fontes::Usage { agent_id: "a".into(), provider: "antigravity".into(), ..Default::default() });
        let titles: Vec<&str> = real_accounts(&fontes).iter().map(|(t, _, _)| *t).collect();
        assert_eq!(titles, ["Claude (Claude Code e Desktop)", "Grok", "Google Antigravity / Gemini"]);
        assert!(titles.iter().all(|t| !t.contains("Grok Bot") && !t.contains("DeepSeek") && !t.contains("Copilot")));
    }

    #[test]
    fn linha_de_uso_mostra_tokens_e_custo() {
        let sum = UsageSum { turns: 3, input: 12_400, cached: 3_828_855, output: 950, cost: 0.61 };
        assert_eq!(usage_line(&sum), "3 turnos · 12,4 mil de entrada · 3,8 mi em cache · 950 de saída · US$ 0,61 estimados");
    }

    fn fontes_de_bots() -> Fontes {
        let mut fontes = Fontes::default();
        for n in 0..6 {
            fontes.bots.push(BotInfo { id: format!("b{n}"), name: format!("Sett Bot {n}"), title: "Resumo bem comprido do que o bot faz, para provar que a linha quebra dentro do cartão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), effort: "high".into(), access: String::new() });
            for r in 0..3 {
                fontes.routines.push(crate::fontes::Routine {
                    id: format!("r{n}-{r}"),
                    agent_id: format!("b{n}"),
                    name: "Agendar post Google 17h a partir do Instagram, segunda, quarta e sexta 12h30".into(),
                    active: r == 0,
                    schedule: serde_json::json!({"kind": "weekdays", "time": "09:00"}),
                    ..Default::default()
                });
            }
            fontes.usage.push(crate::fontes::Usage { agent_id: format!("b{n}"), provider: "claude".into(), model: "claude-sonnet-5-5".into(), ..Default::default() });
        }
        fontes
    }

    /// Defeito (captura 10 do Bernardo): os cartões "Seus bots" estouravam à direita da janela e o texto não quebrava.
    #[test]
    fn cartoes_dos_bots_cabem_na_largura_da_janela() {
        use egui_kittest::kittest::Queryable;
        for (w, h) in [(1920.0_f32, 940.0_f32), (1280.0, 850.0), (1024.0, 700.0), (860.0, 620.0)] {
            let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(|cc| {
                let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
                app.motion_on = false;
                app.page = Page::Apps;
                app.fontes = Some(fontes_de_bots());
                app
            });
            harness.run_steps(8);
            let texts: Vec<_> = harness.get_all_by_label_contains("30 dias").map(|n| n.rect()).chain(harness.get_all_by_label_contains("Agendar post").map(|n| n.rect())).collect();
            assert!(!texts.is_empty());
            assert!(texts.iter().all(|r| r.max.x <= w + 0.5), "texto fora da janela de {w}x{h}: {texts:?}");
            let buttons: Vec<_> = harness.get_all_by_label("Conversar no Início").map(|n| n.rect()).collect();
            assert!(!buttons.is_empty(), "os bots aparecem em {w}x{h}");
            assert!(buttons.iter().all(|r| r.max.x <= w + 0.5), "botão fora da janela de {w}x{h}: {buttons:?}");
        }
    }

    /// Defeito (captura 06 e auditoria): colunas da tabela de rotinas do modal Automações passavam por baixo dos botões.
    #[test]
    fn colunas_da_tabela_de_rotinas_nao_passam_por_baixo_dos_botoes() {
        for width in [640.0_f32, 700.0, 820.0, 1000.0] {
            let actions = 290.0;
            let (next_x, state_x, name_room, next_room) = super::agentico::routine_columns(width, actions);
            assert!(16.0 + 26.0 + name_room <= next_x, "nome invade a próxima execução em {width}");
            assert!(next_x + next_room <= state_x, "próxima execução invade o estado em {width}");
            assert!(state_x + 100.0 <= width - actions, "estado invade os botões em {width}");
        }
    }

    /// Defeito (auditoria): em 860x620 a tabela do modal Automações aparecia só com o cabeçalho; os botões da linha
    /// têm de estar na janela.
    #[test]
    fn modal_de_automacoes_mostra_as_linhas_em_860_por_620() {
        use egui_kittest::kittest::Queryable;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(860.0, 620.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.fontes = Some(fontes_de_bots());
            app.ag.overlay = Some(super::agentico::Overlay::Automacao);
            app
        });
        harness.run_steps(10);
        let rect = harness.get_all_by_label("Rodar agora").next().expect("a primeira rotina aparece").rect();
        assert!(rect.max.x <= 860.0 && rect.max.y <= 620.0 && rect.min.x >= 0.0, "botão fora da janela: {rect:?}");
    }

    /// Assistente "Nova rotina" no Início: do primeiro passo até o pedido, sem enviar nada (não há OpenBot nos testes).
    #[test]
    fn assistente_de_nova_rotina_leva_do_nome_ao_pedido() {
        use egui_kittest::kittest::Queryable;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.fontes = Some(fontes_de_bots());
            app.ag.overlay = Some(super::agentico::Overlay::Automacao);
            app.creator = Some(esteiras_view::Creator::new(fontes_de_bots().bots[0].clone(), true));
            app
        });
        harness.run_steps(6);
        {
            let creator = harness.state_mut().creator.as_mut().unwrap();
            creator.name = "Resumo diário".into();
            creator.instruction = "Resuma o dia.".into();
        }
        harness.run_steps(3);
        harness.get_by_label("Próximo").click();
        harness.run_steps(4);
        harness.get_by_label("Sex").click();
        harness.run_steps(3);
        harness.get_by_label("08:00").click();
        harness.run_steps(3);
        {
            let c = harness.state().creator.as_ref().unwrap();
            assert_eq!((c.form.kind, c.form.weekday, c.form.time.as_str(), c.step), (crate::esteiras::Kind::Weekly, 5, "08:00", 1));
            let text = esteiras_view::wizard_request(c, "2026-11-19T10:00:00-03:00").unwrap();
            assert!(text.contains("Resumo diário") && text.contains("weekly"), "{text}");
        }
        harness.get_by_label("Próximo").click();
        harness.run_steps(4);
        assert_eq!(harness.state().creator.as_ref().unwrap().step, 2);
        harness.get_by_label("Criar rotina").click();
        harness.run_steps(4);
        assert!(harness.state().changes.is_empty(), "sem OpenBot, nada é enviado");
    }

    /// A prévia da próxima execução: dias úteis às 09:00 numa quinta-feira às 10:00 cai na sexta; mensal e uma vez também.
    #[test]
    fn previa_da_proxima_execucao_conta_certo() {
        use crate::esteiras::{Kind, ScheduleForm};
        let now = "2026-11-19 10:00:00"; // quinta-feira
        let form = |kind, time: &str| ScheduleForm { kind, time: time.into(), weekday: 1, day: 1, hours: 4, date: "2026-12-05".into() };
        let text = |f: &ScheduleForm| esteiras_view::next_run_minutes(f, now).map(|at| esteiras_view::describe_next_run(at, now));
        assert_eq!(text(&form(Kind::Weekdays, "09:00")).as_deref(), Some("amanhã, 09:00"));
        assert_eq!(text(&form(Kind::Daily, "18:00")).as_deref(), Some("hoje, 18:00"));
        assert_eq!(text(&form(Kind::Weekly, "09:30")).as_deref(), Some("segunda, 09:30"));
        assert_eq!(text(&form(Kind::Monthly, "07:00")).as_deref(), Some("01/12, 07:00"));
        assert_eq!(text(&form(Kind::Once, "12:00")).as_deref(), Some("05/12, 12:00"));
        assert_eq!(text(&form(Kind::Daily, "9h")), None, "hora mal escrita não tem prévia");
    }
}

#[cfg(test)]
#[path = "../../tests/regression/painel-diff-ocultar-testes-ligado.rs"]
mod painel_diff_ocultar_testes_ligado;
