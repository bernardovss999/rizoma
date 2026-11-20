//! Tela "Configurações" (as settings do T3 Code, `apps/web` settings, adaptadas): aparência com tema escuro (padrão),
//! claro ou do sistema, a voz (modelos locais do ditado, em `ditado.rs`), os padrões das conversas novas (modo, acesso, esforço, modelo por CLI) e os atalhos.
//! Tudo grava em arquivos locais do Rizoma (`padroes.json`, `atalhos.json`), sem servidor nem conta.

use super::*;
use super::icones::{Icon, icon};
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

impl Desktop {
    pub(super) fn settings_page(&mut self, ui: &mut Ui) {
        masthead(ui, "Configurações", "", "Aparência, padrões das conversas novas e atalhos. Tudo fica em arquivos locais do Rizoma.", 1);
        content(ui, |ui| {
            let mut p = self.padroes();
            let before = p.clone();
            let cli_names: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();

            section_title(ui, "Aparência", "Tema do Rizoma. “Sistema” acompanha o claro ou escuro do Windows.");
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for mode in crate::tema::MODOS {
                        if chip(ui, crate::tema::rotulo(mode), p.theme == mode).clicked() {
                            p.theme = mode.to_owned();
                        }
                    }
                });
            });

            self.secao_voz(ui, &mut p);

            section_title(ui, "Notificações", "Aviso do Windows. Com “só em segundo plano”, a janela em primeiro plano não avisa.");
            card(ui, |ui| {
                ui.checkbox(&mut p.notify.terminou, "Quando um turno terminar");
                ui.checkbox(&mut p.notify.aprovacao, "Quando uma conversa pedir aprovação");
                ui.checkbox(&mut p.notify.falhou, "Quando um turno falhar");
                ui.checkbox(&mut p.notify.so_em_segundo_plano, "Só com o app em segundo plano");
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
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(cli, 15.0, c_ink()));
                        tag(ui, if found.is_some() { "instalado" } else { "não encontrado" }, if found.is_some() { MINT.gamma_multiply(0.55) } else { CORAL.gamma_multiply(0.28) }, DEEP);
                        if found.is_some() {
                            let version = match versions.get(cli) {
                                Some(v) if !v.is_empty() => v.to_string(),
                                Some(_) => "versão não informada".to_owned(),
                                None => "lendo a versão…".to_owned(),
                            };
                            ui.label(RichText::new(version).size(12.5).color(c_muted()));
                        }
                    });
                    ui.label(RichText::new(format!("Conta: {account}")).size(12.5).color(c_muted()));
                    ui.label(RichText::new(found.clone().unwrap_or_else(|| "Sem executável. Informe o caminho abaixo.".into())).size(12.0).color(c_muted()));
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
                        let note = if std::path::Path::new(path).is_file() { "Caminho escolhido por você." } else { "Esse arquivo não existe; o Rizoma ignora o caminho." };
                        ui.label(RichText::new(note).size(12.0).color(if std::path::Path::new(path).is_file() { TEAL } else { CORAL }));
                    }
                    ui.data_mut(|d| d.insert_temp(id, draft));
                });
            }

            section_title(ui, "Destino padrão", "Para onde vai a conversa nova. O Início continua deixando trocar a cada conversa.");
            card(ui, |ui| {
                let mut labels: Vec<String> = self.harnesses.iter().filter(|h| inicio::provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
                labels.sort();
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

            section_title(ui, "Padrões das conversas novas", "Valem para toda conversa nova e mudam quando você escolhe outra coisa no Início.");
            card(ui, |ui| {
                ui.label(bold("Modo", 14.0, c_ink()));
                ui.horizontal_wrapped(|ui| {
                    for id in padroes::MODES {
                        if chip(ui, mode_label(id), p.mode == id).clicked() {
                            p.mode = id.to_owned();
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(bold("Acesso", 14.0, c_ink()));
                ui.horizontal_wrapped(|ui| {
                    for id in padroes::ACCESS {
                        if chip(ui, access_label(id), p.access == id).clicked() {
                            p.access = id.to_owned();
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(bold("Esforço", 14.0, c_ink()));
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in EFFORTS {
                        if chip(ui, label, p.effort == id).on_hover_text(effort_hint(id)).clicked() {
                            p.effort = id.to_owned();
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(bold("Modelo por CLI", 14.0, c_ink()));
                let mut clis: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
                for k in p.models.keys() {
                    if !clis.contains(k) {
                        clis.push(k.clone());
                    }
                }
                clis.sort();
                if clis.is_empty() {
                    ui.label(RichText::new("Os modelos de cada CLI aparecem aqui depois que você abre o Início.").size(13.0).color(c_muted()));
                }
                for cli in clis {
                    let ids: Vec<String> = self.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
                    let current = p.models.get(&cli).cloned().unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 24.0], egui::Label::new(RichText::new(&cli).size(14.0).color(c_ink())).truncate());
                        let shown = if current.is_empty() { "Padrão do CLI".to_owned() } else { crate::ecosystem::pretty(&current) };
                        egui::ComboBox::from_id_salt(("ajuste-modelo", &cli)).selected_text(shown).width(220.0).show_ui(ui, |ui| {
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
            card(ui, |ui| {
                ui.label(bold("Preços personalizados", 14.0, c_ink()));
                let mut remove = None;
                for (model, [input, output]) in p.prices.iter_mut() {
                    ui.horizontal(|ui| {
                        ui.add_sized([220.0, 24.0], egui::Label::new(RichText::new(model.as_str()).size(13.5).color(c_ink())).truncate());
                        ui.label(RichText::new("entrada").size(12.5).color(c_muted()));
                        ui.add(egui::DragValue::new(input).speed(0.05).range(0.0..=10_000.0).prefix("US$ "));
                        ui.label(RichText::new("saída").size(12.5).color(c_muted()));
                        ui.add(egui::DragValue::new(output).speed(0.05).range(0.0..=10_000.0).prefix("US$ "));
                        if small_btn(ui, "Remover").clicked() {
                            remove = Some(model.clone());
                        }
                    });
                }
                if let Some(model) = remove {
                    p.prices.remove(&model);
                }
                let draft_id = egui::Id::new("preco-novo");
                let mut draft: (String, f64, f64) = ui.data_mut(|d| d.get_temp(draft_id).unwrap_or_default());
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut draft.0).hint_text(dica("modelo, ex.: claude-opus-5")).desired_width(220.0));
                    ui.add(egui::DragValue::new(&mut draft.1).speed(0.05).range(0.0..=10_000.0).prefix("entrada US$ "));
                    ui.add(egui::DragValue::new(&mut draft.2).speed(0.05).range(0.0..=10_000.0).prefix("saída US$ "));
                    if secondary(ui, "Adicionar preço").clicked() && !draft.0.trim().is_empty() {
                        p.prices.insert(draft.0.trim().to_owned(), [draft.1, draft.2]);
                        draft = Default::default();
                    }
                });
                ui.data_mut(|d| d.insert_temp(draft_id, draft));
                ui.add_space(6.0);
                ui.label(bold("Modelos no seletor", 14.0, c_ink()));
                let mut any = false;
                for cli in &cli_names {
                    let Some(catalog) = self.t3.catalog(cli) else { continue };
                    for model in &catalog.models {
                        any = true;
                        let mut shown = !p.hidden_models.contains(&model.id);
                        if ui.checkbox(&mut shown, format!("{} · {}", cli, model.label)).clicked() {
                            if shown {
                                p.hidden_models.retain(|m| m != &model.id);
                            } else {
                                p.hidden_models.push(model.id.clone());
                            }
                        }
                    }
                }
                if !any {
                    ui.label(RichText::new("Os modelos aparecem aqui depois que o Início lê cada CLI.").size(13.0).color(c_muted()));
                }
            });

            section_title(ui, "Atalhos de teclado", "Os mesmos comandos do T3 Code; troque a tecla de cada um.");
            card(ui, |ui| {
                if secondary(ui, "Editar atalhos…").clicked() {
                    self.t3.keys_open = true;
                }
            });

            section_title(ui, "Esta máquina", "Onde ficam os arquivos que esta tela grava.");
            card(ui, |ui| {
                let dir = self.local.as_ref().map(|l| l.data_path("padroes.json").display().to_string()).unwrap_or_else(|| "sem pasta local nesta sessão".into());
                ui.label(RichText::new(format!("Padrões e aparência: {dir}")).size(12.5).color(c_muted()));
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
