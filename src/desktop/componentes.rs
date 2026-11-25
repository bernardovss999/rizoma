//! Componentes visuais comuns a todas as páginas (botões, cartões, marcas, cabeçalho de página). Os números vêm da
//! biblioteca de padrões (`estilo.rs`).

use super::*;

#[cfg(test)]
#[path = "../../tests/regression/titulos_de_pagina_secao_e_cartao_do_mesmo_tamanho.rs"]
mod titulos_de_pagina_secao_e_cartao_do_mesmo_tamanho;

/// Dá nome de botão a um controle desenhado à mão: leitores de tela e os testes de clique (`egui_kittest`) o acham
/// pelo rótulo.
pub(in crate::desktop) fn labeled(response: egui::Response, label: &str) -> egui::Response {
    let enabled = response.sense.senses_click();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response
}

pub(in crate::desktop) fn font(size: f32, name: &str) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}

/// Título de seção. As chamadas antigas pedem 18–30 px; na biblioteca (`estilo.rs`) todo pedido a partir de 18 px é
/// o título de seção (16 px, abaixo do título da página) e os menores encaixam no degrau mais próximo.
pub(in crate::desktop) fn display_size(size: f32) -> f32 {
    if size >= 18.0 { tipo::TITULO_SECAO } else { degrau(size).min(tipo::TITULO_SECAO) }
}

pub(in crate::desktop) fn display(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font(display_size(size), "dm-bold")).color(color)
}

/// Texto em negrito dentro de cartões, listas e controles, num degrau da escala (`estilo::degrau`). Abaixo de 19 px o
/// negrito fica no máximo no corpo (14 px): título de cartão e de item é 14 em negrito, sempre abaixo do título de seção
/// (16, `section_title`) e do de página (20, `masthead`). Até a v0.1.4 os cartões pediam 16–17 px e saíam do tamanho
/// dos títulos de seção e de página. Títulos acima de 18 px (página, número grande) ficam no degrau pedido.
pub(in crate::desktop) fn bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    let tamanho = if size < 19.0 { degrau(size).min(tipo::CORPO) } else { degrau(size) };
    RichText::new(text).font(font(tamanho, "dm-bold")).color(color)
}

/// Selo “ao vivo”: pisca quando um arquivo vigiado acabou de mudar.
pub(in crate::desktop) fn live_badge(ui: &mut Ui, app: &Desktop) {
    let m = motion::get(ui.ctx());
    let fresh = (m.now - app.live_at) < 4.0 && !app.live_note.is_empty();
    let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    let glow = if fresh { 0.5 + 0.5 * ((m.now * 6.0) as f32).sin() } else { 0.0 };
    ui.painter().circle_filled(dot.center(), 4.5 + glow * 1.5, if app.fontes.is_some() { c_sucesso() } else { c_line() });
    let text = match (&app.fontes, fresh) {
        (Some(_), true) => format!("ao vivo · {}", app.live_note),
        (Some(fontes), false) => format!("ao vivo · lido às {}", fontes.read_at.rsplit(' ').next().unwrap_or("")),
        (None, _) => "lendo as fontes…".into(),
    };
    ui.label(RichText::new(text).size(tipo::CONTROLE).color(if fresh { c_sucesso() } else { c_muted() }));
    if fresh {
        ui.ctx().request_repaint();
    }
}

/// Botão do egui com hover que muda de cor aos poucos. A cor usa o hover do quadro anterior.
pub(in crate::desktop) fn animated_button(ui: &mut Ui, text: RichText, fill: (Color32, Color32), stroke: Option<(Color32, Color32)>, radius: u8) -> egui::Response {
    let id = ui.next_auto_id().with("animated-button");
    let ctx = ui.ctx().clone();
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.15);
    let stroke = stroke.map(|(rest, hovered)| Stroke::new(1.0_f32, mix(rest, hovered, hover))).unwrap_or(Stroke::NONE);
    let response = ui.add(egui::Button::new(text).fill(mix(fill.0, fill.1, hover)).stroke(stroke).corner_radius(radius));
    motion::remember_hover(&ctx, id, response.hovered());
    response
}

/// Raio dos controles (`--control-radius` do t3code: 0.5rem), o `raio::CONTROLE` da biblioteca.
pub(super) const CONTROL_RADIUS: u8 = raio::CONTROLE;
/// Borda de um controle sob o mouse: a linha neutra escurece um pouco, sem trocar de cor.
pub(in crate::desktop) fn hover_line(hover: f32) -> Color32 {
    mix(c_line(), mix(c_line(), c_ink(), 0.35), hover)
}

