//! Tela "Configurações" (as settings do T3 Code, `apps/web` settings, adaptadas): aparência com tema escuro (padrão),
//! claro ou do sistema, a voz (modelos locais do ditado, em `ditado.rs`), os padrões das conversas novas (modo, acesso, esforço, modelo por CLI) e os atalhos.
//! Tudo grava em arquivos locais do Rizoma (`padroes.json`, `atalhos.json`), sem servidor nem conta.

use super::*;
use super::paineis::section_title;
use crate::padroes;

pub(super) const EFFORTS: [(&str, &str); 5] = [("low", "Baixo"), ("medium", "Médio"), ("high", "Alto"), ("xhigh", "Muito alto"), ("max", "Máximo")];

fn mode_label(id: &str) -> &'static str {
    match id {
        "talk" => "Conversar",
        "plan" => "Planejar",
        _ => "Criar",
    }
}

fn access_label(id: &str) -> &'static str {
    match id {
        "read" => "Só leitura",
        "edit" => "Editar",
        "approve" => "Pedir aprovação",
        _ => "Acesso total",
    }
}

/// Texto de exemplo de um campo vazio, em cinza. Sem cor própria, o `override_text_color` do tema pintava a dica com a
/// tinta do texto e ela parecia um valor já preenchido (no escuro, branco).
fn dica(texto: &str) -> RichText {
    RichText::new(texto).color(c_muted())
}

/// Contador de linhas de um [`grupo`]: da segunda em diante cada linha abre com um fio.
pub(super) struct Linhas(usize);

/// Grupo de ajustes (`SettingsGroup` do T3): um cartão de borda fina, raio de 12 px e sem folga própria; as linhas
/// ([`linha_controle`], [`linha_pilha`], [`linha_chave`]) levam a folga de 16 × 12 e são separadas por um fio.
pub(super) fn grupo(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut Linhas)) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CARTAO).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui, &mut Linhas(0));
    });
    ui.add_space(espaco::S);
}

/// O corpo de uma linha (`SettingsRow`): fio em cima (menos na primeira) e folga de `px-4 py-3`.
fn linha_corpo<R>(ui: &mut Ui, linhas: &mut Linhas, add: impl FnOnce(&mut Ui) -> R) -> R {
    if linhas.0 > 0 {
        let topo = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), topo, Stroke::new(1.0_f32, c_line().gamma_multiply(0.8)));
    }
    linhas.0 += 1;
    Frame::new()
        .inner_margin(margem(espaco::L, espaco::M))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = espaco::XS;
            add(ui)
        })
        .inner
}

/// Título (14, negrito) e descrição (12,5, cinza) de uma linha.
fn titulo_e_descricao(ui: &mut Ui, titulo: &str, descricao: &str) {
    ui.add(egui::Label::new(bold(titulo, tipo::CORPO, c_ink())).wrap());
    if !descricao.is_empty() {
        ui.add(egui::Label::new(RichText::new(descricao).size(tipo::SECUNDARIO).color(c_muted())).wrap());
    }
}

/// Texto desenhado direto no pintor, sem nó de acessibilidade: o rótulo de uma chave é o da própria chave.
fn texto_mudo(ui: &mut Ui, texto: &str, fonte: FontId, cor: Color32, largura: f32) {
    let galley = ui.painter().layout(texto.to_owned(), fonte, cor, largura);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, cor);
}

/// Janela estreita demais para texto e controle lado a lado: o controle desce para baixo do texto (como o T3 abaixo
/// de 32 rem).
const LARGURA_LADO_A_LADO: f32 = 460.0;

/// Linha com o texto à esquerda e um controle de `largura` px à direita, centrado na vertical.
pub(super) fn linha_controle(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, largura: f32, controle: impl FnOnce(&mut Ui)) {
    linha_corpo(ui, linhas, |ui| {
        let total = ui.available_width();
        if total < LARGURA_LADO_A_LADO {
            titulo_e_descricao(ui, titulo, descricao);
            ui.add_space(espaco::XS);
            ui.horizontal(controle);
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::XXL;
            ui.vertical(|ui| {
                ui.set_width((total - largura - espaco::XXL).max(120.0));
                ui.spacing_mut().item_spacing.y = espaco::XS;
                titulo_e_descricao(ui, titulo, descricao);
            });
            ui.allocate_ui_with_layout(vec2(largura, altura::CONTROLE), Layout::right_to_left(Align::Center), controle);
        });
    });
}

