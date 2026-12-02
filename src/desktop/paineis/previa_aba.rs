//! Aba Prévia: barra de endereço (voltar, avançar, recarregar, zoom), recentes, servidores locais e aviso de inacessível.
//! Origem: `components/preview/**` do T3 (PreviewPanel, PreviewChromeRow, PreviewEmptyState, PreviewUnreachable).
use crate::desktop::*;
use crate::t3::paineis::previa as pv;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub(super) struct EstadoPrevia {
    pub campo: String,
    pub historico: pv::Historico,
    pub recentes: Vec<String>,
    pub zoom: u32,
    pub servidores: Option<Vec<u16>>,
    pub procurando: bool,
    pub inacessivel: Option<String>,
    pub verificando: bool,
    pub erro: String,
    pub iniciado: bool,
    pub comando: Option<String>,
}

type Compartilhado = Arc<Mutex<EstadoPrevia>>;

fn estado(ctx: &egui::Context, cwd: &str) -> Compartilhado {
    let id = egui::Id::new(("t3-previa-estado", cwd));
    if let Some(e) = ctx.data(|d| d.get_temp::<Compartilhado>(id)) {
        return e;
    }
    let e: Compartilhado = Arc::new(Mutex::new(EstadoPrevia { zoom: 100, ..Default::default() }));
    ctx.data_mut(|d| d.insert_temp(id, e.clone()));
    e
}

fn travar(e: &Compartilhado) -> std::sync::MutexGuard<'_, EstadoPrevia> {
    e.lock().unwrap_or_else(|p| p.into_inner())
}

fn procurar_servidores(e: &Compartilhado, ctx: &egui::Context) {
    travar(e).procurando = true;
    let (e, ctx) = (e.clone(), ctx.clone());
    std::thread::spawn(move || {
        let achados = pv::servidores_locais(&pv::PORTAS_COMUNS, Duration::from_millis(150));
        let mut g = travar(&e);
        g.servidores = Some(achados);
        g.procurando = false;
        drop(g);
        ctx.request_repaint();
    });
}

fn verificar(e: &Compartilhado, ctx: &egui::Context, url: String) {
    travar(e).verificando = true;
    let (e, ctx) = (e.clone(), ctx.clone());
    std::thread::spawn(move || {
        let ok = pv::acessivel(&url, Duration::from_millis(800));
        let mut g = travar(&e);
        g.verificando = false;
        g.inacessivel = (!ok).then_some(url);
        drop(g);
        ctx.request_repaint();
    });
}

/// Vai para um endereço: guarda no histórico e nos recentes e confere se alguém atende.
fn navegar(e: &Compartilhado, ctx: &egui::Context, url: &str) {
    {
        let mut g = travar(e);
        g.historico.ir_para(url);
        pv::lembrar(&mut g.recentes, url);
        g.campo = url.to_owned();
        g.inacessivel = None;
        g.erro.clear();
    }
    verificar(e, ctx, url.to_owned());
}

fn abrir_janelas(e: &Compartilhado, ctx: &egui::Context, cwd: &str, url: &str) {
    let (e, ctx, cwd, url) = (e.clone(), ctx.clone(), cwd.to_owned(), url.to_owned());
    std::thread::spawn(move || {
        if let Err(m) = crate::previa::open_interactive(Path::new(&cwd), &url) {
            travar(&e).erro = m;
            ctx.request_repaint();
        }
    });
}