/// Botão principal: a única superfície com a cor de destaque cheia. v0.1.6: é a pílula do ateliê (`atelier::pilula`),
/// cheia no destaque do tema, sem degradê, com o texto que se lê sobre ele nos dois temas.
pub(in crate::desktop) fn primary(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    atelier::pilula(ui, label)
}

/// Botão contornado neutro (`variant="outline"`).
pub(in crate::desktop) fn secondary(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    animated_button(ui, bold(label, tipo::CONTROLE, c_ink()), (c_card(), c_bright()), Some((c_line(), mix(c_line(), c_ink(), 0.35))), CONTROL_RADIUS)
}

/// Botão pequeno no mesmo desenho do `secondary` (fundo de cartão, borda fina, mesmo raio e mesma altura), para os
/// botões de uma linha de cartão. Substitui o `small_button` do egui, que saía chapado, cinza e com 17 px.
pub(in crate::desktop) fn small_btn(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    // Sem `ui.scope`: dentro de uma linha que quebra, o escopo encolheria o botão para a largura que sobrou.
    let id = ui.next_auto_id().with("botao-pequeno");
    let ctx = ui.ctx().clone();
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.15);
    let response = ui.add(
        egui::Button::new(bold(label, tipo::CONTROLE, c_ink()))
            .fill(mix(c_card(), c_bright(), hover))
            .stroke(Stroke::new(1.0_f32, hover_line(hover)))
            .corner_radius(CONTROL_RADIUS)
            .min_size(vec2(0.0, SMALL_BUTTON_HEIGHT)),
    );
    motion::remember_hover(&ctx, id, response.hovered());
    response
}

/// Altura dos botões pequenos (`altura::CONTROLE`).
pub(super) const SMALL_BUTTON_HEIGHT: f32 = altura::CONTROLE;

/// Opção: a seleção acende em menta e o hover clareia, os dois com transição.
/// Trilho único de esforço, no estilo do seletor do Claude: o trecho escolhido inverte a cor.
/// Devolve o id clicado. `""` é o padrão do CLI.
pub(in crate::desktop) fn effort_track(ui: &mut Ui, current: &str, efforts: &[String]) -> Option<String> {
    let mut options = vec![("".to_owned(), "Padrão".to_owned())];
    for effort in efforts {
        options.push((effort.clone(), crate::t3::models::effort_label(effort)));
    }
    let font_id = font(12.5, "dm-bold");
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| ui.painter().layout_no_wrap(label.clone(), font_id.clone(), c_ink()).size().x + 20.0)
        .collect();
    let height = 28.0;
    let total = widths.iter().copied().sum::<f32>().max(40.0);
    let (rect, response) = ui.allocate_exact_size(vec2(total, height), Sense::click());
    let r = CONTROL_RADIUS;
    ui.painter().rect_filled(rect, r, c_bright());
    ui.painter().rect_stroke(rect, r, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let mut x = rect.left();
    let mut chosen = None;
    for (index, ((id, label), width)) in options.iter().zip(widths).enumerate() {
        let piece = Rect::from_min_size(pos2(x, rect.top()), vec2(width, height));
        let on = current == id;
        if on {
            let radius = if options.len() == 1 {
                egui::CornerRadius::same(r)
            } else if index == 0 {
                egui::CornerRadius { nw: r, ne: 0, sw: r, se: 0 }
            } else if index + 1 == options.len() {
                egui::CornerRadius { nw: 0, ne: r, sw: 0, se: r }
            } else {
                egui::CornerRadius::ZERO
            };
            // No escuro o azul-marinho sumia no fundo quase preto: o escolhido ganha o neutro claro do t3code.
            ui.painter().rect_filled(piece, radius, if crate::tema::escuro() { mix(c_bright(), c_ink(), 0.16) } else { NAVY });
        }
        ui.painter().text(piece.center(), Align2::CENTER_CENTER, label, font_id.clone(), if on { PAPER } else { c_ink() });
        if response.clicked() && pointer.is_some_and(|p| piece.contains(p)) {
            chosen = Some(id.clone());
        }
        x += width;
    }
    teclado_do_esforco(ui, &response, current, &options, &mut chosen); // ENCAIXE paridade-b: T3 #40798
    chosen
}

