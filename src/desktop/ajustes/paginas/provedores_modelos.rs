//! Ajustes › páginas Provedores (CLIs, contas, Modo rápido) e Modelos.

use super::*;

/// Configurações › Provedores no desenho do vídeo (q_093/q_095): um cartão com uma linha por CLI — logo em cinza, nome
/// e conta, a chave "Usar nas conversas novas" e o selo do estado ("Em uso" na pílula branca quando pronto) — e, no pé,
/// o "Modo rápido". Clicar na linha abre os detalhes (executável e versão anunciada), que antes ficavam sempre abertos,
/// um cartão por CLI. As contas do Claude vêm logo abaixo, no cartão delas.
pub(super) fn provedores(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes, travadas: &[String]) {
    section_title(ui, "Provedores", "Cada CLI: instalação, login, versão e atualização. Tudo local, sem conta na nuvem.");
    app.read_provider_versions(ui.ctx());
    let versions = app.provedores_versao.clone().unwrap_or_default();
    let aberto_id = egui::Id::new("ajustes-provedor-aberto");
    let mut aberto: Option<String> = ui.data(|d| d.get_temp(aberto_id)).flatten();
    let mut avisos = Vec::new();
    let destino_atual: Option<String> = match &app.target {
        Some(crate::threads::Target::Cli { label }) => Some(label.clone()),
        Some(crate::threads::Target::Agent { cli, .. }) => Some(cli.clone()),
        _ => None,
    };
    grupo(ui, |ui, l| {
        for cli in harness::CLIS {
            let found = app.harnesses.iter().find(|h| h.label == cli).and_then(|h| match &h.delivery {
                harness::Delivery::Cli { exe, .. } => Some(exe.display().to_string()),
                _ => None,
            });
            let account = app.provider_account(cli);
            let instalado = found.is_some();
            let autenticado = account == "conta lida neste computador";
            let ligado = !p.extras.provedores_desligados.iter().any(|n| n == cli);
            let vista = nucleo::VistaProvedor { ligado, instalado, autenticado, driver: cli, conta: &account };
            let (titulo_status, detalhe_status) = nucleo::resumo_do_provedor(&vista);
            let versao = versions.get(cli).map(|s| s.as_str()).unwrap_or(if instalado { "lendo a versão…" } else { "" });
            let anunciada = p.extras.versoes_anunciadas.get(cli).cloned().unwrap_or_default();
            if let Some(texto) = nucleo::texto_de_atualizacao(cli, versao, &anunciada) {
                avisos.push(texto);
            }
            let detalhe = if versao.is_empty() { detalhe_status } else { format!("{detalhe_status} · {versao}") };
            // "Em uso" (a pílula branca do vídeo) é o CLI das conversas novas, pronto para rodar; os outros dizem o estado.
            let em_uso = ligado && instalado && autenticado && destino_atual.as_deref() == Some(cli);
            let selo = if em_uso { "Em uso" } else { titulo_status };
            let mut ativo = ligado;
            let esta_aberto = aberto.as_deref() == Some(cli);
            if linha_de_provedor(ui, l, cli, &detalhe, selo, em_uso, esta_aberto, &mut ativo) {
                aberto = if esta_aberto { None } else { Some(cli.to_owned()) };
            }
            if ativo != ligado && nucleo::pode_alterar(travadas, "provedores") {
                if ativo {
                    p.extras.provedores_desligados.retain(|n| n != cli);
                } else if !p.extras.provedores_desligados.iter().any(|n| n == cli) {
                    p.extras.provedores_desligados.push(cli.to_owned());
                }
            }
            if !esta_aberto {
                continue;
            }
            let caminho = found.clone().unwrap_or_else(|| "Sem executável. Informe o caminho abaixo.".into());
            linha_pilha(ui, l, "Executável", &caminho, |ui| {
                let id = egui::Id::new(("provedor-caminho", cli));
                let mut draft: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| p.exe_paths.get(cli).cloned().unwrap_or_default());
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut draft).hint_text(dica("caminho do executável")).desired_width(380.0));
                    if secondary(ui, "Usar este caminho").clicked() && !draft.trim().is_empty() {
                        p.exe_paths.insert(cli.to_owned(), draft.trim().to_owned());
                    }
                    if p.exe_paths.contains_key(cli) && secondary(ui, "Voltar ao encontrado").clicked() {
                        p.exe_paths.remove(cli);
                        draft.clear();
                    }
                });
                if let Some(path) = p.exe_paths.get(cli) {
                    let existe = std::path::Path::new(path).is_file();
                    let note = if existe { "Caminho escolhido por você." } else { "Esse arquivo não existe; o Rizoma ignora o caminho." };
                    ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(if existe { c_muted() } else { c_perigo() }));
                }
                ui.data_mut(|d| d.insert_temp(id, draft));
            });
            let anuncio_id = egui::Id::new(("provedor-anuncio", cli));
            let mut anuncio: String = ui.data_mut(|d| d.get_temp(anuncio_id)).unwrap_or_else(|| anunciada.clone());
            linha_pilha(ui, l, "Versão anunciada", "Cole a versão nova para o Rizoma avisar. Sem rede.", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut anuncio).hint_text(dica("ex.: 1.4.0")).desired_width(160.0));
                    if secondary(ui, "Comparar versão").clicked() {
                        if anuncio.trim().is_empty() {
                            p.extras.versoes_anunciadas.remove(cli);
                        } else {
                            p.extras.versoes_anunciadas.insert(cli.to_owned(), anuncio.trim().to_owned());
                        }
                    }
                });
            });
            ui.data_mut(|d| d.insert_temp(anuncio_id, anuncio));
        }
        // O "Modo rápido" do vídeo: o mesmo ajuste do seletor de modelo (`modo_rapido_ui`), aqui à vista.
        linha_modo_rapido(ui, l, &mut p.extras.modo_rapido);
    });
    ui.data_mut(|d| d.insert_temp(aberto_id, aberto));
    // v0.2.1: as contas do Claude moraram na gaveta de Uso; agora ficam aqui, como as contas do T3 em Provedores.
    grupo(ui, |ui, _| {
        Frame::new().inner_margin(margem(espaco::L + espaco::XS, espaco::M)).show(ui, |ui| {
            let selecionada = app.current_account();
            app.accounts_list(ui, &selecionada);
        });
    });
    if !avisos.is_empty() {
        section_title(ui, "Atualizações", "Um CLI instalado está atrás da versão que você anotou.");
        for texto in avisos {
            ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink()));
        }
    }
}

