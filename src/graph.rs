use crate::local::{Local, Result};
use eframe::egui::{self, Align2, Color32, FontId, Sense, Stroke, Ui, pos2, vec2};
use serde::Deserialize;
use std::{path::Path, time::SystemTime};

#[derive(Deserialize)]
pub struct Snapshot {
    pub vault: std::path::PathBuf,
    pub nodes: Vec<String>,
    edges: Vec<[usize; 2]>,
}

#[derive(Default)]
pub struct Graph {
    snapshot: Option<Snapshot>,
    updated: Option<SystemTime>,
    query: String,
    selected: usize,
    focused: bool,
    layout: Vec<egui::Vec2>,
    notice: String,
}

impl Graph {
    pub fn show(&mut self, ui: &mut Ui, local: &Local) -> Option<String> {
        let path = local.data_path("obsidian-graph.json");
        let updated = path.metadata().and_then(|file| file.modified()).ok();
        if updated.is_some() && updated != self.updated {
            match load(&path, local.vault()) {
                Ok(snapshot) => {
                    let previous = self
                        .snapshot
                        .as_ref()
                        .and_then(|s| s.nodes.get(self.selected));
                    let preferred = previous
                        .map(String::as_str)
                        .unwrap_or("03-projetos/ativos/rizoma.md");
                    self.selected = snapshot
                        .nodes
                        .iter()
                        .position(|node| node == preferred)
                        .unwrap_or(0);
                    self.layout = overview_layout(&snapshot.nodes);
                    self.snapshot = Some(snapshot);
                    self.updated = updated;
                    self.notice.clear();
                }
                Err(error) => self.notice = error.to_string(),
            }
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(2));
        ui.horizontal_wrapped(|ui| {
            for (label, native) in [
                ("Abrir grafo nativo no Obsidian", true),
                ("Atualizar do Obsidian", false),
            ] {
                if ui.button(label).clicked() {
                    self.notice = match local.open_graph(native) {
                        Ok(()) => "Solicitação enviada ao Obsidian.".into(),
                        Err(error) => error.to_string(),
                    };
                }
            }
        });
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        let Some(graph) = &self.snapshot else {
            ui.label("Abra o vault no Obsidian para carregar o grafo real.");
            return None;
        };
        ui.label(format!(
            "{} notas · {} links internos resolvidos",
            graph.nodes.len(),
            graph.edges.len()
        ));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.focused, false, "Visão geral");
            ui.selectable_value(&mut self.focused, true, "Conexões da nota");
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text("Buscar uma nota no grafo")
                .desired_width(450.0),
        );
        if !self.query.trim().is_empty() {
            let query = self.query.to_lowercase();
            for (index, name) in graph
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, name)| name.to_lowercase().contains(&query))
                .take(8)
            {
                if ui.selectable_label(index == self.selected, name).clicked() {
                    self.selected = index;
                    self.focused = true;
                }
            }
        }
        if !self.focused {
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 375.0), Sense::click());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 16, Color32::from_rgb(4, 44, 62));
            let scale = vec2(rect.width() * 0.43, rect.height() * 0.43);
            let points: Vec<_> = self
                .layout
                .iter()
                .map(|point| rect.center() + *point * scale)
                .collect();
            let edge = Stroke::new(0.45_f32, Color32::from_rgba_unmultiplied(98, 242, 221, 24));
            for [a, b] in &graph.edges {
                if let (Some(a), Some(b)) = (points.get(*a), points.get(*b)) {
                    p.line_segment([*a, *b], edge);
                }
            }
            let mint = Color32::from_rgb(98, 242, 221);
            for point in &points {
                p.circle_filled(*point, 1.2, mint.gamma_multiply(0.68));
            }
            if let Some(pointer) = response.hover_pos()
                && let Some((index, point)) = points
                    .iter()
                    .enumerate()
                    .filter(|(_, point)| point.distance_sq(pointer) < 100.0)
                    .min_by(|(_, a), (_, b)| {
                        a.distance_sq(pointer).total_cmp(&b.distance_sq(pointer))
                    })
            {
                p.circle_filled(*point, 5.0, mint);
                if response.clicked() {
                    self.selected = index;
                    self.focused = true;
                }
                response.on_hover_text(&graph.nodes[index]);
            }
            return None;
        }
        let selected = graph.nodes.get(self.selected)?;
        let mut neighbors: Vec<_> = graph
            .edges
            .iter()
            .filter_map(|[a, b]| {
                if *a == self.selected {
                    Some(*b)
                } else if *b == self.selected {
                    Some(*a)
                } else {
                    None
                }
            })
            .filter(|&index| index < graph.nodes.len() && index != self.selected)
            .collect();
        neighbors.sort_unstable();
        neighbors.dedup();
        ui.horizontal_wrapped(|ui| {
            ui.strong(selected);
            ui.label(format!("{} conexões", neighbors.len()));
        });
        let open = ui
            .horizontal(|ui| {
                let read = ui.button("Ler nota no Rizoma").clicked();
                if ui.button("Abrir nota no Obsidian").clicked()
                    && let Err(error) = local.open_note(selected)
                {
                    self.notice = error.to_string();
                }
                read
            })
            .inner;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 340.0), Sense::click());
        let p = ui.painter();
        let navy = Color32::from_rgb(4, 44, 62);
        let mint = Color32::from_rgb(98, 242, 221);
        p.rect_filled(rect, 16, navy);
        let center = rect.center();
        let visible = neighbors.len().min(36);
        let mut target = None;
        for (i, index) in neighbors.iter().copied().take(visible).enumerate() {
            let angle = i as f32 * std::f32::consts::TAU / visible as f32;
            let pos = center + vec2(angle.cos() * rect.width() * 0.40, angle.sin() * 128.0);
            p.line_segment(
                [center, pos],
                Stroke::new(1.0_f32, mint.gamma_multiply(0.35)),
            );
            let hover = response
                .hover_pos()
                .is_some_and(|pointer| pointer.distance(pos) < 12.0);
            p.circle_filled(pos, if hover { 8.0 } else { 5.0 }, mint);
            if hover {
                if response.clicked() {
                    target = Some(index);
                }
                let label = Path::new(&graph.nodes[index])
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                p.text(
                    pos + vec2(0.0, -12.0),
                    Align2::CENTER_BOTTOM,
                    label,
                    FontId::proportional(14.0),
                    Color32::WHITE,
                );
            }
        }
        p.circle_filled(center, 12.0, mint);
        if neighbors.is_empty() {
            p.text(
                pos2(center.x, center.y + 36.0),
                Align2::CENTER_CENTER,
                "Nota sem links internos",
                FontId::proportional(16.0),
                Color32::WHITE,
            );
        }
        if neighbors.len() > visible {
            ui.label(format!(
                "{} conexões no desenho. Lista completa abaixo.",
                visible
            ));
        }
        egui::CollapsingHeader::new("Notas ligadas").show(ui, |ui| {
            for index in neighbors {
                if ui.link(&graph.nodes[index]).clicked() {
                    target = Some(index);
                }
            }
        });
        if let Some(index) = target {
            self.selected = index;
        }
        open.then(|| selected.clone())
    }
}