/// T3 #40798: com o trilho focado (clique ou Tab), setas andam um nível e uma letra pula para o nível que começa com ela.
fn teclado_do_esforco(ui: &Ui, response: &egui::Response, current: &str, options: &[(String, String)], chosen: &mut Option<String>) {
    use crate::t3::paridade_b::esforco_tecla::{nivel_pela_tecla, tecla_do_evento};
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Esforço"));
    if response.clicked() {
        response.request_focus();
    }
    if !response.has_focus() {
        return;
    }
    // As setas ficam com o trilho, em vez de passar o foco para o widget vizinho.
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
    let rotulos: Vec<String> = options.iter().map(|(_, l)| l.clone()).collect();
    let mut atual = options.iter().position(|(id, _)| id == current).unwrap_or(0);
    for tecla in ui.input(|i| i.events.iter().filter_map(tecla_do_evento).collect::<Vec<_>>()) {
        if let Some(i) = nivel_pela_tecla(&rotulos, atual, tecla) {
            atual = i;
            *chosen = Some(options[i].0.clone());
        }
    }
}

/// Uma linha sobre o custo de tokens de cada esforço.
pub(in crate::desktop) fn effort_hint(id: &str) -> &'static str {
    match id {
        "" => "O CLI escolhe. Serve para o dia a dia.",
        "minimal" | "low" => "Respostas curtas. Gasta menos tokens.",
        "medium" => "Equilíbrio entre a resposta e o custo.",
        "high" => "Mais raciocínio. Gasta mais.",
        "xhigh" => "Problema difícil. Gasta bem mais.",
        "max" => "Teto do modelo. É o que mais gasta.",
        _ => "Nível deste CLI.",
    }
}

pub(in crate::desktop) fn chip(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let id = ui.next_auto_id().with("chip");
    let ctx = ui.ctx().clone();
    let on = motion::toggle(&ctx, id.with("selected"), selected, 0.24);
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.14);
    // Como o `toggle` do t3code: o selecionado ganha fundo neutro e borda tinta, sem cor de destaque.
    let rest = mix(c_card(), c_bright(), hover);
    // Mesma altura e mesmo raio dos botões da linha (antes 26 px e raio 6, desalinhado ao lado de um botão).
    let response = ui.add(
        egui::Button::new(bold(label, tipo::CONTROLE, mix(c_muted(), c_ink(), on.max(hover))))
            .fill(mix(rest, mix(c_card(), c_ink(), 0.07), on))
            .stroke(Stroke::new(1.0_f32, mix(hover_line(hover), mix(c_line(), c_ink(), 0.55), on)))
            .corner_radius(CONTROL_RADIUS)
            .min_size(vec2(0.0, altura::CONTROLE)),
    );
    motion::remember_hover(&ctx, id, response.hovered());
    response
}

/// Selo pequeno colorido: estado de rotina, de execução ou de plano.
pub(in crate::desktop) fn tag(ui: &mut Ui, text: &str, fill: Color32, color: Color32) {
    // `badge` do t3code: 11 px, 4 px de raio, 18 px de altura.
    // As cores de selo são pensadas para o claro (texto `DEEP` sobre menta translúcida); no escuro o texto troca
    // para a cor que se lê sobre o fundo que de fato aparece.
    let (fill, color) = crate::tema::selo(fill, color, c_card());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font(tipo::SELO, "dm-bold"), color);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 2.0 * espaco::LINHA, (galley.size().y + espaco::XS).max(18.0)), Sense::hover());
    ui.painter().rect_filled(rect, raio::SELO, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// Barra de uso de 0 a 100 %, com a cor subindo de menta para âmbar e coral.
pub(in crate::desktop) fn usage_bar(ui: &mut Ui, pct: f64, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3, c_line().gamma_multiply(0.6));
    let fraction = (pct / 100.0).clamp(0.0, 1.0) as f32;
    let color = if pct >= 85.0 { c_perigo() } else if pct >= 60.0 { c_aviso() } else { c_sucesso() };
    let m = motion::get(ui.ctx());
    let shown = if m.on { ease_out_cubic(progress(m.now, m.now - 10.0, 0.6)) } else { 1.0 };
    let filled = Rect::from_min_size(rect.min, vec2(rect.width() * fraction * shown, rect.height()));
    ui.painter().rect_filled(filled, 3, color);
}