/// Linha com o texto em cima e o controle (seletores, campos) embaixo, na largura toda.
pub(super) fn linha_pilha(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, controle: impl FnOnce(&mut Ui)) {
    linha_corpo(ui, linhas, |ui| {
        titulo_e_descricao(ui, titulo, descricao);
        ui.add_space(espaco::XS);
        controle(ui);
    });
}

/// Linha de uma chave (`Switch` do T3). O rótulo de acessibilidade é `rotulo`, o que os testes de interface procuram.
pub(super) fn linha_chave(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, rotulo: &str, valor: &mut bool) {
    linha_corpo(ui, linhas, |ui| {
        let total = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::XXL;
            let texto = (total - CHAVE.x - espaco::XXL).max(120.0);
            ui.vertical(|ui| {
                ui.set_width(texto);
                ui.spacing_mut().item_spacing.y = espaco::XS;
                texto_mudo(ui, titulo, font(tipo::CORPO, "dm-bold"), c_ink(), texto);
                if !descricao.is_empty() {
                    texto_mudo(ui, descricao, font(tipo::SECUNDARIO, "dm"), c_muted(), texto);
                }
            });
            ui.allocate_ui_with_layout(vec2(CHAVE.x, altura::CONTROLE), Layout::right_to_left(Align::Center), |ui| {
                chave(ui, valor, rotulo);
            });
        });
    });
}

/// Tamanho da chave: o `Switch` do T3 em `sm:` (polegar de 16 px, trilho de 30 × 18 px).
pub(super) const CHAVE: Vec2 = vec2(30.0, 18.0);

/// A chave liga/desliga: trilho menta quando ligada, neutro quando desligada, polegar que desliza.
pub(super) fn chave(ui: &mut Ui, valor: &mut bool, rotulo: &str) -> egui::Response {
    let (rect, mut resposta) = ui.allocate_exact_size(CHAVE, Sense::click());
    if resposta.clicked() {
        *valor = !*valor;
        resposta.mark_changed();
    }
    let ligada = *valor;
    resposta.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, ligada, rotulo));
    let t = motion::toggle(ui.ctx(), resposta.id.with("chave"), ligada, 0.2);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("chave-h"), resposta.hovered(), estado::TRANSICAO);
    let desligada = mix(c_line(), c_ink(), 0.12 + 0.08 * hover);
    ui.painter().rect_filled(rect, 255, mix(desligada, c_destaque(), t));
    if resposta.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 255, Stroke::new(2.0_f32, c_foco()), egui::StrokeKind::Outside);
    }
    let polegar = CHAVE.y - 4.0;
    let x = egui::lerp(rect.left() + 2.0 + polegar / 2.0..=rect.right() - 2.0 - polegar / 2.0, t);
    let cor = if ligada || !crate::tema::escuro() { c_paper() } else { c_muted() };
    ui.painter().circle_filled(pos2(x, rect.center().y), polegar / 2.0, cor);
    resposta
}

