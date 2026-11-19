//! Memória: o vault do Obsidian e o AI Memory numa tela só, pensada para quem abre pela primeira vez.
//!
//! De cima para baixo: uma caixa de busca única; o estado de cada fonte em uma linha; os resultados das duas fontes
//! juntos, cada um com o selo da origem; e, ao clicar, a nota lida ao lado com as ações (anexar à conversa, abrir no
//! Obsidian, guardar no AI Memory). Sem busca, a tela explica o que é cada fonte, mostra as notas recentes e deixa
//! explorar o vault por pasta, tag e data. Nada aqui lê o Google Drive na thread da janela: o índice de relevância
//! vive na memória e a leitura das notas passa por `Desktop::read` (segundo plano).

use super::*;
use crate::acervo::{area_name, counts, grouped, human_size, kind_name};
use crate::busca::{Located, Origin};

fn group_label(group: Group, key: &str) -> String {
    match group {
        Group::Folder => {
            let (top, rest) = key.split_once('/').unwrap_or((key, ""));
            if rest.is_empty() { area_name(top).to_owned() } else { format!("{} / {rest}", area_name(top)) }
        }
        Group::Kind => kind_name(key).to_owned(),
        Group::Type | Group::Tag => key.to_owned(),
        Group::Month => {
            let months = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
            match key.split_once('-') {
                Some((y, m)) => m.parse::<usize>().ok().and_then(|m| months.get(m.wrapping_sub(1))).map(|m| format!("{m} de {y}")).unwrap_or(key.to_owned()),
                None => key.to_owned(),
            }
        }
    }
}

/// Uma linha da lista de resultados: de qual fonte veio, qual nota, e um trecho quando há.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub origin: Origin,
    /// Projeto do AI Memory (identificador), quando a fonte é o AI Memory.
    pub project: Option<String>,
    /// Caminho dentro da fonte: no vault, o da nota; no AI Memory, `notes/x.md`.
    pub path: String,
    pub title: String,
    pub snippet: String,
}

/// Junta o ranking por relevância (índice local, melhor primeiro) com os achados da busca no texto completo, sem
/// repetir a mesma nota, respeitando a fonte escolhida (0 tudo, 1 Obsidian, 2 AI Memory).
pub(super) fn build_rows(found: &[Located], hits: &[(Source, Hit)], scope: u8, limit: usize) -> Vec<Row> {
    let wanted = |origin: Origin| match scope {
        1 => origin == Origin::Obsidian,
        2 => origin == Origin::Memory,
        _ => true,
    };
    let mut rows: Vec<Row> = Vec::new();
    // Cada fonte entra com no máximo `PER_SOURCE` notas: sem isso os registros do vault, que são milhares, empurram
    // todas as memórias do AI Memory para fora da lista.
    let (mut vault, mut memory) = (0usize, 0usize);
    for l in found.iter().filter(|l| wanted(l.found.origin)) {
        let count = if l.found.origin == Origin::Obsidian { &mut vault } else { &mut memory };
        *count += 1;
        if *count > PER_SOURCE {
            continue;
        }
        let f = &l.found;
        let snippet = if f.matched > 1 { format!("Tem {} palavras da busca.", f.matched) } else { String::new() };
        rows.push(Row { origin: f.origin, project: l.project.clone(), path: l.note_path.clone(), title: f.title.clone(), snippet });
    }
    for (source, hit) in hits {
        let (origin, project) = match source {
            Source::Vault => (Origin::Obsidian, None),
            Source::Memory(p) => (Origin::Memory, Some(p.clone())),
        };
        if !wanted(origin) {
            continue;
        }
        let snippet = clean_snippet(&hit.text);
        if let Some(row) = rows.iter_mut().find(|r| r.origin == origin && r.path == hit.path && (r.project == project || r.project.is_none())) {
            if !snippet.is_empty() {
                row.snippet = snippet;
            }
            if row.project.is_none() {
                row.project = project;
            }
            continue;
        }
        let title = if hit.title.is_empty() { hit.path.clone() } else { hit.title.clone() };
        rows.push(Row { origin, project, path: hit.path.clone(), title, snippet });
    }
    rows.truncate(limit);
    rows
}

/// Um trecho de uma linha só, sem marcação de busca nem quebras.
fn clean_snippet(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ").replace(['[', ']'], "");
    let mut out: String = flat.chars().take(220).collect();
    if flat.chars().count() > 220 {
        out.push('…');
    }
    out
}

