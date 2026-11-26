//! A paleta de comandos (`CommandPalette.tsx`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/CommandPalette.tsx).

use super::*;

/// `RECENT_THREAD_LIMIT` de `CommandPalette.logic.ts`.
const RECENT_THREAD_LIMIT: usize = 12;

use crate::desktop::carga_bg::{paleta_arquivos, paleta_conteudo};

impl Desktop {
    pub(in crate::desktop) fn palette_items(&self, query: &str) -> Vec<(&'static str, String, String, Action)> {
        let mut items = vec![
            ("Ações", "Nova thread".to_owned(), self.t3.keys.label_for("chat.new"), Action::NewThread),
            ("Ações", "Alternar o diff".to_owned(), self.t3.keys.label_for("diff.toggle"), Action::ToggleDiff),
            ("Ações", "Alternar o terminal".to_owned(), self.t3.keys.label_for("terminal.toggle"), Action::ToggleTerminal),
            ("Ações", "Alternar a barra lateral".to_owned(), self.t3.keys.label_for("sidebar.toggle"), Action::ToggleSidebar),
            ("Ações", "Nova thread sem projeto".to_owned(), self.t3.keys.label_for("chat.newWithoutProject"), Action::Project(String::new())),
            ("Ações", "Voltar".to_owned(), self.t3.keys.label_for("navigation.back"), Action::Go(6)),
            ("Ações", "Avançar".to_owned(), self.t3.keys.label_for("navigation.forward"), Action::Go(7)),
            ("Ações", "Reabrir a visão fechada".to_owned(), self.t3.keys.label_for("view.reopenClosed"), Action::Go(8)),
            ("Ações", "Atalhos de teclado".to_owned(), "trocar as teclas".to_owned(), Action::Shortcuts),
            ("Ações", "Abrir Ajustes".to_owned(), "Ctrl+,".to_owned(), Action::Go(5)),
            ("Ações", "Aparência: tema claro, escuro ou do sistema".to_owned(), "em Ajustes".to_owned(), Action::Go(5)),
            ("Ações", "Aparência: tema claro".to_owned(), "em Ajustes".to_owned(), Action::Theme("light")),
            ("Ações", "Aparência: tema escuro".to_owned(), "em Ajustes".to_owned(), Action::Theme("dark")),
            ("Ações", "Aparência: tema do sistema".to_owned(), "em Ajustes".to_owned(), Action::Theme("system")),
            ("Ações", "Reiniciar a sessão do agente".to_owned(), "para o turno e recomeça no próximo envio".to_owned(), Action::RestartSession),
            ("Ações", "Copiar a conversa".to_owned(), "thread aberta".to_owned(), Action::CopyConversation),
            ("Ações", "Buscar no conteúdo do projeto".to_owned(), "?".to_owned(), Action::PaletteQuery("?".into())),
            ("Adicionar projeto", "Adicionar uma pasta como projeto".to_owned(), "escolher a pasta".to_owned(), Action::AddFolder),
            ("Adicionar projeto", "Clonar repositório Git".to_owned(), "cole o endereço".to_owned(), Action::PaletteQuery("https://".into())),
            ("Adicionar projeto", "Criar repositório novo".to_owned(), "digite o nome".to_owned(), Action::PaletteQuery("novo ".into())),
            ("Ações", "Abrir Memória".to_owned(), String::new(), Action::Go(1)),
            ("Ações", "Abrir Modelos".to_owned(), String::new(), Action::Go(2)),
            ("Ações", "Abrir Automações".to_owned(), String::new(), Action::Go(3)),
            ("Ações", "Tarefas agendadas".to_owned(), "em Ajustes".to_owned(), Action::Go(9)), // ENCAIXE automacoes
            ("Ações", "Abrir Uso".to_owned(), String::new(), Action::Go(4)),
        ];
        for harness in self.harnesses.iter().filter(|h| provider_of(&h.label).is_some()) {
            items.push(("Nova thread com", harness.label.clone(), "agente de código".into(), Action::Target(Target::Cli { label: harness.label.clone() })));
        }
        for agent in &self.agents {
            items.push(("Nova thread com", agent.name.clone(), format!("agente · {}", agent.cli), Action::Target(Target::Agent { id: agent.id.clone(), name: agent.name.clone(), cli: agent.cli.clone() })));
        }
        let mut order: Vec<usize> = (0..self.threads.len()).filter(|i| !self.threads[*i].archived).collect();
        order.sort_by(|a, b| self.threads[*b].updated.cmp(&self.threads[*a].updated));
        // `RECENT_THREAD_LIMIT` do T3: sem busca, só as 12 mais recentes; com busca, todas, e as que só casam no conteúdo
        // das mensagens entram depois (`CommandPaletteLookups.ts`).
        let searching = !query.trim().is_empty();
        let limit = if searching { order.len() } else { RECENT_THREAD_LIMIT };
        let group = if searching { "Threads" } else { "Threads recentes" };
        for index in order.iter().copied().take(limit) {
            let thread = &self.threads[index];
            items.push((group, thread.title.clone(), thread.target.label().to_owned(), Action::OpenThread(thread.id.clone())));
        }
        if searching {
            for index in super::super::barra_logica::busca_em_cache(&self.threads, query).found.clone().unwrap_or_default() {
                let thread = &self.threads[index];
                if !thread.archived && !items.iter().any(|item| matches!(&item.3, Action::OpenThread(id) if *id == thread.id)) {
                    items.push(("Threads", thread.title.clone(), "na conversa".to_owned(), Action::OpenThread(thread.id.clone())));
                }
            }
        }
        for project in &self.projects {
            items.push(("Nova thread no projeto", project.title.clone(), String::new(), Action::Project(project.id.clone())));
        }
        for project in &self.projects {
            items.push(("Projetos", format!("Configurações do projeto {}", project.title), String::new(), Action::ProjectSettings(project.id.clone())));
        }
        for project in &self.projects {
            let pinned = self.t3.side.prefs.is_pinned(&project.id);
            items.push(("Projetos", format!("{} o projeto {}", if pinned { "Desafixar" } else { "Fixar" }, project.title), String::new(), Action::PinProject(project.id.clone())));
        }
        let typed = query.trim();
        if crate::t3::navegacao::is_git_url(typed) {
            items.push(("Adicionar projeto", format!("Clonar {typed}"), "escolher a pasta".to_owned(), Action::CloneRepo(typed.to_owned())));
        }
        if let Some(name) = typed.strip_prefix("novo ").and_then(crate::t3::navegacao::folder_name) {
            items.push(("Adicionar projeto", format!("Criar repositório novo {name}"), "escolher a pasta".to_owned(), Action::NewRepo(name)));
        }
        items.extend(self.recurso_palette_items().into_iter().map(|(group, title, hint, recurso)| (group, title, hint, Action::Recurso(recurso))));
        // v0.2.2: como no vídeo (q_077), a busca digitada também vira "Buscar na memória: “…”", categoria Memória.
        if typed.chars().count() >= 2 && !typed.starts_with('?') && !typed.starts_with('@') {
            items.push(("Memória", format!("Buscar na memória: “{typed}”"), "Memória".to_owned(), Action::BuscarMemoria(typed.to_owned())));
        }
        items
    }