/// Uma linha de provedor (q_095): logo cinza de 26, nome 15/500 e a conta em texto 2; à direita o selo do estado, a
/// chave "Usar nas conversas novas" (rótulo `Usar {cli}`) e a seta dos detalhes. Devolve `true` quando a linha foi
/// clicada (abrir ou fechar os detalhes).
#[allow(clippy::too_many_arguments)]
pub(super) fn linha_de_provedor(ui: &mut Ui, l: &mut super::super::Linhas, cli: &str, detalhe: &str, selo: &str, em_uso: bool, aberto: bool, ativo: &mut bool) -> bool {
    super::super::linha_corpo(ui, l, |ui| {
        let v = crate::tema::c_visual();
        let (rect, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, cli));
        let logo = crate::ecosystem::harness_logo(cli);
        visual::logo_cinza(ui.painter(), logo, Rect::from_min_size(pos2(rect.left(), rect.center().y - 13.0), Vec2::splat(26.0)), 1.0);
        // A direita: seta, chave e selo, da borda para dentro.
        let mut direita = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
        direita.spacing_mut().item_spacing.x = espaco::M;
        let (seta, _) = direita.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        let giro = motion::toggle(ui.ctx(), resposta.id.with("seta"), aberto, estado::TRANSICAO);
        icon(direita.painter(), seta, if giro > 0.5 { Icon::ChevronDown } else { Icon::ChevronRight }, v.texto_3);
        super::super::chave(&mut direita, ativo, &format!("Usar {cli}")).on_hover_text("Usar nas conversas novas");
        visual::selo(&mut direita, selo, em_uso);
        let limite = direita.min_rect().left() - espaco::L;
        let x = rect.left() + 26.0 + 14.0;
        let largura = (limite - x).max(60.0);
        let nome = ui.painter().layout_no_wrap(cli.to_owned(), font(tipo::LEITURA, "medio"), v.texto);
        let conta = ui.painter().layout(detalhe.to_owned(), font(tipo::CONTROLE, "dm"), v.texto_2, largura);
        let alto = nome.size().y + 2.0 + conta.size().y.min(18.0);
        let topo = rect.center().y - alto / 2.0;
        let pintor = ui.painter().with_clip_rect(Rect::from_min_max(pos2(x, rect.top()), pos2(limite, rect.bottom())));
        pintor.galley(pos2(x, topo), nome.clone(), v.texto);
        pintor.galley(pos2(x, topo + nome.size().y + 2.0), conta, v.texto_2);
        resposta.clicked()
    })
}