/// O corpo de uma página: uma coluna centralizada de até `largura::PAGINA`, com margem mínima de 24 px, alinhada com
/// o cabeçalho (`masthead`). Antes ia de ponta a ponta: em 1600 px um cartão com três opções ocupava 1552 px.
pub(in crate::desktop) fn content(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    content_em(ui, largura::PAGINA, add);
}

/// `content` com outra largura máxima (Configurações usa a coluna de leitura, `largura::LEITURA`).
pub(in crate::desktop) fn content_em(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui)) {
    // v0.1.6: virar a página (`movimento::folha`): fade, sobe um pouco e desliza na direção do capítulo.
    let folha = movimento::folha(ui.ctx());
    ui.add_space(espaco::L);
    em_coluna(ui, max, |ui| {
        ui.multiply_opacity(folha.alfa);
        ui.add_space(folha.dy);
        movimento::deslocar(ui, folha.dx, add);
    });
    ui.add_space(espaco::XL);
}

/// Desenha `add` numa coluna centralizada de até `max` px (`estilo::coluna`), com o espaçamento normal dentro dela.
pub(in crate::desktop) fn em_coluna<R>(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (recuo, largura) = coluna(ui.available_width(), max);
    let spacing = ui.spacing().item_spacing;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(recuo);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(largura);
            add(ui)
        })
        .inner
    })
    .inner
}

pub(in crate::desktop) fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    card_with(ui, None, add);
}

/// Cartão que acompanha a altura do maior cartão do mesmo `group` (colunas lado a lado ficam em esquadro).
/// A altura vem do quadro anterior; se mudou, pede mais um quadro.
pub(in crate::desktop) fn card_equal(ui: &mut Ui, group: &str, add: impl FnOnce(&mut Ui)) {
    card_with(ui, Some(group), add);
}

/// Memória por grupo: (passada, maior altura nesta passada, maior altura da passada anterior).
pub(in crate::desktop) fn equal_height(ctx: &egui::Context, group: &str, natural: f32) -> f32 {
    let id = egui::Id::new(("card-igual", group));
    let pass = ctx.cumulative_pass_nr();
    let (mut at, mut now, mut before) = ctx.data(|d| d.get_temp::<(u64, f32, f32)>(id)).unwrap_or((pass, 0.0, 0.0));
    if at != pass {
        before = now;
        now = 0.0;
        at = pass;
    }
    now = now.max(natural);
    ctx.data_mut(|d| d.insert_temp(id, (at, now, before)));
    if (before - now).abs() > 0.5 && before > 0.0 {
        ctx.request_repaint();
    }
    before.max(natural)
}

pub(in crate::desktop) fn card_with(ui: &mut Ui, group: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let id = ui.next_auto_id().with("card");
    let ctx = ui.ctx().clone();
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.18);
    // Lugar do grão do papel (`gravuras::grao`): entre o fundo do cartão e o conteúdo.
    let mut grao = None;
    // Cartão de grupo do t3code (`SettingsGroup`): borda de 1 px, raio de 12 px, folga de 16 × 12, sem sombra; o hover
    // só escurece a borda.
    let response = Frame::new()
        .fill(c_card())
        .stroke(Stroke::new(1.0_f32, hover_line(hover * 0.6)))
        .corner_radius(raio::CARTAO)
        .inner_margin(margem(espaco::L, espaco::M))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            grao = Some(ui.painter().add(egui::Shape::Noop));
            // Dentro de `ui.columns` o layout é justificado e o egui espaçaria as letras do texto quebrado.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let top = ui.cursor().top();
                add(ui);
                if let Some(group) = group {
                    let natural = (ui.cursor().top() - top - ui.spacing().item_spacing.y).max(0.0);
                    let best = equal_height(ui.ctx(), group, natural);
                    // O `add_space` também pede o espaçamento entre itens antes de si.
                    let extra = best - natural - ui.spacing().item_spacing.y;
                    if extra > 0.0 {
                        ui.add_space(extra);
                    }
                }
            });
        })
        .response;
    if let Some(slot) = grao {
        gravuras::grao(ui, slot, response.rect, raio::CARTAO);
    }
    motion::remember_hover(&ctx, id, response.contains_pointer());
}

/// Cartão de largura fixa, para ficar lado a lado numa linha que quebra.
#[cfg(test)]
pub(in crate::desktop) fn fixed_card(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) -> egui::Response {
    ui.scope(|ui| {
        ui.set_max_width(width);
        card(ui, add);
    })
    .response
}

