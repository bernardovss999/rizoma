//! Grafo dos harnesses deste computador e dos modelos que cada um usa, com os logos de cada marca.
//!
//! Fontes, todas lidas na hora e sem gravar nada:
//! - bots do OpenBot: `openbot.db` em modo somente leitura (provider, modelo e esforço de cada bot);
//! - CLIs: o campo de modelo do arquivo de configuração de cada um (Codex, Hermes, Claude Code, OpenCode);
//! - apps de desktop: escolhem o modelo dentro do próprio app, então aparecem sem ligação.

use crate::harness::{Delivery, Harness};
use crate::motion::{self, ease_out_cubic, mix, progress};
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontFamily, FontId, Id, Pos2, Rect, Sense, Shape, Stroke,
    TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path};

const NAVY: Color32 = Color32::from_rgb(12, 12, 12); // ENCAIXE o-voz-ui: só preto, branco e cinza.
const NODE: Color32 = Color32::from_rgb(30, 30, 30); // ENCAIXE o-voz-ui
const INK: Color32 = Color32::from_rgb(12, 12, 12); // ENCAIXE o-voz-ui
/// O grafo é desenhado sobre o azul-marinho fixo: as ligações acesas usam a menta da Sett (`--cyan`, o destaque do tema).
const MINT: Color32 = crate::tema::SETT_CYAN;
const PAPER: Color32 = Color32::from_rgb(245, 245, 245); // ENCAIXE o-voz-ui
const PALE: Color32 = Color32::from_rgb(178, 178, 178); // ENCAIXE o-voz-ui

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Logo {
    Claude,
    OpenAi,
    Xai,
    GrokBot,
    DeepSeek,
    OpenCode,
    OpenBot,
    Hermes,
    Antigravity,
    /// Sem logo local: o nó mostra a inicial da marca.
    Initial(char),
}

const LOGO_FILES: [(Logo, &[u8]); 9] = [
    (Logo::Claude, include_bytes!("../assets/logos/claude.png")),
    (Logo::OpenAi, include_bytes!("../assets/logos/openai.png")),
    (Logo::Xai, include_bytes!("../assets/logos/xai.png")),
    (Logo::GrokBot, include_bytes!("../assets/logos/grok-bot.png")),
    (Logo::DeepSeek, include_bytes!("../assets/logos/deepseek.png")),
    (Logo::OpenCode, include_bytes!("../assets/logos/opencode.png")),
    (Logo::OpenBot, include_bytes!("../assets/logos/openbot.png")),
    (Logo::Hermes, include_bytes!("../assets/logos/hermes.png")),
    (Logo::Antigravity, include_bytes!("../assets/logos/antigravity.png")),
];

pub type Logos = HashMap<Logo, TextureHandle>;

pub fn load_logos(ctx: &egui::Context) -> Logos {
    LOGO_FILES
        .iter()
        .filter_map(|(logo, bytes)| {
            let rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let texture = ctx.load_texture(
                format!("logo-{logo:?}"),
                ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                TextureOptions::LINEAR,
            );
            Some((*logo, texture))
        })
        .collect()
}

