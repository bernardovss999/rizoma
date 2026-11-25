//! Desenho dos chips, títulos, cercas, diagrama, quadro HTML, vídeo e zoom das imagens da conversa.
//! A lógica mora em `crate::t3::markdown_conversa`; aqui só o que aparece na tela.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT
//! (`ChatMarkdown.tsx`, `MarkdownFileLink.tsx`, `ExpandedImagePreview`, `DiffStatLabel.tsx`).

use super::super::icones::{Icon, icon};
use super::*;
use crate::t3::markdown::Inline;
use crate::t3::markdown_conversa::{self as conv, Cerca, ChipArquivo, Fatia, LinkNaConversa};
use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};

const ID_IDS: &str = "md-ids-titulo";
const ID_IMAGENS: &str = "md-imagens";
const ID_TROCAS: &str = "md-trocas";
const ID_CHIPS: &str = "md-chips-vistos";
const ID_RECTS: &str = "md-rects-vistos";
const ID_ABRIR_THREAD: &str = "markdown-abrir-thread";
const ID_HTML: &str = "md-quadro-html";
const ID_ZOOM: &str = "md-zoom-imagem";
const ID_MERMAID: &str = "md-mermaid-aberto";
const ID_PASSO: &str = "md-dialogo-passo";

#[derive(Clone)]
struct Troca {
    mostrado: String,
    markdown: String,
}

#[derive(Clone)]
struct QuadroAberto {
    titulo: String,
    texto: String,
}

#[derive(Clone)]
struct Zoom {
    urls: Vec<String>,
    alts: Vec<String>,
    indice: usize,
    zoom: f32,
    pan: Vec2,
}

fn id(nome: &str) -> Id {
    Id::new(nome)
}

/// Listas da passada guardadas por `Arc<Mutex<..>>`: `ui.data().get_temp` clona o valor inteiro, e cada título ou chip
/// clonava a lista toda (custo quadrático por resposta). Com o `Arc` só o ponteiro é copiado.
type Lista<T> = std::sync::Arc<std::sync::Mutex<T>>;

fn lista<T: Default + Send + 'static>(ui: &Ui, nome: &str) -> Lista<T> {
    ui.data_mut(|d| d.get_temp_mut_or_insert_with::<Lista<T>>(id(nome), Default::default).clone())
}

fn travar<T>(l: &Lista<T>) -> std::sync::MutexGuard<'_, T> {
    l.lock().unwrap_or_else(|e| e.into_inner())
}

/// O texto que esta passada desenhou (para os testes de regressão).
#[cfg(test)]
pub(super) fn lista_de_vistos(ui: &Ui) -> Vec<String> {
    travar(&lista::<Vec<String>>(ui, ID_CHIPS)).clone()
}

#[cfg(test)]
pub(super) fn lista_de_rects(ui: &Ui) -> Vec<(String, Rect)> {
    ui.data(|d| d.get_temp::<Vec<(String, Rect)>>(id(ID_RECTS))).unwrap_or_default()
}

pub(super) fn preparar(ui: &mut Ui, blocks: &[crate::t3::markdown::Block]) {
    let mut imagens = Vec::new();
    coletar_imagens(blocks, &mut imagens);
    travar(&lista::<std::collections::HashSet<String>>(ui, ID_IDS)).clear();
    travar(&lista::<Vec<String>>(ui, ID_CHIPS)).clear();
    ui.data_mut(|d| {
        d.insert_temp(id(ID_RECTS), Vec::<(String, Rect)>::new());
        d.insert_temp(id(ID_IMAGENS), imagens);
        d.insert_temp(id(ID_TROCAS), Vec::<Troca>::new());
    });
}

