//! A conversa nova (rascunho) e o pulso de "trabalhando" (`chat/ChatView.tsx`, estado vazio e rascunhos).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ChatView.tsx).

use super::*;

impl Desktop {
    /// Clique na faixa da direita da rolagem, ou o botão do meio, desce sozinho. A roda do mouse para.
    pub(in crate::desktop) fn note_glide(&mut self, ui: &mut Ui) {
        let clip = ui.clip_rect();
        let track = Rect::from_min_max(pos2(clip.right() - 16.0, clip.top()), clip.right_bottom());
        let (pos, primary, middle, wheel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_clicked(),
                i.pointer.button_clicked(egui::PointerButton::Middle),
                i.raw_scroll_delta.y != 0.0,
            )
        });
        if wheel {
            self.t3.glide = false;
        }
        if let Some(pos) = pos {
            let on_track = primary && track.contains(pos);
            let on_middle = middle && clip.contains(pos);
            if on_track || on_middle {
                self.t3.glide = !self.t3.glide;
            }
        }
        if self.t3.glide {
            // v0.1.6: 1080 px/s em qualquer taxa de quadros (eram 18 px por quadro: o dobro a 120 fps, metade a 30).
            let dt = ui.input(|i| i.stable_dt);
            ui.scroll_with_delta(vec2(0.0, movimento::deslize_do_meio(dt)));
            ui.ctx().request_repaint();
        }
    }

    pub(in crate::desktop) fn agent_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(bold("Agente do Rizoma", tipo::CORPO, c_ink()));
            ui.label(RichText::new("Ele roda num CLI deste computador, com a instrução na frente de cada pedido. O bot do OpenBot continua no OpenBot.").size(12.5).color(c_muted()));
            ui.horizontal(|ui| {
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut self.t3.agent_name).margin(Margin::symmetric(10, 7)).desired_width(220.0).hint_text("Revisor"));
            });
            let clis: Vec<String> = self.harnesses.iter().filter(|h| provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
            ui.horizontal(|ui| {
                ui.label("CLI");
                egui::ComboBox::from_id_salt("agente-cli")
                    .selected_text(if self.t3.agent_cli.is_empty() { "Claude Code" } else { self.t3.agent_cli.as_str() })
                    .show_ui(ui, |ui| {
                        for cli in clis {
                            ui.selectable_value(&mut self.t3.agent_cli, cli.clone(), cli);
                        }
                    });
            });
            ui.add(egui::TextEdit::multiline(&mut self.t3.agent_text).desired_rows(3).desired_width(f32::INFINITY).hint_text("O que este agente deve fazer."));
            ui.horizontal(|ui| {
                if primary(ui, "Criar agente").clicked() {
                    self.create_agent();
                }
                if secondary(ui, "Cancelar").clicked() {
                    self.t3.agent_draft = false;
                }
            });
        });
    }

    pub(in crate::desktop) fn create_agent(&mut self) {
        let name = self.t3.agent_name.trim().to_owned();
        if name.is_empty() {
            self.notice("Dê um nome ao agente.", true);
            return;
        }
        let cli = if self.t3.agent_cli.is_empty() { "Claude Code".into() } else { self.t3.agent_cli.clone() };
        let id = format!("ag{}", crate::local::now_stamp().replace([' ', ':', '-'], ""));
        self.agents.push(crate::agentes::Agent {
            id: id.clone(),
            name: name.clone(),
            instructions: self.t3.agent_text.trim().to_owned(),
            cli: cli.clone(),
            model: self.t3.model.clone(),
            effort: self.t3.effort.clone(),
        });
        self.save_agents();
        self.target = Some(Target::Agent { id, name: name.clone(), cli });
        self.t3.agent_draft = false;
        self.t3.agent_name.clear();
        self.t3.agent_text.clear();
        self.page = Page::Home;
        self.notice(format!("“{name}” está pronto. A conversa usa o CLI dele."), false);
    }

    /// Thread nova: a chamada grande no centro, o compositor e o estado do ecossistema.
    pub(in crate::desktop) fn t3_draft(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        egui::ScrollArea::vertical().id_salt("t3-rascunho").auto_shrink([false, false]).suave(ui, "t3-rascunho").show(ui, |ui| {
            self.note_glide(ui);
            let full = ui.available_width();
            let lane = (full - 40.0).min(LANE);
            ui.horizontal_top(|ui| {
                ui.add_space(((full - lane) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(lane);
                    ui.horizontal(|ui| self.sidebar_toggle(ui));
                    // O t3code centraliza o compositor na vertical; aqui ele desce um pouco mais que antes (10% da
                    // altura), para a chamada e o compositor ficarem no terço de cima sem colar no topo.
                    ui.add_space((height * 0.18).clamp(espaco::M, 180.0));
                    let m = motion::get(ui.ctx());
                    let shown = |delay: f64| if m.on { ease_out_cubic(progress(m.now, self.page_at + delay, 0.55)) } else { 1.0 };
                    // Chamada do t3code (`DraftHeroHeadline`), uma linha de peso normal; v0.1.6: no título da folha do
                    // ateliê, a Rizoma Serifa com "trabalhar" em itálico na cor de gravura (capítulo I, a semente).
                    let (rect, _) = ui.allocate_exact_size(vec2(lane, 40.0), Sense::hover());
                    let t = shown(0.0);
                    let chamada = [("Em que vamos ", false), ("trabalhar", true), ("?", false)];
                    atelier::pintar_titulo(ui.painter(), pos2(rect.center().x, rect.center().y + 6.0 * (1.0 - t)), Align2::CENTER_CENTER, &chamada, atelier::TITULO, t);
                    let project = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone()).unwrap_or_else(|| self.project.clone());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(project.clone()).size(tipo::CONTROLE).color(c_muted()));
                    });
                    ui.add_space(espaco::L);
                    self.t3_composer(ui, None);
                    ui.add_space(8.0);
                    self.welcome_card(ui);
                    // Faixa de contexto: projeto e pasta da thread nova.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let pill = dropdown_pill(ui, &self.logos, None, Some(Icon::Memory), &project, true);
                        Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                            ui.set_min_width(300.0);
                            ui.set_max_width(360.0);
                            ui.label(bold("Projeto", 12.0, c_muted()));
                            let recentes: Vec<(String, String)> = self.threads.iter().map(|t| (t.project.clone(), t.updated.clone())).collect();
                            let todos: Vec<(String, String)> = self.projects.iter().map(|p| (p.id.clone(), p.title.clone())).collect();
                            let ordem = projetos_recentes(&todos, &recentes);
                            let busca = campo_de_busca(ui, "t3-busca-projeto", ordem.len(), "Buscar projeto");
                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                for (id, titulo) in ordem.into_iter().filter(|(_, t)| casa_busca(&busca, t, "")) {
                                    if linha_de_escolha(ui, &titulo, None, self.project == id).clicked() {
                                        self.project = id;
                                        self.apply_project_defaults();
                                        ui.close();
                                    }
                                }
                            });
                            ui.separator();
                            if linha_de_escolha(ui, "Sem projeto", Some("Pasta própria para cada conversa, sem git (Ctrl+Alt+N)"), self.sem_projeto_ativo()).clicked() {
                                self.escolher_sem_projeto();
                                ui.close();
                            }
                            if linha_de_escolha(ui, "Configurar este projeto…", None, false).on_hover_text("Instruções fixas, verificação, destino, modelo, conta, MCP, pasta e prévia do site").clicked() {
                                let id = self.project.clone();
                                self.open_project_settings(ui.ctx(), &id);
                                ui.close();
                            }
                        });
                        if matches!(self.target, Some(Target::Cli { .. } | Target::Agent { .. })) {
                            let name = if self.sem_projeto_ativo() { "Sem projeto".to_owned() } else { nome_curto(&self.cwd) };
                            let pill = dropdown_pill(ui, &self.logos, None, Some(Icon::Folder), &name, true);
                            Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                                ui.set_min_width(340.0);
                                ui.set_max_width(440.0);
                                ui.label(bold("Pasta de trabalho", 12.0, c_muted()));
                                // Recentes primeiro: a escolhida, as das conversas do Rizoma (mais nova antes), o vault e
                                // as que os CLIs usaram.
                                let mut candidatas = vec![self.cwd.clone()];
                                let mut conversas: Vec<(&str, &str)> = self.threads.iter().map(|t| (t.updated.as_str(), t.cwd.as_str())).collect();
                                conversas.sort_by(|a, b| b.0.cmp(a.0));
                                candidatas.extend(conversas.into_iter().map(|(_, cwd)| cwd.to_owned()));
                                if let Some(local) = &self.local {
                                    candidatas.push(local.vault().display().to_string());
                                }
                                if let Some(fontes) = &self.fontes {
                                    candidatas.extend(fontes.cwds.iter().cloned());
                                }
                                // `projectImport`: os repositórios Git achados nas pastas de sempre entram depois dos recentes.
                                candidatas.extend(self.projetos_no_pc(ui.ctx()));
                                let pastas = pastas_recentes(&candidatas, 24, |p| std::path::Path::new(p).is_dir());
                                let busca = campo_de_busca(ui, "t3-busca-pasta", pastas.len(), "Buscar pasta");
                                let atual = chave_pasta(&self.cwd);
                                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                    for pasta in pastas.into_iter().filter(|p| casa_busca(&busca, &p.nome, &p.caminho)) {
                                        let on = !self.sem_projeto_ativo() && chave_pasta(&pasta.caminho) == atual;
                                        if linha_de_escolha(ui, &pasta.nome, Some(&pasta.caminho), on).clicked() {
                                            self.cwd = pasta.caminho;
                                            ui.close();
                                        }
                                    }
                                });
                                ui.separator();
                                if linha_de_escolha(ui, "Escolher outra pasta…", None, false).clicked() {
                                    self.pick_in_background(ui.ctx(), super::segundo_plano::Dialog::Folder, |d, path| d.cwd = path);
                                    ui.close();
                                }
                            });
                            if let Some(branch) = self.t3.git.get(&self.cwd).cloned().flatten().and_then(|g| g.branch) {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                icon(ui.painter(), r, Icon::Branch, c_muted());
                                ui.label(RichText::new(branch).size(tipo::CONTROLE).color(c_muted()));
                            }
                        }
                    });
                    ui.add_space(espaco::XL);
                    self.t3_pulse(ui);
                    ui.add_space(espaco::XL);
                    atelier::oficina_inteira(ui); // ENCAIXE o-voz-ui: a oficina inteira, sem corte, no Início vazio.
                    ui.add_space(espaco::XL);
                });
            });
        });
    }

    /// Repositórios Git achados nas pastas usuais da pessoa (varredura única por sessão, guardada na memória do egui).
    pub(in crate::desktop) fn projetos_no_pc(&self, ctx: &egui::Context) -> Vec<String> {
        let key = Id::new("projetos-no-pc");
        if let Some(found) = ctx.data(|d| d.get_temp::<Vec<String>>(key)) {
            return found;
        }
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from);
        let found = home.map(|h| crate::t3::boas_vindas::scan_git_projects(&crate::t3::boas_vindas::usual_project_roots(&h), 3, 40)).unwrap_or_default();
        ctx.data_mut(|d| d.insert_temp(key, found.clone()));
        found
    }

    /// Agora no ecossistema: assinaturas, próximas rotinas e esteiras recentes.
    pub(in crate::desktop) fn t3_pulse(&mut self, ui: &mut Ui) {
        let Some(fontes) = self.fontes.clone() else {
            return;
        };
        ui.columns(3, |columns| {
            card_equal(&mut columns[0], "pulso-inicio", |ui| {
                ui.label(bold("Assinaturas", tipo::CORPO, c_ink()));
                // Vazio como os outros dois cartões: uma frase, e não só o título com um botão solto.
                if fontes.subs.claude.is_none() && fontes.subs.desktop.is_none() && fontes.subs.codex.is_none() {
                    ui.label(RichText::new("Nenhuma assinatura lida neste computador.").size(tipo::CONTROLE).color(c_muted()));
                }
                if let Some(claude) = &fontes.subs.claude {
                    ui.label(RichText::new(format!("Claude Code · {}", fontes::claude_plan(claude))).size(tipo::CONTROLE));
                    if let Some(week) = &claude.week {
                        usage_bar(ui, week.pct, ui.available_width());
                        ui.label(RichText::new(crate::t3::limits::used_in(week.pct, "semana")).size(tipo::META).color(c_muted()));
                    }
                }
                if let Some(desktop) = &fontes.subs.desktop {
                    ui.label(RichText::new("Claude Desktop").size(tipo::CONTROLE));
                    if let Some(five) = &desktop.five {
                        ui.label(RichText::new(format!("{} · {}", crate::t3::limits::used_in(five.pct, "5 h"), crate::t3::limits::used_in(desktop.week.as_ref().map(|w| w.pct).unwrap_or(0.0), "semana"))).size(tipo::META).color(c_muted()));
                    }
                }
                if let Some(codex) = &fontes.subs.codex {
                    ui.label(RichText::new(format!("ChatGPT · {}", plan_name(&codex.plan))).size(tipo::CONTROLE));
                    if let Some(window) = &codex.primary {
                        usage_bar(ui, window.pct, ui.available_width());
                        ui.label(RichText::new(crate::t3::limits::used_in(window.pct, &fontes::window_name(window, "uso"))).size(tipo::META).color(c_muted()));
                    }
                }
                if small_btn(ui, "Abrir Uso").clicked() {
                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Uso);
                }
            });
            card_equal(&mut columns[1], "pulso-inicio", |ui| {
                ui.label(bold("Próximas rotinas", tipo::CORPO, c_ink()));
                let mut next: Vec<_> = fontes.routines.iter().filter(|r| r.active && !r.next_run.is_empty()).collect();
                next.sort_by_key(|r| fontes::stamp_key(&r.next_run));
                if next.is_empty() {
                    ui.label(RichText::new("Nenhuma rotina ativa com horário.").size(tipo::CONTROLE).color(c_muted()));
                }
                for routine in next.into_iter().take(3) {
                    ui.add(egui::Label::new(RichText::new(&routine.name).size(tipo::CONTROLE)).truncate());
                    ui.label(RichText::new(format!("{} · {}", fontes.bot_name(&routine.agent_id), routine.next_run)).size(tipo::META).color(c_muted()));
                }
                if small_btn(ui, "Abrir Automações").clicked() {
                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Automacao);
                }
            });
            card_equal(&mut columns[2], "pulso-inicio", |ui| {
                ui.label(bold("Esteiras · 30 dias", tipo::CORPO, c_ink()));
                if fontes.chains.is_empty() {
                    ui.label(RichText::new("Nenhuma mensagem entre bots.").size(tipo::CONTROLE).color(c_muted()));
                }
                for chain in fontes.chains.iter().take(4) {
                    ui.label(RichText::new(format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to))).size(tipo::CONTROLE));
                    ui.label(RichText::new(format!("{} mensagens", chain.count)).size(tipo::META).color(c_muted()));
                }
            });
        });
    }
}