impl Desktop {
    pub(super) fn settings_page(&mut self, ui: &mut Ui) {
        // Formulário: coluna de leitura (o "readable" do T3), não a largura inteira da janela.
        masthead_em(ui, largura::LEITURA, "Configurações", "", "Aparência, padrões das conversas novas e atalhos. Tudo fica em arquivos locais do Rizoma.", Some(gravuras::Placa::Busto));
        content_em(ui, largura::LEITURA, |ui| {
            let mut p = self.padroes();
            let before = p.clone();
            let cli_names: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();

            section_title(ui, "Aparência", "Tema do Rizoma. “Sistema” acompanha o claro ou escuro do Windows.");
            grupo(ui, |ui, l| {
                linha_pilha(ui, l, "Tema", "Escuro é o padrão.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for mode in crate::tema::MODOS {
                            if chip(ui, crate::tema::rotulo(mode), p.theme == mode).clicked() {
                                p.theme = mode.to_owned();
                            }
                        }
                    });
                });
                // v0.1.5: a abertura (`entrada.rs`); sem animação ou com menos movimento no Windows, ela não roda.
                linha_chave(ui, l, "Abertura animada ao abrir o Rizoma", "Um clique ou tecla pula. Sem animação ou com menos movimento no Windows, ela não roda.", "Abertura animada ao abrir o Rizoma (um clique ou tecla pula)", &mut p.abertura);
                // v0.1.6: o movimento do app inteiro (`movimento.rs`); ligada, tudo vai direto ao estado final.
                linha_chave(ui, l, "Reduzir movimento", "Painéis, páginas, botões e rolagem vão direto ao lugar, sem animar. A abertura também não roda.", "Reduzir movimento", &mut p.reduzir_movimento);
            });

            section_title(ui, "Notificações", "Aviso do Windows. Com “só em segundo plano”, a janela em primeiro plano não avisa.");
            grupo(ui, |ui, l| {
                linha_chave(ui, l, "Quando um turno terminar", "", "Quando um turno terminar", &mut p.notify.terminou);
                linha_chave(ui, l, "Quando uma conversa pedir aprovação", "", "Quando uma conversa pedir aprovação", &mut p.notify.aprovacao);
                linha_chave(ui, l, "Quando um turno falhar", "", "Quando um turno falhar", &mut p.notify.falhou);
                linha_chave(ui, l, "Só com o app em segundo plano", "", "Só com o app em segundo plano", &mut p.notify.so_em_segundo_plano);
            });

            section_title(ui, "Provedores", "Cada CLI: se está instalado, a versão, a conta lida e o executável. Troque o caminho se o Rizoma achou o errado.");
            self.read_provider_versions(ui.ctx());
            let versions = self.provedores_versao.clone().unwrap_or_default();
            for cli in harness::CLIS {
                let found = self.harnesses.iter().find(|h| h.label == cli).and_then(|h| match &h.delivery {
                    harness::Delivery::Cli { exe, .. } => Some(exe.display().to_string()),
                    _ => None,
                });
                let account = self.provider_account(cli);
                let detalhe = if found.is_some() {
                    let version = match versions.get(cli) {
                        Some(v) if !v.is_empty() => v.to_string(),
                        Some(_) => "versão não informada".to_owned(),
                        None => "lendo a versão…".to_owned(),
                    };
                    format!("{version} · Conta: {account}")
                } else {
                    format!("Conta: {account}")
                };
                grupo(ui, |ui, l| {
                    linha_controle(ui, l, cli, &detalhe, 110.0, |ui| {
                        tag(ui, if found.is_some() { "instalado" } else { "não encontrado" }, if found.is_some() { c_destaque().gamma_multiply(0.55) } else { c_perigo().gamma_multiply(0.28) }, DEEP);
                    });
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
                            ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(if existe { c_sucesso() } else { c_perigo() }));
                        }
                        ui.data_mut(|d| d.insert_temp(id, draft));
                    });
                });
            }

            section_title(ui, "Destino padrão", "Para onde vai a conversa nova. O Início continua deixando trocar a cada conversa.");
            grupo(ui, |ui, l| {
                let mut labels: Vec<String> = self.harnesses.iter().filter(|h| inicio::provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
                labels.sort();
                linha_pilha(ui, l, "Conversa nova", "O primeiro CLI instalado ou um CLI fixo.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if chip(ui, "Primeiro instalado", p.default_target.is_empty()).clicked() {
                            p.default_target.clear();
                        }
                        for label in &labels {
                            if chip(ui, label, &p.default_target == label).clicked() {
                                p.default_target = label.clone();
                            }
                        }
                    });
                });
            });

            section_title(ui, "Padrões das conversas novas", "Valem para toda conversa nova e mudam quando você escolhe outra coisa no Início.");
            grupo(ui, |ui, l| {
                linha_pilha(ui, l, "Modo", "O que o agente faz por padrão.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for id in padroes::MODES {
                            if chip(ui, mode_label(id), p.mode == id).clicked() {
                                p.mode = id.to_owned();
                            }
                        }
                    });
                });
                linha_pilha(ui, l, "Acesso", "O que o agente pode tocar na sua pasta.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for id in padroes::ACCESS {
                            if chip(ui, access_label(id), p.access == id).clicked() {
                                p.access = id.to_owned();
                            }
                        }
                    });
                });
                linha_pilha(ui, l, "Esforço", "Quanto o modelo raciocina antes de responder.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in EFFORTS {
                            if chip(ui, label, p.effort == id).on_hover_text(effort_hint(id)).clicked() {
                                p.effort = id.to_owned();
                            }
                        }
                    });
                });
                let mut clis: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
                for k in p.models.keys() {
                    if !clis.contains(k) {
                        clis.push(k.clone());
                    }
                }
                clis.sort();
                if clis.is_empty() {
                    linha_pilha(ui, l, "Modelo por CLI", "Os modelos de cada CLI aparecem aqui depois que você abre o Início.", |_| {});
                }
                for cli in clis {
                    let ids: Vec<String> = self.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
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
                        });
                    });
                }
            });

            section_title(ui, "Uso", "Preços personalizados (US$ por milhão de tokens) valem sobre a tabela na página Uso; modelos escondidos saem do seletor.");
            grupo(ui, |ui, l| {
                let mut remove = None;
                for (model, [input, output]) in p.prices.iter_mut() {
                    linha_controle(ui, l, model, "Preço personalizado, US$ por milhão de tokens.", 340.0, |ui| {
                        if small_btn(ui, "Remover").clicked() {
                            remove = Some(model.clone());
                        }
                        ui.add(egui::DragValue::new(output).speed(0.05).range(0.0..=10_000.0).prefix("saída US$ "));
                        ui.add(egui::DragValue::new(input).speed(0.05).range(0.0..=10_000.0).prefix("entrada US$ "));
                    });
                }
                if let Some(model) = remove {
                    p.prices.remove(&model);
                }
                let draft_id = egui::Id::new("preco-novo");
                let mut draft: (String, f64, f64) = ui.data_mut(|d| d.get_temp(draft_id).unwrap_or_default());
                linha_pilha(ui, l, "Preços personalizados", "Informe o modelo e o preço de entrada e de saída.", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut draft.0).hint_text(dica("modelo, ex.: claude-opus-5")).desired_width(220.0));
                        ui.add(egui::DragValue::new(&mut draft.1).speed(0.05).range(0.0..=10_000.0).prefix("entrada US$ "));
                        ui.add(egui::DragValue::new(&mut draft.2).speed(0.05).range(0.0..=10_000.0).prefix("saída US$ "));
                        if secondary(ui, "Adicionar preço").clicked() && !draft.0.trim().is_empty() {
                            p.prices.insert(draft.0.trim().to_owned(), [draft.1, draft.2]);
                            draft = Default::default();
                        }
                    });
                });
                ui.data_mut(|d| d.insert_temp(draft_id, draft));
            });
            ui.label(bold("Modelos no seletor", tipo::CORPO, c_ink()));
            grupo(ui, |ui, l| {
                let mut any = false;
                for cli in &cli_names {
                    let Some(catalog) = self.t3.catalog(cli) else { continue };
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

            // ENCAIXE o-voz-ui: a seção Voz (agora com Entrada, Transcrição, Dicionário e Limpeza, como a página Voice do T3)
            // vem depois dos padrões das conversas, para não empurrar as seções curtas para o fim da página.
            self.secao_voz(ui, &mut p);

            section_title(ui, "Atalhos de teclado", "Os mesmos comandos do T3 Code; troque a tecla de cada um.");
            grupo(ui, |ui, l| {
                linha_controle(ui, l, "Atalhos", "Cada comando tem a sua tecla.", 140.0, |ui| {
                    if secondary(ui, "Editar atalhos…").clicked() {
                        self.t3.keys_open = true;
                    }
                });
            });

            section_title(ui, "Esta máquina", "Onde ficam os arquivos que esta tela grava.");
            grupo(ui, |ui, l| {
                let dir = self.local.as_ref().map(|l| l.data_path("padroes.json").display().to_string()).unwrap_or_else(|| "sem pasta local nesta sessão".into());
                linha_pilha(ui, l, "Padrões e aparência", &dir, |_| {});
            });

            if p != before {
                let paths_changed = p.exe_paths != before.exe_paths;
                let p_paths = p.exe_paths.clone();
                self.save_padroes(p);
                if self.current.is_none() {
                    self.apply_padroes();
                }
                self.apply_custom_prices();
                if paths_changed {
                    self.reload_harnesses(ui.ctx(), p_paths);
                }
                ui.ctx().request_repaint();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_in_settings(w: f32, h: f32) -> egui_kittest::Harness<'static, Desktop> {
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Settings;
            app
        });
        harness.run_steps(6);
        harness
    }

    #[test]
    fn configuracoes_mostram_tema_e_padroes_e_trocam_o_tema() {
        use egui_kittest::kittest::Queryable;
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(false);
        let mut h = app_in_settings(1280.0, 4000.0);
        for label in ["Claro", "Escuro", "Sistema", "Conversar", "Planejar", "Criar", "Só leitura", "Acesso total", "Médio"] {
            assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
        }
        h.get_by_label("Escuro").click();
        h.run_steps(4);
        assert_eq!(h.state_mut().theme_mode(), "dark");
        assert!(crate::tema::escuro(), "escolher Escuro aplica a paleta escura");
        h.get_by_label("Claro").click();
        h.run_steps(4);
        assert!(!crate::tema::escuro());
        h.get_by_label("Planejar").click();
        h.run_steps(3);
        assert_eq!(h.state_mut().padroes().mode, "plan");
        crate::tema::definir_escuro(false);
    }

    // Bug original: a dica dos campos vazios saía na cor do texto (branca no escuro) e parecia um caminho preenchido.
    #[test]
    fn dica_de_campo_vazio_sai_em_cinza() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(true);
        let ctx = egui::Context::default();
        let style = ctx.style();
        let job = egui::WidgetText::from(dica("caminho do executável")).into_layout_job(&style, egui::FontSelection::Default, Align::LEFT);
        assert_eq!(job.sections[0].format.color, crate::tema::ESCURA.muted);
        crate::tema::definir_escuro(false);
    }

    // Bug original: com `override_text_color`, a dica de todo campo vazio do app (paleta, buscas, caminhos) saía branca
    // no escuro, como se o campo estivesse preenchido.
    #[test]
    fn dicas_de_todos_os_campos_saem_cinza_nos_dois_temas() {
        for (escuro, paleta) in [(true, crate::tema::ESCURA), (false, crate::tema::CLARA)] {
            let visuals = super::super::visuals_for(escuro);
            let ctx = egui::Context::default();
            ctx.set_visuals(visuals.clone());
            let job = egui::WidgetText::from("Buscar comandos…").into_layout_job(&ctx.style(), egui::FontSelection::Default, Align::LEFT);
            assert_eq!(job.sections[0].format.color, Color32::PLACEHOLDER, "a dica pega a cor de dica do TextEdit");
            assert_eq!(visuals.weak_text_color(), paleta.muted);
            assert_eq!(visuals.text_color(), paleta.ink, "o texto comum continua na tinta do tema");
            assert_eq!(visuals.widgets.inactive.text_color(), paleta.ink);
        }
    }

    #[test]
    fn configuracoes_cabem_na_janela_pequena() {
        use egui_kittest::kittest::Queryable;
        for (w, hgt) in [(1280.0_f32, 850.0_f32), (860.0, 620.0)] {
            let h = app_in_settings(w, hgt);
            let rects: Vec<_> = h.get_all_by_label_contains("Acesso").map(|n| n.rect()).collect();
            assert!(!rects.is_empty() && rects.iter().all(|r| r.max.x <= w + 0.5), "fora da janela {w}: {rects:?}");
        }
    }
}