fn coletar_imagens(blocks: &[crate::t3::markdown::Block], out: &mut Vec<(String, String)>) {
    for block in blocks {
        match block {
            crate::t3::markdown::Block::Image { alt, url } if !conv::eh_video(url) => out.push((alt.clone(), url.clone())),
            crate::t3::markdown::Block::Quote(inner) | crate::t3::markdown::Block::Details { body: inner, .. } => coletar_imagens(inner, out),
            crate::t3::markdown::Block::List { items, .. } => {
                for item in items {
                    coletar_imagens(&item.blocks, out);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn reservar_id(ui: &mut Ui, texto: &str) -> String {
    let usados = lista::<std::collections::HashSet<String>>(ui, ID_IDS);
    let novo = conv::id_de_titulo(texto, &mut travar(&usados));
    novo
}

pub(super) fn guardar_ancora(ui: &mut Ui, ancora: &str, rect: Rect) {
    ui.data_mut(|d| d.insert_temp(Id::new(("md-ancora", ancora)), rect));
}

fn ir_para_ancora(ui: &mut Ui, ancora: &str) {
    if let Some(rect) = ui.data(|d| d.get_temp::<Rect>(Id::new(("md-ancora", ancora)))) {
        ui.scroll_to_rect(rect, Some(egui::Align::TOP));
    }
}

fn lembrar_troca(ui: &mut Ui, mostrado: &str, markdown: &str) {
    let mut trocas = ui.data(|d| d.get_temp::<Vec<Troca>>(id(ID_TROCAS))).unwrap_or_default();
    trocas.push(Troca { mostrado: mostrado.to_string(), markdown: markdown.to_string() });
    ui.data_mut(|d| d.insert_temp(id(ID_TROCAS), trocas));
    visto(ui, mostrado);
}

/// Texto que esta passada desenhou. O teste de regressão lê esta lista para saber o que ficou na tela.
pub(super) fn visto(ui: &mut Ui, texto: &str) {
    travar(&lista::<Vec<String>>(ui, ID_CHIPS)).push(texto.to_string());
}

pub(super) fn visto_rect(ui: &mut Ui, texto: &str, rect: Rect) {
    visto(ui, texto);
    // Só os chips guardam posição (poucos por resposta); a lista de vistos, que cresce com o texto, é compartilhada.
    ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<(String, Rect)>>(id(ID_RECTS)).push((texto.to_string(), rect)));
}

fn anotar(ui: &mut Ui, texto: &str, size: f32, strong: bool, italic: bool, strike: bool) {
    let mut rich = RichText::new(texto).color(c_ink());
    rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
    if italic {
        rich = rich.italics();
    }
    if strike {
        rich = rich.strikethrough();
    }
    ui.add(egui::Label::new(rich).selectable(true).wrap());
}

fn tecla(ui: &mut Ui, nome: &str) {
    let galley = ui.painter().layout_no_wrap(nome.to_owned(), FontId::monospace(tipo::META), c_ink());
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 10.0, galley.size().y + 4.0), Sense::hover());
    ui.painter().rect(rect, raio::SELO, c_paper(), Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
    ui.painter().galley(pos2(rect.left() + 5.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    visto(ui, nome);
}

fn desenhar_chip_de_arquivo(ui: &mut Ui, nome: &str, caminho: &str) -> egui::Response {
    dica_de_caminho(desenhar_chip_sem_dica(ui, nome, Icon::File), caminho)
}

fn desenhar_chip(ui: &mut Ui, nome: &str, dica: &str, qual: Icon) -> egui::Response {
    desenhar_chip_sem_dica(ui, nome, qual).on_hover_text(dica)
}

fn desenhar_chip_sem_dica(ui: &mut Ui, nome: &str, qual: Icon) -> egui::Response {
    let fonte = FontId::proportional(tipo::SECUNDARIO);
    let galley = ui.painter().layout_no_wrap(nome.to_owned(), fonte, c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, 22.0), Sense::click());
    ui.painter().rect(rect, raio::LINHA, c_card(), Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(12.0)), qual, c_muted());
    ui.painter().galley(pos2(rect.left() + 20.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    visto_rect(ui, nome, response.rect);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, nome));
    response
}

fn favicon(ui: &mut Ui, host: &str) {
    let letra = host.chars().next().unwrap_or('?').to_uppercase().to_string();
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 7.0, c_ink());
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, letra, FontId::proportional(9.0), c_paper());
}

fn grupo<R>(ui: &mut Ui, desenho: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        desenho(ui)
    })
    .inner
}