    pub(in crate::desktop) fn t3_palette(&mut self, ctx: &egui::Context) {
        // v0.1.6 (capítulo III, "a lupa que foca"): a paleta entra em foco (fade e sobe) e o destaque desliza até o
        // item escolhido (`movimento`).
        let aberta = Id::new("t3-paleta-aberta");
        let Some(mut palette) = self.t3.palette.take() else {
            // Acabou de fechar: a próxima abertura lê a pasta de novo (a lista não fica velha até fechar o app).
            if ctx.data(|d| d.get_temp::<bool>(aberta)).unwrap_or(false) {
                paleta_arquivos().limpar();
                paleta_conteudo().limpar();
            }
            ctx.data_mut(|d| d.insert_temp(aberta, false));
            return;
        };
        let abrindo = !ctx.data(|d| d.get_temp::<bool>(aberta)).unwrap_or(false);
        ctx.data_mut(|d| d.insert_temp(aberta, true));
        if abrindo {
            movimento::pular_para(ctx, aberta.with("t"), 0.0);
        }
        let foco = movimento::animar(ctx, aberta.with("t"), 1.0, 0.22, movimento::Curva::Sai);
        let files_mode = palette.query.starts_with('/');
        let content_mode = palette.query.starts_with('?');
        let mut procurando = false;
        let all = if files_mode {
            // `filePicker.toggle`: a paleta vira lista de arquivos da pasta da thread. A pasta é lida numa thread
            // (nada de `read_dir` no quadro) e a lista fica guardada enquanto a paleta estiver aberta.
            let root = self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)).map(|t| t.cwd.clone()).filter(|c| !c.is_empty()).unwrap_or_default();
            let files: Vec<String> = if root.is_empty() {
                Vec::new()
            } else {
                let r = root.clone();
                match paleta_arquivos().obter(ctx, root, move || crate::t3::navegacao::list_files(std::path::Path::new(&r), 5000)) {
                    Some(files) => files,
                    None => {
                        procurando = true;
                        Vec::new()
                    }
                }
            };
            files.into_iter().map(|path| ("Arquivos", path.clone(), String::new(), Action::File(path))).collect()
        } else if content_mode {
            // `ProjectContentSearchDialog`: as linhas dos arquivos da pasta da thread que contêm o texto. A varredura roda
            // numa thread, só depois de a digitação assentar (250 ms), e o resultado chega por `CargaBg`.
            let root = self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)).map(|t| t.cwd.clone()).filter(|c| !c.is_empty()).unwrap_or_default();
            let text = palette.query.trim_start_matches('?').trim().to_owned();
            let hits: Vec<crate::t3::navegacao::ContentHit> = if root.is_empty() || text.chars().count() < 2 {
                Vec::new()
            } else {
                let atraso_id = Id::new("paleta-atraso-da-busca");
                let mut atraso = ctx.data(|d| d.get_temp::<crate::desktop::carga_bg::Atraso>(atraso_id)).unwrap_or_default();
                let assentou = atraso.assentou(ctx, &text, std::time::Duration::from_millis(250));
                ctx.data_mut(|d| d.insert_temp(atraso_id, atraso));
                let ja_lida = paleta_conteudo().pronto(&(root.clone(), text.clone()));
                match ja_lida {
                    Some(hits) => hits,
                    None if assentou => {
                        let (r, t) = (root.clone(), text.clone());
                        let achados = paleta_conteudo().obter(ctx, (root, text), move || crate::t3::navegacao::search_content(std::path::Path::new(&r), &t, 60));
                        procurando = achados.is_none();
                        achados.unwrap_or_default()
                    }
                    None => {
                        procurando = true;
                        Vec::new()
                    }
                }
            };
            hits.into_iter().map(|hit| ("Conteúdo", format!("{}:{}  {}", hit.path, hit.line, hit.text), String::new(), Action::File(hit.path))).collect()
        } else {
            self.palette_items(&palette.query)
        };
        let search_text = palette.query.trim_start_matches(['/', '?']).to_owned();
        let mut matches: Vec<(u32, usize)> = all.iter().enumerate().filter_map(|(i, item)| if content_mode { Some((0, i)) } else { palette_score(&search_text, &item.1).map(|score| (score, i)) }).collect();
        if !search_text.trim().is_empty() {
            matches.sort_by_key(|m| std::cmp::Reverse(m.0));
        }
        matches.truncate(60);
        palette.index = palette.index.min(matches.len().saturating_sub(1));
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if down && palette.index + 1 < matches.len() {
            palette.index += 1;
        }
        if up && palette.index > 0 {
            palette.index -= 1;
        }
        let mut chosen = if enter { matches.get(palette.index).map(|m| m.1) } else { None };
        let mut close = escape;
        let screen = ctx.screen_rect();
        let backdrop = egui::Area::new(Id::new("t3-paleta-fundo")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0, (if crate::tema::escuro() { Color32::BLACK.gamma_multiply(0.45) } else { DEEP.gamma_multiply(0.35) }).gamma_multiply(foco));
            response.clicked()
        });
        // v0.2.2: a paleta do vídeo (q_075–079): 600 de largura, raio 16, campo de 60 com divisor e "Esc".
        let width = 600.0_f32.min(screen.width() - 40.0);
        egui::Area::new(Id::new("t3-paleta"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos2(screen.center().x - width / 2.0, screen.top() + (screen.height() * 0.12).max(70.0) + 10.0 * (1.0 - foco)))
            .show(ctx, |ui| {
                ui.multiply_opacity(foco);
                let cartao = Frame::new()
                    .fill(c_card())
                    .stroke(Stroke::new(1.0_f32, mix(c_card(), c_ink(), 0.13)))
                    .corner_radius(16)
                    .shadow(Shadow { offset: [0, 14], blur: 36, spread: 0, color: if crate::tema::escuro() { Color32::BLACK.gamma_multiply(0.5) } else { c_ink().gamma_multiply(0.22) } })
                    .inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 8 })
                    .show(ui, |ui| {
                        ui.set_width(width - 16.0);
                        let topo = ui.cursor().top();
                        ui.horizontal(|ui| {
                            ui.set_min_height(60.0);
                            ui.add_space(12.0);
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::hover());
                            icon(ui.painter(), r, Icon::Search, c_muted());
                            // A tecla "Esc" na ponta direita (tecla do vídeo: 22 de altura, raio 6, contorno `#3a3a3a`).
                            let esc = ui.painter().layout_no_wrap("Esc".to_owned(), FontId::proportional(12.0), c_muted());
                            let largura_esc = esc.size().x + 14.0;
                            let tecla = Rect::from_min_size(pos2(ui.max_rect().right() - 14.0 - largura_esc, r.center().y - 11.0), vec2(largura_esc, 22.0));
                            ui.painter().rect_stroke(tecla, 6, Stroke::new(1.0_f32, mix(c_card(), c_ink(), 0.2)), StrokeKind::Inside);
                            ui.painter().galley_with_override_text_color(tecla.center() - esc.size() / 2.0, esc, c_muted());
                            ui.add_space(4.0);
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut palette.query).margin(Margin::symmetric(8, 7))
                                    .frame(false)
                                    .font(FontId::proportional(19.0))
                                    .hint_text(if content_mode { "Buscar texto nos arquivos do projeto…" } else if files_mode { "Buscar arquivos do projeto…" } else { "Buscar comandos, projetos e threads…" })
                                    .desired_width(ui.available_width() - largura_esc - 26.0),
                            );
                            if palette.focus {
                                edit.request_focus();
                                palette.focus = false;
                            }
                            if edit.changed() {
                                palette.index = 0;
                            }
                        });
                        // Divisor de ponta a ponta embaixo do campo.
                        let x = ui.max_rect().x_range();
                        ui.painter().hline(egui::Rangef::new(x.min - 8.0, x.max + 8.0), topo + 60.0, Stroke::new(1.0_f32, c_line()));
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                            let lugar_do_destaque = ui.painter().add(egui::Shape::Noop);
                            let mut destaque: Option<Rect> = None;
                            if matches.is_empty() {
                                ui.label(RichText::new(if procurando { "Procurando…" } else if content_mode { "Digite ao menos 2 letras (com uma thread de pasta aberta)." } else if files_mode { "Nenhum arquivo com esse nome (abra uma thread com pasta)." } else { "Nenhum comando, projeto ou thread com esse nome." }).size(13.5).color(c_muted()));
                            }
                            let mut group = "";
                            for (position, (_, index)) in matches.iter().enumerate() {
                                let (item_group, label, hint, _) = &all[*index];
                                if *item_group != group && palette.query.trim().is_empty() {
                                    group = item_group;
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(14.0);
                                        ui.label(RichText::new(group).font(font(tipo::META, "medio")).color(c_muted()));
                                    });
                                }
                                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINHA_DA_PALETA), Sense::click());
                                let active = position == palette.index;
                                if active {
                                    destaque = Some(rect);
                                } else if response.hovered() {
                                    ui.painter().rect_filled(rect, 10, c_ink().gamma_multiply(0.04));
                                }
                                let acao = &all[*index].3;
                                icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 14.0 + 8.0, rect.center().y), Vec2::splat(icone::PADRAO)), icone_da_acao(acao, item_group), c_muted());
                                if active && (up || down) {
                                    ui.scroll_to_rect(rect, None);
                                }
                                if files_mode {
                                    // `ProjectFilePicker`: as letras digitadas ficam em destaque no caminho (T3 #41216: certo depois de İ).
                                    let marcas = crate::t3::seletor_arquivos::indices_do_casamento(label, &crate::t3::seletor_arquivos::normalizar_consulta(&search_text)).unwrap_or_default();
                                    let mut job = egui::text::LayoutJob::default();
                                    for (i, c) in label.chars().enumerate() {
                                        let cor = if marcas.is_empty() || marcas.contains(&i) { c_ink() } else { c_muted() };
                                        job.append(c.encode_utf8(&mut [0; 4]), 0.0, egui::TextFormat::simple(FontId::proportional(15.0), cor));
                                    }
                                    let galley = ui.painter().layout_job(job);
                                    ui.painter().galley(pos2(rect.left() + TEXTO_DA_PALETA, rect.center().y - galley.size().y / 2.0), galley, c_ink());
                                } else {
                                    ui.painter().with_clip_rect(rect.shrink2(vec2(12.0, 0.0))).text(pos2(rect.left() + TEXTO_DA_PALETA, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(15.0), c_ink());
                                }
                                // A categoria à direita, apagada, como "Bots e automações" no vídeo.
                                ui.painter().text(pos2(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, hint, FontId::proportional(12.5), super::c_placeholder());
                                if response.clicked() {
                                    chosen = Some(*index);
                                }
                            }
                            if let Some(alvo) = destaque {
                                // Em coordenadas do conteúdo, para o destaque não arrastar atrás da rolagem.
                                let topo = ui.min_rect().top();
                                let id = aberta.with("destaque");
                                if abrindo {
                                    movimento::pular_para(ui.ctx(), id, alvo.top() - topo);
                                }
                                let y = topo + movimento::animar(ui.ctx(), id, alvo.top() - topo, 0.18, movimento::Curva::Gaveta);
                                // O escolhido com o fundo `#1e1e1e` do vídeo (raio 10).
                                let cor = mix(c_card(), c_ink(), 0.075);
                                ui.painter().set(lugar_do_destaque, egui::Shape::rect_filled(Rect::from_min_size(pos2(alvo.left(), y), alvo.size()), 10, cor));
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            ui.label(RichText::new("↑ ↓ navegar  ·  Enter escolher").size(tipo::META).color(super::c_placeholder()));
                        });
                    });
                super::brilho_do_canto(ui.painter(), cartao.response.rect, 16.0);
            });
        if backdrop.inner {
            close = true;
        }
        if let Some(index) = chosen {
            let action = all[index].3.clone();
            self.run_action(ctx, action);
            self.t3.focus_composer = true;
            return;
        }
        if close {
            self.t3.focus_composer = true;
            return;
        }
        self.t3.palette = Some(palette);
    }
}


