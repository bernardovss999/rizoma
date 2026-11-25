//! Início: o harness agêntico da Sett.
//!
//! Inspirado no t3code (threads por projeto, uma sessão do provedor por thread, streaming da resposta,
//! passos, arquivos alterados e diff) e na ideia de times do OpenBot (mandar a tarefa a um bot e acompanhar a
//! entrega). Os CLIs rodam sem console, pelo motor de `sessions.rs`; os bots recebem a mensagem pela API local
//! do OpenBot e o Rizoma acompanha a entrega até a resposta.

use super::*;
mod markdown_vista;
mod visao_markdown;
pub(in crate::desktop) use visao_markdown::*;
mod paragrafo_fluido;
mod formula_ui;
mod video_ui;
mod abrir_links;
pub(in crate::desktop) use abrir_links::*;
mod acompanhar_turnos;
mod enviar_turno;
use crate::fontes::status_pt;
use crate::sessions::{self, Access, Event, Provider, Request};
use crate::t3::markdown::{self as md, Block, Inline};
use crate::threads::{self, Message, Role};

pub(super) fn provider_of(label: &str) -> Option<Provider> {
    match label {
        "Claude Code" => Some(Provider::ClaudeCode),
        "Codex CLI" => Some(Provider::Codex),
        "OpenCode CLI" => Some(Provider::OpenCode),
        "Hermes Agent" => Some(Provider::Hermes),
        "Grok CLI" => Some(Provider::Grok),
        _ => None,
    }
}

pub(super) struct DestinoMenu {
    pub texto: String,
    pub enabled: bool,
}

/// CLIs com motor de sessão, mais Cursor e Gemini. Sem o programa, o item fica "não instalado".
pub(super) fn destinos_do_seletor(harnesses: &[crate::harness::Harness]) -> Vec<DestinoMenu> {
    const AVISO: &[&str] = &["Cursor CLI", "Gemini CLI"];
    let mut itens: Vec<DestinoMenu> = harnesses
        .iter()
        .filter_map(|h| {
            let motor = provider_of(&h.label).is_some();
            match &h.delivery {
                crate::harness::Delivery::Cli { .. } if motor => {
                    Some(DestinoMenu { texto: h.label.clone(), enabled: true })
                }
                crate::harness::Delivery::Cli { .. } if AVISO.contains(&h.label.as_str()) => {
                    Some(DestinoMenu { texto: h.label.clone(), enabled: false })
                }
                _ => None,
            }
        })
        .collect();
    for nome in AVISO {
        if !harnesses.iter().any(|h| h.label == *nome) {
            itens.push(DestinoMenu { texto: format!("{nome} · não instalado"), enabled: false });
        }
    }
    itens
}

/// Acompanha uma mensagem enviada a um bot do OpenBot até a resposta, como `openbot-cli run --wait`.
pub(super) fn follow_bot(local: Local, bot: String, text: String, ctx: egui::Context) -> mpsc::Receiver<Event> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let send = |event: Event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        };
        let sent = match local.send_to_openbot_with(&bot, &text, false) {
            Ok(sent) => sent,
            Err(error) => {
                send(Event::Error(error.to_string()));
                send(Event::Done { ok: false, summary: String::new() });
                return;
            }
        };
        send(Event::Started { session_id: sent.delivery.clone() });
        let mut last = String::new();
        let mut warned = false;
        // Até 45 minutos, de 2,5 em 2,5 s. Se o OpenBot reiniciar, a entrega continua no banco e a leitura volta.
        for _ in 0..1080 {
            thread::sleep(Duration::from_millis(2500));
            let Ok(delivery) = local.openbot_delivery(&sent.agent_id, &sent.delivery) else {
                continue;
            };
            if delivery.status != last {
                last = delivery.status.clone();
                send(Event::Tool { name: "OpenBot".into(), detail: status_pt(&delivery.status).into(), output: String::new(), truncated: false });
            }
            if delivery.ended() {
                let ok = delivery.status == "completed";
                if let Some(answer) = delivery.answer {
                    send(Event::Text(answer));
                }
                let summary = delivery.error.unwrap_or_else(|| {
                    if ok { String::new() } else { format!("A entrega terminou {}.", status_pt(&delivery.status)) }
                });
                send(Event::Done { ok, summary });
                return;
            }
            // Uma pergunta ou aprovação do bot trava a entrega até alguém responder no OpenBot.
            let waiting = local.openbot_pending(&sent.agent_id).unwrap_or(0) > 0;
            if waiting && !warned {
                send(Event::Tool {
                    name: "OpenBot".into(),
                    detail: "esperando você: responda a pergunta ou a aprovação no OpenBot".into(), output: String::new(), truncated: false });
            }
            warned = waiting;
        }
        send(Event::Done { ok: false, summary: "Sem resposta em 45 minutos. A tarefa continua no OpenBot.".into() });
    });
    receiver
}

