//! PRs › o detalhe do PR: cartão do título, verificações, ações e as abas Resumo, Linha do tempo, Código e Guia.

use super::*;

/// O estado do PR como o vídeo diz: o selo e se é o final (Mesclado vira a pílula branca).
pub(super) fn estado_do_detalhe(d: &Detalhe) -> (&'static str, bool) {
    match (d.estado.as_str(), d.rascunho) {
        ("MERGED", _) => ("Mesclado", true),
        ("CLOSED", _) => ("Fechado", false),
        (_, true) => ("Rascunho", false),
        _ => ("Aberto", false),
    }
}

/// O detalhe do PR no desenho do vídeo (q_085–091): o cartão com "#42" mudo + título e o selo do estado, o ramo em
/// mono, o cartão "Verificações N de M" com giro/✓ por checagem e, embaixo, as ações com o botão branco "Mesclar"
/// (que vira "✓ Mesclado" escuro). As abas Resumo, Linha do tempo, Código e Guia seguem embaixo, num segmentado.
pub(super) fn desenhar_detalhe(ui: &mut Ui, estado: &PrCompartilhado) {
    let mut e = travar(estado);
    let v = c_visual();
    let mut voltar = false;
    let mut acoes: Vec<(Vec<String>, u64)> = Vec::new();
    let mut atualizar: Vec<u64> = Vec::new();
    let mut abrir_outro: Option<u64> = None;
    // A barra de cima do detalhe: voltar à lista e os atalhos do PR.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        if visual::chip(ui, None, "Voltar").clicked() {
            voltar = true;
        }
        // `useOpenPanelPullRequestUrl`: copiar e abrir valem já antes do detalhe chegar, com o endereço ligado.
        let url = super::super::ajuda_pr_url::url_do_pr_no_painel(e.selecionado, e.detalhe.as_ref().map(|d| (d.numero, d.url.as_str())), &e.url_ligada);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            if let Some(pedido) = e.detalhe.as_ref().map(|d| (d.numero, crate::t3::paineis::forja::pedido_do_pr(d.numero, &d.titulo, &d.url, &d.ramo, &d.base)))
                && visual::chip(ui, Some(Icon::Chat), "Iniciar conversa").on_hover_text("Abre uma conversa nova com este PR no compositor").clicked()
            {
                e.conversa = Some(pedido);
            }
            if let Some(url) = url {
                if visual::chip(ui, Some(Icon::External), "Abrir no GitHub").clicked() {
                    abrir_no_sistema_url(&url);
                }
                if visual::chip(ui, Some(Icon::Copy), "Copiar link").on_hover_text(&url).clicked() {
                    copiar(ui.ctx(), url.clone());
                    super::super::ajuda_anuncio::anunciar(ui.ctx(), "Link do PR copiado.");
                }
            }
        });
    });
    if voltar {
        e.selecionado = None;
        e.detalhe = None;
        return;
    }
    ui.add_space(espaco::M);
    if e.detalhe_carregando {
        ui.spinner();
        return;
    }
    let Some(d) = e.detalhe.clone() else {
        let r = e.resultado.clone();
        if r.is_empty() {
            super::super::forja_tela::frase_com_acao(ui, "Não consegui abrir este pull request.", "", None);
        } else if super::super::forja_tela::falha_da_gh(ui, &r, false) == Some(Acao::TentarDeNovo)
            && let Some(n) = e.selecionado
        {
            e.resultado.clear();
            drop(e);
            abrir_detalhe(estado, ui.ctx(), n);
        }
        return;
    };
    // Atualiza as checagens e o estado a cada 30 s enquanto o detalhe está aberto (`usePullRequestChecksRefresh`).
    let agora = ui.input(|i| i.time);
    if e.detalhe_em == 0.0 {
        e.detalhe_em = agora;
    }
    if agora - e.detalhe_em >= 30.0 && !e.detalhe_carregando {
        e.detalhe_em = agora;
        atualizar.push(d.numero);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
    let aberto = d.estado == "OPEN";
    let mesclado = d.estado == "MERGED";

    egui::ScrollArea::vertical().id_salt("t3-pr-detalhe").auto_shrink([false, false]).show(ui, |ui| {
        // T3 #39319: setas e PageUp/PageDown rolam o PR depois de um clique no painel ou quando ele abre.
        let id_aberto = egui::Id::new("t3-pr-detalhe-aberto");
        let abriu = ui.data(|dd| dd.get_temp::<Option<u64>>(id_aberto)).flatten() != e.selecionado;
        ui.data_mut(|dd| dd.insert_temp(id_aberto, e.selecionado));
        crate::desktop::rolar_por_teclado(ui, egui::Id::new("t3-pr-detalhe"), ui.clip_rect(), abriu);
        ui.spacing_mut().item_spacing.y = 0.0;

        // --- O cartão do PR.
        visual::cartao_com(ui, vec2(30.0, 26.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let largura = ui.available_width();
            match e.novo_titulo.clone() {
                Some(mut t) => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = espaco::S;
                        visual::campo(ui, &mut t, "Título do pull request", (largura - 240.0).max(160.0), false);
                        if visual::botao_principal_em(ui, None, "Salvar título", 32.0).clicked() {
                            if let Ok(a) = det::args_titulo(d.numero, &t) {
                                acoes.push((a, d.numero));
                            }
                            e.novo_titulo = None;
                        } else if visual::botao_secundario_em(ui, None, "Cancelar", 32.0).clicked() {
                            e.novo_titulo = None;
                        } else {
                            e.novo_titulo = Some(t);
                        }
                    });
                }
                None => {
                    let (selo, final_) = estado_do_detalhe(&d);
                    let (linha, _) = ui.allocate_exact_size(vec2(largura, 32.0), Sense::hover());
                    let p = ui.painter();
                    icon(p, Rect::from_center_size(pos2(linha.left() + 10.0, linha.center().y), Vec2::splat(20.0)), Icon::PullRequest, v.texto);
                    let numero = p.text(pos2(linha.left() + 30.0, linha.center().y), Align2::LEFT_CENTER, format!("#{}", d.numero), font(20.0, "dm"), v.texto_3);
                    let selo_w = ui.painter().layout_no_wrap(selo.to_owned(), font(13.0, "dm-bold"), v.texto).size().x + 24.0;
                    let fim_do_titulo = linha.right() - selo_w - 44.0;
                    let clip = p.with_clip_rect(Rect::from_min_max(linha.min, pos2(fim_do_titulo, linha.bottom())));
                    let titulo = clip.text(pos2(numero.right() + 8.0, linha.center().y), Align2::LEFT_CENTER, &d.titulo, font(20.0, "dm-bold"), v.texto);
                    let r = ui.interact(titulo.intersect(Rect::from_min_max(linha.min, pos2(fim_do_titulo, linha.bottom()))), ui.id().with("pr-titulo"), Sense::hover());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &d.titulo));
                    // O lápis de editar o título, logo depois dele.
                    let lapis = Rect::from_center_size(pos2((titulo.right() + 18.0).min(fim_do_titulo + 18.0), linha.center().y), Vec2::splat(28.0));
                    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lapis).layout(Layout::left_to_right(Align::Center)));
                    if super::super::super::pagina::botao_do_cabecalho(&mut filho, Icon::Pencil, "Editar título", false).clicked() {
                        e.novo_titulo = Some(d.titulo.clone());
                    }
                    visual::pintar_selo(ui.painter(), Rect::from_min_max(pos2(linha.right() - selo_w, linha.center().y - 13.0), pos2(linha.right(), linha.center().y + 13.0)), selo, final_);
                    let r = ui.interact(Rect::from_min_max(pos2(linha.right() - selo_w, linha.top()), linha.max), ui.id().with("pr-selo"), Sense::hover());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, selo));
                }
            }
            ui.add_space(10.0);
            let arquivos = d.arquivos.len();
            let mut ramo = format!("{} → {}", d.ramo, d.base);
            if arquivos > 0 {
                ramo.push_str(&format!(" · {arquivos} arquivo{}", if arquivos == 1 { "" } else { "s" }));
            }
            ramo.push_str(&format!(" · +{} −{}", d.adicoes, d.remocoes));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = espaco::S;
                ui.add(egui::Label::new(RichText::new(ramo).font(visual::mono(13.5)).color(v.texto_2)).truncate());
                if !d.autor.is_empty() {
                    ui.label(RichText::new(format!("· {}", d.autor)).font(font(13.5, "dm")).color(v.texto_3));
                }
            });

            // Verificações.
            if !d.checagens.is_empty() {
                ui.add_space(18.0);
                let ok = d.checagens.iter().filter(|c| c.1 == "sucesso").count();
                let falhas = d.checagens.iter().filter(|c| c.1 == "falha").count();
                let pendentes = d.checagens.iter().filter(|c| c.1 == "pendente").count();
                let fundo = ui.painter().add(egui::Shape::Noop);
                let dentro = Frame::new().inner_margin(margem(16.0, 4.0)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_min_width(ui.available_width());
                    let largura = ui.available_width();
                    let (cab, resposta) = ui.allocate_exact_size(vec2(largura, 38.0), Sense::hover());
                    let resumo = format!("Checagens: {ok} ok · {falhas} falhas · {pendentes} pendentes");
                    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &resumo));
                    ui.painter().text(pos2(cab.left(), cab.center().y), Align2::LEFT_CENTER, "Verificações", font(15.0, "dm-bold"), v.texto);
                    ui.painter().text(pos2(cab.right(), cab.center().y), Align2::RIGHT_CENTER, format!("{ok} de {}", d.checagens.len()), font(15.0, "dm"), v.texto_2);
                    for (nome, r) in &d.checagens {
                        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 41.0), Sense::hover());
                        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, nome));
                        let p = ui.painter();
                        p.line_segment([linha.left_top(), linha.right_top()], Stroke::new(1.0_f32, v.grade));
                        let c = pos2(linha.left() + 9.0, linha.center().y);
                        match r.as_str() {
                            "sucesso" => visual::check(p, c, 16.0, v.texto),
                            "falha" => {
                                let s = Stroke::new(1.8_f32, v.texto_2);
                                p.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], s);
                                p.line_segment([c + vec2(-4.5, 4.5), c + vec2(4.5, -4.5)], s);
                            }
                            _ => visual::giro(p, c, 6.5, v.texto_2),
                        }
                        let clip = p.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 90.0, linha.bottom())));
                        clip.text(pos2(linha.left() + 26.0, linha.center().y), Align2::LEFT_CENTER, nome, visual::mono(14.0), v.texto);
                        let direita = match r.as_str() {
                            "falha" => "falhou",
                            "pendente" => "rodando",
                            _ => "",
                        };
                        p.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, direita, font(14.0, "dm"), v.texto_2);
                    }
                });
                ui.painter().set(fundo, egui::Shape::rect_stroke(dentro.response.rect, 12, Stroke::new(1.0_f32, v.divisor), StrokeKind::Inside));
            }

            // As ações: o que dá para fazer com o PR à esquerda e o "Mesclar" branco à direita.
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.set_min_height(visual::medida::BOTAO);
                ui.spacing_mut().item_spacing.x = espaco::S;
                let mesclavel = match d.mesclavel.as_str() {
                    "MERGEABLE" if aberto => "Sem conflitos com a base",
                    "CONFLICTING" if aberto => "Tem conflitos com a base",
                    _ => "",
                };
                if !mesclavel.is_empty() {

                    ui.label(RichText::new(mesclavel).font(font(14.0, "dm")).color(v.texto_2));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::S;
                    if mesclado {
                        // "✓ Mesclado" escuro, como no fim do vídeo.
                        let g = ui.painter().layout_no_wrap("Mesclado".into(), font(14.0, "dm-bold"), v.texto);
                        let (r, resposta) = ui.allocate_exact_size(vec2(g.size().x + 54.0, visual::medida::BOTAO), Sense::hover());
                        ui.painter().rect_filled(r, 19, v.elevado);
                        visual::check(ui.painter(), pos2(r.left() + 22.0, r.center().y), 15.0, v.texto);
                        ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, v.texto);
                        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Mesclado"));
                    } else if aberto && !d.rascunho {
                        let mais = super::super::super::pagina::botao_do_cabecalho(ui, Icon::ChevronDown, "Outras formas de mesclar", false);
                        egui::Popup::menu(&mais).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                            ui.set_min_width(180.0);
                            for (m, rotulo) in [("squash", "Mesclar (squash)"), ("rebase", "Mesclar (rebase)")] {
                                if ui.button(rotulo).clicked() {
                                    acoes.push((crate::gitops::merge_args(&d.numero.to_string(), m), d.numero));
                                    ui.close();
                                }
                            }
                        });
                        if visual::botao_principal(ui, Some(Icon::PullRequest), "Mesclar").clicked() {
                            acoes.push((crate::gitops::merge_args(&d.numero.to_string(), "merge"), d.numero));
                        }
                    }
                    if !mesclado && visual::botao_secundario(ui, None, if aberto { "Fechar" } else { "Reabrir" }).clicked() {
                        acoes.push((det::args_fechar_ou_reabrir(d.numero, !aberto), d.numero));
                    }
                    if d.rascunho {
                        if visual::botao_secundario(ui, None, "Marcar como pronto").clicked() {
                            acoes.push((det::args_rascunho(d.numero, false), d.numero));
                        }
                    } else if aberto && visual::botao_secundario(ui, None, "Voltar para rascunho").clicked() {
                        acoes.push((det::args_rascunho(d.numero, true), d.numero));
                    }
                });
            });
        });

        // --- As abas.
        ui.add_space(espaco::L);
        let aba_atual = e.aba.unwrap_or(Aba::Resumo);
        let rotulos: Vec<&str> = det::ABAS.iter().map(|(_, r)| *r).collect();
        let atual = det::ABAS.iter().position(|(a, _)| *a == aba_atual).unwrap_or(0);
        if let Some(novo) = visual::segmentado_compacto(ui, "pr-abas", &rotulos, atual) {
            e.aba = Some(det::ABAS[novo].0);
        }
        ui.add_space(espaco::M);
        let aba = e.aba.unwrap_or(Aba::Resumo);
        visual::cartao(ui, |ui| {
            ui.spacing_mut().item_spacing.y = espaco::S;
            match aba {
                Aba::Resumo => resumo_do_pr(ui, &mut e, &d, &mut acoes, &mut abrir_outro),
                Aba::LinhaDoTempo => linha_do_tempo_do_pr(ui, &mut e, &d, &mut acoes),
                Aba::Codigo => codigo_do_pr(ui, &mut e, &d),
                Aba::Guia => guia_do_pr(ui, &d),
            }
        });
        ui.add_space(espaco::XL);
    });
    if !e.resultado.is_empty() {
        ui.label(RichText::new(e.resultado.clone()).font(font(12.5, "dm")).color(v.texto_2));
    }
    drop(e);
    for (a, n) in acoes {
        executar(estado, ui.ctx(), a, n);
    }
    for n in atualizar {
        reler_detalhe(estado, ui.ctx(), n);
    }
    if let Some(n) = abrir_outro {
        abrir_detalhe(estado, ui.ctx(), n);
    }
}