impl Desktop {
    /// `CommandPaletteAddProject`: escolhe a pasta de destino, roda `work` fora da janela e abre a conversa nova no resultado.
    fn add_repo(&mut self, ctx: &egui::Context, work: impl FnOnce(std::path::PathBuf) -> std::result::Result<std::path::PathBuf, String> + Send + 'static) {
        if self.cb.bg.dialog {
            self.notice("Já há uma janela de escolha aberta.", false);
            return;
        }
        self.cb.bg.dialog = true;
        self.background(
            ctx,
            move || crate::pick::pick_folder().map(|parent| work(std::path::PathBuf::from(parent))),
            |d, result| {
                d.cb.bg.dialog = false;
                match result {
                    Some(Ok(dest)) => {
                        d.new_thread();
                        d.cwd = dest.to_string_lossy().into_owned();
                        d.notice("Projeto pronto: a conversa nova abre nessa pasta.", false);
                    }
                    Some(Err(error)) => d.notice(format!("Não deu certo: {error}"), true),
                    None => {}
                }
            },
        );
    }

    pub(in crate::desktop) fn clone_repo(&mut self, ctx: &egui::Context, url: String) {
        let Some(name) = crate::t3::navegacao::repo_name_from_url(&url) else {
            self.notice("Não entendi o endereço do repositório.", true);
            return;
        };
        self.notice(format!("Escolha a pasta onde “{name}” será clonado."), false);
        if self.cb.bg.dialog {
            self.notice("Já há uma janela de escolha aberta.", false);
            return;
        }
        self.cb.bg.dialog = true;
        let wake = ctx.clone();
        self.background(ctx, crate::pick::pick_folder, move |d, parent| {
            d.cb.bg.dialog = false;
            if let Some(parent) = parent {
                d.clonar_na_pasta(&wake, std::path::PathBuf::from(parent), url, name);
            }
        });
    }