fn overview_layout(nodes: &[String]) -> Vec<egui::Vec2> {
    let mut folders = std::collections::BTreeMap::<&str, Vec<usize>>::new();
    for (index, note) in nodes.iter().enumerate() {
        let folder = note.split_once('/').map(|(folder, _)| folder).unwrap_or("");
        folders.entry(folder).or_default().push(index);
    }
    let count = folders.len().max(1) as f32;
    let mut layout = vec![egui::Vec2::ZERO; nodes.len()];
    for (group, indices) in folders.into_values().enumerate() {
        let angle = group as f32 * std::f32::consts::TAU / count;
        let center = vec2(angle.cos(), angle.sin()) * if count > 1.0 { 0.65 } else { 0.0 };
        let size = indices.len() as f32;
        let radius = (size.sqrt() / 140.0).clamp(0.045, 0.32);
        for (index, node) in indices.into_iter().enumerate() {
            let a = index as f32 * 2.399_963_1;
            let distance = radius * ((index as f32 + 0.5) / size).sqrt();
            layout[node] = center + vec2(a.cos(), a.sin()) * distance;
        }
    }
    layout
}

fn load(path: &Path, vault: &Path) -> Result<Snapshot> {
    let file = std::fs::File::open(path)?;
    let graph: Snapshot = serde_json::from_reader(std::io::BufReader::new(file))?;
    if graph.vault.canonicalize()? != vault.canonicalize()? {
        return Err("O grafo recebido pertence a outro vault.".into());
    }
    Ok(graph)
}