/// Um rótulo cinza de propriedade ("Etiquetas", "Revisores", "Base"), na coluna da esquerda do Resumo.
pub(super) fn rotulo_de_propriedade(ui: &mut Ui, texto: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(88.0, visual::medida::CHIP), Sense::hover());
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, texto, font(13.0, "dm"), c_visual().texto_2);
}

/// A aba Resumo: etiquetas, revisores, base, vínculo com a conversa, pilha, reações, detalhamento e a descrição.
pub(super) fn resumo_do_pr(ui: &mut Ui, e: &mut EstadoPr, d: &Detalhe, acoes: &mut Vec<(Vec<String>, u64)>, abrir_outro: &mut Option<u64>) {
    let v = c_visual();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        rotulo_de_propriedade(ui, "Etiquetas");
        for r in &d.rotulos {
            if visual::chip(ui, None, &format!("{r} ✕")).on_hover_text("Remover etiqueta").clicked() {
                acoes.push((det::args_rotulo(d.numero, r, false), d.numero));
            }
        }
        visual::campo(ui, &mut e.novo_rotulo, "Nova etiqueta", 130.0, false);
        if visual::chip(ui, Some(Icon::Plus), "Adicionar etiqueta").clicked() && !e.novo_rotulo.trim().is_empty() {
            acoes.push((det::args_rotulo(d.numero, e.novo_rotulo.trim(), true), d.numero));
            e.novo_rotulo.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        rotulo_de_propriedade(ui, "Revisores");
        for r in &d.revisores {
            if visual::chip(ui, None, &format!("{r} ✕")).on_hover_text("Remover revisor").clicked() {
                acoes.push((det::args_revisor(d.numero, r, false), d.numero));
            }
        }
        visual::campo(ui, &mut e.novo_revisor, "login", 110.0, false);
        if visual::chip(ui, Some(Icon::Plus), "Adicionar revisor").clicked() && !e.novo_revisor.trim().is_empty() {
            acoes.push((det::args_revisor(d.numero, e.novo_revisor.trim(), true), d.numero));
            e.novo_revisor.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        rotulo_de_propriedade(ui, "Base");
        visual::campo(ui, &mut e.nova_base, d.base.as_str(), 130.0, true);
        if visual::chip(ui, None, "Mudar base").clicked() {
            match det::args_base(d.numero, e.nova_base.trim()) {
                Ok(a) => {
                    acoes.push((a, d.numero));
                    e.nova_base.clear();
                }
                Err(m) => e.resultado = m,
            }
        }
        let ligado = e.vinculos.contains(&d.numero);
        if visual::chip_alternavel(ui, Some(Icon::Chat), if ligado { "Desligar da conversa" } else { "Ligar à conversa" }, ligado).clicked() {
            if ligado {
                e.vinculos.retain(|n| *n != d.numero);
            } else {
                e.vinculos.push(d.numero);
            }
            gravar_no_disco(e);
        }
    });
    let tuplas: Vec<(u64, String, String)> = e.lista.iter().map(|p| (p.numero, p.ramo.clone(), p.base.clone())).collect();
    let pilha = det::pilha(&tuplas, d.numero);
    if !pilha.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            rotulo_de_propriedade(ui, "Pilha");
            for n in &pilha {
                let rotulo = format!("#{n}");
                let r = if *n == d.numero { visual::chip_ligado(ui, None, &rotulo) } else { visual::chip(ui, None, &rotulo) };
                if r.clicked() && *n != d.numero {
                    *abrir_outro = Some(*n);
                }
            }
        });
    }
    crate::desktop::pr_graphql::barra_do_pr(ui, &e.cwd, d.numero, &d.reacoes); // ENCAIXE paridade-c: reagir ao PR (T3 PullRequestReactions)
    let partes = det::detalhamento(&d.arquivos);
    if !partes.is_empty() {
        ui.add_space(espaco::S);
        visual::divisor(ui);
        ui.add_space(espaco::S);
        ui.label(RichText::new("Detalhamento das mudanças").font(font(14.0, "medio")).color(v.texto));
        for (c, a, r) in partes {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}: +{a} −{r}", det::rotulo_categoria(c))).font(font(13.0, "dm")).color(v.texto_2));
            });
        }
    }
    ui.add_space(espaco::S);
    visual::divisor(ui);
    ui.add_space(espaco::S);
    if d.corpo.trim().is_empty() {
        ui.label(RichText::new("Sem descrição.").font(font(14.0, "dm")).color(v.texto_2));
    } else {
        // T3 #41073: a descrição é Markdown, e o link de arquivo abre na aba Arquivos pela raiz do repositório do PR.
        let mut link: Option<String> = None;
        crate::desktop::inicio::markdown(ui, &d.corpo, &mut |href: &str| link = Some(href.to_owned()));
        if let Some(href) = link {
            abrir_link_da_descricao(ui.ctx(), &e.cwd, &href);
        }
    }
}