/// Desenha `inlines[i]` e devolve quantos trechos consumiu (2 quando a pontuação seguinte fica colada no chip).
pub(super) fn empurrar(ui: &mut Ui, inlines: &[Inline], i: usize, size: f32, strong: bool, italic: bool, strike: bool, on_link: &mut dyn FnMut(&str)) -> usize {
    let inline = &inlines[i];
    match inline {
        Inline::Text(text) => {
            for fatia in conv::fatias_html(text) {
                match fatia {
                    Fatia::Texto(t) => anotar(ui, &t, size, strong, italic, strike),
                    Fatia::Quebra => ui.end_row(),
                    Fatia::Tecla(t) => tecla(ui, &t),
                }
            }
            1
        }
        Inline::Bold(inner) => {
            let mut j = 0;
            while j < inner.len() {
                j += empurrar(ui, inner, j, size, true, italic, strike, on_link);
            }
            1
        }
        Inline::Italic(inner) => {
            let mut j = 0;
            while j < inner.len() {
                j += empurrar(ui, inner, j, size, strong, true, strike, on_link);
            }
            1
        }
        Inline::Strike(inner) => {
            let mut j = 0;
            while j < inner.len() {
                j += empurrar(ui, inner, j, size, strong, italic, true, on_link);
            }
            1
        }
        Inline::Code(code) => {
            if let Some(chip) = conv::chip_de_codigo(code) {
                let (extra, consumir, resto) = pontuacao_seguinte(inlines.get(i + 1), &chip);
                grupo(ui, |ui| {
                    let resposta = desenhar_chip_de_arquivo(ui, &chip.nome_curto, &chip.caminho);
                    if resposta.clicked() {
                        on_link(&chip.href);
                    }
                    if !extra.is_empty() {
                        visto(ui, &format!("pontuação:{extra}"));
                        anotar(ui, &extra, size, strong, italic, strike);
                    }
                });
                lembrar_troca(ui, &chip.nome_curto, &format!("`{code}`"));
                if !resto.is_empty() {
                    anotar(ui, &resto, size, strong, italic, strike);
                }
                consumir
            } else {
                let rich = RichText::new(code).monospace().size(size - 1.5).color(crate::tema::c_md().codigo_fg).background_color(crate::tema::c_md().codigo_bg);
                ui.add(egui::Label::new(rich).selectable(true).wrap());
                lembrar_troca(ui, code, &format!("`{code}`"));
                1
            }
        }
        Inline::Math { tex, .. } => {
            anotar(ui, &crate::t3::formulas::to_unicode(tex), size, strong, italic, strike);
            1
        }
        Inline::Link { text, url } => desenhar_link(ui, inlines, i, text, url, size, strong, italic, strike, on_link),
        Inline::LineBreak => {
            ui.end_row();
            1
        }
    }
}

fn pontuacao_seguinte(seguinte: Option<&Inline>, chip: &ChipArquivo) -> (String, usize, String) {
    let mut extra = chip.pontuacao.clone();
    let mut resto = String::new();
    let mut consumir = 1usize;
    if extra.is_empty() {
        if let Some(Inline::Text(texto)) = seguinte {
            if let Some((pontuacao, depois)) = conv::pontuacao_inicial(texto) {
                extra = pontuacao.to_string();
                resto = depois.to_string();
                consumir = 2;
            }
        }
    }
    (extra, consumir, resto)
}