/// Um bot do OpenBot com o harness (provider) e o modelo configurados.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Bot {
    pub name: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HarnessNode {
    pub label: String,
    pub logo: Logo,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelNode {
    pub id: String,
    pub name: String,
    pub vendor: &'static str,
    pub logo: Logo,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub harness: usize,
    pub model: usize,
    pub label: String,
    pub detail: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ecosystem {
    pub harnesses: Vec<HarnessNode>,
    pub models: Vec<ModelNode>,
    pub edges: Vec<Edge>,
    /// Aviso sobre uma fonte que não pôde ser lida.
    pub warning: Option<String>,
}

pub fn harness_logo(label: &str) -> Logo {
    let label = label.to_lowercase();
    match () {
        _ if label.contains("openbot") => Logo::OpenBot,
        _ if label.contains("claude") => Logo::Claude,
        _ if label.contains("codex") || label.contains("chatgpt") => Logo::OpenAi,
        _ if label.contains("hermes") => Logo::Hermes,
        _ if label.contains("antigravity") => Logo::Antigravity,
        _ if label.contains("opencode") => Logo::OpenCode,
        _ if label.contains("grok") => Logo::GrokBot,
        _ if label.contains("deepseek") => Logo::DeepSeek,
        _ => Logo::Initial(label.chars().next().unwrap_or('?').to_ascii_uppercase()),
    }
}

/// A marca do modelo pelo identificador.
pub fn vendor(model: &str) -> (&'static str, Logo) {
    let id = model.to_lowercase();
    match () {
        _ if id.contains("claude") => ("Anthropic", Logo::Claude),
        _ if id.starts_with("opencode/") => ("OpenCode", Logo::OpenCode),
        _ if id.contains("gpt") || id.contains("codex") || id.starts_with("o3") || id.starts_with("o4") => {
            ("OpenAI", Logo::OpenAi)
        }
        _ if id.contains("grok") => ("xAI", Logo::Xai),
        _ if id.contains("deepseek") => ("DeepSeek", Logo::DeepSeek),
        _ if id.contains("gemini") => ("Google", Logo::Initial('G')),
        _ => ("Outro", Logo::Initial(id.chars().next().unwrap_or('?').to_ascii_uppercase())),
    }
}

/// Nome legível: `claude-opus-5-5` vira `Claude Opus 5.5`, `gpt-6.1-terra` vira `GPT-6.1 Terra`.
pub fn pretty(model: &str) -> String {
    let (base, host) = match model.split_once('/') {
        Some((host, rest)) => (rest, Some(host)),
        None => (model, None),
    };
    let words: Vec<&str> = base.split('-').filter(|w| !w.is_empty()).collect();
    let mut out: Vec<String> = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let word = words[index];
        if word.eq_ignore_ascii_case("gpt") && index + 1 < words.len() {
            out.push(format!("GPT-{}", words[index + 1]));
            index += 2;
            continue;
        }
        let numeric = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit());
        if numeric(word) && index + 1 < words.len() && numeric(words[index + 1]) {
            out.push(format!("{word}.{}", words[index + 1]));
            index += 2;
            continue;
        }
        let mut chars = word.chars();
        out.push(match chars.next() {
            Some(first) if first.is_ascii_alphabetic() => first.to_uppercase().chain(chars).collect(),
            _ => word.to_owned(),
        });
        index += 1;
    }
    let name = out.join(" ");
    match host {
        Some("opencode") => format!("{name} (OpenCode)"),
        Some("openrouter") => format!("{name} (OpenRouter)"),
        Some(host) => format!("{name} ({})", pretty(host)),
        None => name,
    }
}

/// Monta os nós e as ligações. `cli_models` traz o modelo fixado no arquivo de cada CLI, se houver.
pub fn build(harnesses: &[Harness], bots: &[Bot], cli_models: &HashMap<String, String>) -> Ecosystem {
    let mut eco = Ecosystem::default();
    let model_index = |eco: &mut Ecosystem, id: &str| -> usize {
        if let Some(found) = eco.models.iter().position(|m| m.id == id) {
            return found;
        }
        let (vendor, logo) = vendor(id);
        eco.models.push(ModelNode {
            id: id.to_owned(),
            name: pretty(id),
            vendor,
            logo,
        });
        eco.models.len() - 1
    };
    for harness in harnesses {
        let index = eco.harnesses.len();
        let note = match &harness.delivery {
            Delivery::OpenBot => {
                let mut by_model: Vec<(String, Vec<&Bot>)> = Vec::new();
                for bot in bots.iter().filter(|bot| !bot.model.is_empty()) {
                    match by_model.iter_mut().find(|(model, _)| *model == bot.model) {
                        Some((_, list)) => list.push(bot),
                        None => by_model.push((bot.model.clone(), vec![bot])),
                    }
                }
                for (model, list) in by_model {
                    let target = model_index(&mut eco, &model);
                    eco.edges.push(Edge {
                        harness: index,
                        model: target,
                        label: if list.len() == 1 {
                            "1 bot".into()
                        } else {
                            format!("{} bots", list.len())
                        },
                        detail: list
                            .iter()
                            .map(|bot| {
                                let mut line = bot.name.clone();
                                if !bot.provider.is_empty() {
                                    line.push_str(&format!(" · runtime {}", bot.provider));
                                }
                                if !bot.effort.is_empty() {
                                    line.push_str(&format!(" · esforço {}", bot.effort));
                                }
                                line
                            })
                            .collect(),
                    });
                }
                format!("{} bots", bots.len())
            }
            Delivery::Cli { .. } => match cli_models.get(&harness.label) {
                Some(model) => {
                    let target = model_index(&mut eco, model);
                    eco.edges.push(Edge {
                        harness: index,
                        model: target,
                        label: "config".into(),
                        detail: vec![format!("Modelo fixado no arquivo de configuração do {}", harness.label)],
                    });
                    "CLI · modelo fixado".into()
                }
                None => "CLI · modelo padrão da conta".into(),
            },
            Delivery::App(_) => "App · modelo escolhido no app".into(),
        };
        eco.harnesses.push(HarnessNode {
            label: harness.label.clone(),
            logo: harness_logo(&harness.label),
            note,
        });
    }
    eco
}

