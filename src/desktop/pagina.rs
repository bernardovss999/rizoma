//! v0.2.1: o esqueleto de página do T3 Code. Toda página que não é o Início tem a mesma casca:
//!
//! - uma barra de 48 px presa no alto (`WorkspacePageHeader`), com a migalha à esquerda (`WorkspaceBreadcrumb`: itens
//!   em 14 px, o atual em tinta e os anteriores em cinza, separados por `/`) e os controles da página à direita
//!   (`ToggleGroup variant="segmented"`, botões de ícone fantasma), e uma linha fina embaixo;
//! - o conteúdo rola por baixo dela numa coluna centralizada (`WorkspacePageContainer`: 24 px em cima, 20–24 nas
//!   laterais, 48 embaixo);
//! - a gravura da página no espaço livre do fim (`gravuras::no_vazio`), nunca atrás do texto.
//!
//! Antes (até a v0.2.0) cada página abria com um título em serifa ("Uso, *o portal*"), uma frase de apoio e a gravura
//! grande por trás do texto. O Bernardo achou "AI slop": o T3 não tem nada disso.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/WorkspacePageHeader.tsx,
//! WorkspaceBreadcrumb.tsx, WorkspacePageContainer.tsx, ui/toggle-group.tsx).

use super::*;

/// Altura da barra da página (`--workspace-topbar-height`).
pub(in crate::desktop) const CABECALHO: f32 = 48.0;
/// Recuo da migalha: a mesma linha da marca "rizoma." na barra de cima (24 px).
const RECUO_ESQUERDO: f32 = 24.0;
/// Recuo dos controles: o último botão fica no eixo da engrenagem da barra de cima.
const RECUO_DIREITO: f32 = 22.0;

/// O título de cada página na migalha.
pub(in crate::desktop) fn titulo_da_pagina(page: Page) -> &'static str {
    match page {
        Page::Home => "Início",
        Page::Memory => "Memória",
        Page::Auto | Page::Graph => "Bots e automações",
        Page::Apps => "Uso",
        Page::Settings => "Configurações",
    }
}

/// Um pedaço da migalha: texto puro ou um menu (texto + seta, abre um popup).
pub(in crate::desktop) enum Migalha<'a> {
    Texto(&'a str),
    Menu(&'a str),
}

/// A migalha do T3: `Uso / Todas as máquinas ˅ / 2 provedores ˅`. O último item é o atual (tinta); os anteriores ficam
/// em cinza. Devolve a resposta de cada menu, na ordem, para quem chamou abrir o popup dele.
pub(in crate::desktop) fn migalha(ui: &mut Ui, partes: &[Migalha]) -> Vec<egui::Response> {
    let mut menus = Vec::new();
    let fonte = font(tipo::CORPO, "dm-bold");
    let ultimo = partes.len().saturating_sub(1);
    for (i, parte) in partes.iter().enumerate() {
        if i > 0 {
            // v0.2.2: a seta do vídeo ("Configurações › Provedores") no lugar da barra.
            let (r, _) = ui.allocate_exact_size(vec2(22.0, altura::CONTROLE), Sense::hover());
            icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(icone::PEQUENO)), Icon::ChevronRight, c_muted().gamma_multiply(0.8));
        }
        let cor = if i == ultimo { c_ink() } else { c_muted() };
        match parte {
            Migalha::Texto(texto) => {
                let galley = ui.painter().layout_no_wrap((*texto).to_owned(), fonte.clone(), cor);
                let (r, resposta) = ui.allocate_exact_size(vec2(galley.size().x, altura::CONTROLE), Sense::hover());
                // Título pintado à mão: o nome vai para a acessibilidade (leitores de tela e testes).
                resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, *texto));
                ui.painter().galley(pos2(r.left(), r.center().y - galley.size().y / 2.0), galley, cor);
            }
            Migalha::Menu(texto) => {
                // `InlineButton`: o texto com a seta discreta; hover acende o fundo de leve.
                let galley = ui.painter().layout_no_wrap((*texto).to_owned(), fonte.clone(), cor);
                let largura = galley.size().x + 8.0 + 14.0 + 8.0;
                let (r, resposta) = ui.allocate_exact_size(vec2(largura, altura::CONTROLE), Sense::click());
                let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
                ui.painter().rect_filled(r, raio::LINHA, camada(estado::HOVER, hover));
                ui.painter().galley(pos2(r.left() + 6.0, r.center().y - galley.size().y / 2.0), galley, cor);
                let seta = Rect::from_center_size(pos2(r.right() - 12.0, r.center().y + 0.5), Vec2::splat(icone::MINI));
                icon(ui.painter(), seta, Icon::ChevronDown, c_muted().gamma_multiply(0.6 + 0.4 * hover));
                menus.push(labeled(resposta, texto));
            }
        }
    }
    menus
}