fn desenhar_link(ui: &mut Ui, inlines: &[Inline], i: usize, text: &str, url: &str, size: f32, strong: bool, italic: bool, strike: bool, on_link: &mut dyn FnMut(&str)) -> usize {
    match conv::classificar_link(text, url) {
        LinkNaConversa::Web { host, rotulo, href } => {
            let (extra, consumir, resto) = pontuacao_seguinte(inlines.get(i + 1), &ChipArquivo { nome_curto: String::new(), href: href.clone(), caminho: String::new(), linha: None, coluna: None, pontuacao: String::new() });
            let resposta = grupo(ui, |ui| {
                favicon(ui, &host);
                ui.add_space(4.0);
                let mut rich = RichText::new(rotulo.clone()).color(crate::tema::c_link()).underline();
                rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
                let resposta = ui.add(egui::Label::new(rich).sense(Sense::click())).on_hover_text(format!("{host}\n{href}"));
                if !extra.is_empty() {
                    anotar(ui, &extra, size, strong, italic, strike);
                }
                resposta
            });
            if resposta.clicked() {
                on_link(&href);
            }
            lembrar_troca(ui, &rotulo, &format!("[{text}]({url})"));
            if !resto.is_empty() {
                anotar(ui, &resto, size, strong, italic, strike);
            }
            consumir
        }
        LinkNaConversa::Thread { rotulo, id: thread } => {
            let resposta = crate::desktop::cartao_thread::no_chip(desenhar_chip_sem_dica(ui, &rotulo, Icon::Chat), &thread, &format!("Abrir a conversa {thread}"));
            if resposta.clicked() {
                ui.data_mut(|d| d.insert_temp(id(ID_ABRIR_THREAD), thread));
            }
            lembrar_troca(ui, &rotulo, &format!("[{text}]({url})"));
            1
        }
        LinkNaConversa::Arquivo { chip, prefixo } => {
            if let Some(prefixo) = prefixo {
                anotar(ui, &prefixo, size, strong, italic, strike);
                ui.add_space(4.0);
            }
            let resposta = desenhar_chip_de_arquivo(ui, &chip.nome_curto, &chip.caminho);
            if resposta.clicked() {
                on_link(&chip.href);
            }
            lembrar_troca(ui, &chip.nome_curto, &format!("[{text}]({url})"));
            1
        }
        LinkNaConversa::Ancora(ancora) => {
            let mut rich = RichText::new(text).color(crate::tema::c_link()).underline();
            rich = rich.size(size);
            if ui.add(egui::Label::new(rich).sense(Sense::click())).clicked() {
                ir_para_ancora(ui, &ancora);
            }
            1
        }
        LinkNaConversa::Comum => {
            let mut rich = RichText::new(text).color(crate::tema::c_link()).underline();
            rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
            if italic {
                rich = rich.italics();
            }
            if strike {
                rich = rich.strikethrough();
            }
            let resposta = ui.add(egui::Label::new(rich).sense(Sense::click()).wrap()).on_hover_text(url);
            if resposta.clicked() {
                on_link(url);
            }
            1
        }
    }
}

pub(super) fn rotulo_da_cerca(ui: &mut Ui, cerca: &Cerca) {
    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 16.0), Sense::hover());
    ui.painter().rect(rect, raio::SELO, c_paper(), Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, &cerca.selo, FontId::monospace(9.0), c_ink());
    visto(ui, &cerca.selo);
    let rotulo = cerca.titulo.clone().unwrap_or_else(|| if cerca.linguagem.is_empty() { "código".into() } else { cerca.linguagem.clone() });
    visto(ui, &rotulo);
    ui.label(RichText::new(rotulo).monospace().size(tipo::META).color(c_muted()));
}

pub(super) fn botoes_da_cerca(ui: &mut Ui, cerca: &Cerca, code: &str) {
    if cerca.linguagem.eq_ignore_ascii_case("mermaid") {
        let aberto = diagrama_aberto(ui, code);
        let rotulo = if aberto { "Código" } else { "Diagrama" };
        let alternar = small_btn(ui, rotulo);
        visto_rect(ui, rotulo, alternar.rect);
        if alternar.clicked() {
            ui.data_mut(|d| d.insert_temp(Id::new((ID_MERMAID, code.len(), code.chars().take(24).collect::<String>())), !aberto));
        }
        let navegador = small_btn(ui, "Abrir no navegador");
        visto_rect(ui, "Abrir no navegador", navegador.rect);
        if navegador.clicked() {
            abrir_arquivo_html(ui, "mermaid", &pagina_do_diagrama(code));
        }
    }
    if crate::t3::html_render::is_page(&cerca.linguagem, code) {
        let ver = small_btn(ui, "Ver página");
        visto_rect(ui, "Ver página", ver.rect);
        if ver.clicked() {
            let quadro = conv::quadro_html(code);
            ui.data_mut(|d| d.insert_temp(id(ID_HTML), QuadroAberto { titulo: quadro.titulo, texto: quadro.texto }));
        }
    }
}

pub(super) fn diagrama_aberto(ui: &mut Ui, code: &str) -> bool {
    ui.data(|d| d.get_temp(Id::new((ID_MERMAID, code.len(), code.chars().take(24).collect::<String>())))).unwrap_or(false)
}