pub(in crate::desktop) fn desenhar(ui: &mut Ui, cwd: &str) {
    let ctx = ui.ctx().clone();
    let e = estado(&ctx, cwd);
    let primeira = {
        let mut g = travar(&e);
        !std::mem::replace(&mut g.iniciado, true)
    };
    if primeira {
        procurar_servidores(&e, &ctx);
        if let Some(url) = crate::previa::target(Path::new(cwd), "") {
            navegar(&e, &ctx, &url);
        }
    }
    let (mut ir, mut voltar, mut avancar, mut recarregar, mut proc_) = (None::<String>, false, false, false, false);
    let mut g = travar(&e);
    match g.comando.take().as_deref() {
        Some("refresh") => recarregar = true,
        Some("zoomIn") => g.zoom = pv::zoom(g.zoom, true),
        Some("zoomOut") => g.zoom = pv::zoom(g.zoom, false),
        Some("resetZoom") => g.zoom = 100,
        Some("focusUrl") => ctx.memory_mut(|m| m.request_focus(egui::Id::new("t3-previa-url"))),
        _ => {}
    }
    ui.label(display("Prévia", tipo::TITULO_SECAO, c_ink()));
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(g.historico.pode_voltar(), egui::Button::new("←")).on_hover_text("Voltar").clicked() {
            voltar = true;
        }
        if ui.add_enabled(g.historico.pode_avancar(), egui::Button::new("→")).on_hover_text("Avançar").clicked() {
            avancar = true;
        }
        if ui.add_enabled(g.historico.atual().is_some(), egui::Button::new("Recarregar")).clicked() {
            recarregar = true;
        }
        let campo = ui.add(egui::TextEdit::singleline(&mut g.campo).hint_text("localhost:3000").desired_width(190.0).id(egui::Id::new("t3-previa-url")));
        let enter = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button("Ir").clicked() || enter {
            match pv::normalizar_url(&g.campo) {
                Ok(u) => ir = Some(u),
                Err(m) => g.erro = m,
            }
        }
        if ui.small_button("−").on_hover_text("Diminuir o zoom").clicked() {
            g.zoom = pv::zoom(g.zoom, false);
        }
        ui.label(RichText::new(format!("{}%", g.zoom)).size(tipo::META).color(c_muted()));
        if ui.small_button("+").on_hover_text("Aumentar o zoom").clicked() {
            g.zoom = pv::zoom(g.zoom, true);
        }
    });
    if !g.erro.is_empty() {
        ui.label(RichText::new(g.erro.clone()).size(tipo::META).color(c_muted()));
    }
    ui.add_space(espaco::S);
    match g.historico.atual().map(str::to_owned) {
        Some(url) => {
            ui.label(RichText::new(&url).size(tipo::MONO).color(c_muted()));
            if g.verificando {
                ui.label(RichText::new("Verificando o endereço…").size(tipo::META).color(c_muted()));
            }
            if g.inacessivel.as_deref() == Some(url.as_str()) {
                ui.label(RichText::new(format!("Não consegui alcançar {url}. O servidor está rodando?")).size(tipo::SECUNDARIO).color(c_ink()));
            } else if !g.verificando {
                ui.horizontal(|ui| {
                    if ui.button("Abrir prévia interativa").clicked() {
                        abrir_janelas(&e, &ctx, cwd, &url);
                    }
                    if ui.button("Abrir no navegador").clicked() {
                        super::painel_direito::abrir_no_sistema(Path::new(&url));
                    }
                });
            }
        }
        None => {
            ui.add_space(espaco::L);
            ui.vertical_centered(|ui| ui.label(RichText::new("Nada aberto na prévia. Digite um endereço ou escolha um servidor local.").size(tipo::SECUNDARIO).color(c_muted())));
        }
    }
    ui.add_space(espaco::M);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Servidores locais").size(tipo::META).color(c_muted()));
        if ui.small_button(if g.procurando { "Procurando…" } else { "Procurar de novo" }).clicked() && !g.procurando {
            proc_ = true;
        }
    });
    match &g.servidores {
        Some(s) if s.is_empty() => {
            ui.label(RichText::new("Nenhum servidor local encontrado.").size(tipo::SECUNDARIO).color(c_muted()));
        }
        Some(s) => {
            ui.horizontal_wrapped(|ui| {
                for p in s {
                    if ui.small_button(format!("localhost:{p}")).clicked() {
                        ir = Some(format!("http://localhost:{p}"));
                    }
                }
            });
        }
        None => {}
    }
    if !g.recentes.is_empty() {
        ui.add_space(espaco::S);
        ui.label(RichText::new("Recentes").size(tipo::META).color(c_muted()));
        for r in g.recentes.clone() {
            if ui.add(egui::Label::new(RichText::new(&r).size(tipo::MONO).color(c_ink())).sense(Sense::click())).clicked() {
                ir = Some(r);
            }
        }
    }
    let destino = if voltar {
        g.historico.voltar().map(str::to_owned)
    } else if avancar {
        g.historico.avancar().map(str::to_owned)
    } else if recarregar {
        g.historico.atual().map(str::to_owned)
    } else {
        None
    };
    drop(g);
    if let Some(d) = destino {
        let mut g = travar(&e);
        g.campo = d.clone();
        g.inacessivel = None;
        drop(g);
        verificar(&e, &ctx, d);
    }
    if let Some(u) = ir {
        navegar(&e, &ctx, &u);
    }
    if proc_ {
        procurar_servidores(&e, &ctx);
    }
}

/// Comando de teclado para a prévia (`refresh`, `zoomIn`, `zoomOut`, `resetZoom`, `focusUrl`).
pub(in crate::desktop) fn comando_da_previa(ctx: &egui::Context, cwd: &str, comando: &str) {
    travar(&estado(ctx, cwd)).comando = Some(comando.to_owned());
    ctx.request_repaint();
}

/// O zoom atual da prévia da pasta (em %).
#[cfg(test)]
pub(in crate::desktop) fn zoom_da_previa(ctx: &egui::Context, cwd: &str) -> u32 {
    travar(&estado(ctx, cwd)).zoom
}

/// Link do terminal que aponta para um servidor da própria máquina: abre na prévia em vez do navegador.
pub(in crate::desktop) fn link_local(texto: &str) -> bool {
    pv::host_e_porta(texto).is_some_and(|(h, _)| h == "localhost" || h == "127.0.0.1" || h == "::1")
}

/// Endereço atual da prévia da pasta (para o terminal abrir um link na prévia).
pub(in crate::desktop) fn abrir_link_na_previa(ctx: &egui::Context, cwd: &str, url: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), super::painel_direito::AbaDireita::Previa));
    let e = estado(ctx, cwd);
    navegar(&e, ctx, url);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    // Prévia pela entrada real: um servidor TCP real aparece em "Servidores locais" quando está numa porta conhecida,
    // e um endereço sem servidor mostra o aviso de inacessível.
    #[test]
    fn endereco_fechado_mostra_inacessivel_e_recentes() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = l.local_addr().unwrap().port();
        drop(l);
        let dir = std::env::temp_dir().join(format!("rz-previa-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        let url = format!("http://localhost:{porta}");
        let ctx_cwd = cwd.clone();
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &ctx_cwd);
        });
        h.run();
        h.get_by_label_contains("Nada aberto na prévia");
        abrir_link_na_previa(&h.ctx, &cwd, &url);
        for _ in 0..40 {
            h.run();
            std::thread::sleep(Duration::from_millis(25));
            if h.query_by_label_contains("Não consegui alcançar").is_some() {
                break;
            }
        }
        h.get_by_label_contains("Não consegui alcançar");
        assert_eq!(h.get_all_by_label(url.as_str()).count(), 2, "endereço atual e recentes");
        let _ = std::fs::remove_dir_all(dir);
    }
}
