//! Botões e pílulas da conversa (`ui/button.tsx`, seletores em pílula do compositor).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ui/button.tsx, chat/ChatComposer.tsx).

use super::*;

#[cfg(test)]
#[path = "../../../tests/regression/compositor-seletor-do-compositor-sem-seta.rs"]
mod compositor_seletor_sem_seta;

#[cfg(test)]
#[path = "../../../tests/regression/compositor-botao-enviar-e-parar.rs"]
mod compositor_botao_enviar_e_parar;

/// Fonte dos controles fantasma (cabeçalho da conversa, seletores do compositor): peso normal. Os botões com fundo ou
/// borda (`primary`, `secondary`, `small_btn`, `chip`) ficam em negrito; o fantasma é a ação quieta (`ghost` do T3).
pub(in crate::desktop) fn fonte_fantasma() -> FontId {
    font(PILL_FONT, "dm")
}

/// Botão com ícone e rótulo do cabeçalho da conversa: fantasma, como os `Toggle variant="ghost" size="sm"` do
/// `ChatHeader` do t3code. Sem borda; o hover acende uma camada neutra e o ligado (diff ou terminal aberto) fica com a
/// camada de selecionado. Até a v0.1.4 eram cinco caixas contornadas em fila.
pub(in crate::desktop) fn pill_button(ui: &mut Ui, which: Icon, label: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), fonte_fantasma(), c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, PILL_HEIGHT), Sense::click());
    // v0.1.6: apertada encolhe para 0,98 e volta na mola (`movimento::apertar`).
    let rect = movimento::apertar(ui, &response, rect);
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    let fundo = if active { camada(estado::SELECIONADO, 1.0 + 0.4 * hover) } else { camada(estado::HOVER, hover) };
    // v0.2.2: pílula (raio = metade da altura), como os controles do vídeo.
    ui.painter().rect_filled(rect, (rect.height() / 2.0) as u8, fundo);
    let cor = if active { c_ink() } else { mix(c_muted(), c_ink(), 0.6 + 0.4 * hover) };
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(icone::PEQUENO)), which, cor);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley, cor);
    labeled(response, label)
}

/// Pílula que abre um menu (controles do compositor): logo ou ícone, rótulo e seta.
pub(in crate::desktop) fn dropdown_pill(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, which: Option<Icon>, label: &str, enabled: bool) -> egui::Response {
    // Com pouco espaço (painel de diff aberto), a pílula mostra só o ícone e o rótulo vai para a dica.
    let compact = ui.data(|d| d.get_temp::<bool>(Id::new("t3-compacto"))).unwrap_or(false) && (logo.is_some() || which.is_some());
    let galley = ui.painter().layout_no_wrap(if compact { String::new() } else { label.to_owned() }, fonte_fantasma(), c_ink());
    let lead = if logo.is_some() || which.is_some() { 22.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + lead + 34.0, PILL_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    let rect = movimento::apertar(ui, &response, rect);
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, estado::TRANSICAO);
    // Controles do compositor do t3code: botão fantasma, o hover só acende um fundo neutro.
    let apertado = response.is_pointer_button_down_on() && enabled;
    ui.painter().rect_filled(rect, (rect.height() / 2.0) as u8, if apertado { camada(estado::PRESSIONADO, 1.0) } else { camada(estado::HOVER, hover) });
    let mut x = rect.left() + 9.0;
    if let Some(logo) = logo {
        // v0.2.2: logos de provedor em cinza (o `grayscale(1)` do vídeo).
        let _ = logos;
        visual::logo_cinza(ui.painter(), logo, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(icone::PADRAO + 1.0)), 1.0);
        x += lead;
    } else if let Some(which) = which {
        icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), which, c_muted());
        x += lead;
    }
    let text = if enabled { mix(c_muted(), c_ink(), 0.6 + 0.4 * hover) } else { c_muted() };
    ui.painter().galley_with_override_text_color(pos2(x, rect.center().y - galley.size().y / 2.0), galley, text);
    if enabled {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(10.0)), Icon::ChevronDown, c_muted());
    }
    let response = labeled(response, label);
    if compact { response.on_hover_text(label) } else { response }
}