pub(super) fn target_logo(target: &Target) -> crate::ecosystem::Logo {
    match target {
        Target::Cli { label } | Target::Agent { cli: label, .. } => crate::ecosystem::harness_logo(label),
        Target::Bot { .. } => crate::ecosystem::Logo::OpenBot,
    }
}

#[cfg(windows)]
fn hide_console(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut std::process::Command) {}

impl Desktop {
    pub(super) fn save_threads(&mut self) {
        self.threads_dirty_at = None;
        self.report_thread_save_error();
        let Some(local) = &self.local else {
            return;
        };
        // A serialização fica neste quadro; o disco é outra thread (a última versão vence).
        if let Err(error) = threads::queue_save(&local.data_path("harness-threads.json"), &self.threads) {
            self.notice(format!("Não gravei as threads: {error}"), true);
        }
    }

    pub(super) fn report_thread_save_error(&mut self) {
        if let Some(error) = threads::take_save_error() {
            self.notice(format!("Não gravei as threads: {error}"), true);
        }
    }

    pub(super) fn save_agents(&mut self) {
        let Some(local) = &self.local else {
            return;
        };
        if let Err(error) = crate::agentes::save(&local.data_path("agentes.json"), &self.agents) {
            self.notice(format!("Não gravei os agentes: {error}"), true);
        }
    }

    fn work_mode(&self) -> String {
        match self.t3.mode.as_str() {
            "talk" | "plan" | "create" => self.t3.mode.clone(),
            _ => {
                if self.t3.plan {
                    "plan".into()
                } else {
                    "talk".into()
                }
            }
        }
    }

    pub(super) fn thread_index(&self, id: &str) -> Option<usize> {
        self.threads.iter().position(|t| t.id == id)
    }

}

impl Desktop {
    fn registrar_atividade(&mut self, ok: bool, titulo: &str, destino: &str) {
        let Some(path) = self.local.as_ref().map(|l| l.data_path("atividades.jsonl")) else { return };
        let carimbo = crate::local::now_stamp();
        let (dia, hora) = carimbo.split_once(' ').map(|(d, h)| (d.to_string(), h.chars().take(5).collect())).unwrap_or((carimbo, String::new()));
        let texto = crate::atividades::fato_turno(ok, titulo, destino);
        std::thread::spawn(move || {
            let _ = crate::atividades::registrar(&path, &dia, &hora, &texto);
        });
        self.atividade_pronta = false;
    }

    /// O pedido ao CLI de uma thread, com tudo o que muda os argumentos do processo. O envio e o pré-aquecimento usam
    /// esta mesma função: assim o processo aberto antes serve exatamente para o turno.
    pub(super) fn cli_request(&self, thread: &Thread, label: &str, prompt: String, model: String, effort: String, instructions: String) -> Option<Request> {
        let found = self.harnesses.iter().find(|h| h.label == label)?;
        let (harness::Delivery::Cli { exe, .. }, Some(provider)) = (&found.delivery, provider_of(label)) else { return None };
        let mut request = Request::new(provider, exe.clone(), prompt, PathBuf::from(&thread.cwd));
        request.resume = thread.session.clone();
        request.access = match thread.access_kind() {
            "full" => Access::Full,
            "edit" => Access::EditFiles,
            "approve" => Access::Approve,
            _ => Access::ReadOnly,
        };
        request.isolated = self.isolated;
        request.plan = thread.work_mode() == "plan";
        request.create = thread.work_mode() == "create";
        request.interactive = true;
        request.lean = !thread.mcp;
        request.prompt_suggestions = self.t3.padroes.as_ref().is_some_and(|p| p.extras.laboratorio_sugestao_pedido); // ENCAIXE paridade-b
        request.stable_instructions = crate::projetos::merge_instructions(&instructions, &self.project_config(&thread.project).instructions);
        request.effort = (!effort.is_empty()).then_some(effort);
        if provider == Provider::ClaudeCode {
            request.extra_env = self.account_env(thread);
        }
        if !model.is_empty() {
            request.model_provider = self
                .t3
                .catalog(label)
                .and_then(|c| c.models.iter().find(|m| m.id == model).and_then(|m| m.model_provider.clone()));
            request.model = Some(model);
        }
        let modelo = request.model.clone().or_else(|| self.t3.catalog(label).and_then(|c| c.default_model.clone())).unwrap_or_default(); // T3 #33588
        request.fast_mode = provider == Provider::ClaudeCode && crate::contratos::modo_rapido::vale(self.t3.padroes.as_ref().is_some_and(|p| p.extras.modo_rapido), &modelo);
        Some(request)
    }
}

