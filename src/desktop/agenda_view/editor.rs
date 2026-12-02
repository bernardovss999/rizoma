//! O editor de tarefa agendada (`ScheduledTaskEditorDialog`/`ScheduledTaskEditorForm` do T3), numa janela que não
//! fecha com um clique fora (só Esc ou Cancelar, para não perder o rascunho): Nome, Destino (modo e conversa, com
//! busca), Projeto, Espaço de trabalho, Branch base, Caminho do checkout, Prompt, Modelo (travado na conversa ligada),
//! Agenda (num horário com dias, uma vez, a cada intervalo e, extra do Rizoma, cron), Ativada e Criar/Salvar.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/ScheduledTasksSettings.tsx`.

use super::*;
use crate::agenda::{Espaco, ModoConversa};
use crate::automacoes::{fuso, rotulos};

/// Valor do seletor de conversa que escolhe "conversa nova a cada execução" (`NEW_THREAD_DESTINATION`).
const NOVA: &str = " nova-conversa";

/// O que a janela precisa ler do app antes de desenhar (a janela só mexe no rascunho).
struct Contexto {
    candidatas: Vec<rascunho::Candidata>,
    projetos: Vec<(String, String)>,
    agentes: Vec<String>,
    modelos: Vec<String>,
    /// O modelo que uma conversa nova usa sem escolha (`scheduledTaskDefaultModel`).
    modelo_padrao: Option<String>,
    agente_efetivo: String,
    modelo_da_conversa: Option<String>,
    titulo_ligada: Option<String>,
    branches: Option<std::result::Result<Vec<(String, bool)>, String>>,
    sumiu: bool,
    zona: String,
    agora: i64,
}

fn rotulo(ui: &mut Ui, texto: &str) {
    ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink()));
}

impl Desktop {
    fn contexto_do_editor(&mut self, ctx: &egui::Context, form: &Form) -> Contexto {
        let agora = now_ms();
        let candidatas: Vec<rascunho::Candidata> = self
            .threads
            .iter()
            .map(|t| rascunho::Candidata { id: t.id.clone(), title: if t.title.trim().is_empty() { "Conversa sem título".into() } else { t.title.trim().to_owned() }, project: t.project.clone(), archived: t.archived, listed: t.forked_from.is_empty() || !t.group.starts_with("lateral"), updated: t.updated.clone() })
            .collect();
        let projetos = self.projetos_das_tarefas();
        let agentes: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
        let ligada = form.item.bound_thread().and_then(|c| self.thread_index(c));
        let cfg = self.project_config(&form.item.project);
        let recente = self.threads.iter().filter(|t| t.project == form.item.project).max_by(|a, b| a.updated.cmp(&b.updated)).map(|t| t.target.label().to_owned());
        let agente_efetivo = if !form.item.cli.is_empty() {
            form.item.cli.clone()
        } else if !cfg.target.is_empty() {
            cfg.target.clone()
        } else {
            recente.or_else(|| agentes.first().cloned()).unwrap_or_default()
        };
        let catalogo = self.t3.catalog(&agente_efetivo).cloned();
        let modelos: Vec<String> = catalogo.as_ref().map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
        let padroes = self.padroes();
        let disponiveis: Vec<rascunho::ModeloDisponivel> = modelos.iter().map(|id| rascunho::ModeloDisponivel { agente: agente_efetivo.clone(), modelo: id.clone(), padrao: catalogo.as_ref().and_then(|c| c.default_model.as_deref()) == Some(id.as_str()), legado: padroes.hidden_models.contains(id) }).collect();
        let do_projeto = (!cfg.model.is_empty()).then(|| (agente_efetivo.as_str(), cfg.model.as_str()));
        let geral = padroes.models.get(&agente_efetivo).map(|m| (agente_efetivo.as_str(), m.as_str()));
        let modelo_padrao = rascunho::modelo_padrao(do_projeto, geral, &disponiveis).map(|(_, m)| m);
        let modelo_da_conversa = ligada.map(|i| {
            let t = &self.threads[i];
            if t.model.is_empty() { format!("{} · modelo padrão", t.target.label()) } else { format!("{} · {}", t.target.label(), crate::ecosystem::pretty(&t.model)) }
        });
        let titulo_ligada = ligada.map(|i| candidatas[i].title.clone()).or_else(|| form.item.bound_thread().map(|c| format!("Conversa {c}")));
        let pasta = self.pasta_do_projeto(&form.item.project);
        let branches = if form.item.espaco() == Espaco::Worktree && form.item.bound_thread().is_none() { self.branches_do_projeto(ctx, &pasta) } else { None };
        let sumiu = form.editing && self.agenda_path().is_some_and(|p| !self.agenda.list(&p).iter().any(|a| a.id == form.item.id));
        Contexto { candidatas, projetos, agentes, modelos, modelo_padrao, agente_efetivo, modelo_da_conversa, titulo_ligada, branches, sumiu, zona: fuso::zone_label(fuso::offset_at(agora)), agora }
    }