/// Chave do nível de compactação da linha do compositor (0 = tudo com nome; 1 = modo, acesso e conta só com ícone;
/// 2 = todos só com ícone).
pub(in crate::desktop) const NIVEL_COMPACTO: &str = "t3-compacto-nivel";
/// Soma, por prioridade, da largura que os seletores compactos deixaram de usar no quadro atual.
pub(in crate::desktop) const ECONOMIA: &str = "t3-seletor-economia";
/// Controle "sm" do compositor do t3code (`ComposerControl`): 28 px de altura.
const SELETOR_ALTURA: f32 = altura::CONTROLE;

/// O que vai à esquerda do nome num seletor do compositor.
#[derive(Clone, Copy)]
pub(in crate::desktop) enum Lead {
    Logo(crate::ecosystem::Logo),
    Icon(Icon),
}

/// Largura de um seletor com o nome visível ou só com o ícone (a mesma conta do desenho; usada nos testes).
pub(in crate::desktop) fn seletor_largura(texto: f32, compacto: bool) -> f32 {
    // `ComposerControl` do t3code: `px-2` (8), ícone de 16 (numa faixa de 18), `gap-1.5` (6) e o nome; sem seta (o
    // gatilho do `ProviderModelPicker` não tem).
    if compacto { SELETOR_ICONE_SO } else { 8.0 + 18.0 + 6.0 + texto + 8.0 }
}

/// Largura do seletor só com ícone (um pouco mais que um quadrado de 28, para o alvo de clique).
const SELETOR_ICONE_SO: f32 = 44.0;

/// Seletor do compositor, como os do `ChatComposer`/`ProviderModelPicker` do t3code: botão fantasma com ícone, nome
/// legível e seta. Em janela estreita encolhe por etapas: primeiro os de `prioridade` 1 (modo, acesso, conta) viram só
/// ícone, depois os de prioridade 2 (agente e modelo); o nome vai para a dica.
pub(in crate::desktop) fn seletor(ui: &mut Ui, logos: &Logos, lead: Lead, label: &str, prioridade: u8) -> egui::Response {
    let nivel = ui.data(|d| d.get_temp::<u8>(Id::new(NIVEL_COMPACTO))).unwrap_or(0);
    let compacto = nivel >= prioridade;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), fonte_fantasma(), c_ink());
    let largura = seletor_largura(galley.size().x, compacto);
    if compacto {
        // Quanto este seletor economizou sem o nome: a linha re-estima a largura cheia sem ficar presa numa medida velha.
        let id = Id::new(ECONOMIA).with(prioridade);
        let economia = seletor_largura(galley.size().x, false) - largura;
        ui.data_mut(|d| *d.get_temp_mut_or_default::<f32>(id) += economia);
    }
    // v0.1.6 (`MorphingText` da referência): outro nome anda a largura na mola; virar só ícone (ou voltar) é direto.
    let id_largura = ui.next_auto_id().with("largura");
    let era_compacto = ui.data(|d| d.get_temp::<bool>(id_largura.with("compacto")));
    ui.data_mut(|d| d.insert_temp(id_largura.with("compacto"), compacto));
    let largura = movimento::largura_que_troca(ui, id_largura, largura, era_compacto != Some(compacto));
    let (rect, response) = ui.allocate_exact_size(vec2(largura, SELETOR_ALTURA), Sense::click());
    let rect = movimento::apertar(ui, &response, rect);
    let aberto = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() || aberto, estado::TRANSICAO);
    // `hover:bg-accent data-pressed:bg-accent`; apertado (sem menu aberto), a camada de pressionado.
    let apertado = response.is_pointer_button_down_on() && !aberto;
    let fundo = if apertado { camada(estado::PRESSIONADO, 1.0) } else { camada(estado::HOVER, hover) };
    ui.painter().rect_filled(rect, (rect.height() / 2.0) as u8, fundo);
    let x_icone = if compacto { rect.center().x } else { rect.left() + 8.0 + 9.0 };
    let centro = pos2(x_icone, rect.center().y);
    match lead {
        // `size-4` (16 px) para o logo e para o ícone.
        // v0.2.2: o logo do agente em cinza, como o chip do agente do vídeo.
        Lead::Logo(logo) => {
            let _ = logos;
            visual::logo_cinza(ui.painter(), logo, Rect::from_center_size(centro, Vec2::splat(icone::PADRAO + 2.0)), 1.0)
        }
        Lead::Icon(which) => icon(ui.painter(), Rect::from_center_size(centro, Vec2::splat(icone::PADRAO)), which, mix(c_muted(), c_ink(), 0.35 + 0.5 * hover)),
    }
    // O nome em tinta (como o `text-foreground/80` do T3), que sobe para a tinta cheia no hover.
    let texto = mix(c_muted(), c_ink(), 0.75 + 0.25 * hover);
    if !compacto {
        // O nome novo entra com fade e zoom de 95 % a 100 %, o antigo sai em fade (`movimento::texto_que_troca`).
        let x = rect.left() + 8.0 + 18.0 + 6.0;
        movimento::texto_que_troca(ui, response.id.with("nome"), galley, pos2(x, rect.center().y), texto);
    }
    let response = labeled(response, label);
    if compacto { response.on_hover_text(label) } else { response }
}