/// O segmentado da barra de página. v0.2.2: desenha o do vídeo (`visual::segmentado_compacto`): trilho escuro em
/// pílula, itens de largura igual e a pílula branca que desliza em mola. Até a v0.2.1 era o `ToggleGroup` do T3
/// (trilho cinza de 28 px e a pílula clara de 24 px que acendia no lugar).
/// Devolve o índice clicado (diferente do atual).
pub(in crate::desktop) fn segmentado(ui: &mut Ui, id: impl std::hash::Hash, opcoes: &[&str], atual: usize) -> Option<usize> {
    super::visual::segmentado_compacto(ui, id, opcoes, atual)
}

/// O trilho do segmentado (v0.2.2: o `#171717` do vídeo).
#[allow(dead_code)]
pub(in crate::desktop) fn cor_do_trilho() -> Color32 {
    crate::tema::c_visual().trilho
}

/// A pílula escolhida (v0.2.2: a pílula branca do vídeo).
#[allow(dead_code)]
pub(in crate::desktop) fn cor_da_pilula() -> Color32 {
    crate::tema::c_visual().principal
}

/// Botão de ícone fantasma do cabeçalho (`size="icon-sm" variant="ghost"`), 28 px.
pub(in crate::desktop) fn botao_do_cabecalho(ui: &mut Ui, qual: Icon, dica: &str, girando: bool) -> egui::Response {
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(altura::CONTROLE), Sense::click());
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::CONTROLE, camada(estado::HOVER, hover));
    let cor = mix(c_muted(), c_ink(), 0.4 + 0.6 * hover);
    if girando {
        // O `RefreshIcon refreshing`: o ícone gira enquanto relê.
        let t = ui.input(|i| i.time) as f32;
        let centro = rect.center();
        let raio_arco = icone::PADRAO * 0.36;
        let pontos: Vec<egui::Pos2> = (0..=20)
            .map(|k| {
                let a = t * 5.0 + k as f32 / 20.0 * std::f32::consts::PI * 1.5;
                pos2(centro.x + raio_arco * a.cos(), centro.y + raio_arco * a.sin())
            })
            .collect();
        ui.painter().add(egui::Shape::line(pontos, Stroke::new(1.6_f32, cor)));
        ui.ctx().request_repaint();
    } else {
        icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(icone::PADRAO - 1.0)), qual, cor);
    }
    labeled(resposta.on_hover_text(dica), dica)
}

/// Botão com texto do cabeçalho (`Button size="sm"`): contorno fino, ícone opcional.
pub(in crate::desktop) fn botao_texto(ui: &mut Ui, qual: Option<Icon>, texto: &str, cheio: bool) -> egui::Response {
    let fonte = font(tipo::CONTROLE, "dm-bold");
    let galley = ui.painter().layout_no_wrap(texto.to_owned(), fonte, c_ink());
    let lead = if qual.is_some() { 20.0 } else { 0.0 };
    let (rect, resposta) = ui.allocate_exact_size(vec2(galley.size().x + 20.0 + lead, altura::CONTROLE), Sense::click());
    let rect = movimento::apertar(ui, &resposta, rect);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    let (fundo, tinta) = if cheio {
        (mix(c_ink(), c_muted(), 0.12 * hover), c_paper())
    } else {
        (mix(c_paper(), c_ink(), 0.03 + estado::HOVER * hover), c_ink())
    };
    ui.painter().rect_filled(rect, raio::CONTROLE, fundo);
    if !cheio {
        ui.painter().rect_stroke(rect, raio::CONTROLE, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
    }
    if let Some(qual) = qual {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(icone::PEQUENO)), qual, tinta);
    }
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 10.0 + lead, rect.center().y - galley.size().y / 2.0), galley, tinta);
    labeled(resposta, texto)
}