#[cfg(test)]
mod tests_uso {
    use crate::ledger::{Prices, Tokens};
    use crate::padroes::{Padroes, is_hidden};

    #[test]
    fn preco_personalizado_vale_sobre_a_tabela() {
        let mut prices = Prices::from_litellm(r#"{"modelo-x":{"input_cost_per_token":0.000003,"output_cost_per_token":0.000015}}"#);
        let tokens = Tokens { uncached: 1_000_000, output: 1_000_000, ..Default::default() };
        assert!((prices.cost("modelo-x", &tokens).unwrap() - 18.0).abs() < 1e-9);
        prices.set_custom("modelo-x", 1.0, 2.0);
        assert!((prices.cost("modelo-x", &tokens).unwrap() - 3.0).abs() < 1e-9);
        prices.set_custom("so-meu", 5.0, 10.0);
        assert!(prices.cost("so-meu", &tokens).is_some(), "modelo fora da tabela passa a ter preço");
    }

    #[test]
    fn precos_e_modelos_escondidos_sobrevivem_ao_arquivo_e_lixo_e_descartado() {
        let raw = r#"{"prices":{"a":[1.0,2.0],"":[1.0,1.0],"b":[-1.0,2.0]},"hidden_models":["x","x"," ","y"]}"#;
        let p: Padroes = serde_json::from_str(raw).unwrap();
        let p = p.normalized();
        assert_eq!(p.prices.len(), 1);
        assert_eq!(p.hidden_models, ["x", "y"]);
        assert_eq!(p.theme, "dark", "v0.1.3: sem tema gravado, o padrão é o escuro");
        assert!(is_hidden(&p.hidden_models, "x", "z"));
        assert!(!is_hidden(&p.hidden_models, "x", "x"), "o modelo da conversa nunca some");
        assert!(!is_hidden(&p.hidden_models, "w", "z"));
    }
}

#[cfg(test)]
mod tests_provedores {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn caminho_escolhido_a_mao_troca_o_achado_e_cria_o_que_faltava() {
        let dir = std::env::temp_dir().join(format!("rizoma-provedores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("meu-gemini.exe");
        std::fs::write(&exe, "x").unwrap();
        let achado = harness::Harness { label: "Claude Code".into(), delivery: harness::Delivery::Cli { exe: "C:/antigo/claude.exe".into(), style: harness::Style::Claude } };
        let mut list = vec![achado];
        let mut overrides = BTreeMap::new();
        overrides.insert("Gemini CLI".to_owned(), exe.display().to_string());
        overrides.insert("Claude Code".to_owned(), exe.display().to_string());
        overrides.insert("Grok CLI".to_owned(), dir.join("nao-existe.exe").display().to_string());
        overrides.insert("Programa Qualquer".to_owned(), exe.display().to_string());
        harness::apply_overrides(&mut list, &overrides);
        let exe_of = |label: &str| list.iter().find(|h| h.label == label).and_then(|h| match &h.delivery {
            harness::Delivery::Cli { exe, .. } => Some(exe.clone()),
            _ => None,
        });
        assert_eq!(exe_of("Claude Code"), Some(exe.clone()), "o caminho escolhido vale sobre o achado");
        assert_eq!(exe_of("Gemini CLI"), Some(exe.clone()), "CLI não achado passa a existir");
        assert_eq!(exe_of("Grok CLI"), None, "arquivo que não existe é ignorado");
        assert!(list.iter().all(|h| h.label != "Programa Qualquer"), "rótulo desconhecido é ignorado");
        assert_eq!(harness::version_of(&dir.join("nao-existe.exe")), "");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn configuracoes_tem_notificacoes_provedores_e_destino_e_as_chaves_gravam() {
        use egui_kittest::kittest::Queryable;
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(false);
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 4000.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Settings;
            app
        });
        h.run_steps(8);
        for label in ["Notificações", "Provedores", "Destino padrão", "Claude Code", "Codex CLI", "Grok CLI", "OpenCode CLI", "Hermes Agent", "Cursor CLI", "Gemini CLI"] {
            assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
        }
        assert!(h.state_mut().padroes().notify.terminou);
        h.get_by_label("Quando um turno terminar").click();
        h.run_steps(4);
        assert!(!h.state_mut().padroes().notify.terminou, "a chave desliga o aviso de turno terminado");
        assert!(h.state_mut().padroes().notify.falhou, "as outras chaves ficam como estavam");
    }
}

#[cfg(test)]
#[path = "../../tests/regression/config-chave-de-ajuste-nao-grava.rs"]
mod config_chave_de_ajuste_nao_grava;