// ------------------------------------------------------------------------------------------------------------------
// Seletores de projeto e de pasta (`ProjectPicker` do T3: recentes primeiro, busca, nome curto e caminho em cinza)
// ------------------------------------------------------------------------------------------------------------------

/// Uma pasta do seletor: o nome curto e o caminho inteiro já normalizado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct PastaRecente {
    pub nome: String,
    pub caminho: String,
}

/// Caminho do Windows com `\`, a unidade em maiúscula e sem barra no fim: `c:/x/y/` vira `C:\x\y`.
pub(in crate::desktop) fn normalizar_pasta(path: &str) -> String {
    let mut s = path.trim().trim_matches('"').replace('/', "\\");
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_owned();
    }
    // `C:\a\\b` vira `C:\a\b` (o começo `\\servidor` de rede fica).
    let (lead, rest) = if s.starts_with(r"\\") { (r"\\", &s[2..]) } else { ("", s.as_str()) };
    let mut out = String::from(lead);
    let mut last_sep = false;
    for ch in rest.chars() {
        if ch == '\\' && last_sep {
            continue;
        }
        last_sep = ch == '\\';
        out.push(ch);
    }
    let mut chars: Vec<char> = out.chars().collect();
    if chars.len() >= 2 && chars[1] == ':' {
        chars[0] = chars[0].to_ascii_uppercase();
    }
    let mut out: String = chars.into_iter().collect();
    let raiz = |o: &str| o.len() == 3 && o.as_bytes()[1] == b':';
    while out.len() > 2 && out.ends_with('\\') && !raiz(&out) {
        out.pop();
    }
    if out.len() == 2 && out.as_bytes()[1] == b':' {
        out.push('\\');
    }
    out
}