/// Entrada em cascata de uma lista: cada item aparece 45 ms depois do anterior, vindo da esquerda.
pub(in crate::desktop) fn reveal(ui: &mut Ui, index: usize, since: f64, add: impl FnOnce(&mut Ui)) {
    let m = motion::get(ui.ctx());
    let shown = if m.on { ease_out_cubic(progress(m.now, since + index.min(12) as f64 * 0.045, 0.35)) } else { 1.0 };
    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        Frame::new()
            .outer_margin(Margin { left: (16.0 * (1.0 - shown)).round() as i8, ..Margin::ZERO })
            .show(ui, add);
    });
}

/// Título de uma linha do cabeçalho: "Bots e" + "automações" vira "Bots e automações"; nos demais, o complemento
/// vem depois, em cinza ("Uso, *o portal*   contas, bots e ferramentas").
pub(in crate::desktop) fn masthead_title(title: &str, accent: &str) -> (String, String) {
    if title.ends_with(" e") || title.ends_with(" de") {
        (format!("{title} {accent}"), String::new())
    } else {
        (title.to_owned(), accent.to_owned())
    }
}

/// Cabeçalho de página no desenho do t3code (`WorkspacePageHeader` + `WorkspacePageContainer`): título, complemento e
/// subtítulo em cinza, na mesma coluna centralizada do conteúdo e sem fio embaixo (o T3 separa por espaço). v0.1.6: o
/// título é o da folha do ateliê (`atelier::cabecalho`), na Rizoma Serifa com o capítulo da página em itálico na cor de
/// gravura ("Uso, *o portal*"); até a v0.1.5 era DM Sans negrito de 20 px.
///
/// v0.1.6: a página larga ganha as nuvens na base (`gravuras::base_larga`), a ociosidade da história.
pub(in crate::desktop) fn masthead(ui: &mut Ui, title: &str, accent: &str, subtitle: &str, _icon: usize) {
    masthead_em(ui, largura::PAGINA, title, accent, subtitle, None);
}

/// `masthead` com a placa de gravura da página (`gravuras`) encostada à direita do cabeçalho, sem mudar a altura dele
/// (o texto só fica mais estreito).
pub(in crate::desktop) fn masthead_placa(ui: &mut Ui, title: &str, accent: &str, subtitle: &str, placa: gravuras::Placa) {
    masthead_em(ui, largura::PAGINA, title, accent, subtitle, Some(placa));
}

/// `masthead` alinhado a uma coluna de outra largura (a mesma passada a `content_em`), com ou sem placa.
pub(in crate::desktop) fn masthead_em(ui: &mut Ui, max: f32, title: &str, accent: &str, subtitle: &str, placa: Option<gravuras::Placa>) {
    let (title, accent) = masthead_title(title, accent);
    gravuras::base_larga(ui, placa); // ENCAIXE visual v0.2.0: a placa da página vira o fundo.
    let respiro = espaco::M + espaco::XXS;
    ui.add_space(respiro);
    em_coluna(ui, max, |ui| {
        let coluna = ui.available_width();
        let (esquerda, topo) = (ui.cursor().left(), ui.cursor().top());
        let lado = placa.and_then(|_| gravuras::lado_do_cabecalho(coluna));
        ui.scope(|ui| {
            if let Some(lado) = lado {
                ui.set_max_width(coluna - lado - espaco::L);
            }
            ui.spacing_mut().item_spacing.y = espaco::XXS;
            // Sem a altura mínima de controle: a linha do título mede só o texto.
            ui.spacing_mut().interact_size.y = 0.0;
            atelier::cabecalho(ui, &title, &accent);
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(tipo::SECUNDARIO).color(c_muted()));
            }
        });
        if let (Some(placa), Some(lado)) = (placa, lado) {
            // A placa ocupa o respiro de cima e a altura do texto, encostada na margem direita da coluna. v0.1.7: o
            // cabeçalho cresce até a altura natural da placa (largura `lado`, proporção da imagem), para a gravura não
            // encolher à altura de uma linha de título ("as gravuras estão minúsculas").
            let alvo = gravuras::altura_da_placa_no_cabecalho(placa, lado);
            let feito = ui.min_rect().bottom() - (topo - respiro + espaco::XS);
            if alvo > feito {
                ui.add_space(alvo - feito);
            }
            let fundo = ui.min_rect().bottom();
            let caixa = Rect::from_min_max(pos2(esquerda + coluna - lado, topo - respiro + espaco::XS), pos2(esquerda + coluna, fundo + espaco::XS));
            gravuras::pintar(ui, placa, caixa, gravuras::Lado::Direita, 0.75);
        }
    });
}