/// Título de um grupo num menu do compositor (`MenuGroupLabel` do t3code: 12 px, peso médio, cinza).
pub(in crate::desktop) fn grupo_menu(ui: &mut Ui, titulo: &str) {
    // `px-2 py-1.5`: o título alinha com o texto dos itens (recuo de 8) e respira em cima e embaixo.
    ui.add_space(espaco::XS);
    ui.horizontal(|ui| {
        ui.add_space(espaco::S);
        ui.label(bold(titulo, tipo::META, c_muted()));
    });
    ui.add_space(espaco::XXS);
}

/// Item de menu com ícone, nome, descrição curta em cinza e o visto quando escolhido (`MenuRadioItem` do t3code).
pub(in crate::desktop) fn item_menu(ui: &mut Ui, logos: &Logos, lead: Option<Lead>, nome: &str, detalhe: &str, marcado: bool, ativo: bool) -> egui::Response {
    let largura = ui.available_width().max(220.0);
    let altura = if detalhe.is_empty() { altura::PADRAO } else { altura::LINHA_DUPLA };
    let (rect, response) = ui.allocate_exact_size(vec2(largura, altura), if ativo { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && ativo, estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::SELECIONADO, hover));
    let cor = if ativo { c_ink() } else { c_muted() };
    let mut x = rect.left() + 10.0;
    if let Some(lead) = lead {
        let centro = pos2(x + 8.0, rect.top() + 16.0);
        match lead {
            Lead::Logo(logo) => {
                let _ = logos;
                visual::logo_cinza(ui.painter(), logo, Rect::from_center_size(centro, Vec2::splat(18.0)), if ativo { 1.0 } else { 0.5 })
            }
            Lead::Icon(which) => icon(ui.painter(), Rect::from_center_size(centro, Vec2::splat(15.0)), which, if marcado { c_ink() } else { c_muted() }),
        }
        x += 26.0;
    }
    let fim = rect.right() - 30.0;
    let nome_g = ui.painter().layout(nome.to_owned(), FontId::proportional(tipo::CORPO), cor, fim - x);
    ui.painter().galley(pos2(x, rect.top() + 16.0 - nome_g.size().y / 2.0), nome_g, cor);
    if !detalhe.is_empty() {
        let mut d = detalhe.to_owned();
        while d.chars().count() > 8 && ui.painter().layout_no_wrap(d.clone(), FontId::proportional(tipo::META), c_muted()).size().x > fim - x {
            d = format!("{}…", d.chars().take(d.chars().count().saturating_sub(4)).collect::<String>().trim_end_matches('…'));
        }
        ui.painter().text(pos2(x, rect.top() + 32.0), Align2::LEFT_CENTER, d, FontId::proportional(tipo::META), c_muted());
    }
    if marcado {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 15.0, rect.top() + 16.0), Vec2::splat(icone::PEQUENO)), Icon::Check, c_ink());
    }
    labeled(response, nome)
}