    /// A janela do editor (v0.2.7): "O que fazer" e "Quando" à vista, "Criar rotina" embaixo e todo o resto em "Opções
    /// avançadas", recolhidas e já com os valores de sempre. Fecha com Esc ou Cancelar; um clique fora não perde o rascunho.
    pub(in crate::desktop) fn editor_de_tarefa(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.agenda.form.take() else { return };
        let c = self.contexto_do_editor(ctx, &form);
        let mut fechar = false;
        let mut salvar = false;
        let carregando_base = form.item.espaco() == Espaco::Worktree && form.item.bound_thread().is_none() && form.item.base_ref.trim().is_empty() && c.branches.is_none() && !self.pasta_do_projeto(&form.item.project).is_empty();
        let altura = (ctx.screen_rect().height() * 0.72).max(280.0);
        let modal = egui::Modal::new(egui::Id::new("tarefa-editor")).show(ctx, |ui| {
            ui.set_width(520.0_f32.min(ctx.screen_rect().width() - 64.0));
            ui.label(bold(if form.editing { "Editar rotina" } else { "Nova rotina" }, tipo::TITULO_SECAO, c_ink()));
            ui.label(RichText::new("Diga o que fazer e quando. O resto já vem pronto.").size(tipo::SECUNDARIO).color(c_muted()));
            ui.add_space(espaco::S);
            egui::ScrollArea::vertical().id_salt("tarefa-editor-rolagem").max_height(altura).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = espaco::S;
                let largura = ui.available_width();
                if c.sumiu {
                    ui.label(RichText::new("Esta tarefa agendada não existe mais.").size(tipo::META).color(c_perigo()));
                }
                // O que fazer.
                rotulo(ui, "O que fazer");
                self.compositor_no_texto(ui, &mut form.item.prompt, egui::Id::new("automacao-instrucao"));
                ui.add(egui::TextEdit::multiline(&mut form.item.prompt).id(egui::Id::new("automacao-instrucao")).hint_text("Ex.: Rode os testes do projeto e me conte o que falhou.").desired_rows(4).desired_width(largura));
                let sem_pedido = form.item.prompt.trim().is_empty();
                if !form.error.is_empty() && sem_pedido {
                    ui.label(RichText::new(&form.error).size(tipo::SECUNDARIO).color(c_perigo()));
                }
                ui.add_space(espaco::XS);
                // Quando.
                self.campo_quando(ui, &mut form, &c);
                ui.add_space(espaco::XS);
                // Tudo o mais.
                let cab = egui::CollapsingHeader::new(RichText::new("Opções avançadas").size(tipo::SECUNDARIO).color(c_ink())).id_salt("tarefa-avancado").open(Some(form.avancado)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = espaco::S;
                    self.opcoes_avancadas(ui, &mut form, &c, largura);
                });
                if cab.header_response.clicked() {
                    form.avancado = !form.avancado;
                }
                if !form.error.is_empty() && !sem_pedido {
                    ui.label(RichText::new(&form.error).size(tipo::SECUNDARIO).color(c_perigo()));
                }
            });
            ui.add_space(espaco::S);
            ui.separator();
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pode = !c.sumiu && !carregando_base;
                    let texto = if form.editing { "Salvar rotina" } else { "Criar rotina" };
                    if ui.add_enabled_ui(pode, |ui| visual::botao_principal(ui, None, texto)).inner.clicked() {
                        salvar = true;
                    }
                    if visual::botao_secundario(ui, None, "Cancelar").clicked() {
                        fechar = true;
                    }
                });
            });
        });
        // O clique fora não fecha (`disablePointerDismissal`); Esc fecha.
        if modal.should_close() && !modal.backdrop_response.clicked() {
            fechar = true;
        }
        if salvar {
            match self.salvar_tarefa(ctx, &form, &c) {
                Ok(()) => fechar = true,
                Err(erro) => {
                    // Um aviso sobre o que está recolhido (projeto, pasta, modelo…) abre as opções avançadas.
                    if !form.item.prompt.trim().is_empty() && simples::problema(&form, c.agora).is_none() {
                        form.avancado = true;
                    }
                    form.error = erro;
                }
            }
        }
        if !fechar {
            self.agenda.form = Some(form);
        }
    }

    /// "Quando": as cinco opções em linguagem comum, o campo de cada uma e a frase do que vai acontecer.
    fn campo_quando(&mut self, ui: &mut Ui, form: &mut Form, c: &Contexto) {
        rotulo(ui, "Quando");
        let atual = simples::classificar(form);
        ui.horizontal_wrapped(|ui| {
            for (quando, texto) in simples::OPCOES {
                if chip(ui, texto, atual.mesmo_grupo(quando)).clicked() && !atual.mesmo_grupo(quando) {
                    simples::escolher(form, quando, c.agora);
                }
            }
            if atual == simples::Quando::Outra {
                chip(ui, "Personalizada", true);
            }
        });
        let atual = simples::classificar(form);
        if let simples::Quando::Semana(dia) = atual {
            ui.horizontal_wrapped(|ui| {
                rotulo(ui, "Em");
                for (n, curto, _) in simples::DIAS {
                    if chip(ui, curto, n == dia).clicked() {
                        form.item.weekdays = vec![n];
                    }
                }
            });
        }
        if atual.tem_hora() {
            ui.horizontal(|ui| {
                rotulo(ui, "Às");
                ui.add(egui::TextEdit::singleline(&mut form.time).id(egui::Id::new("tarefa-hora")).hint_text("09:00").desired_width(64.0));
                ui.label(RichText::new(&c.zona).size(tipo::META).color(c_muted()));
            });
        }
        match atual {
            simples::Quando::Horas => {
                // Mudou nos minutos (Opções avançadas)? O campo de horas acompanha, a menos que se esteja digitando nele.
                let id_horas = egui::Id::new("tarefa-horas");
                if !ui.memory(|m| m.has_focus(id_horas))
                    && let Ok(ms) = rascunho::intervalo_do_campo(&form.interval)
                    && ms % 3_600_000 == 0
                {
                    form.horas = (ms / 3_600_000).to_string();
                }
                ui.horizontal(|ui| {
                    rotulo(ui, "A cada");
                    if ui.add(egui::TextEdit::singleline(&mut form.horas).id(id_horas).desired_width(48.0)).changed() {
                        simples::gravar_horas(form);
                    }
                    rotulo(ui, "horas");
                });
            }
            simples::Quando::UmaVez => {
                ui.horizontal_wrapped(|ui| {
                    rotulo(ui, "Em");
                    ui.add(egui::TextEdit::singleline(&mut form.date).id(egui::Id::new("tarefa-data")).hint_text("dd/mm/aaaa").desired_width(96.0));
                    rotulo(ui, "às");
                    ui.add(egui::TextEdit::singleline(&mut form.time).id(egui::Id::new("tarefa-hora-unica")).hint_text("09:00").desired_width(56.0));
                    ui.label(RichText::new(&c.zona).size(tipo::META).color(c_muted()));
                });
            }
            _ => {}
        }
        match simples::problema(form, c.agora) {
            Some(erro) => ui.label(RichText::new(erro).size(tipo::SECUNDARIO).color(c_perigo())),
            None => ui.label(RichText::new(simples::frase(form, &c.zona)).size(tipo::SECUNDARIO).color(c_muted())),
        };
    }

    /// As "Opções avançadas": título, onde e com quem roda, agenda detalhada (cron, minutos, dias soltos) e extras.
    /// Os valores já vêm preenchidos com os padrões de sempre.
    fn opcoes_avancadas(&mut self, ui: &mut Ui, form: &mut Form, c: &Contexto, largura: f32) {
        // Título (vazio = o começo do pedido).
        rotulo(ui, "Título");
        let sugestao = super::super::rotinas_pagina::resumo_da_instrucao(&form.item.prompt);
        let dica = if sugestao.is_empty() { "Se ficar vazio, usa o começo do pedido".to_owned() } else { format!("Se ficar vazio: {sugestao}") };
        ui.add(egui::TextEdit::singleline(&mut form.item.name).id(egui::Id::new("tarefa-nome")).hint_text(dica).desired_width(largura));
        // Destino.
        self.campo_destino(ui, form, c, largura);
        // Projeto e espaço de trabalho.
        ui.columns(2, |cols| {
            rotulo(&mut cols[0], "Projeto");
            let nome = c.projetos.iter().find(|(id, _)| *id == form.item.project).map(|(_, t)| t.clone()).unwrap_or_else(|| if form.item.project.is_empty() { "Escolha um projeto".into() } else { form.item.project.clone() });
            let w = cols[0].available_width();
            egui::ComboBox::from_id_salt("tarefa-projeto").selected_text(nome).width(w).show_ui(&mut cols[0], |ui| {
                for (id, titulo) in &c.projetos {
                    if ui.selectable_label(*id == form.item.project, titulo).clicked() {
                        rascunho::trocar_projeto(&mut form.item, id);
                    }
                }
            });
            rotulo(&mut cols[1], "Espaço de trabalho");
            let w = cols[1].available_width();
            let atual = form.item.espaco();
            egui::ComboBox::from_id_salt("tarefa-espaco").selected_text(atual.label()).width(w).show_ui(&mut cols[1], |ui| {
                for e in Espaco::TODOS {
                    if ui.selectable_label(e == atual, e.label()).clicked() {
                        let caminho = form.item.checkout.clone();
                        form.item.set_espaco(e, &caminho);
                    }
                }
            });
        });
        match form.item.espaco() {
            Espaco::Worktree => self.campo_base(ui, form, c, largura),
            Espaco::Checkout => {
                rotulo(ui, "Caminho do checkout");
                let mut caminho = form.item.checkout.trim().to_owned();
                if ui.add(egui::TextEdit::singleline(&mut caminho).id(egui::Id::new("tarefa-checkout")).hint_text("C:\\caminho\\do\\checkout").desired_width(largura)).changed() {
                    // Um caminho colado entre aspas (o "Copiar como caminho" do Windows) entra sem elas.
                    let limpo = caminho.trim().trim_matches('"').to_owned();
                    form.item.checkout = if limpo.is_empty() { " ".into() } else { limpo };
                }
            }
            Espaco::Raiz => {}
        }
        // Modelo.
        Self::campo_modelo(ui, form, c);
        // Agenda detalhada: cron, minutos e dias soltos (as cinco opções de "Quando" cobrem o resto).
        ui.label(RichText::new("Agenda detalhada").size(tipo::SECUNDARIO).color(c_ink()));
        self.campo_agenda(ui, form, c, "-avancado");
        // Extras do Rizoma.
        ui.checkbox(&mut form.item.catch_up, "Recuperar ao abrir: se o horário passou com o app fechado, roda uma vez (até 12 h)");
        if form.kind != Kind::Data {
            ui.checkbox(&mut form.item.closed_too, "Rodar também com o app fechado (o Agendador do Windows abre o Rizoma)");
        }
        // Ativada.
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((largura - 60.0).max(160.0));
                rotulo(ui, "Ativada");
                ui.label(RichText::new("Rotinas desativadas continuam salvas, mas não rodam.").size(tipo::SECUNDARIO).color(c_muted()));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                super::super::ajustes::chave(ui, &mut form.item.enabled, "Ativada");
            });
        });
    }

    /// O destino (`ScheduledTaskDestination`): o modo e, fora do modo conversa nova, a conversa com busca.
    fn campo_destino(&mut self, ui: &mut Ui, form: &mut Form, c: &Contexto, largura: f32) {
        rotulo(ui, "Destino");
        let modo = form.item.modo();
        egui::ComboBox::from_id_salt("tarefa-destino").selected_text(modo.label()).width(largura).show_ui(ui, |ui| {
            for m in ModoConversa::TODOS {
                if ui.selectable_label(m == modo, m.label()).clicked() {
                    rascunho::trocar_modo(&mut form.item, m);
                }
            }
        });
        let modo = form.item.modo();
        let ligada = form.item.bound_thread().is_some();
        if modo != ModoConversa::NovaConversa {
            let atual = if ligada { c.titulo_ligada.clone().unwrap_or_default() } else { "Iniciada pela primeira execução".into() };
            let botao = outline_button(ui, Some(Icon::Chat), &super::super::agentico::fit_text(ui, &atual, FontId::proportional(tipo::CONTROLE), largura - 60.0), false);
            let botao = labeled(botao, "Conversa de destino");
            egui::Popup::menu(&botao).align(egui::RectAlign::BOTTOM_START).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_width(320.0);
                ui.add(egui::TextEdit::singleline(&mut self.agenda.thread_query).hint_text("Buscar em todas as conversas…").desired_width(310.0));
                let busca = self.agenda.thread_query.trim().to_lowercase();
                let lista = rascunho::conversas_destino(&c.candidatas, &form.item.project, form.item.bound_thread(), &self.agenda.thread_query);
                let mut itens: Vec<(String, String)> = Vec::new();
                if busca.is_empty() {
                    itens.push((NOVA.into(), "Conversa nova a cada execução".into()));
                }
                if ligada && atual.to_lowercase().contains(&busca) {
                    itens.push((form.item.thread.clone(), atual.clone()));
                }
                itens.extend(lista.iter().map(|t| (t.id.clone(), t.title.clone())));
                egui::ScrollArea::vertical().max_height(288.0).show(ui, |ui| {
                    if itens.is_empty() {
                        ui.label(RichText::new("Nenhuma conversa encontrada.").size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    for (id, titulo) in itens {
                        let marcada = if id == NOVA { modo == ModoConversa::NovaConversa } else { form.item.bound_thread() == Some(id.as_str()) };
                        if ui.selectable_label(marcada, titulo).clicked() {
                            if id == NOVA {
                                rascunho::desligar_conversa(&mut form.item);
                                form.item.set_modo(ModoConversa::NovaConversa);
                            } else if let Some(t) = c.candidatas.iter().find(|t| t.id == id) {
                                rascunho::mover_para_conversa(&mut form.item, &t.id, &t.project);
                            }
                            self.agenda.thread_query.clear();
                            ui.close();
                        }
                    }
                });
            });
        }
        ui.label(RichText::new(rascunho::detalhe_do_destino(modo, ligada)).size(tipo::SECUNDARIO).color(c_muted()));
        if modo != ModoConversa::NovaConversa {
            ui.label(RichText::new("Apagar a conversa também apaga esta tarefa.").size(tipo::SECUNDARIO).color(c_muted()));
        }
    }

    /// A branch base da worktree nova (`WorktreeBaseBranchPicker`): automática, ou uma branch do projeto; e se parte
    /// do remoto.
    fn campo_base(&mut self, ui: &mut Ui, form: &mut Form, c: &Contexto, largura: f32) {
        if form.item.bound_thread().is_some() {
            return;
        }
        rotulo(ui, "Branch base");
        match &c.branches {
            Some(Err(_)) => {
                ui.label(RichText::new("A pasta do projeto não é um repositório Git: a tarefa roda no checkout do projeto.").size(tipo::SECUNDARIO).color(c_muted()));
            }
            Some(Ok(refs)) => {
                let automatica = rascunho::base_da_worktree("", refs);
                let mostrada = if form.item.base_ref.trim().is_empty() { format!("{automatica} (automática)") } else { form.item.base_ref.clone() };
                egui::ComboBox::from_id_salt("tarefa-base").selected_text(mostrada).width(largura).height(280.0).show_ui(ui, |ui| {
                    if ui.selectable_label(form.item.base_ref.trim().is_empty(), format!("{automatica} (automática)")).clicked() {
                        form.item.base_ref.clear();
                    }
                    for (nome, _) in refs {
                        if ui.selectable_label(form.item.base_ref == *nome, nome).clicked() {
                            form.item.base_ref = nome.clone();
                        }
                    }
                });
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Lendo as branches do projeto…").size(tipo::SECUNDARIO).color(c_muted()));
                });
            }
        }
        ui.checkbox(&mut form.item.from_origin, "Começar do remoto (origin)");
    }

    /// O modelo: o agente e o modelo das conversas novas. Travado na conversa ligada, que roda com o modelo dela.
    fn campo_modelo(ui: &mut Ui, form: &mut Form, c: &Contexto) {
        rotulo(ui, "Modelo");
        if let Some(modelo) = &c.modelo_da_conversa {
            ui.add_enabled(false, egui::Button::new(RichText::new(modelo).size(tipo::CONTROLE))).on_disabled_hover_text("As execuções usam o modelo atual da conversa.");
            return;
        }
        ui.horizontal(|ui| {
            let agente = if form.item.cli.is_empty() { format!("{} (padrão do projeto)", c.agente_efetivo) } else { form.item.cli.clone() };
            let antes = form.item.cli.clone();
            egui::ComboBox::from_id_salt("tarefa-agente").selected_text(agente).width(200.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut form.item.cli, String::new(), "Padrão do projeto");
                for a in &c.agentes {
                    ui.selectable_value(&mut form.item.cli, a.clone(), a);
                }
            });
            if form.item.cli != antes {
                form.item.model.clear();
            }
            let padrao = c.modelo_padrao.as_deref().map(|m| format!("Modelo padrão ({})", crate::ecosystem::pretty(m))).unwrap_or_else(|| "Modelo padrão".to_owned());
            let mostrado = if form.item.model.is_empty() { padrao.clone() } else { crate::ecosystem::pretty(&form.item.model) };
            if c.modelos.is_empty() {
                ui.add(egui::TextEdit::singleline(&mut form.item.model).hint_text("modelo padrão").desired_width(200.0));
            } else {
                egui::ComboBox::from_id_salt("tarefa-modelo").selected_text(mostrado).width(220.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut form.item.model, String::new(), padrao.clone());
                    for id in &c.modelos {
                        ui.selectable_value(&mut form.item.model, id.clone(), crate::ecosystem::pretty(id));
                    }
                });
            }
        });
    }

    /// A agenda: o seletor (num horário, uma vez, a cada intervalo, cron) e os campos de cada tipo.
    fn campo_agenda(&mut self, ui: &mut Ui, form: &mut Form, c: &Contexto, sufixo: &str) {
        ui.horizontal_wrapped(|ui| {
            for (kind, texto) in MODOS_AGENDA {
                if chip(ui, texto, form.kind.modo() == kind).clicked() && form.kind.modo() != kind {
                    form.kind = kind;
                    match kind {
                        Kind::Data if form.date.is_empty() => {
                            // A próxima hora cheia (com o instante, para uma hora que se repete continuar exata).
                            let sugestao = rascunho::proxima_hora_cheia(c.agora);
                            (form.date, form.time) = rascunho::campos_da_data(sugestao, &fuso::offset_at);
                            form.saved_once = Some(sugestao);
                        }
                        Kind::Intervalo if form.interval.trim().is_empty() => form.interval = "15".into(),
                        Kind::Semanal => {
                            if form.item.weekdays.is_empty() {
                                form.item.weekdays = (0..7).collect();
                            }
                            if rascunho::hora_do_campo(&form.time).is_none() && parse_time(&form.time).is_none() {
                                form.time = "09:00".into();
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
        match form.kind {
            Kind::Diaria | Kind::Semanal => {
                ui.horizontal_wrapped(|ui| {
                    rotulo(ui, "Rodar às");
                    ui.add(egui::TextEdit::singleline(&mut form.time).id(egui::Id::new(("tarefa-hora", sufixo))).desired_width(56.0));
                    ui.label(RichText::new(&c.zona).size(tipo::META).color(c_muted()));
                    ui.label(RichText::new("em").size(tipo::META).color(c_muted()));
                    for d in rotulos::ORDEM_DIAS {
                        let mut on = form.item.weekdays.contains(&d) || (form.kind == Kind::Diaria);
                        let r = ui.toggle_value(&mut on, rotulos::DIAS_BOTOES[d as usize]).on_hover_text(rotulos::DIAS_CURTOS[d as usize]);
                        let r = labeled(r, rotulos::DIAS_CURTOS[d as usize]);
                        if r.changed() {
                            if form.kind == Kind::Diaria {
                                form.item.weekdays = (0..7).collect();
                            }
                            let mut dias = form.item.weekdays.clone();
                            if on {
                                dias.push(d);
                            } else {
                                dias.retain(|x| *x != d);
                            }
                            dias.sort_unstable();
                            dias.dedup();
                            // Pelo menos um dia fica marcado.
                            if !dias.is_empty() {
                                form.kind = if dias.len() == 7 { Kind::Diaria } else { Kind::Semanal };
                                form.item.weekdays = dias;
                            }
                        }
                    }
                });
            }
            Kind::Data => {
                ui.horizontal(|ui| {
                    rotulo(ui, "Rodar em");
                    ui.add(egui::TextEdit::singleline(&mut form.date).id(egui::Id::new(("tarefa-data", sufixo))).hint_text("dd/mm/aaaa").desired_width(96.0));
                    ui.add(egui::TextEdit::singleline(&mut form.time).id(egui::Id::new(("tarefa-hora-unica", sufixo))).hint_text("09:00").desired_width(56.0));
                    ui.label(RichText::new(&c.zona).size(tipo::META).color(c_muted()));
                });
            }
            Kind::Intervalo => {
                ui.horizontal(|ui| {
                    rotulo(ui, "Rodar a cada");
                    ui.add(egui::TextEdit::singleline(&mut form.interval).id(egui::Id::new("tarefa-intervalo")).desired_width(64.0));
                    ui.label(RichText::new("minutos").size(tipo::META).color(c_muted()));
                });
            }
            Kind::Proprio => {
                let texto = if form.item.on_open { "Roda ao abrir o Rizoma." } else { "Roda só quando você pedir." };
                ui.label(RichText::new(texto).size(12.0).color(c_muted()));
            }
            Kind::Cron => {
                ui.add(egui::TextEdit::singleline(&mut form.cron).hint_text("0 9 * * 1-5").desired_width(180.0));
                ui.label(RichText::new("minuto, hora, dia, mês e dia da semana. 0 = domingo. Ex.: 0 9 * * 1-5").size(12.0).color(c_muted()));
            }
        }
    }

    /// Salvar (`submit` + `upsert`): valida, aplica as regras do serviço e grava. `Err` com o texto a mostrar.
    fn salvar_tarefa(&mut self, ctx: &egui::Context, form: &Form, c: &Contexto) -> std::result::Result<(), String> {
        let now = now_ms();
        let aviso = |e: rascunho::ErroAgenda| format!("{}: {}", e.0, e.1);
        let mut item = form.build_no_fuso(now, &fuso::offset_at)?;
        // A conversa ligada manda no projeto.
        if let Some(conversa) = item.bound_thread()
            && let Some(t) = c.candidatas.iter().find(|t| t.id == conversa)
            && item.thread != form.saved_thread
        {
            item.project = t.project.clone();
        }
        // v0.2.7: o título é opcional; sem ele, vale o começo do pedido.
        if item.name.trim().is_empty() {
            item.name = super::super::rotinas_pagina::resumo_da_instrucao(&item.prompt);
        }
        let projeto_existe = c.projetos.iter().any(|(id, _)| *id == item.project);
        // A tarefa guarda o modelo resolvido, como o T3 guarda a seleção que o seletor mostrava.
        if item.bound_thread().is_none() && item.model.is_empty() && item.cli.is_empty()
            && let Some(m) = &c.modelo_padrao
        {
            item.model = m.clone();
        }
        let tem_modelo = item.bound_thread().is_some() || !c.agente_efetivo.is_empty() || !item.cli.is_empty();
        rascunho::validar_envio(&item, projeto_existe, tem_modelo).map_err(aviso)?;
        // `requireDestinationThread`: só quando o destino muda.
        if let Some(conversa) = item.bound_thread()
            && conversa != form.saved_thread
        {
            rascunho::conferir_destino(c.candidatas.iter().find(|t| t.id == conversa), &item.project)?;
        }
        if item.bound_thread().is_none() {
            item.checkout = item.checkout.trim().to_owned();
            // Uma pasta que não é repositório Git não guarda worktree.
            if item.espaco() == Espaco::Worktree {
                match &c.branches {
                    Some(Err(_)) => item.set_espaco(Espaco::Raiz, ""),
                    Some(Ok(refs)) => item.base_ref = rascunho::base_da_worktree(&item.base_ref, refs),
                    None => {}
                }
            }
        }
        let path = self.agenda_path().ok_or("Sem pasta local para gravar a agenda.")?;
        if form.editing {
            let id = item.id.clone();
            let mut saved = None;
            let original = form.original.clone();
            let desligou = !form.saved_thread.is_empty() && item.thread.is_empty();
            let achou = agenda::modify(&path, &id, |a| {
                // A mesma agenda (e o mesmo "ativada") mantém a próxima execução; mudar recomeça a contagem.
                let mesma = a.same_schedule(&item) && a.enabled == item.enabled && original.as_ref().is_none_or(|o| o.same_schedule(a));
                let guardar = (std::mem::take(&mut a.runs), a.last_ms, a.last_status, a.last_error.clone(), a.run_count, a.last_run_ms, a.created_ms);
                let thread_atual = a.thread.clone();
                let projeto_antigo = a.project.clone();
                *a = item.clone();
                (a.runs, a.last_ms, a.last_status, a.last_error, a.run_count, a.last_run_ms, a.created_ms) = guardar;
                if !mesma {
                    a.last_ms = a.last_ms.max(now);
                }
                // Uma primeira execução pode ter ligado a conversa com o editor aberto: salvar sem conversa a mantém,
                // a menos que a pessoa tenha desligado ou trocado de projeto.
                if a.thread.is_empty() && !thread_atual.is_empty() && !desligou && a.modo() != ModoConversa::NovaConversa && a.project == projeto_antigo {
                    a.thread = thread_atual;
                }
                saved = Some(a.clone());
            })
            .map_err(|e| format!("Não consegui gravar a agenda: {e}"))?;
            if !achou {
                return Err(rascunho::ERRO_NAO_EXISTE.into());
            }
            if let Some(a) = saved {
                item = a;
            }
        } else {
            item.id = format!("a{now}");
            item.runs.clear();
            item.created_ms = now;
            item.last_status = agenda::Estado::Never;
            // Os horários de antes da criação não contam (nem como perdidos).
            item.last_ms = now;
            agenda::update(&path, |list| list.push(item.clone())).map_err(|e| format!("Não consegui gravar a agenda: {e}"))?;
        }
        self.agenda.cache = None;
        self.sync_task(ctx, item, false);
        Ok(())
    }
}