/// Título de seção dentro da página (`h2 text-sm font-medium`): 14 px em negrito, sem frase de apoio.
pub(in crate::desktop) fn secao(ui: &mut Ui, titulo: &str) {
    ui.label(bold(titulo, tipo::CORPO, c_ink()));
}

/// Texto cinza de apoio (`text-xs text-muted-foreground`).
pub(in crate::desktop) fn apoio(ui: &mut Ui, texto: impl Into<String>) -> egui::Response {
    ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_muted()))
}

impl Desktop {
    /// A barra da página: migalha e controles da página aberta, linha fina embaixo. Fica fora da rolagem.
    pub(in crate::desktop) fn cabecalho_da_pagina(&mut self, ui: &mut Ui) {
        let largura = ui.available_width();
        let (barra, _) = ui.allocate_exact_size(vec2(largura, CABECALHO), Sense::hover());
        ui.painter().line_segment([pos2(barra.left(), barra.bottom() - 0.5), pos2(barra.right(), barra.bottom() - 0.5)], Stroke::new(1.0_f32, c_line()));
        let dentro = Rect::from_min_max(pos2(barra.left() + RECUO_ESQUERDO, barra.top()), pos2(barra.right() - RECUO_DIREITO, barra.bottom() - 1.0));
        let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(dentro).layout(Layout::left_to_right(Align::Center)));
        filho.spacing_mut().item_spacing.x = espaco::XS;
        let ui = &mut filho;
        match self.page {
            Page::Apps => self.uso_cabecalho(ui),
            Page::Memory => {
                migalha(ui, &[Migalha::Texto("Memória")]);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // O escopo da busca (antes, botões soltos embaixo do título). O segmentado pinta pelo retângulo
                    // que recebe, então funciona direto no layout da direita para a esquerda.
                    let opcoes = ["Tudo", "Obsidian", "AI Memory"];
                    if let Some(novo) = segmentado(ui, "escopo-memoria", &opcoes, self.mem_scope as usize) {
                        self.mem_scope = novo as u8;
                        self.hits = None;
                    }
                });
            }
            Page::Auto | Page::Graph => self.automacoes_cabecalho(ui),
            Page::Settings => {
                // v0.2.2 (q_093): "Configurações › Provedores", com a página aberta de Configurações.
                // O nome da página vai só pintado: a navegação ao lado já tem um item com esse nome para leitores de
                // tela e testes.
                let sub: Option<String> = ui.data(|d| d.get_temp(egui::Id::new("ajustes-pagina")));
                let nome = sub.filter(|s| super::ajustes::nucleo::pagina_valida(s)).map(|s| super::ajustes::nucleo::nome_pagina(&s)).unwrap_or("Geral");
                migalha(ui, &[Migalha::Texto("Configurações"), Migalha::Texto("")]);
                let g = ui.painter().layout_no_wrap(nome.to_owned(), font(tipo::CORPO, "dm-bold"), c_ink());
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x, altura::CONTROLE), Sense::hover());
                ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, c_ink());
            }
            Page::Home => {}
        }
    }
}

/// A placa da página aberta, guardada por `masthead_em` para a gravura do fim (`gravuras::no_vazio`).
pub(in crate::desktop) fn guardar_placa(ctx: &egui::Context, placa: Option<gravuras::Placa>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("pagina-placa"), placa));
}

/// A gravura no espaço livre do fim da página, chamada depois do conteúdo, dentro da rolagem.
pub(in crate::desktop) fn gravura_do_fim(ui: &Ui) {
    let placa: Option<gravuras::Placa> = ui.ctx().data(|d| d.get_temp(egui::Id::new("pagina-placa"))).flatten();
    // Página sem placa própria: as nuvens, como a base antiga das telas largas.
    gravuras::no_vazio(ui, placa.unwrap_or(gravuras::Placa::Nuvens), ui.min_rect().bottom());
}