/// `model = "…"` fora de qualquer seção de um TOML.
pub fn toml_model(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            return None;
        }
        if let Some((key, value)) = line.split_once('=')
            && key.trim() == "model"
        {
            return unquote(value);
        }
    }
    None
}

/// `model: x` ou o bloco `model:` com `default: x`, no topo de um YAML.
pub fn yaml_model(text: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let top = !line.starts_with([' ', '\t']);
        if top {
            if inside {
                return None;
            }
            if let Some(value) = line.strip_prefix("model:") {
                if value.trim().is_empty() {
                    inside = true;
                } else {
                    return unquote(value);
                }
            }
        } else if inside && let Some(value) = line.trim().strip_prefix("default:") {
            return unquote(value);
        }
    }
    None
}

pub fn json_model(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    value["model"].as_str().filter(|m| !m.trim().is_empty()).map(str::to_owned)
}

fn unquote(value: &str) -> Option<String> {
    let value = value.split(" #").next()?.trim().trim_matches(['"', '\'']).trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// O modelo fixado em cada CLI, lendo só o campo de modelo do arquivo de configuração.
#[cfg(test)]
thread_local! {
    /// Quantas vezes esta thread leu as configurações das CLIs (os testes provam que a janela não lê por quadro).
    pub static CLI_MODELS_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn cli_models(home: &Path, local: &Path) -> HashMap<String, String> {
    #[cfg(test)]
    CLI_MODELS_CALLS.with(|c| c.set(c.get() + 1));
    let read = |path: &Path| fs::read_to_string(path).ok();
    let mut found = HashMap::new();
    let mut put = |label: &str, model: Option<String>| {
        if let Some(model) = model {
            found.insert(label.to_owned(), model);
        }
    };
    put("Codex CLI", read(&home.join(".codex/config.toml")).as_deref().and_then(toml_model));
    put(
        "Hermes Agent",
        read(&local.join("hermes/config.yaml"))
            .or_else(|| read(&home.join(".hermes/config.yaml")))
            .as_deref()
            .and_then(yaml_model),
    );
    put("Claude Code", read(&home.join(".claude/settings.json")).as_deref().and_then(json_model));
    put(
        "OpenCode CLI",
        read(&home.join(".config/opencode/opencode.json")).as_deref().and_then(json_model),
    );
    found
}

fn cubic(p: [Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    pos2(
        p.iter().zip(w).map(|(p, w)| p.x * w).sum(),
        p.iter().zip(w).map(|(p, w)| p.y * w).sum(),
    )
}

/// O nó escolhido no grafo de ferramentas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Harness(String),
    Model(String),
}

pub fn draw_logo(painter: &egui::Painter, logos: &Logos, logo: Logo, tile: Rect, alpha: f32) {
    painter.rect_filled(tile, 10, Color32::WHITE.gamma_multiply(alpha));
    match (logo, logos.get(&logo)) {
        (_, Some(texture)) => {
            painter.image(
                texture.id(),
                tile.shrink(3.0),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE.gamma_multiply(alpha),
            );
        }
        (Logo::Initial(letter), None) => {
            let _ = painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                letter,
                FontId::new(20.0, FontFamily::Name("space".into())),
                INK.gamma_multiply(alpha),
            );
        }
        _ => {}
    }
}

/// Desenha o grafo. Devolve a ferramenta ou o modelo clicado, para abrir o painel de detalhes.
pub fn show(ui: &mut Ui, eco: &Ecosystem, logos: &Logos, since: f64, selected: Option<&Pick>) -> Option<Pick> {
    let m = motion::get(ui.ctx());
    let rows = eco.harnesses.len().max(eco.models.len()).max(1) as f32;
    let row = 62.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 86.0 + rows * row), Sense::hover());
    let node_w = (width * 0.31).clamp(200.0, 300.0);
    let top = rect.top() + 64.0;
    let span = rows * row;
    let harness_rect = |i: usize| {
        let step = span / eco.harnesses.len().max(1) as f32;
        Rect::from_min_size(
            pos2(rect.left() + 24.0, top + step * (i as f32 + 0.5) - 25.0),
            vec2(node_w, 50.0),
        )
    };
    let model_rect = |i: usize| {
        let step = span / eco.models.len().max(1) as f32;
        Rect::from_min_size(
            pos2(rect.right() - 24.0 - node_w, top + step * (i as f32 + 0.5) - 25.0),
            vec2(node_w, 50.0),
        )
    };
    // Primeiro as interações, para saber o nó sob o ponteiro antes de desenhar as ligações.
    let base = Id::new("ecosystem");
    let harness_hits: Vec<_> = (0..eco.harnesses.len())
        .map(|i| ui.interact(harness_rect(i), base.with(("h", i)), Sense::click()))
        .collect();
    let model_hits: Vec<_> = (0..eco.models.len())
        .map(|i| ui.interact(model_rect(i), base.with(("m", i)), Sense::click()))
        .collect();
    let picked_harness = match selected {
        Some(Pick::Harness(label)) => eco.harnesses.iter().position(|h| &h.label == label),
        _ => None,
    };
    let picked_model = match selected {
        Some(Pick::Model(id)) => eco.models.iter().position(|m| &m.id == id),
        _ => None,
    };
    let hot_harness = harness_hits.iter().position(|r| r.hovered()).or(picked_harness);
    let hot_model = model_hits.iter().position(|r| r.hovered()).or(picked_model);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 16, NAVY);
    let shown = |delay: f64, seconds: f32| {
        if m.on {
            ease_out_cubic(progress(m.now, since + delay, seconds))
        } else {
            1.0
        }
    };
    let heading = FontId::new(19.0, FontFamily::Name("space".into()));
    let head_alpha = shown(0.0, 0.4);
    painter.text(
        pos2(rect.left() + 26.0, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        "Ferramentas",
        heading.clone(),
        PAPER.gamma_multiply(head_alpha),
    );
    painter.text(
        pos2(rect.right() - 24.0 - node_w, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        "Modelos em uso",
        heading,
        MINT.gamma_multiply(head_alpha),
    );
    let small = FontId::proportional(12.0);
    for (i, edge) in eco.edges.iter().enumerate() {
        let a = harness_rect(edge.harness).right_center();
        let b = model_rect(edge.model).left_center();
        let bend = (b.x - a.x) * 0.45;
        let points = [a, a + vec2(bend, 0.0), b - vec2(bend, 0.0), b];
        let hot = hot_harness == Some(edge.harness) || hot_model == Some(edge.model);
        let calm = hot_harness.is_none() && hot_model.is_none();
        let strength = if hot { 1.0 } else if calm { 0.55 } else { 0.12 };
        let weight = 1.4 + 0.5 * (edge.detail.len().min(6) as f32);
        // A ligação se desenha da esquerda para a direita, uma depois da outra.
        let drawn = shown(0.25 + i as f64 * 0.07, 0.8);
        let steps = 40;
        let line: Vec<Pos2> = (0..=steps)
            .map(|s| cubic(points, drawn * s as f32 / steps as f32))
            .collect();
        painter.add(Shape::line(line, Stroke::new(weight, MINT.gamma_multiply(strength))));
        if m.ambient && drawn >= 1.0 {
            let t = (m.phase * 0.3 + i as f32 * 0.21).fract();
            painter.circle_filled(cubic(points, t), 2.6, MINT.gamma_multiply(0.4 + 0.6 * strength));
        }
        if drawn >= 1.0 {
            // Perto do modelo cada rótulo fica na altura da sua ligação, sem empilhar no meio.
            let mid = cubic(points, 0.74);
            let galley = painter.layout_no_wrap(edge.label.clone(), small.clone(), INK);
            let pill = Rect::from_center_size(mid, galley.size() + vec2(14.0, 6.0));
            painter.rect_filled(pill, 9, mix(PALE, MINT, if hot { 1.0 } else { 0.0 }).gamma_multiply(0.35 + 0.65 * strength));
            painter.galley(pill.center() - galley.size() / 2.0, galley, INK);
        }
    }
    let node = |rect: Rect, logo: Logo, title: &str, note: &str, hot: bool, alpha: f32| {
        let lift = rect.translate(vec2(0.0, 8.0 * (1.0 - alpha)));
        painter.rect_filled(lift, 14, mix(NODE, Color32::from_rgb(52, 52, 52), if hot { 1.0 } else { 0.0 }).gamma_multiply(alpha));
        painter.rect_stroke(
            lift,
            14,
            Stroke::new(1.0_f32, (if hot { MINT } else { PALE.gamma_multiply(0.35) }).gamma_multiply(alpha)),
            egui::StrokeKind::Inside,
        );
        let tile = Rect::from_min_size(lift.min + vec2(6.0, 6.0), vec2(38.0, 38.0));
        draw_logo(&painter, logos, logo, tile, alpha);
        let x = tile.right() + 11.0;
        painter.text(
            pos2(x, lift.center().y - 8.0),
            Align2::LEFT_CENTER,
            title,
            FontId::new(15.0, FontFamily::Name("dm-bold".into())),
            PAPER.gamma_multiply(alpha),
        );
        painter.text(
            pos2(x, lift.center().y + 10.0),
            Align2::LEFT_CENTER,
            note,
            small.clone(),
            PALE.gamma_multiply(alpha),
        );
    };
    for (i, h) in eco.harnesses.iter().enumerate() {
        node(harness_rect(i), h.logo, &h.label, &h.note, hot_harness == Some(i), shown(i as f64 * 0.04, 0.45));
    }
    for (i, model) in eco.models.iter().enumerate() {
        let note = format!("{} · {}", model.vendor, model.id);
        node(model_rect(i), model.logo, &model.name, &note, hot_model == Some(i), shown(0.15 + i as f64 * 0.05, 0.45));
    }
    let mut clicked = None;
    for (i, response) in harness_hits.into_iter().enumerate() {
        let h = &eco.harnesses[i];
        let links: Vec<_> = eco.edges.iter().filter(|e| e.harness == i).collect();
        let response = response.on_hover_ui(|ui| {
            ui.strong(&h.label);
            for edge in &links {
                ui.label(format!("{} ({})", eco.models[edge.model].name, edge.label));
                for line in &edge.detail {
                    ui.label(egui::RichText::new(format!("  {line}")).small());
                }
            }
            if links.is_empty() {
                ui.label(&h.note);
            }
            ui.label(egui::RichText::new("Clique para ver conta, uso e bots.").small());
        });
        if response.clicked() {
            clicked = Some(Pick::Harness(h.label.clone()));
        }
    }
    for (i, response) in model_hits.into_iter().enumerate() {
        let model = &eco.models[i];
        if response.clicked() {
            clicked = Some(Pick::Model(model.id.clone()));
        }
        response.on_hover_ui(|ui| {
            ui.strong(format!("{} · {}", model.name, model.vendor));
            for edge in eco.edges.iter().filter(|e| e.model == i) {
                ui.label(format!("{} ({})", eco.harnesses[edge.harness].label, edge.label));
                for line in &edge.detail {
                    ui.label(egui::RichText::new(format!("  {line}")).small());
                }
            }
        });
    }
    if m.on && m.now - since < 2.5 {
        ui.ctx().request_repaint();
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Open, Style};
    use std::path::PathBuf;

    fn harness(label: &str, delivery: Delivery) -> Harness {
        Harness {
            label: label.into(),
            delivery,
        }
    }

    fn bot(name: &str, provider: &str, model: &str) -> Bot {
        Bot {
            name: name.into(),
            provider: provider.into(),
            model: model.into(),
            effort: "high".into(),
        }
    }

    #[test]
    fn nomes_legiveis_dos_modelos() {
        assert_eq!(pretty("claude-opus-5-5"), "Claude Opus 5.5");
        assert_eq!(pretty("claude-sonnet-5-5"), "Claude Sonnet 5.5");
        assert_eq!(pretty("gpt-6.1-terra"), "GPT-6.1 Terra");
        assert_eq!(pretty("gpt-6-luna"), "GPT-6 Luna");
        assert_eq!(pretty("grok-4.7"), "Grok 4.7");
        assert_eq!(pretty("opencode/beam-free"), "Beam Free (OpenCode)");
    }

    #[test]
    fn marca_e_logo_pelo_identificador() {
        assert_eq!(vendor("claude-opus-5-5"), ("Anthropic", Logo::Claude));
        assert_eq!(vendor("gpt-6.2-sol"), ("OpenAI", Logo::OpenAi));
        assert_eq!(vendor("grok-4.7"), ("xAI", Logo::Xai));
        assert_eq!(vendor("opencode/beam-free"), ("OpenCode", Logo::OpenCode));
        assert_eq!(vendor("deepseek-v4").1, Logo::DeepSeek);
        assert_eq!(vendor("gemini-3-pro").1, Logo::Initial('G'));
        assert_eq!(harness_logo("ChatGPT / Codex"), Logo::OpenAi);
        assert_eq!(harness_logo("Hermes Desktop"), Logo::Hermes);
        assert_eq!(harness_logo("Grok Bot"), Logo::GrokBot);
    }

    #[test]
    fn todos_os_logos_embutidos_carregam() {
        for (logo, bytes) in LOGO_FILES {
            let image = image::load_from_memory(bytes).unwrap_or_else(|_| panic!("{logo:?} inválido"));
            assert_eq!((image.width(), image.height()), (128, 128), "{logo:?}");
        }
    }

    #[test]
    fn agrupa_bots_por_modelo_e_liga_os_clis_com_modelo_fixado() {
        let harnesses = vec![
            harness("OpenBot", Delivery::OpenBot),
            harness(
                "Codex CLI",
                Delivery::Cli {
                    exe: PathBuf::from("codex.exe"),
                    style: Style::Codex,
                },
            ),
            harness(
                "Claude Code",
                Delivery::Cli {
                    exe: PathBuf::from("claude.exe"),
                    style: Style::Claude,
                },
            ),
            harness("Grok Bot", Delivery::App(Open::Shell("x".into()))),
        ];
        let bots = vec![
            bot("Sett", "claude", "claude-opus-5-5"),
            bot("Sett Leads", "codex", "gpt-6-luna"),
            bot("Sett Motion", "claude", "claude-opus-5-5"),
        ];
        let cli = HashMap::from([("Codex CLI".to_owned(), "gpt-6-luna".to_owned())]);
        let eco = build(&harnesses, &bots, &cli);
        assert_eq!(eco.harnesses.len(), 4);
        let ids: Vec<_> = eco.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["claude-opus-5-5", "gpt-6-luna"], "modelo repetido vira um nó só");
        let opus = &eco.edges[0];
        assert_eq!((opus.harness, opus.model, opus.label.as_str()), (0, 0, "2 bots"));
        assert!(opus.detail[0].contains("runtime claude"));
        assert_eq!((eco.edges[2].harness, eco.edges[2].model), (1, 1), "CLI liga ao modelo do arquivo");
        assert_eq!(eco.edges.len(), 3, "Claude Code sem modelo e o app não ganham ligação");
        assert_eq!(eco.harnesses[2].note, "CLI · modelo padrão da conta");
        assert_eq!(eco.harnesses[3].note, "App · modelo escolhido no app");
    }

    #[test]
    fn le_o_modelo_dos_arquivos_de_configuracao() {
        assert_eq!(toml_model("model = \"gpt-6.2-sol\"\n[profiles.x]\nmodel = \"o\""), Some("gpt-6.2-sol".into()));
        assert_eq!(toml_model("[x]\nmodel = \"o\""), None, "só fora de seções");
        assert_eq!(
            yaml_model("# c\nmodel:\n  default: gpt-6-luna\n  provider: openai-codex\nother:\n  default: x\n"),
            Some("gpt-6-luna".into())
        );
        assert_eq!(yaml_model("model: claude-sonnet-5-5 # comentário\n"), Some("claude-sonnet-5-5".into()));
        assert_eq!(yaml_model("other:\n  default: x\n"), None);
        assert_eq!(json_model("{\"model\":\"claude-opus-5-5\",\"hooks\":{}}"), Some("claude-opus-5-5".into()));
        assert_eq!(json_model("{\"hooks\":{}}"), None);
    }

    #[test]
    fn le_os_clis_numa_pasta_falsa() {
        let root = std::env::temp_dir().join(format!("rizoma-eco-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home/.codex")).unwrap();
        fs::create_dir_all(root.join("local/hermes")).unwrap();
        fs::write(root.join("home/.codex/config.toml"), "model = \"gpt-6.2-sol\"\n").unwrap();
        fs::write(root.join("local/hermes/config.yaml"), "model:\n  default: gpt-6-luna\n").unwrap();
        let found = cli_models(&root.join("home"), &root.join("local"));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(found.get("Codex CLI").map(String::as_str), Some("gpt-6.2-sol"));
        assert_eq!(found.get("Hermes Agent").map(String::as_str), Some("gpt-6-luna"));
        assert!(!found.contains_key("Claude Code"));
    }
}