/// A aba Linha do tempo: eventos, conversas de revisão e o campo de comentar/revisar.
pub(super) fn linha_do_tempo_do_pr(ui: &mut Ui, e: &mut EstadoPr, d: &Detalhe, acoes: &mut Vec<(Vec<String>, u64)>) {
    let v = c_visual();
    if d.eventos.is_empty() {
        ui.label(RichText::new("Nada na linha do tempo ainda.").font(font(14.0, "dm")).color(v.texto_2));
    }
    for ev in &d.eventos {
        let verbo = match ev.tipo {
            TipoEvento::Commit => "fez commit",
            TipoEvento::Comentario => "comentou",
            TipoEvento::Aprovou => "aprovou",
            TipoEvento::PediuMudancas => "pediu mudanças",
            TipoEvento::Revisou => "revisou",
        };
        crate::desktop::linha_de_autor(ui, RichText::new(format!("{} {verbo} · {}", ev.autor, ev.data.get(..10).unwrap_or(&ev.data))).font(font(12.5, "dm")).color(v.texto_2));
        if !ev.texto.trim().is_empty() {
            ui.add(egui::Label::new(RichText::new(&ev.texto).font(font(14.0, "dm")).color(v.texto)).wrap());
        }
        if ev.tipo == TipoEvento::Comentario {
            crate::desktop::pr_graphql::barra_do_comentario(ui, &e.cwd, d.numero, &ev.autor, &ev.data, &ev.reacoes); // ENCAIXE paridade-c
        } else if !ev.reacoes.is_empty() {
            ui.label(ev.reacoes.iter().map(|(em, n)| format!("{em} {n}")).collect::<Vec<_>>().join("  "));
        }
        ui.add_space(espaco::XS);
    }
    crate::desktop::pr_graphql::conversas_de_revisao(ui, &e.cwd, d.numero); // ENCAIXE paridade-c: resolver conversa (T3 PullRequestResolveThreadButton)
    visual::divisor(ui);
    ui.add(egui::TextEdit::multiline(&mut e.rascunho_comentario).hint_text("Comentar neste pull request").desired_rows(3).desired_width(f32::INFINITY));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        let corpo = e.rascunho_comentario.clone();
        if ui.add_enabled_ui(!corpo.trim().is_empty(), |ui| visual::botao_principal_em(ui, None, "Comentar", 32.0)).inner.clicked() {
            acoes.push((det::args_comentar(d.numero, &corpo), d.numero));
            e.rascunho_comentario.clear();
        }
        for (acao, rotulo) in [("approve", "Aprovar"), ("request-changes", "Pedir mudanças"), ("comment", "Enviar revisão")] {
            if visual::botao_secundario_em(ui, None, rotulo, 32.0).clicked() {
                match det::args_revisar(d.numero, acao, &corpo) {
                    Ok(a) => {
                        acoes.push((a, d.numero));
                        e.rascunho_comentario.clear();
                    }
                    Err(m) => e.resultado = m,
                }
            }
        }
    });
}