/// A linha "Modo rápido" do vídeo: ícone de medidor, título e a frase, e o interruptor.
pub(super) fn linha_modo_rapido(ui: &mut Ui, l: &mut super::super::Linhas, ligado: &mut bool) {
    super::super::linha_corpo(ui, l, |ui| {
        let v = crate::tema::c_visual();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let (r, _) = ui.allocate_exact_size(vec2(26.0, 40.0), Sense::hover());
            icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(19.0)), Icon::Gauge, v.texto);
            let texto = (ui.available_width() - super::super::CHAVE.x - espaco::XXL).max(120.0);
            ui.vertical(|ui| {
                ui.set_width(texto);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("Modo rápido").font(font(tipo::LEITURA, "medio")).color(v.texto));
                ui.add(egui::Label::new(RichText::new("Vale para todo o Rizoma, nos modelos do Claude que oferecem.").size(tipo::CONTROLE).color(v.texto_2)).wrap());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                super::super::chave(ui, ligado, "Modo rápido");
            });
        });
    });
}

pub(super) fn modelos(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Modelos", "Ordem, favoritos, modelos escondidos e um modelo seu. O seletor da conversa usa esta ordem.");
    let cli_names: Vec<String> = app.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
    grupo(ui, |ui, l| {
        let mut clis: Vec<String> = cli_names.clone();
        for k in p.models.keys() {
            if !clis.contains(k) {
                clis.push(k.clone());
            }
        }
        clis.sort();
        if clis.is_empty() {
            linha_pilha(ui, l, "Modelo por CLI", "Os modelos aparecem depois que o Início lê cada CLI.", |_| {});
        }
        for cli in clis {
            let ids: Vec<String> = app.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
            let current = p.models.get(&cli).cloned().unwrap_or_default();
            linha_controle(ui, l, &format!("Modelo · {cli}"), "", 220.0, |ui| {
                let shown = if current.is_empty() { "Padrão do CLI".to_owned() } else { crate::ecosystem::pretty(&current) };
                egui::ComboBox::from_id_salt(("ajuste-modelo", &cli)).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_empty(), "Padrão do CLI").clicked() {
                        p.models.remove(&cli);
                    }
                    for id in &ids {
                        if ui.selectable_label(&current == id, crate::ecosystem::pretty(id)).clicked() {
                            p.models.insert(cli.clone(), id.clone());
                        }
                    }
                    for id in &p.extras.modelos_custom {
                        if ui.selectable_label(&current == id, crate::ecosystem::pretty(id)).clicked() {
                            p.models.insert(cli.clone(), id.clone());
                        }
                    }
                });
            });
        }
    });

    section_title(ui, "Ordem e favoritos", "Favoritos sobem. Subir e descer valem no seletor.");
    let mut mutacoes: Vec<(String, String, bool)> = Vec::new();
    let mut favoritar: Vec<String> = Vec::new();
    grupo(ui, |ui, l| {
        let mut any = false;
        for cli in &cli_names {
            let Some(catalog) = app.t3.catalog(cli) else { continue };
            let ordem = p.extras.ordem_modelos.get(cli).cloned().unwrap_or_else(|| catalog.models.iter().map(|m| m.id.clone()).collect());
            let ordenados = nucleo::agrupar_ids(&ordem, &ordem, &p.extras.favoritos, true);
            for id in ordenados {
                let Some(model) = catalog.models.iter().find(|m| m.id == id) else { continue };
                any = true;
                let fav = p.extras.favoritos.iter().any(|f| f == &model.id);
                let nome = format!("{} · {}", cli, model.label);
                let nota = if fav { "Favorito" } else { "" };
                linha_controle(ui, l, &nome, nota, 210.0, |ui| {
                    if small_btn(ui, "Subir").clicked() {
                        mutacoes.push((cli.clone(), model.id.clone(), true));
                    }
                    if small_btn(ui, "Descer").clicked() {
                        mutacoes.push((cli.clone(), model.id.clone(), false));
                    }
                    if small_btn(ui, if fav { "Tirar" } else { "Fixar" }).clicked() {
                        favoritar.push(model.id.clone());
                    }
                });
            }
        }
        if !any {
            linha_pilha(ui, l, "Nenhum modelo lido ainda", "Abra o Início para o Rizoma ler cada CLI.", |_| {});
        }
    });
    for (cli, id, subir) in mutacoes {
        let catalog_ids: Vec<String> = app.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
        let ordem = p.extras.ordem_modelos.entry(cli).or_default();
        if ordem.is_empty() {
            ordem.extend(catalog_ids);
        }
        nucleo::mover_na_ordem(ordem, &id, subir);
    }
    for id in favoritar {
        if let Some(i) = p.extras.favoritos.iter().position(|f| f == &id) {
            p.extras.favoritos.remove(i);
        } else {
            p.extras.favoritos.push(id);
        }
    }

    section_title(ui, "No seletor", "Desligar esconde o modelo. O que a conversa já usa continua aparecendo.");
    grupo(ui, |ui, l| {
        let mut any = false;
        for cli in &cli_names {
            let Some(catalog) = app.t3.catalog(cli) else { continue };
            for model in &catalog.models {
                any = true;
                let mut shown = !p.hidden_models.contains(&model.id);
                let nome = format!("{} · {}", cli, model.label);
                linha_chave(ui, l, &nome, "", &nome, &mut shown);
                if shown == p.hidden_models.contains(&model.id) {
                    if shown {
                        p.hidden_models.retain(|m| m != &model.id);
                    } else {
                        p.hidden_models.push(model.id.clone());
                    }
                }
            }
        }
        if !any {
            linha_pilha(ui, l, "Nenhum modelo lido ainda", "Os modelos aparecem aqui depois que o Início lê cada CLI.", |_| {});
        }
    });

    section_title(ui, "Modelo seu", "Um id que o CLI aceita e o catálogo ainda não listou.");
    grupo(ui, |ui, l| {
        let id = egui::Id::new("modelo-custom");
        let mut draft: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        linha_pilha(ui, l, "Adicionar", "Entra na lista de padrões e no seletor.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut draft).hint_text(dica("ex.: claude-opus-5")).desired_width(240.0));
                if secondary(ui, "Adicionar modelo").clicked() && !draft.trim().is_empty() {
                    let nome = draft.trim().to_owned();
                    if !p.extras.modelos_custom.iter().any(|m| m == &nome) {
                        p.extras.modelos_custom.push(nome);
                    }
                    draft.clear();
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(id, draft));
        let mut remover = None;
        for modelo in &p.extras.modelos_custom {
            linha_controle(ui, l, modelo, "Modelo informado por você.", 100.0, |ui| {
                if small_btn(ui, "Remover").clicked() {
                    remover = Some(modelo.clone());
                }
            });
        }
        if let Some(modelo) = remover {
            p.extras.modelos_custom.retain(|m| m != &modelo);
        }
    });
}