/// Dica com um caminho de arquivo que fica aberta enquanto o ponteiro está nela e deixa selecionar o texto (T3 #24603,
/// `pointer-events-auto` no `TooltipPopup`): o egui mantém aberta a dica que tem algo interativo, como texto selecionável.
pub(in crate::desktop) fn dica_de_caminho(response: egui::Response, caminho: &str) -> egui::Response {
    response.on_hover_ui(|ui| {
        ui.add(egui::Label::new(RichText::new(caminho).monospace().size(tipo::META)).selectable(true));
    })
}

/// Quanto rolar por teclado (T3 #39319): setas andam 40 px, PageUp/PageDown uma tela menos uma linha, Home/End até a
/// ponta. Positivo sobe o conteúdo para baixo (convenção do `scroll_with_delta` do egui).
pub(in crate::desktop) fn delta_de_rolagem(baixo: bool, cima: bool, pagina_baixo: bool, pagina_cima: bool, inicio: bool, fim: bool, altura: f32) -> f32 {
    let pagina = (altura - 40.0).max(40.0);
    if fim {
        -1.0e7
    } else if inicio {
        1.0e7
    } else if pagina_baixo {
        -pagina
    } else if pagina_cima {
        pagina
    } else if baixo {
        -40.0
    } else if cima {
        40.0
    } else {
        0.0
    }
}

/// Rolagem por teclado de um painel (dentro do `ScrollArea`): vale depois de um clique no painel ou quando ele abre
/// (`abriu`), até um clique fora; um campo de texto com foco fica com as teclas.
pub(in crate::desktop) fn rolar_por_teclado(ui: &mut Ui, id: egui::Id, area: egui::Rect, abriu: bool) {
    let id = id.with("foco-de-rolagem");
    let mut ativo: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false) || abriu;
    if let Some(p) = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
        ativo = area.contains(p);
    }
    ui.data_mut(|d| d.insert_temp(id, ativo));
    if !ativo || ui.ctx().wants_keyboard_input() {
        return;
    }
    let delta = ui.input(|i| {
        let k = |t| i.key_pressed(t);
        delta_de_rolagem(k(egui::Key::ArrowDown), k(egui::Key::ArrowUp), k(egui::Key::PageDown), k(egui::Key::PageUp), k(egui::Key::Home), k(egui::Key::End), area.height())
    });
    if delta != 0.0 {
        ui.scroll_with_delta(egui::vec2(0.0, delta));
    }
}

/// Linha de busca de um popup (T3 #33110, `<label>` em volta do campo): clicar em qualquer ponto da linha — lupa,
/// margem — foca o campo. Chame antes de desenhar a linha; a área vem do quadro anterior (`guardar_linha_de_busca`),
/// então o campo, desenhado depois e por cima, continua recebendo os próprios cliques.
pub(in crate::desktop) fn clique_na_linha_de_busca(ui: &mut Ui, linha: egui::Id) -> bool {
    let Some(area) = ui.data(|d| d.get_temp::<egui::Rect>(linha)) else { return false };
    ui.interact(area, linha.with("clique"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text).clicked()
}

/// Guarda onde a linha de busca ficou, para o clique do quadro seguinte.
pub(in crate::desktop) fn guardar_linha_de_busca(ui: &Ui, linha: egui::Id, area: egui::Rect) {
    ui.data_mut(|d| d.insert_temp(linha, area));
}

/// Linha de autor de um comentário ou revisão como título para o leitor de tela (T3 #39648, `<h3>`): quem navega por
/// títulos pula de comentário em comentário.
pub(in crate::desktop) fn linha_de_autor(ui: &mut Ui, texto: RichText) -> egui::Response {
    let nome = texto.text().to_owned();
    let resposta = ui.label(texto);
    // A árvore de acessibilidade só existe com o recurso `accesskit` do egui, que o app liga nos testes (kittest);
    // sem ele o build normal não tem `accesskit_node_builder`.
    #[cfg(test)]
    ui.ctx().accesskit_node_builder(resposta.id, |no| {
        no.set_role(egui::accesskit::Role::Heading);
        no.set_label(nome);
        no.set_level(3);
    });
    #[cfg(not(test))]
    let _ = nome;
    resposta
}