    /// `ProjectCloneToastCoordinator` (T3 #40951): "Clonando {nome}" enquanto roda; no fim, "{nome} clonado" ou
    /// "Falha ao clonar {nome}" com o erro, que sempre aparece, mesmo que outro aviso tenha tomado o lugar do progresso.
    pub(in crate::desktop) fn clonar_na_pasta(&mut self, ctx: &egui::Context, parent: std::path::PathBuf, url: String, name: String) {
        self.notice(format!("Clonando {name}"), false);
        let rotulo = name.clone();
        self.background(
            ctx,
            move || crate::gitops::git_output(&parent, &["clone", &url, &name]).map(|_| parent.join(&name)),
            move |d, result| match result {
                Ok(dest) => {
                    d.new_thread();
                    d.cwd = dest.to_string_lossy().into_owned();
                    d.notice(format!("{rotulo} clonado. A conversa nova abre nessa pasta."), false);
                }
                Err(error) => {
                    let error = if error.trim().is_empty() { "O clone falhou.".to_owned() } else { error };
                    d.notice(format!("Falha ao clonar {rotulo}: {error}"), true);
                }
            },
        );
    }

    pub(in crate::desktop) fn new_repo(&mut self, ctx: &egui::Context, name: String) {
        self.notice(format!("Escolha a pasta onde “{name}” será criado."), false);
        self.add_repo(ctx, move |parent| {
            let dest = parent.join(&name);
            std::fs::create_dir(&dest).map_err(|e| format!("não consegui criar a pasta: {e}"))?;
            crate::gitops::git_output(&dest, &["init"])?;
            Ok(dest)
        });
    }
}
#[cfg(test)]
#[path = "../../../tests/regression/paleta-navegacao-sem-projeto-e-recentes.rs"]
mod regressao_paleta;