/// A aba Código: os arquivos com a caixa "Visto" e o diff de cada um.
pub(super) fn codigo_do_pr(ui: &mut Ui, e: &mut EstadoPr, d: &Detalhe) {
    let v = c_visual();
    let itens: Vec<(String, String)> = d.arquivos.iter().map(|a| (a.caminho.clone(), vistos::revisao(&format!("{}:{}:{}", a.caminho, a.adicoes, a.remocoes)))).collect();
    ui.label(RichText::new(format!("{} de {} arquivos vistos", e.vistos.contar(&itens), itens.len())).font(font(13.0, "dm")).color(v.texto_2));
    for (a, (caminho, rev)) in d.arquivos.iter().zip(&itens) {
        let estado_v = e.vistos.estado(caminho, rev);
        ui.horizontal(|ui| {
            let mut visto = estado_v == vistos::Estado::Visto;
            if ui.checkbox(&mut visto, "").on_hover_text("Marcar como visto").changed() {
                e.vistos.alternar(caminho, rev);
                gravar_no_disco(e);
            }
            ui.label(RichText::new(caminho).font(visual::mono(13.5)).color(v.texto));
            ui.label(RichText::new(format!("+{} −{}", a.adicoes, a.remocoes)).font(visual::mono(12.5)).color(v.texto_2));
            if estado_v == vistos::Estado::Obsoleto {
                visual::selo(ui, "Mudou depois de visto", false);
            }
        });
        crate::desktop::pr_diff_arquivo::diff_do_arquivo(ui, &e.cwd, d.numero, caminho); // ENCAIXE paridade-c: diff do arquivo do PR (T3 PullRequestCodeTab)
    }
}

/// A aba Guia: as paradas sugeridas para ler o PR.
pub(super) fn guia_do_pr(ui: &mut Ui, d: &Detalhe) {
    let v = c_visual();
    let paradas = det::guia(&d.arquivos);
    if paradas.is_empty() {
        ui.label(RichText::new("Sem arquivos para guiar.").font(font(14.0, "dm")).color(v.texto_2));
    }
    for (i, p) in paradas.iter().enumerate() {
        ui.label(RichText::new(format!("{}. {} (+{} −{})", i + 1, p.titulo, p.adicoes, p.remocoes)).font(font(14.0, "medio")).color(v.texto));
        for f in &p.arquivos {
            ui.label(RichText::new(f).font(visual::mono(13.0)).color(v.texto_2));
        }
    }
}