/// A chave de comparação: mesma pasta com outra grafia (barras, maiúsculas) é a mesma pasta.
pub(in crate::desktop) fn chave_pasta(path: &str) -> String {
    normalizar_pasta(path).to_lowercase()
}

/// O último nome do caminho (`G:\Meu Drive\Rizoma` vira `Rizoma`; a raiz `C:\` fica `C:\`).
pub(in crate::desktop) fn nome_curto(path: &str) -> String {
    let norm = normalizar_pasta(path);
    norm.rsplit('\\').find(|p| !p.is_empty()).filter(|p| !p.ends_with(':')).map(str::to_owned).unwrap_or(norm)
}

/// Pastas que não servem de lugar de trabalho: a raiz do disco, o Windows e os programas instalados, tudo dentro do
/// AppData (temporárias, programas por usuário, as pastas do próprio Rizoma), as pastas de agentes do OpenBot, as
/// worktrees que os agentes criam e as cópias `*-tmp`.
pub(in crate::desktop) fn pasta_escondida(path: &str) -> bool {
    let low = chave_pasta(path);
    let partes: Vec<&str> = low.split('\\').filter(|p| !p.is_empty()).collect();
    let seguidas = |seq: &[&str]| partes.windows(seq.len()).any(|w| w == seq);
    let ultima = partes.last().copied().unwrap_or("");
    partes.len() <= 1
        || partes.get(1).is_some_and(|p| matches!(*p, "windows" | "program files" | "program files (x86)" | "programdata" | "$recycle.bin" | "temp" | "tmp"))
        || partes.contains(&"appdata")
        || seguidas(&["openbot", "agents"])
        || seguidas(&[".claude", "worktrees"])
        || seguidas(&[".codex", "worktrees"])
        || ultima.ends_with("-tmp")
        || ultima.ends_with("_tmp")
        || ultima.ends_with(".tmp")
}