/// Botão redondo só com ícone: o enviar e o parar do `ComposerPrimaryActions` do t3code (círculo, sombra curta,
/// cresce 5% no hover e encolhe ao apertar; desabilitado vira a camada neutra com ícone cinza). O clipe de anexo é o
/// controle fantasma do rodapé (`botao_icone_fantasma`).
pub(in crate::desktop) fn round_button(ui: &mut Ui, which: Icon, size: f32, fill: Color32, color: Color32, enabled: bool) -> egui::Response {
    if which == Icon::Clip {
        // `fill` opaco = ligado (a janela de anexos aberta); a camada fraca de antes é só "desligado".
        return botao_icone_fantasma(ui, which, size, fill.a() == 255, enabled);
    }
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, 0.12);
    // v0.1.6: o aperto (0,94) desce em 0,08 s e volta na mola, em vez de saltar; o hover continua crescendo 5 %.
    let press = movimento::aperto(ui, &response, 0.94);
    let raio = size / 2.0 * press * (1.0 + 0.05 * hover);
    // Trocar entre enviar e parar (o turno começou ou acabou) é uma troca de estado: a cor cruza e o ícone novo cresce
    // de 50 % a 100 % enquanto o antigo encolhe (os `scale-50 → scale-100` da referência), em 0,3 s.
    let troca_id = response.id.with("troca");
    let antes: Option<(Icon, Color32, Color32)> = ui.data(|d| d.get_temp(troca_id));
    let anterior = antes.filter(|(icone_antes, _, _)| *icone_antes != which);
    if anterior.is_some() || antes.is_none() {
        ui.data_mut(|d| d.insert_temp(troca_id, (which, fill, color)));
    }
    let troca_tempo = troca_id.with("t");
    if anterior.is_some() {
        movimento::pular_para(ui.ctx(), troca_tempo, 0.0);
    }
    let troca = movimento::animar(ui.ctx(), troca_tempo, 1.0, 0.3, movimento::Curva::Mola).max(0.0);
    let saindo = ui.data(|d| d.get_temp::<(Icon, Color32, Color32)>(troca_id.with("antes")));
    if let Some(saiu) = anterior {
        ui.data_mut(|d| d.insert_temp(troca_id.with("antes"), saiu));
    }
    let saindo = anterior.or(saindo).filter(|_| troca < 1.0);
    // Parar: `bg-destructive/90`; o enviar mantém a cor cheia.
    let cheio_de = |icone: Icon, cor: Color32| if icone == Icon::Stop { cor.gamma_multiply(0.9) } else { cor };
    let cheio = match saindo {
        Some((icone_antes, fill_antes, _)) => mix(cheio_de(icone_antes, fill_antes), cheio_de(which, fill), troca.min(1.0)),
        None => cheio_de(which, fill),
    };
    if enabled {
        // `shadow-xs`: sombra de 1 px da própria cor, a 24%.
        ui.painter().circle_filled(rect.center() + vec2(0.0, 1.0), raio + 0.5, cheio.gamma_multiply(0.24));
        ui.painter().circle_filled(rect.center(), raio, mix(cheio, Color32::WHITE, hover * 0.18));
    } else {
        // `disabled:bg-foreground/12 disabled:text-muted-foreground`.
        ui.painter().circle_filled(rect.center(), raio, camada(0.12, 1.0));
    }
    let desenhar_icone = |icone: Icon, cor: Color32, escala: f32| {
        if escala <= 0.01 {
            return;
        }
        if icone == Icon::Stop {
            // O quadrado de 12 px com cantos de 1,5 do T3, em vez do glifo cheio.
            ui.painter().rect_filled(Rect::from_center_size(rect.center(), Vec2::splat(icone::MINI * escala)), 1.5 * escala, cor);
        } else {
            // `size-4` fixo (16 px); em botões menores, metade do diâmetro.
            let lado = if size >= 30.0 { icone::PADRAO } else { size * 0.5 };
            icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(lado * escala)), icone, cor);
        }
    };
    let cor = if enabled { color } else { c_muted() };
    match saindo {
        Some((icone_antes, _, cor_antes)) => {
            let p = troca.min(1.0);
            let cor_antes = if enabled { cor_antes } else { c_muted() };
            desenhar_icone(icone_antes, cor_antes.gamma_multiply(1.0 - p), 1.0 - 0.5 * p);
            desenhar_icone(which, cor.gamma_multiply(p), 0.5 + 0.5 * troca);
        }
        None => desenhar_icone(which, cor, 1.0),
    }
    labeled(response, which.name())
}

