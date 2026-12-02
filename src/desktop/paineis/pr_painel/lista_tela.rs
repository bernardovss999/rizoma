//! PRs › a lista (filtros, grupos, visões salvas) e a linha de cada PR.

use super::*;

pub(super) fn desenhar_lista(ui: &mut Ui, estado: &PrCompartilhado) {
    let mut e = travar(estado);
    let antes = e.prefs.clone();
    let visoes_antes = e.visoes.clone();
    if !e.na_tela {
        ui.horizontal(|ui| {
            ui.label(display("Pull requests", tipo::TITULO_SECAO, c_ink()));
            if ui.small_button("Atualizar").clicked() {
                e.pedido.clear();
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (v, rotulo) in lista::ENVOLVIMENTOS {
            if chip(ui, rotulo, e.prefs.involvement == v).clicked() {
                e.prefs.involvement = v;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (v, rotulo) in lista::ESTADOS {
            if chip(ui, &format!("{rotulo} "), e.prefs.state == v).clicked() {
                e.prefs.state = v;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut q = e.prefs.q.clone().unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut q).hint_text("Buscar título, número, autor, ramo ou rótulo").desired_width(220.0)).changed() {
            e.prefs.q = Some(q);
        }
        egui::ComboBox::from_id_salt("pr-ordem").selected_text(lista::ORDENS.iter().find(|o| o.0 == e.prefs.sort).map(|o| o.1).unwrap_or("")).show_ui(ui, |ui| {
            for (v, rotulo) in lista::ORDENS {
                if ui.selectable_label(e.prefs.sort == v, rotulo).clicked() {
                    e.prefs.sort = v;
                }
            }
        });
        if chip(ui, "Só rascunhos", e.prefs.draft == Some(lista::Rascunho::Only)).clicked() {
            e.prefs.draft = if e.prefs.draft == Some(lista::Rascunho::Only) { None } else { Some(lista::Rascunho::Only) };
        }
        if chip(ui, "Sem rascunhos", e.prefs.draft == Some(lista::Rascunho::Hide)).clicked() {
            e.prefs.draft = if e.prefs.draft == Some(lista::Rascunho::Hide) { None } else { Some(lista::Rascunho::Hide) };
        }
    });
    // Visões salvas: atalhos para combinações de filtros.
    ui.horizontal_wrapped(|ui| {
        let visoes = e.visoes.clone();
        for v in &visoes {
            let ativa = lista::visao_confere(v, &e.prefs);
            if chip(ui, &v.nome, ativa).clicked() {
                e.prefs = v.preferences.clone();
            }
            if ativa && ui.small_button("Remover visão").clicked() {
                lista::remover_visao(&mut e.visoes, &v.id);
            }
        }
        let sugestao = lista::nome_sugerido(&e.prefs);
        let mut nome = std::mem::take(&mut e.nome_visao);
        ui.add(egui::TextEdit::singleline(&mut nome).hint_text(if sugestao.is_empty() { "Nome da visão" } else { sugestao }).desired_width(140.0));
        if ui.small_button("Salvar visão").clicked() {
            let usar = if nome.trim().is_empty() { sugestao.to_owned() } else { nome.clone() };
            let prefs = e.prefs.clone();
            if lista::salvar_visao(&mut e.visoes, &usar, &prefs).is_some() {
                nome.clear();
            }
        }
        e.nome_visao = nome;
    });
    if e.prefs != antes || e.visoes != visoes_antes {
        e.prefs = lista::normalizar(&e.prefs);
        gravar_no_disco(&e);
    }
    if e.carregando {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Lendo o GitHub…").size(tipo::SECUNDARIO).color(c_muted()));
        });
    }
    // A falha aparece mesmo com a lista anterior na tela.
    if !e.nota.is_empty() && !e.carregando {
        match super::super::forja_tela::falha_da_gh(ui, &e.nota, e.na_tela) {
            Some(Acao::TentarDeNovo) => e.pedido.clear(),
            Some(Acao::EscolherPasta) => e.pede_pasta = true,
            _ => {}
        }
    }
    let grupos = lista::grupos(&e.lista, &e.prefs, &e.eu);
    if grupos.is_empty() {
        if !e.carregando && e.nota.is_empty() {
            let texto = if e.lista.is_empty() { "Este repositório não tem pull requests." } else { "Nenhum pull request combina com os filtros." };
            super::super::forja_tela::frase_com_acao(ui, texto, "", None);
        }
        return;
    }
    let mut abrir = None;
    let mut conversa = None;
    let vinculados = e.vinculos.clone();
    egui::ScrollArea::vertical().id_salt("t3-prs-rolagem").auto_shrink([false, false]).show(ui, |ui| {
        for g in &grupos {
            if !g.rotulo.is_empty() {
                ui.add_space(espaco::XS);
                ui.label(RichText::new(format!("{} ({})", g.rotulo, g.itens.len())).size(tipo::META).color(c_muted()));
            }
            for it in &g.itens {
                linha_do_pr(ui, it, vinculados.contains(&it.numero), &mut abrir, &mut conversa);
            }
        }
    });
    if conversa.is_some() {
        e.conversa = conversa;
    }
    if let Some(n) = abrir {
        drop(e);
        abrir_detalhe(estado, ui.ctx(), n);
    }
}

/// Uma linha da lista (`PullRequestListRow`) no desenho do vídeo: "#42" mudo e o título à esquerda; o selo do estado
/// (Aberto em contorno, Mesclado em branco), checagens, revisão, autor e tamanho à direita.
pub(super) fn linha_do_pr(ui: &mut Ui, it: &Entrada, vinculado: bool, abrir: &mut Option<u64>, conversa: &mut Option<(u64, String)>) {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        let larga = ui.available_width() >= 640.0;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            if larga {
                let mut meta = vec![it.autor.clone(), format!("+{} −{}", it.adicoes, it.remocoes)];
                meta.extend(it.rotulos.iter().take(3).cloned());
                ui.label(RichText::new(meta.join(" · ")).font(font(12.5, "dm")).color(v.texto_2));
            }
            for t in [texto_checagens(it.checagens), texto_revisao(it.revisao)].into_iter().flatten() {
                ui.label(RichText::new(t).font(font(12.5, "dm")).color(v.texto_2));
            }
            selo_estado(ui, it);
            if vinculado {
                visual::selo(ui, "Desta conversa", false);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(format!("#{}", it.numero)).font(font(14.0, "dm")).color(v.texto_3));
                let titulo = RichText::new(format!("#{} {}", it.numero, it.titulo)).font(font(14.0, "medio")).color(v.texto);
                // O número já está à esquerda em cinza; o botão guarda "#N título" para o rótulo acessível e os testes.
                let r = ui.add(egui::Button::new(RichText::new(&it.titulo).font(font(14.0, "medio")).color(v.texto)).frame(false).truncate()).on_hover_text(format!("{} · {} → {}", it.autor, it.ramo, it.base));
                let r = labeled(r, titulo.text());
                if r.clicked() {
                    *abrir = Some(it.numero);
                }
                r.context_menu(|ui| {
                    if ui.button("Iniciar conversa").clicked() {
                        *conversa = Some((it.numero, crate::t3::paineis::forja::pedido_do_pr(it.numero, &it.titulo, &it.url, &it.ramo, &it.base)));
                        ui.close();
                    }
                    menu_do_link(ui, it.numero, &it.url);
                });
            });
        });
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, v.grade));
}