/// O texto da nota sem o cabeçalho de propriedades (`--- … ---`), que só atrapalha a leitura.
pub(super) fn strip_frontmatter(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) else { return text };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == "---" {
            return rest[offset..].trim_start_matches(['\r', '\n']);
        }
    }
    text
}

fn ficha() -> Hit {
    Hit { title: "Ficha do projeto".into(), path: "notes/projeto.md".into(), kind: String::new(), start: None, end: None, text: String::new() }
}

/// Quantas notas de cada fonte a lista mostra no máximo.
const PER_SOURCE: usize = 15;

const OBSIDIAN_BG: Color32 = Color32::from_rgb(226, 214, 245);

/// Com largura de sobra a nota lida fica ao lado da lista; na janela estreita ocupa o lugar dela (com "Voltar").
pub(super) fn preview_beside(content_width: f32) -> bool {
    content_width >= 940.0
}

impl Desktop {
    pub(super) fn memoria_page(&mut self, ui: &mut Ui) {
        masthead(ui, "Memória", "Obsidian + AI Memory", "Procure uma nota, leia aqui e leve para a conversa.", 0);
        // Só nas capturas de tela: busca pronta (RIZOMA_PREVIEW_QUERY) e primeira nota aberta (RIZOMA_PREVIEW_OPEN).
        #[cfg(feature = "preview")]
        {
            if self.query.is_empty() && let Ok(q) = std::env::var("RIZOMA_PREVIEW_QUERY") {
                self.query = q;
            }
            if self.selected.is_none() && self.pending.is_none() && std::env::var_os("RIZOMA_PREVIEW_OPEN").is_some() && !self.query.is_empty() {
                let query = self.query.trim().to_owned();
                if let Some(found) = self.live_found(&query) {
                    let rows = build_rows(&found, &[], self.mem_scope, 2 * PER_SOURCE);
                    let pick = std::env::var("RIZOMA_PREVIEW_OPEN").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                    if let Some(row) = rows.get(pick) {
                        self.open_row(ui.ctx(), row);
                    }
                }
            }
        }
        content(ui, |ui| {
            let docs = self.acervo.clone().unwrap_or_default();
            let query = self.query.trim().to_owned();
            self.memoria_search(ui);
            ui.add_space(8.0);
            self.memoria_sources(ui, docs.len(), query.is_empty() && self.selected.is_none());
            ui.add_space(10.0);
            let width = ui.available_width();
            match self.selected.clone() {
                Some(selected) if !preview_beside(width) => self.memoria_preview(ui, selected, true),
                Some(selected) => {
                    let right = (width * 0.40).clamp(380.0, 520.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width - right - 20.0);
                            self.memoria_body(ui, &query, &docs);
                        });
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.set_width(right);
                            self.memoria_preview(ui, selected, false);
                        });
                    });
                }
                None => self.memoria_body(ui, &query, &docs),
            }
        });
    }

    /// A caixa de busca única, a escolha da fonte e uma linha dizendo como a busca funciona.
    fn memoria_search(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let button = 96.0;
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .font(egui::TextStyle::Heading)
                    .margin(Margin::symmetric(12, 9))
                    .hint_text("Buscar uma nota, decisão ou ideia…")
                    // `desired_width` é a área do texto: a margem (12 + 12) entra por fora e passava 7 px da janela.
                    .desired_width((ui.available_width() - button - ui.spacing().item_spacing.x - 24.0).max(120.0)),
            );
            if edit.changed() {
                self.acervo_filter.text = self.query.clone();
                self.acervo_show = 40;
                // O resultado do texto completo era de outra busca.
                self.hits = None;
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (primary(ui, "Buscar").clicked() || enter) && !self.query.trim().is_empty() {
                let query = self.query.clone();
                self.search(ui.ctx(), query);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Procurar em").size(13.0).color(c_muted()));
            for (scope, label) in [(0, "Obsidian e AI Memory"), (1, "Só Obsidian"), (2, "Só AI Memory")] {
                if chip(ui, label, self.mem_scope == scope).clicked() {
                    self.mem_scope = scope;
                }
            }
        });
        let how = self.semantic_line();
        ui.label(RichText::new(format!("{how} Enter busca também dentro do texto completo.")).size(12.5).color(c_muted()));
    }

    /// O que é cada fonte e em que estado está, em uma linha. Com busca ou nota aberta, vira uma faixa compacta.
    fn memoria_sources(&mut self, ui: &mut Ui, notes: usize, full: bool) {
        let obsidian_ok = self.acervo_error.is_empty() && (self.vault_ready || notes > 0);
        let obsidian_state = if !self.acervo_error.is_empty() {
            "Não consegui ler o índice do vault. Abra o Obsidian uma vez.".to_owned()
        } else if obsidian_ok {
            format!("Conectado · {notes} notas")
        } else {
            "Conferindo o vault…".to_owned()
        };
        let memory_state = match &self.engine_version {
            Some(version) => format!("Ligado (versão {version}) · {} projetos", self.projects.len()),
            None => format!("{} projetos · liga sozinho na primeira busca", self.projects.len()),
        };
        if !full {
            ui.horizontal_wrapped(|ui| {
                origin_tag(ui, &Source::Vault);
                ui.label(RichText::new(&obsidian_state).size(12.5).color(if obsidian_ok { c_muted() } else { CORAL }));
                ui.add_space(8.0);
                origin_tag(ui, &Source::Memory(String::new()));
                ui.label(RichText::new(&memory_state).size(12.5).color(c_muted()));
            });
            return;
        }
        let two = ui.available_width() >= 720.0;
        let mut new_note = false;
        let mut new_memory = false;
        let mut new_project = false;
        let mut open_card = false;
        let projects = self.projects.clone();
        let mut chosen = self.project.clone();
        let obsidian = |ui: &mut Ui, new_note: &mut bool| {
            card_equal(ui, "mem-fonte", |ui| {
                ui.horizontal(|ui| {
                    origin_tag(ui, &Source::Vault);
                    ui.label(bold("Seu caderno de notas", 15.0, c_ink()));
                });
                ui.label(RichText::new("As notas que você escreve no Obsidian: ideias, clientes, estudos, registros.").size(13.0).color(c_muted()));
                ui.label(RichText::new(&obsidian_state).size(13.0).color(if obsidian_ok { TEAL } else { CORAL }));
                if small_btn(ui, "+ Nota nova").on_hover_text("Cria uma nota na entrada do vault.").clicked() {
                    *new_note = true;
                }
            });
        };
        let memory = |ui: &mut Ui, new_memory: &mut bool, new_project: &mut bool, open_card: &mut bool, chosen: &mut String| {
            card_equal(ui, "mem-fonte", |ui| {
                ui.horizontal(|ui| {
                    origin_tag(ui, &Source::Memory(String::new()));
                    ui.label(bold("O que as IAs guardam", 15.0, c_ink()));
                });
                ui.label(RichText::new("Decisões, regras e fatos de cada projeto, que o Claude e o Codex lembram nas próximas conversas.").size(13.0).color(c_muted()));
                ui.label(RichText::new(&memory_state).size(13.0).color(TEAL));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Projeto").size(13.0).color(c_muted()));
                    let label = projects.iter().find(|p| p.id == *chosen).map(|p| p.title.clone()).unwrap_or_else(|| chosen.clone());
                    egui::ComboBox::from_id_salt("mem-projeto").selected_text(label).width(190.0).show_ui(ui, |ui| {
                        for p in &projects {
                            ui.selectable_value(chosen, p.id.clone(), &p.title);
                        }
                    });
                    if small_btn(ui, "Ficha").on_hover_text("Abre a ficha do projeto.").clicked() {
                        *open_card = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if small_btn(ui, "+ Memória").on_hover_text("Guarda uma memória no projeto escolhido.").clicked() {
                        *new_memory = true;
                    }
                    if small_btn(ui, "+ Projeto").clicked() {
                        *new_project = true;
                    }
                });
            });
        };
        if two {
            ui.columns(2, |cols| {
                obsidian(&mut cols[0], &mut new_note);
                memory(&mut cols[1], &mut new_memory, &mut new_project, &mut open_card, &mut chosen);
            });
        } else {
            obsidian(ui, &mut new_note);
            ui.add_space(6.0);
            memory(ui, &mut new_memory, &mut new_project, &mut open_card, &mut chosen);
        }
        self.project = chosen;
        if new_note {
            self.draft = Some(Draft::default());
        }
        if new_memory {
            self.draft = Some(Draft { memory: true, ..Default::default() });
        }
        if new_project {
            self.new_project = Some(ProjectDraft::default());
        }
        if open_card {
            let project = self.project.clone();
            self.read(ui.ctx(), Source::Memory(project), ficha());
        }
    }

    /// Resultados quando há busca; explicação, recentes e exploração quando não há.
    fn memoria_body(&mut self, ui: &mut Ui, query: &str, docs: &[crate::acervo::Doc]) {
        if query.is_empty() {
            self.memoria_empty(ui, docs);
        } else {
            self.memoria_results(ui, query);
        }
        ui.add_space(10.0);
        self.memoria_explore(ui, docs);
    }

    fn memoria_results(&mut self, ui: &mut Ui, query: &str) {
        let found = self.live_found(query);
        let rows = build_rows(found.as_deref().unwrap_or(&[]), self.hits.as_deref().unwrap_or(&[]), self.mem_scope, 2 * PER_SOURCE);
        let loading = self.pending.is_some();
        ui.horizontal_wrapped(|ui| {
            if rows.is_empty() {
                ui.label(bold("Nenhum resultado", 16.0, c_ink()));
            } else {
                let vault = rows.iter().filter(|r| r.origin == Origin::Obsidian).count();
                ui.label(bold(format!("{} resultados · {vault} no Obsidian · {} no AI Memory", rows.len(), rows.len() - vault), 15.0, c_ink()));
            }
            if loading {
                ui.spinner();
            }
            if small_btn(ui, "Limpar busca").clicked() {
                self.query.clear();
                self.acervo_filter.text.clear();
                self.hits = None;
            }
        });
        ui.add_space(4.0);
        if found.is_none() && rows.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Montando o índice das notas. Os resultados aparecem em instantes; Enter busca já.").color(c_muted()));
            });
            return;
        }
        if rows.is_empty() {
            let hint = match self.mem_scope {
                1 | 2 => "Nada nessa fonte. Tente “Obsidian e AI Memory”, menos palavras ou outra grafia.",
                _ => "Nenhuma nota tem essas palavras. Tente menos palavras ou um sinônimo. Acentos e plural não importam.",
            };
            ui.label(RichText::new(hint).color(c_muted()));
            return;
        }
        let since = self.hits_at;
        let open = self.selected.as_ref().map(|s| (matches!(s.source, Source::Vault), s.note.path.clone()));
        let mut clicked = None;
        for (index, row) in rows.iter().enumerate() {
            reveal(ui, index, since, |ui| {
                let on = open.as_ref().is_some_and(|(vault, path)| *vault == (row.origin == Origin::Obsidian) && *path == row.path);
                if self.memoria_row(ui, index, row, on) {
                    clicked = Some(row.clone());
                }
            });
        }
        if let Some(row) = clicked {
            self.open_row(ui.ctx(), &row);
        }
    }

    /// Uma linha de resultado. Devolve se foi clicada.
    fn memoria_row(&self, ui: &mut Ui, index: usize, row: &Row, selected: bool) -> bool {
        let frame = Frame::new()
            .fill(if selected { MINT.gamma_multiply(0.22) } else { c_card() })
            .stroke(Stroke::new(1.0_f32, if selected { TEAL } else { c_line() }))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let source = match row.origin {
                        Origin::Obsidian => Source::Vault,
                        Origin::Memory => Source::Memory(String::new()),
                    };
                    origin_tag(ui, &source);
                    if let Some(project) = &row.project {
                        let title = self.projects.iter().find(|p| p.id == *project).map(|p| p.title.clone()).unwrap_or_else(|| project.clone());
                        ui.label(RichText::new(title).size(12.5).color(TEAL));
                    }
                    ui.add(egui::Label::new(RichText::new(&row.path).size(12.0).color(c_muted())).truncate());
                });
                ui.add(egui::Label::new(bold(&row.title, 15.5, c_ink())).truncate());
                if !row.snippet.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&row.snippet).size(13.0).color(c_muted())).truncate());
                }
            });
        let response = ui.interact(frame.response.rect, ui.id().with(("mem-linha", index)), Sense::click());
        ui.add_space(4.0);
        response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// Abre a nota do resultado ao lado (leitura em segundo plano).
    pub(super) fn open_row(&mut self, ctx: &egui::Context, row: &Row) {
        let source = match row.origin {
            Origin::Obsidian => Source::Vault,
            Origin::Memory => Source::Memory(row.project.clone().unwrap_or_else(|| self.project.clone())),
        };
        let hit = Hit { title: row.title.clone(), path: row.path.clone(), kind: String::new(), start: None, end: None, text: String::new() };
        self.read(ctx, source, hit);
    }

    /// Sem busca: três passos curtos e as notas mexidas por último.
    fn memoria_empty(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        ui.label(bold("Como usar", 16.0, c_ink()));
        ui.add_space(4.0);
        let steps = [
            ("1", "Procure", "Digite uma palavra ou uma frase. A busca olha nas duas fontes ao mesmo tempo."),
            ("2", "Leia", "Clique num resultado para ler a nota aqui, sem sair da página."),
            ("3", "Use", "“Anexar à conversa” leva a nota para o próximo pedido, no Início."),
        ];
        if ui.available_width() >= 640.0 {
            ui.columns(3, |cols| {
                for (col, (n, title, text)) in cols.iter_mut().zip(steps) {
                    card_equal(col, "mem-passo", |ui| step(ui, n, title, text));
                }
            });
        } else {
            for (n, title, text) in steps {
                card(ui, |ui| step(ui, n, title, text));
                ui.add_space(4.0);
            }
        }
        ui.add_space(10.0);
        ui.label(bold("Notas mexidas por último", 16.0, c_ink()));
        let mut recent: Vec<&crate::acervo::Doc> = docs.iter().filter(|d| !matches!(d.kind.as_str(), "registro" | "fonte-importada")).collect();
        recent.sort_by(|a, b| b.mtime.cmp(&a.mtime));
        if recent.is_empty() {
            let text = if self.acervo.is_none() && self.acervo_error.is_empty() { "Lendo o índice do vault…" } else { "Quando o índice do vault estiver pronto, as notas mais recentes aparecem aqui." };
            ui.label(RichText::new(text).color(c_muted()));
        }
        let mut open = None;
        for doc in recent.into_iter().take(6) {
            let title = if doc.title.is_empty() { doc.name() } else { &doc.title };
            ui.horizontal(|ui| {
                ui.label(RichText::new(doc.date()).size(12.5).color(c_muted()));
                let link = ui.add(egui::Label::new(bold(title, 14.0, c_ink())).truncate().sense(Sense::click()));
                if link.on_hover_text(&doc.path).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open = Some(doc.path.clone());
                }
            });
        }
        if let Some(path) = open {
            self.read_vault_path(ui.ctx(), path);
        }
    }

    /// Explorar o vault por pasta, tag e data: o que a página antiga mostrava de cara, agora recolhido.
    fn memoria_explore(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        egui::CollapsingHeader::new(bold("Explorar o vault por pasta, tag e data", 15.0, c_ink())).id_salt("mem-explorar").default_open(false).show(ui, |ui| {
            if docs.is_empty() {
                let text = if self.acervo_error.is_empty() { "Lendo o índice do vault…".to_owned() } else { self.acervo_error.clone() };
                ui.label(RichText::new(text).color(c_muted()));
                return;
            }
            self.memoria_filters(ui, docs);
            ui.add_space(6.0);
            self.memoria_groups(ui, docs);
        });
    }

    fn memoria_filters(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        if chip(ui, "Esconder registros de sessão e fontes importadas", self.acervo_filter.only_notes)
            .on_hover_text("Registros e fontes importadas são a maior parte do vault.")
            .clicked()
        {
            self.acervo_filter.only_notes = !self.acervo_filter.only_notes;
            self.acervo_show = 40;
        }
        ui.add_space(4.0);
        ui.label(bold("Pasta", 13.0, c_muted()));
        let base = Filter { top: None, ..self.acervo_filter.clone() };
        let mut areas = counts(docs.iter().filter(|d| base.accepts(d)), |d| vec![d.top().to_owned()]);
        let total: usize = areas.iter().map(|a| a.1).sum();
        areas.sort_by(|a, b| a.0.cmp(&b.0));
        ui.horizontal_wrapped(|ui| {
            if chip(ui, &format!("Todas · {total}"), self.acervo_filter.top.is_none()).clicked() {
                self.acervo_filter.top = None;
            }
            for (top, count) in areas {
                let on = self.acervo_filter.top.as_deref() == Some(top.as_str());
                if chip(ui, &format!("{} · {count}", area_name(&top)), on).on_hover_text(&top).clicked() {
                    self.acervo_filter.top = if on { None } else { Some(top) };
                    self.acervo_show = 40;
                }
            }
        });
        ui.label(bold("Categoria", 13.0, c_muted()));
        let base = Filter { kind: None, ..self.acervo_filter.clone() };
        ui.horizontal_wrapped(|ui| {
            for (kind, count) in counts(docs.iter().filter(|d| base.accepts(d)), |d| vec![d.kind.clone()]) {
                let on = self.acervo_filter.kind.as_deref() == Some(kind.as_str());
                if chip(ui, &format!("{} · {count}", kind_name(&kind)), on).clicked() {
                    self.acervo_filter.kind = if on { None } else { Some(kind) };
                    self.acervo_show = 40;
                }
            }
        });
        ui.label(bold("Tags mais usadas", 13.0, c_muted()));
        let base = Filter { tag: None, ..self.acervo_filter.clone() };
        let tags = counts(docs.iter().filter(|d| base.accepts(d)), |d| d.tags.clone());
        ui.horizontal_wrapped(|ui| {
            for (tag_name, count) in tags.into_iter().take(24) {
                let on = self.acervo_filter.tag.as_deref() == Some(tag_name.as_str());
                if ui.selectable_label(on, format!("#{tag_name} {count}")).clicked() {
                    self.acervo_filter.tag = if on { None } else { Some(tag_name) };
                    self.acervo_show = 40;
                }
            }
        });
        let clean = Filter { only_notes: self.acervo_filter.only_notes, text: self.acervo_filter.text.clone(), ..Default::default() };
        if self.acervo_filter != clean && small_btn(ui, "Limpar filtros").clicked() {
            self.acervo_filter = clean;
        }
    }

    fn memoria_groups(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Agrupar por", 13.0, c_muted()));
            for (group, label) in [(Group::Folder, "Pasta"), (Group::Kind, "Categoria"), (Group::Type, "Tipo de nota"), (Group::Tag, "Tag"), (Group::Month, "Mês")] {
                if chip(ui, label, self.acervo_group == group).clicked() {
                    self.acervo_group = group;
                    self.acervo_show = 40;
                }
            }
        });
        let groups = grouped(docs, &self.acervo_filter, self.acervo_group);
        let shown: usize = docs.iter().filter(|d| self.acervo_filter.accepts(d)).count();
        ui.label(RichText::new(format!("{shown} notas · {} grupos", groups.len())).size(13.0).color(c_muted()));
        ui.add_space(4.0);
        let group = self.acervo_group;
        let limit = self.acervo_show;
        let mut open = None;
        let mut more = false;
        for (index, (key, items)) in groups.iter().enumerate().take(80) {
            egui::CollapsingHeader::new(bold(format!("{}  ·  {}", group_label(group, key), items.len()), 15.0, c_ink()))
                .id_salt(("acervo-grupo", group as u8, key))
                .default_open(index < 1)
                .show(ui, |ui| {
                    for doc in items.iter().take(limit) {
                        Frame::new().inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let title = if doc.title.is_empty() { doc.name() } else { &doc.title };
                                if ui.link(bold(title, 14.0, c_ink())).on_hover_text(&doc.path).clicked() {
                                    open = Some(doc.path.clone());
                                }
                                ui.label(RichText::new(format!("{} · {}", doc.date(), human_size(doc.size))).size(12.0).color(c_muted()));
                                for t in doc.tags.iter().take(3) {
                                    ui.label(RichText::new(format!("#{t}")).size(12.0).color(TEAL));
                                }
                            });
                            if group != Group::Folder {
                                ui.label(RichText::new(doc.folder()).size(11.5).color(c_muted()));
                            }
                        });
                    }
                    if items.len() > limit && small_btn(ui, format!("Mostrar mais ({} restantes)", items.len() - limit)).clicked() {
                        more = true;
                    }
                });
        }
        if groups.len() > 80 {
            ui.label(RichText::new(format!("Mais {} grupos. Use os filtros para reduzir.", groups.len() - 80)).size(12.5).color(c_muted()));
        }
        if more {
            self.acervo_show += 60;
        }
        if let Some(path) = open {
            self.read_vault_path(ui.ctx(), path);
        }
    }

    /// A nota lida, com as ações que levam a algum lugar.
    fn memoria_preview(&mut self, ui: &mut Ui, selected: Selected, back: bool) {
        ui.horizontal_wrapped(|ui| {
            if back {
                if small_btn(ui, "Voltar").clicked() {
                    self.selected = None;
                }
            } else if small_btn(ui, "Fechar nota").clicked() {
                self.selected = None;
            }
            origin_tag(ui, &selected.source);
            if self.pending.is_some() {
                ui.spinner();
            }
        });
        ui.add_space(4.0);
        card(ui, |ui| {
            ui.label(bold(&selected.note.title, 20.0, c_ink()));
            ui.add(egui::Label::new(RichText::new(selected.source.link(&selected.note)).size(12.5).color(c_muted())).truncate());
            ui.separator();
            let body = strip_frontmatter(&selected.note.text);
            egui::ScrollArea::vertical().id_salt(("mem-nota", &selected.note.path)).max_height(360.0).show(ui, |ui| {
                ui.label(RichText::new(if body.trim().is_empty() { "Esta nota está vazia." } else { body }).size(15.0));
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Anexar à conversa").on_hover_text("Leva esta nota para o Início como contexto do próximo pedido.").clicked() {
                self.take_note(selected.clone());
            }
            match &selected.source {
                Source::Vault => {
                    if secondary(ui, "Abrir no Obsidian").clicked() {
                        match self.local.clone() {
                            // `open_note` confere o caminho no vault (Drive): fora da thread da janela.
                            Some(local) => {
                                let path = selected.note.path.clone();
                                self.background(ui.ctx(), move || local.open_note(&path).map_err(|e| e.to_string()), |d, result| {
                                    if let Err(error) = result {
                                        d.notice(error, true);
                                    }
                                });
                            }
                            None => self.notice("Rizoma indisponível.", true),
                        }
                    }
                    if secondary(ui, "Guardar no AI Memory").on_hover_text("Copia esta nota como memória de um projeto, para as IAs lembrarem.").clicked() {
                        self.draft = Some(Draft {
                            memory: true,
                            memory_project: None,
                            title: selected.note.title.clone(),
                            body: strip_frontmatter(&selected.note.text).to_owned(),
                            source: selected.source.link(&selected.note),
                        });
                    }
                }
                Source::Memory(_) => {
                    if secondary(ui, "Copiar para o Obsidian").on_hover_text("Cria um rascunho na entrada do vault.").clicked() {
                        self.draft = Some(Draft {
                            memory: false,
                            memory_project: None,
                            title: selected.note.title.clone(),
                            body: selected.note.text.clone(),
                            source: selected.source.link(&selected.note),
                        });
                    }
                }
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Anexar não muda a nota: a conversa recebe uma cópia do texto.").size(12.0).color(c_muted()));
    }
}

fn step(ui: &mut Ui, n: &str, title: &str, text: &str) {
    ui.horizontal(|ui| {
        tag(ui, n, MINT.gamma_multiply(0.6), DEEP);
        ui.label(bold(title, 15.0, c_ink()));
    });
    ui.label(RichText::new(text).size(13.0).color(c_muted()));
}

/// De qual memória veio: Obsidian ou AI Memory.
fn origin_tag(ui: &mut Ui, source: &Source) {
    match source {
        Source::Vault => tag(ui, "Obsidian", OBSIDIAN_BG, DEEP),
        Source::Memory(_) => tag(ui, "AI Memory", MINT.gamma_multiply(0.55), DEEP),
    }
}

#[cfg(test)]
#[path = "../../tests/regression/memoria_busca_cortada_em_860.rs"]
mod memoria_busca_cortada_em_860;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_dos_grupos_em_portugues() {
        assert_eq!(group_label(Group::Folder, "05-conhecimento/conceitos"), "Conhecimento / conceitos");
        assert_eq!(group_label(Group::Folder, "00-inbox"), "Entrada");
        assert_eq!(group_label(Group::Kind, "fonte-importada"), "Fontes importadas");
        assert_eq!(group_label(Group::Month, "2026-11"), "novembro de 2026");
        assert_eq!(group_label(Group::Tag, "rizoma"), "rizoma");
    }

    /// A busca única junta as duas memórias sem uma esconder a outra.
    #[test]
    fn resultados_das_duas_memorias_se_alternam() {
        let hit = |title: &str| Hit { title: title.into(), path: format!("{title}.md"), kind: String::new(), start: None, end: None, text: String::new() };
        let merged = merge_hits(vec![
            (Source::Vault, hit("v1")),
            (Source::Vault, hit("v2")),
            (Source::Vault, hit("v3")),
            (Source::Memory("rizoma".into()), hit("m1")),
        ]);
        let titles: Vec<&str> = merged.iter().map(|(_, h)| h.title.as_str()).collect();
        assert_eq!(titles, ["m1", "v1", "v2", "v3"], "a memória entra no topo e a ordem de cada fonte se mantém");
        assert!(merge_hits(Vec::new()).is_empty());
    }

    fn found(origin: Origin, project: Option<&str>, path: &str, title: &str, matched: usize) -> Located {
        let found = crate::busca::Found { origin, rel: path.into(), path: path.into(), title: title.into(), score: 1.0, matched };
        Located { found, project: project.map(str::to_owned), note_path: path.into() }
    }

    fn hit(title: &str, path: &str, text: &str) -> Hit {
        Hit { title: title.into(), path: path.into(), kind: String::new(), start: None, end: None, text: text.into() }
    }

    #[test]
    fn linhas_juntam_as_duas_fontes_sem_repetir_a_mesma_nota() {
        let list = [found(Origin::Obsidian, None, "a/padaria.md", "Padaria", 3), found(Origin::Memory, Some("rizoma"), "notes/x.md", "Decisão", 1)];
        let hits = vec![
            (Source::Vault, hit("Padaria", "a/padaria.md", "site da [padaria]\ncom cardápio")),
            (Source::Vault, hit("Oficina", "b/oficina.md", "")),
            (Source::Memory("rizoma".into()), hit("Decisão", "notes/x.md", "")),
        ];
        let rows = build_rows(&list, &hits, 0, 30);
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Padaria", "Decisão", "Oficina"], "a nota achada pelas duas buscas aparece uma vez");
        assert_eq!(rows[0].snippet, "site da padaria com cardápio", "o trecho da busca no texto entra, sem marcação nem quebra de linha");
        assert_eq!(build_rows(&list, &hits, 1, 30).iter().filter(|r| r.origin == Origin::Memory).count(), 0, "só Obsidian");
        assert!(build_rows(&list, &hits, 2, 30).iter().all(|r| r.origin == Origin::Memory), "só AI Memory");
        assert_eq!(build_rows(&list, &hits, 0, 2).len(), 2, "respeita o limite");
    }

    /// Os registros do vault (milhares) enchiam a lista e o AI Memory nunca aparecia.
    #[test]
    fn lista_nao_deixa_uma_fonte_esconder_a_outra() {
        let mut list: Vec<Located> = (0..40).map(|i| found(Origin::Obsidian, None, &format!("r/{i}.md"), "Registro", 2)).collect();
        list.push(found(Origin::Memory, Some("rizoma"), "notes/decisao.md", "Decisão", 2));
        let rows = build_rows(&list, &[], 0, 2 * PER_SOURCE);
        assert!(rows.iter().any(|r| r.origin == Origin::Memory), "a memória do AI Memory aparece mesmo atrás de 40 notas do vault");
        assert_eq!(rows.iter().filter(|r| r.origin == Origin::Obsidian).count(), PER_SOURCE);
    }

    #[test]
    fn nota_mostra_o_texto_sem_o_cabecalho_de_propriedades() {
        assert_eq!(strip_frontmatter("---\ntitle: A\ntags: [x]\n---\n\n# Corpo\nTexto"), "# Corpo\nTexto");
        assert_eq!(strip_frontmatter("---\r\ntitle: A\r\n---\r\nCorpo"), "Corpo");
        assert_eq!(strip_frontmatter("# Sem cabeçalho"), "# Sem cabeçalho");
        assert_eq!(strip_frontmatter("---\nnunca fecha"), "---\nnunca fecha", "cabeçalho sem fim não apaga a nota");
    }

    #[test]
    fn nota_ao_lado_so_com_largura_de_sobra() {
        assert!(preview_beside(1200.0));
        assert!(!preview_beside(796.0), "em 860 de janela a nota ocupa o lugar da lista");
    }
}