pub(super) fn desenhar_diagrama(ui: &mut Ui, code: &str) {
    let Some(diagrama) = conv::diagrama_mermaid(code) else {
        ui.label(RichText::new("Este diagrama não tem setas que o app desenhe. Use Abrir no navegador para ver o código mermaid.").size(tipo::SECUNDARIO).color(c_muted()));
        return;
    };
    ui.add_space(6.0);
    if diagrama.horizontal {
        ui.horizontal_wrapped(|ui| caixas(ui, &diagrama));
    } else {
        ui.vertical(|ui| caixas(ui, &diagrama));
    }
}

fn caixas(ui: &mut Ui, diagrama: &conv::Diagrama) {
    for (n, nome) in diagrama.nos.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(vec2((nome.chars().count() as f32 * 7.5 + 28.0).clamp(72.0, 280.0), 32.0), Sense::hover());
        ui.painter().rect(rect, raio::CONTROLE, c_card(), Stroke::new(1.0_f32, c_ink()), egui::StrokeKind::Inside);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, nome, FontId::proportional(tipo::SECUNDARIO), c_ink());
        visto(ui, nome);
        if diagrama.arestas.iter().any(|(de, _)| *de == n) {
            let (ponto, ancora, seta) = if diagrama.horizontal {
                (pos2(rect.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, "→")
            } else {
                (pos2(rect.center().x, rect.bottom() + 2.0), Align2::CENTER_TOP, "↓")
            };
            ui.painter().text(ponto, ancora, seta, FontId::proportional(12.0), c_muted());
        }
    }
}

fn pagina_do_diagrama(code: &str) -> String {
    let seguro = code.replace('<', "&lt;");
    let mut lista = String::new();
    if let Some(diagrama) = conv::diagrama_mermaid(code) {
        for (de, para) in diagrama.arestas {
            lista.push_str(&format!("<li>{} → {}</li>", diagrama.nos[de], diagrama.nos[para]));
        }
    }
    format!("<!DOCTYPE html><meta charset=\"utf-8\"><title>Diagrama</title><body><h1>Diagrama</h1><ul>{lista}</ul><pre>{seguro}</pre></body>")
}

fn abrir_arquivo_html(ui: &mut Ui, nome: &str, pagina: &str) {
    let dir = std::env::temp_dir().join("rizoma-paginas");
    let pagina = pagina.to_owned();
    let nome = nome.to_owned();
    let ctx = ui.ctx().clone();
    std::thread::spawn(move || {
        if let Ok(path) = crate::t3::html_render::write_page(&dir, &nome, 1, &pagina) {
            let _ = std::process::Command::new("explorer.exe").arg(&path).spawn();
        }
        ctx.request_repaint();
    });
}

pub(super) fn video(ui: &mut Ui, alt: &str, url: &str, on_link: &mut dyn FnMut(&str)) {
    let nome = if alt.is_empty() { url.rsplit(['/', '\\']).next().unwrap_or(url) } else { alt };
    let rotulo = format!("Vídeo · {nome}");
    egui::Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            icon(ui.painter(), rect, Icon::Play, c_ink());
            visto(ui, &rotulo);
            ui.label(RichText::new(&rotulo).size(tipo::CORPO).color(c_ink()));
            let abrir = small_btn(ui, "Abrir");
            visto_rect(ui, "Abrir vídeo", abrir.rect);
            if abrir.clicked() {
                on_link(url);
            }
        });
    });
}

pub(super) fn ampliar(ui: &mut Ui, url: &str, alt: &str) {
    let imagens = ui.data(|d| d.get_temp::<Vec<(String, String)>>(id(ID_IMAGENS))).unwrap_or_default();
    let (alts, urls): (Vec<_>, Vec<_>) = if imagens.is_empty() {
        (vec![alt.to_string()], vec![url.to_string()])
    } else {
        (imagens.iter().map(|(a, _)| a.clone()).collect(), imagens.iter().map(|(_, u)| u.clone()).collect())
    };
    let indice = urls.iter().position(|u| u == url).unwrap_or(0);
    ui.data_mut(|d| d.insert_temp(id(ID_ZOOM), Zoom { urls, alts, indice, zoom: 1.0, pan: Vec2::ZERO }));
}

pub(super) fn fechar_dialogos(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<QuadroAberto>(id(ID_HTML));
        d.remove::<Zoom>(id(ID_ZOOM));
    });
}