/// A lista do seletor de pasta: na ordem recebida (a mais recente antes), sem repetidas de outra grafia, sem as
/// escondidas e só as que `existe` aceita, até `limite` itens.
pub(in crate::desktop) fn pastas_recentes(candidatas: &[String], limite: usize, existe: impl Fn(&str) -> bool) -> Vec<PastaRecente> {
    let mut vistas = std::collections::HashSet::new();
    let mut out = Vec::new();
    for bruta in candidatas {
        if bruta.trim().is_empty() {
            continue;
        }
        let caminho = normalizar_pasta(bruta);
        if pasta_escondida(&caminho) || !vistas.insert(caminho.to_lowercase()) || !existe(&caminho) {
            continue;
        }
        out.push(PastaRecente { nome: nome_curto(&caminho), caminho });
        if out.len() >= limite {
            break;
        }
    }
    out
}

/// Os projetos com conversa recente primeiro (a mais nova antes), depois os outros na ordem de sempre; sem ids
/// repetidos. `recentes` é `(projeto, carimbo da conversa)`.
pub(in crate::desktop) fn projetos_recentes(projetos: &[(String, String)], recentes: &[(String, String)]) -> Vec<(String, String)> {
    let mut ultimo: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    for (id, quando) in recentes {
        let e = ultimo.entry(id.as_str()).or_insert(quando.as_str());
        if quando.as_str() > *e {
            *e = quando.as_str();
        }
    }
    let mut vistos = std::collections::HashSet::new();
    let mut lista: Vec<(usize, &(String, String))> = projetos.iter().enumerate().filter(|(_, (id, _))| vistos.insert(id.clone())).collect();
    lista.sort_by(|(ia, a), (ib, b)| {
        let qa = ultimo.get(a.0.as_str()).copied().unwrap_or("");
        let qb = ultimo.get(b.0.as_str()).copied().unwrap_or("");
        qb.cmp(qa).then(ia.cmp(ib))
    });
    lista.into_iter().map(|(_, p)| p.clone()).collect()
}