/// Botão quadrado só com ícone, fantasma (`ComposerControl` do t3code, ícone de 16 px): sem fundo em repouso, a
/// camada neutra no hover e a de selecionado quando `ligado`.
pub(in crate::desktop) fn botao_icone_fantasma(ui: &mut Ui, which: Icon, size: f32, ligado: bool, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let rect = movimento::apertar(ui, &response, rect);
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, estado::TRANSICAO);
    let fundo = if response.is_pointer_button_down_on() && enabled {
        camada(estado::PRESSIONADO, 1.0)
    } else if ligado {
        camada(estado::SELECIONADO, 1.0 + 0.4 * hover)
    } else {
        camada(estado::HOVER, hover)
    };
    // v0.2.2: botão só de ícone é um círculo (vídeo); em repouso, fantasma, sem forma nenhuma.
    if fundo.a() > 0 {
        ui.painter().circle_filled(rect.center(), rect.width().min(rect.height()) / 2.0, fundo);
    }
    let cor = if enabled { mix(c_muted(), c_ink(), if ligado { 1.0 } else { 0.35 + 0.65 * hover }) } else { c_muted().gamma_multiply(estado::DESABILITADO) };
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(icone::PADRAO)), which, cor);
    labeled(response, which.name())
}

/// Botão pequeno sem moldura, com ícone e texto (ações de uma mensagem): o `Button size="xs" variant="ghost-muted"`
/// do t3code, 24 px, cinza que vira tinta no hover. Até a v0.1.4 o texto ficava cinza mesmo no hover.
pub(in crate::desktop) fn ghost_button(ui: &mut Ui, which: Icon, label: &str) -> egui::Response {
    ghost_button_rotulado(ui, which, label, label)
}

/// `ghost_button` com um rótulo de acessibilidade mais longo que o texto visível ("Editar" → "Editar este pedido").
pub(in crate::desktop) fn ghost_button_rotulado(ui: &mut Ui, which: Icon, label: &str, rotulo: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(tipo::SECUNDARIO), c_muted());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 30.0, altura::PEQUENO), Sense::click());
    let rect = movimento::apertar(ui, &response, rect);
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, (rect.height() / 2.0) as u8, camada(estado::HOVER, hover));
    let color = mix(c_muted(), c_ink(), hover);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(icone::MINI)), which, color);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, color);
    labeled(response, rotulo)
}

/// `+1.2k −3` em verde e vermelho (`formatCompactDiffCount` do t3code).
pub(in crate::desktop) fn stat_text(ui: &mut Ui, adds: u32, dels: u32, size: f32) {
    let (mais, menos) = crate::t3::markdown_conversa::rotulo_diff(adds as u64, dels as u64);
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.label(RichText::new(mais).monospace().size(size).color(crate::tema::c_add_fg()));
    ui.label(RichText::new(menos).monospace().size(size).color(crate::tema::c_del_fg()));
}