pub(super) fn dialogos(ui: &mut Ui, origem: &str) {
    let passo = ui.ctx().cumulative_pass_nr();
    // A cópia é tratada pela vista sob o ponteiro, uma vez por passada; o quadro aberto, pela primeira vista. Antes a
    // mesma guarda valia para os dois, e a vista de cima (outra resposta) calava a de baixo: o Ctrl+C saía sem Markdown.
    let rect = ui.min_rect();
    let copia_ja = ui.data(|d| d.get_temp::<u64>(id("md-copia-passo"))) == Some(passo);
    if !copia_ja && ui.rect_contains_pointer(rect) {
        ui.data_mut(|d| d.insert_temp(id("md-copia-passo"), passo));
        // A seleção de rótulos do egui copia no fim da passada (`LabelSelectionState`), depois desta vista: a troca
        // pelo Markdown fica para o gancho de fim de passada, que roda depois dele.
        ui.data_mut(|d| d.insert_temp(id("md-copia-origem"), (passo, origem.to_owned())));
        garantir_troca_no_fim(ui.ctx());
        trocar_copia_por_markdown(ui.ctx(), origem);
    }
    let ja = ui.data(|d| d.get_temp::<u64>(id(ID_PASSO))).unwrap_or(0);
    if ja == passo {
        return;
    }
    ui.data_mut(|d| d.insert_temp(id(ID_PASSO), passo));
    if let Some(quadro) = ui.data(|d| d.get_temp::<QuadroAberto>(id(ID_HTML))) {
        let mut aberto = true;
        egui::Window::new(quadro.titulo.clone()).collapsible(false).resizable(true).default_width(520.0).open(&mut aberto).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(c_paper()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                ui.set_min_width(360.0);
                visto(ui, &format!("quadro:{}", quadro.titulo));
                ui.label(RichText::new(quadro.titulo).font(font(tipo::TITULO_SECAO, "dm-bold")).color(c_ink()));
                ui.add_space(8.0);
                ui.label(RichText::new(quadro.texto).size(tipo::LEITURA).color(c_ink()));
            });
        });
        if !aberto {
            ui.data_mut(|d| d.remove::<QuadroAberto>(id(ID_HTML)));
        }
    }
    if let Some(mut zoom) = ui.data(|d| d.get_temp::<Zoom>(id(ID_ZOOM))) {
        let mut aberto = true;
        let titulo = zoom.alts.get(zoom.indice).filter(|a| !a.is_empty()).cloned().unwrap_or_else(|| "Imagem".into());
        egui::Window::new(format!("{titulo}  {}/{}", zoom.indice + 1, zoom.urls.len().max(1))).collapsible(false).resizable(true).default_size([640.0, 480.0]).open(&mut aberto).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ui.ctx(), |ui| {
            visto(ui, &format!("zoom:{}", zoom.indice + 1));
            ui.horizontal(|ui| {
                if ui.add_enabled(zoom.urls.len() > 1, egui::Button::new("←")).clicked() {
                    zoom.indice = conv::indice_vizinho(zoom.urls.len(), zoom.indice, -1);
                    zoom.pan = Vec2::ZERO;
                }
                if ui.add_enabled(zoom.urls.len() > 1, egui::Button::new("→")).clicked() {
                    zoom.indice = conv::indice_vizinho(zoom.urls.len(), zoom.indice, 1);
                    zoom.pan = Vec2::ZERO;
                }
                if small_btn(ui, "−").clicked() {
                    zoom.zoom = conv::zoom_depois(zoom.zoom, -400.0);
                }
                if small_btn(ui, "+").clicked() {
                    zoom.zoom = conv::zoom_depois(zoom.zoom, 400.0);
                }
                ui.label(RichText::new("Arraste para mover. A roda amplia.").size(tipo::META).color(c_muted()));
            });
            let url = zoom.urls.get(zoom.indice).cloned().unwrap_or_default();
            if let Some(textura) = textura_da_imagem(ui, &url) {
                let natural = textura.size_vec2();
                let caixa = vec2(ui.available_width().max(320.0), 360.0);
                let (rect, resposta) = ui.allocate_exact_size(caixa, Sense::drag());
                if resposta.hovered() {
                    let rolagem = ui.input(|i| i.raw_scroll_delta.y);
                    if rolagem.abs() > 0.0 {
                        zoom.zoom = conv::zoom_depois(zoom.zoom, rolagem);
                    }
                }
                if resposta.dragged() {
                    zoom.pan += resposta.drag_delta();
                }
                ui.painter().rect_filled(rect, 0.0, c_paper());
                let tam = natural * zoom.zoom * (caixa.x / natural.x.max(1.0)).min(caixa.y / natural.y.max(1.0)).min(1.0);
                let centro = rect.center() + zoom.pan;
                let imagem = Rect::from_center_size(centro, tam);
                ui.painter().image(textura.id(), imagem, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                ui.label(RichText::new(format!("Não deu para ampliar {url}. O clique no link continua abrindo o arquivo.")).color(c_muted()));
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                zoom.indice = conv::indice_vizinho(zoom.urls.len(), zoom.indice, -1);
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                zoom.indice = conv::indice_vizinho(zoom.urls.len(), zoom.indice, 1);
            }
        });
        if aberto {
            ui.data_mut(|d| d.insert_temp(id(ID_ZOOM), zoom));
        } else {
            ui.data_mut(|d| d.remove::<Zoom>(id(ID_ZOOM)));
        }
    }
}