/// A busca casa com o nome ou o caminho, sem diferença de acento e maiúscula; vazia casa com tudo.
pub(in crate::desktop) fn casa_busca(busca: &str, nome: &str, caminho: &str) -> bool {
    let busca = crate::t3::keys::fold_query(busca);
    let nome = crate::t3::keys::fold_query(nome);
    let caminho = crate::t3::keys::fold_query(caminho);
    busca.split_whitespace().all(|w| nome.contains(w) || caminho.contains(w))
}

/// Campo de busca no topo do menu quando a lista passa de 6 itens. Devolve o texto buscado.
fn campo_de_busca(ui: &mut Ui, salt: &str, itens: usize, dica: &str) -> String {
    let id = Id::new(salt);
    let mut texto: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if itens <= 6 && texto.is_empty() {
        return texto;
    }
    ui.add(egui::TextEdit::singleline(&mut texto).hint_text(RichText::new(dica).color(c_muted())).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
    ui.data_mut(|d| d.insert_temp(id, texto.clone()));
    texto
}

/// Uma linha de menu: nome em destaque e, embaixo, o detalhe em cinza (o caminho, cortado pelo começo se não couber).
fn linha_de_escolha(ui: &mut Ui, nome: &str, detalhe: Option<&str>, on: bool) -> egui::Response {
    let width = ui.available_width().max(200.0);
    let height = if detalhe.is_some() { 44.0 } else { 32.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 7, c_ink().gamma_multiply(if on { 0.10 } else { 0.06 }));
    }
    let room = width - 20.0;
    let painter = ui.painter().clone();
    let cortar = |texto: &str, size: f32, pelo_inicio: bool| -> String {
        let cabe = |t: &str| painter.layout_no_wrap(t.to_owned(), FontId::proportional(size), c_muted()).size().x <= room;
        if cabe(texto) {
            return texto.to_owned();
        }
        let chars: Vec<char> = texto.chars().collect();
        for corte in 1..chars.len() {
            let t: String = if pelo_inicio {
                format!("…{}", chars[corte..].iter().collect::<String>())
            } else {
                format!("{}…", chars[..chars.len() - corte].iter().collect::<String>())
            };
            if cabe(&t) {
                return t;
            }
        }
        "…".into()
    };
    let x = rect.left() + 10.0;
    match detalhe {
        Some(detalhe) => {
            painter.text(pos2(x, rect.top() + 14.0), Align2::LEFT_CENTER, cortar(nome, 13.5, false), FontId::proportional(13.5), c_ink());
            painter.text(pos2(x, rect.top() + 31.0), Align2::LEFT_CENTER, cortar(detalhe, 11.5, true), FontId::proportional(11.5), c_muted());
        }
        None => {
            painter.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, cortar(nome, 13.5, false), FontId::proportional(13.5), c_ink());
        }
    }
    let response = labeled(response, nome);
    match detalhe {
        Some(d) if d.contains('\\') || d.contains('/') => response.on_hover_text(d),
        _ => response,
    }
}