/// v0.2.2: altura de uma linha da paleta (68 px de vídeo ≈ 45; 40 no app) e onde o texto começa (depois do ícone).
const LINHA_DA_PALETA: f32 = 40.0;
const TEXTO_DA_PALETA: f32 = 46.0;

/// v0.2.2: o ícone de cada linha da paleta, como no vídeo (livro para a memória, relógio para rotinas, + para novo…).
fn icone_da_acao(acao: &Action, grupo: &str) -> Icon {
    match acao {
        Action::NewThread | Action::Target(_) | Action::Project(_) | Action::NewRepo(_) => Icon::Plus,
        Action::OpenThread(_) => Icon::Chat,
        Action::ToggleDiff => Icon::Branch,
        Action::ToggleTerminal => Icon::Terminal,
        Action::ToggleSidebar => Icon::Sidebar,
        Action::Shortcuts => Icon::Code,
        Action::Go(1) | Action::BuscarMemoria(_) => Icon::Memory,
        Action::Go(3) | Action::Go(9) => Icon::Calendar,
        Action::Go(4) => Icon::Bars,
        Action::Go(5) | Action::Theme(_) | Action::ProjectSettings(_) => Icon::Gear,
        Action::Go(6) | Action::Go(7) | Action::Go(8) => Icon::Undo2,
        Action::Go(_) => Icon::Globe,
        Action::PinProject(_) => Icon::Pin,
        Action::File(_) => Icon::File,
        Action::CopyConversation => Icon::Copy,
        Action::RestartSession => Icon::Refresh,
        Action::PaletteQuery(_) => Icon::Search,
        Action::AddFolder | Action::CloneRepo(_) => Icon::FolderOpen,
        Action::Recurso(_) => if grupo.contains("Bot") || grupo.contains("Rotina") { Icon::Bot } else { Icon::Bolt },
    }
}