fn textura_da_imagem(ui: &mut Ui, url: &str) -> Option<egui::TextureHandle> {
    let cwd = ui.data(|d| d.get_temp::<String>(super::pasta_do_markdown_id())).unwrap_or_default();
    let caminho = match crate::t3::markdown::resolve_link_target(url, &cwd) {
        Some(crate::t3::markdown::LinkTarget::Editor { path, .. }) => path,
        _ => return None,
    };
    let chave = Id::new(("md-imagem", url, &cwd));
    if let Some(pronta) = ui.data(|d| d.get_temp::<Option<egui::TextureHandle>>(chave)) {
        return pronta;
    }
    let carregada = crate::t3::markdown_blocos::decodificar_png(&caminho).map(|(tam, rgba)| {
        ui.ctx().load_texture(format!("zoom-{url}"), egui::ColorImage::from_rgba_unmultiplied(tam, &rgba), egui::TextureOptions::LINEAR)
    });
    ui.data_mut(|d| d.insert_temp(chave, carregada.clone()));
    carregada
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_de_arquivo_e_link_com_host_aparecem_na_resposta() {
        let ctx = egui::Context::default();
        super::super::install_fonts(&ctx);
        let mut vistos = Vec::new();
        let mut abriu = String::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(480.0);
                let mut abrir = |href: &str| abriu = href.to_string();
                super::markdown(ui, "Veja `src/main.rs:10:2`. e https://exemplo.com/docs", &mut abrir);
                vistos = lista_de_vistos(ui);
            });
        });
        assert!(vistos.iter().any(|v| v.contains("main.rs:10:2")), "chip visível: {vistos:?}");
        assert!(vistos.iter().any(|v| v.contains("exemplo.com")), "host visível: {vistos:?}");
        assert!(vistos.iter().any(|v| v == "pontuação:."), "pontuação colada no chip: {vistos:?}");
        let _ = abriu;
    }

    fn passa(ctx: &egui::Context, passo: u64, eventos: Vec<egui::Event>, md: &str) -> (Vec<String>, Vec<(String, Rect)>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 2400.0))),
            time: Some(passo as f64 * 0.05),
            events: eventos,
            ..Default::default()
        };
        let mut vistos = Vec::new();
        let mut rects = Vec::new();
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(720.0);
                let mut abrir = |_href: &str| {};
                super::markdown(ui, md, &mut abrir);
                vistos = lista_de_vistos(ui);
                rects = lista_de_rects(ui);
            });
        });
        (vistos, rects)
    }

    fn centro(rects: &[(String, Rect)], texto: &str) -> Pos2 {
        rects.iter().find(|(t, _)| t == texto).unwrap_or_else(|| panic!("sem {texto}")).1.center()
    }

    fn clica(ctx: &egui::Context, passo: u64, ponto: Pos2, md: &str) -> (Vec<String>, Vec<(String, Rect)>) {
        let mover = egui::Event::PointerMoved(ponto);
        let botao = |pressed| egui::Event::PointerButton { pos: ponto, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        passa(ctx, passo, vec![mover.clone(), botao(true)], md);
        passa(ctx, passo + 1, vec![mover, botao(false)], md)
    }

    #[test]
    fn titulos_tecla_cerca_thread_diagrama_pagina_video_e_zoom_aparecem() {
        let ctx = egui::Context::default();
        super::super::install_fonts(&ctx);
        let md = "\
#### Quarto\n\n\
##### Quinto\n\n\
###### Sexto\n\n\
Aperte <kbd>Esc</kbd> e veja `src/main.rs:10:2`.\n\n\
[outra](t3-thread://v1/abc)\n\n\
```ts title=\"notas.ts\"\nlet x = 1\n```\n\n\
```mermaid\nflowchart LR\n  A[Um] --> B[Dois]\n```\n\n\
```html\n<!DOCTYPE html><html><head><title>Gráfico</title></head><body><p>Olá</p></body></html>\n```\n\n\
![foto](nao-existe.png)\n\n\
![clipe](clip.mp4)\n";
        let (vistos, rects) = passa(&ctx, 1, Vec::new(), md);
        for esperado in ["h4:15", "h5:13.5", "h6:12", "Esc", "main.rs:10:2", "pontuação:.", "outra", "TS", "notas.ts", "Diagrama", "Ver página", "Imagem: foto", "Vídeo · clipe"] {
            assert!(vistos.iter().any(|v| v == esperado), "faltou {esperado} em {vistos:?}");
        }
        let (depois, _) = clica(&ctx, 3, centro(&rects, "outra"), md);
        let thread = ctx.data(|d| d.get_temp::<String>(id(ID_ABRIR_THREAD)).unwrap_or_default());
        assert_eq!(thread, "abc", "o chip de thread não pediu a conversa: {depois:?}");
        let (vistos, rects) = clica(&ctx, 5, centro(&rects, "Diagrama"), md);
        assert!(vistos.iter().any(|v| v == "Um") && vistos.iter().any(|v| v == "Dois"), "diagrama: {vistos:?}");
        let pagina = centro(&rects, "Ver página");
        let foto = centro(&rects, "Imagem: foto");
        fechar_dialogos(&ctx);
        let (vistos, _) = clica(&ctx, 7, pagina, md);
        assert!(vistos.iter().any(|v| v == "quadro:Gráfico"), "quadro html: {vistos:?}");
        fechar_dialogos(&ctx);
        let (vistos, _) = clica(&ctx, 9, foto, md);
        assert!(vistos.iter().any(|v| v.starts_with("zoom:")), "zoom: {vistos:?}");
    }
}

