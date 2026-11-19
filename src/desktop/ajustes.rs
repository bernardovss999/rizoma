//! Tela "Configurações" (as settings do T3 Code, `apps/web` settings, adaptadas): aparência com tema claro, escuro ou
//! do sistema, os padrões das conversas novas (modo, acesso, esforço, modelo por CLI) e os atalhos.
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

impl Desktop {
    pub(super) fn settings_page(&mut self, ui: &mut Ui) {
        masthead(ui, "Configu", "rações", "Aparência, padrões das conversas novas e atalhos. Tudo fica em arquivos locais do Rizoma.", 1);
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
                    ui.add(egui::TextEdit::singleline(&mut draft.0).hint_text("modelo, ex.: claude-opus-5").desired_width(220.0));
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
                self.save_padroes(p);
                if self.current.is_none() {
                    self.apply_padroes();
                }
                self.apply_custom_prices();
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
        let mut h = app_in_settings(1280.0, 900.0);
        for label in ["Claro", "Escuro", "Sistema", "Conversar", "Planejar", "Criar", "Só leitura", "Acesso total", "Médio"] {
            assert!(h.query_by_label(label).is_some(), "falta “{label}”");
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
        assert_eq!(p.theme, "light");
        assert!(is_hidden(&p.hidden_models, "x", "z"));
        assert!(!is_hidden(&p.hidden_models, "x", "x"), "o modelo da conversa nunca some");
        assert!(!is_hidden(&p.hidden_models, "w", "z"));
    }
}