#[cfg(test)]
mod testes_seletores {
    use super::*;

    fn lista(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn caminhos(p: &[PastaRecente]) -> Vec<&str> {
        p.iter().map(|p| p.caminho.as_str()).collect()
    }

    // Bug da captura image-6: OpenBot e system32 apareciam duas vezes, uma com `/` e outra com `\`.
    #[test]
    fn pasta_repetida_com_barras_misturadas_aparece_uma_vez() {
        let v = lista(&["G:\\Meu Drive\\02 PROJETOS\\Rizoma", "g:/Meu Drive/02 PROJETOS/Rizoma/", "D:/Sites/Padaria", "D:\\Sites\\Padaria"]);
        let p = pastas_recentes(&v, 12, |_| true);
        assert_eq!(caminhos(&p), ["G:\\Meu Drive\\02 PROJETOS\\Rizoma", "D:\\Sites\\Padaria"]);
        assert_eq!(p[0].nome, "Rizoma");
        assert_eq!(normalizar_pasta("c:/x//y/"), "C:\\x\\y");
        assert_eq!(normalizar_pasta("c:/"), "C:\\");
        assert_eq!(normalizar_pasta(r"\\?\C:\a"), "C:\\a");
    }

    // Bug da captura image-6: C:\Windows\system32 (e C:/Windows/system32) aparecia como pasta de trabalho.
    #[test]
    fn pastas_de_sistema_ficam_fora() {
        let v = lista(&["C:/Windows/system32", "C:\\Windows\\system32", "C:\\Program Files\\Git", "C:\\", "C:\\ProgramData\\x", "D:\\Sites\\Padaria"]);
        assert_eq!(caminhos(&pastas_recentes(&v, 12, |_| true)), ["D:\\Sites\\Padaria"]);
    }

    // Bug das capturas image-5 e image-6: pastas temporárias de agentes (OpenBot\Agents\agent-…, rizoma-t3-tmp,
    // AppData\Local\Programs\OpenBot) apareciam nos seletores.
    #[test]
    fn pastas_temporarias_de_agentes_ficam_fora() {
        let v = lista(&[
            "C:/Users/berrr/OpenBot/Agents/agent-339c8140-8e76-4ca7-a7ce-f8a95498b71e",
            "C:/Users/berrr/Documents/Codex/2026-11-17/ent-o-eu-quero-que-voc/work/rizoma-t3-tmp",
            "C:/Users/berrr/AppData/Local/Programs/OpenBot",
            "C:\\Users\\berrr\\AppData\\Local\\Temp\\rizoma-x",
            "C:\\Users\\berrr\\AppData\\Local\\Rizoma\\desktop\\scratch\\2026-11-20-oi",
            "D:\\repo\\.claude\\worktrees\\agente-1",
            "C:\\Users\\berrr\\Documents\\Codex\\2026-11-17\\ent-o-eu-quero-que-voc\\work\\rizoma-v013",
        ]);
        let p = pastas_recentes(&v, 12, |_| true);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].nome, "rizoma-v013");
    }

    #[test]
    fn recentes_primeiro_limite_e_so_pastas_que_existem() {
        let v = lista(&["D:\\a", "D:\\b", "D:\\sumiu", "D:\\c", "D:\\a"]);
        let p = pastas_recentes(&v, 2, |c| !c.ends_with("sumiu"));
        assert_eq!(caminhos(&p), ["D:\\a", "D:\\b"]);
        let p = pastas_recentes(&v, 12, |c| !c.ends_with("sumiu"));
        assert_eq!(caminhos(&p), ["D:\\a", "D:\\b", "D:\\c"], "a que sumiu do disco não aparece");
    }

    #[test]
    fn projetos_com_conversa_recente_vem_primeiro_sem_repetir() {
        let projetos = vec![
            ("rizoma".to_string(), "Rizoma".to_string()),
            ("sett".to_string(), "Sett Company".to_string()),
            ("padaria".to_string(), "Padaria".to_string()),
            ("sett".to_string(), "Sett Company".to_string()),
        ];
        let recentes = vec![
            ("padaria".to_string(), "2026-11-19 10:00:00".to_string()),
            ("sett".to_string(), "2026-11-20 07:00:00".to_string()),
            ("padaria".to_string(), "2026-11-18 10:00:00".to_string()),
        ];
        let ids: Vec<String> = projetos_recentes(&projetos, &recentes).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["sett", "padaria", "rizoma"]);
    }

    #[test]
    fn busca_casa_nome_ou_caminho_sem_acento() {
        assert!(casa_busca("", "Rizoma", "G:\\x"));
        assert!(casa_busca("rizo", "Rizoma", ""));
        assert!(casa_busca("meu drive", "Rizoma", "G:\\Meu Drive\\Rizoma"));
        assert!(casa_busca("padaria sao", "Padaria São João", ""));
        assert!(!casa_busca("xyz", "Rizoma", "G:\\x"));
    }
}