/// Troca a última cópia deste quadro pelo Markdown de origem da seleção (o "copiar como Markdown" do T3).
fn trocar_copia_por_markdown(ctx: &egui::Context, origem: &str) {
    let copiado = ctx.output(|o| {
        o.commands.iter().rev().find_map(|c| match c {
            egui::output::OutputCommand::CopyText(texto) => Some(texto.clone()),
            _ => None,
        })
    });
    let Some(copiado) = copiado.filter(|c| c.trim().len() >= 2) else { return };
    let troca = ctx.data(|d| d.get_temp::<Vec<Troca>>(id(ID_TROCAS))).unwrap_or_default().into_iter().find(|t| t.mostrado == copiado.trim());
    if let Some(markdown) = troca.map(|t| t.markdown).or_else(|| conv::selecao_como_markdown(origem, &copiado))
        && markdown != copiado
    {
        ctx.copy_text(markdown);
    }
}

/// Registra uma vez o gancho de fim de passada que troca a cópia da seleção (registrado depois do
/// `LabelSelectionState` do egui, roda depois dele).
fn garantir_troca_no_fim(ctx: &egui::Context) {
    if ctx.data(|d| d.get_temp::<bool>(id("md-copia-gancho"))).unwrap_or(false) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id("md-copia-gancho"), true));
    ctx.on_end_pass(
        "rizoma-copia-markdown",
        std::sync::Arc::new(|ctx: &egui::Context| {
            let passo = ctx.cumulative_pass_nr();
            if let Some((p, origem)) = ctx.data(|d| d.get_temp::<(u64, String)>(id("md-copia-origem")))
                && p == passo
            {
                trocar_copia_por_markdown(ctx, &origem);
            }
        }),
    );
}

#[cfg(test)]
#[path = "../../../tests/regression/markdown_ids_de_titulo_copiavam_a_lista.rs"]
mod markdown_ids_de_titulo_copiavam_a_lista;