/// Nome do plano do Codex como a OpenAI mostra.
pub(super) fn plan_name(plan: &str) -> String {
    match plan {
        "" => "sem dado".into(),
        "plus" => "Plus".into(),
        "pro" => "Pro".into(),
        "team" => "Team".into(),
        "business" => "Business".into(),
        "enterprise" => "Enterprise".into(),
        "free" => "Free".into(),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug visto na primeira conversa real: a resposta mostrava `**`, crases e asteriscos em vez de negrito,
    /// código e itálico.
    #[test]
    fn markdown_da_resposta_vira_negrito_codigo_e_italico() {
        let blocks = md::parse("- **Início virou um harness** com `cargo test` e *Ferramentas e modelos*");
        let Block::List { items, .. } = &blocks[0] else { panic!("lista") };
        let Block::Paragraph(inlines) = &items[0].blocks[0] else { panic!("parágrafo") };
        // O caminho real do desenho (`paragrafo_fluido::montar`), não uma cópia só de teste.
        let job = paragrafo_fluido::montar(inlines, 15.0, false, 600.0).job;
        assert_eq!(job.text, "Início virou um harness com cargo test e Ferramentas e modelos");
        assert!(job.sections.iter().any(|s| s.format.italics), "o trecho entre asteriscos fica em itálico");
        assert!(job.sections.iter().any(|s| s.format.font_id == font(15.0, "dm-bold")), "negrito");
        assert!(job.sections.iter().any(|s| s.format.font_id == FontId::monospace(13.5)), "código");
    }

    /// Bug visto na captura: a resposta em Markdown não quebrava linha e passava da largura da conversa.
    #[test]
    fn markdown_quebra_dentro_da_largura() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut used = 0.0;
        let text = "- **Início virou um harness agêntico** (inspirado no t3code e no OpenBot). Agora tem threads por projeto e conversa com Claude Code, Codex, OpenCode, Hermes ou bots do OpenBot, com resposta ao vivo e diff.\n\nTexto comum também longo o bastante para precisar quebrar em mais de uma linha dentro da conversa.";
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(320.0, 2000.0), |ui| {
                    ui.set_width(320.0);
                    let mut no_link = |_: &str| {};
                    markdown(ui, text, &mut no_link);
                    used = ui.min_rect().width();
                });
            });
        });
        assert!(used > 100.0 && used <= 321.0, "largura usada {used}");
    }


    /// Bug: o espaço entre itens de lista era grande demais; no T3 a lista é compacta.
    #[test]
    fn lista_do_markdown_e_compacta() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut altura = 0.0;
        let text = "- um\n- dois\n- tres\n- quatro\n- cinco\n- seis\n- sete\n- oito\n- nove\n- dez";
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(400.0, 2000.0), |ui| {
                    ui.set_width(400.0);
                    let mut no_link = |_: &str| {};
                    markdown(ui, text, &mut no_link);
                    altura = ui.min_rect().height();
                });
            });
        });
        assert!(altura / 10.0 < 25.0, "altura por item {}", altura / 10.0);
    }
    #[test]
    fn so_os_clis_com_motor_de_sessao_viram_destino() {
        assert!(provider_of("Claude Code").is_some());
        assert!(provider_of("Codex CLI").is_some());
        assert!(provider_of("OpenCode CLI").is_some());
        assert!(provider_of("Hermes Agent").is_some());
        assert!(provider_of("Grok CLI").is_some());
        assert!(provider_of("Grok Bot").is_none(), "app sem entrada externa");
        let aviso = destinos_do_seletor(&[
            harness::Harness { label: "Claude Code".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("claude.exe"), style: harness::Style::Claude } },
            harness::Harness { label: "OpenCode CLI".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("opencode.exe"), style: harness::Style::OpenCode } },
            harness::Harness { label: "Gemini CLI".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("gemini.cmd"), style: harness::Style::Gemini } },
            harness::Harness { label: "Antigravity CLI".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("agy.exe"), style: harness::Style::Antigravity } },
        ]);
        assert_eq!(aviso[0].texto, "Claude Code");
        assert!(aviso[0].enabled);
        assert_eq!(aviso[1].texto, "OpenCode CLI");
        assert!(aviso[1].enabled);
        assert_eq!(aviso[2].texto, "Gemini CLI");
        assert!(!aviso[2].enabled, "detectado, sem motor de sessão");
        assert_eq!(aviso[3].texto, "Cursor CLI · não instalado");
        assert!(!aviso[3].enabled);
        assert_eq!(aviso.len(), 4, "Antigravity continua fora do seletor de conversa");
        assert_eq!(plan_name("plus"), "Plus");
        assert_eq!(plan_name(""), "sem dado");
    }
}
