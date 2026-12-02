//! Ditado › assistente do primeiro uso (dois passos: modelo e microfone).

use super::*;

impl Desktop {
    // ----------------------------------------------------------------------------------------------------------------
    // Assistente do primeiro uso
    // ----------------------------------------------------------------------------------------------------------------

    pub(super) fn abrir_assistente(&mut self, ctx: &egui::Context, alvo: Alvo) {
        let instalado = self.modelo_ativo().map(|(m, _)| m);
        let modelo = instalado.unwrap_or_else(|| modelos::por_id("small").unwrap_or(&modelos::CATALOGO[0]));
        let passo = if instalado.is_some() { 1 } else { 0 };
        self.ag.ditado.assistente = Some(Assistente { passo, modelo, alvo });
        if self.ag.ditado.dispositivos.is_none() {
            self.atualizar_microfones_em_fundo(&ctx);
        }
    }

    pub(super) fn atualizar_microfones_em_fundo(&mut self, ctx: &egui::Context) {
        if self.ag.ditado.listando {
            return;
        }
        self.ag.ditado.listando = true;
        let pedido = novo_pedido_de_microfones(ctx);
        let c2 = ctx.clone();
        self.background(ctx, captura::listar, move |d, lista| {
            d.ag.ditado.listando = false;
            if !pedido_de_microfones_vale(&c2, pedido) {
                return;
            }
            let mut p = d.prefs_voz();
            let ordem = microfones::lembrar(&microfones::ordem(&p.microfones, ""), &lista);
            if ordem != p.microfones {
                p.microfones = ordem;
                d.salvar_prefs_voz(p);
            }
            d.ag.ditado.dispositivos = Some(lista);
        });
    }

    pub(super) fn assistente_ui(&mut self, ctx: &egui::Context) {
        let Some(a) = self.ag.ditado.assistente.as_ref() else { return };
        let (passo, modelo, alvo) = (a.passo, a.modelo, a.alvo.clone());
        let progresso = self.ag.ditado.downloads.get(modelo.id).cloned();
        let falha = self.ag.ditado.falhas.get(modelo.id).cloned();
        let pronto_agora = progresso.is_none() && self.instalados().iter().any(|(id, _)| *id == modelo.id);
        if passo == 0 && pronto_agora {
            if let Some(a) = self.ag.ditado.assistente.as_mut() {
                a.passo = 1;
            }
        }
        let mut fechar = false;
        let mut baixar = false;
        let mut cancelar = false;
        let mut comecar = false;
        let mut configuracoes = false;
        let dispositivos = self.ag.ditado.dispositivos.clone().unwrap_or_default();
        let mut prefs = self.prefs_voz();
        let ordem = microfones::ordem(&prefs.microfones, "");
        let preferido = microfones::preferido(&ordem, &dispositivos);
        let mut escolhido = None;
        let modal = egui::Modal::new(Id::new("ditado-assistente")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = espaco::S;
            let (titulo, descricao) = if passo == 0 {
                ("Configurar o ditado", "Baixe um modelo de voz uma vez. Seu áudio é transcrito neste computador e não sai dele.")
            } else {
                ("O ditado está pronto", "Escolha um microfone e comece a falar.")
            };
            ui.label(bold(titulo, tipo::TITULO_SECAO, c_ink()));
            ui.label(RichText::new(descricao).size(tipo::SECUNDARIO).color(c_muted()));
            ui.add_space(espaco::XS);
            if passo == 0 {
                Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).inner_margin(Margin::same(espaco::M as i8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(bold(modelo.nome, tipo::CORPO, c_ink()));
                        if modelo.recomendado {
                            tag(ui, "Recomendado", c_ink().gamma_multiply(0.08), c_ink());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(modelos::formatar_bytes(modelo.tamanho())).size(tipo::SECUNDARIO).color(c_muted())));
                    });
                    ui.label(RichText::new(format!("Português: {} · {}", modelo.qualidade_pt, modelo.velocidade)).size(tipo::SECUNDARIO).color(c_muted()));
                    if let Some(p) = &progresso {
                        let pct = modelos::percentual(p.feito.load(Ordering::Relaxed), modelo.tamanho());
                        ui.add(egui::ProgressBar::new(pct as f32 / 100.0).desired_height(6.0).fill(c_ink()));
                        ui.label(RichText::new(if pct == 0 { "Começando o download…".to_owned() } else { format!("{pct}% baixado") }).size(tipo::META).color(c_muted()));
                        ui.ctx().request_repaint_after(Duration::from_millis(250));
                    }
                });
                if let Some(f) = &falha {
                    ui.label(RichText::new(f).size(tipo::SECUNDARIO).color(c_perigo()));
                }
            } else {
                ui.label(RichText::new("Microfone").size(tipo::CONTROLE).color(c_ink()));
                let nome_atual = microfones::nome(&preferido, &dispositivos);
                egui::ComboBox::from_id_salt("ditado-assistente-mic").width(ui.available_width()).selected_text(nome_atual).show_ui(ui, |ui| {
                    if ui.selectable_label(preferido == microfones::PADRAO, "Padrão do sistema").clicked() {
                        escolhido = Some(microfones::PADRAO);
                    }
                    for d in &dispositivos {
                        let e = microfones::Entrada::Device { id: d.id.clone(), label: d.nome.clone() };
                        if ui.selectable_label(preferido == e, &d.nome).clicked() {
                            escolhido = Some(e);
                        }
                    }
                });
                if dispositivos.is_empty() && self.ag.ditado.dispositivos.is_some() {
                    ui.label(RichText::new("O Windows não listou microfone; o padrão do sistema continua valendo.").size(tipo::META).color(c_muted()));
                }
            }
            ui.add_space(espaco::S);
            ui.horizontal(|ui| {
                if passo == 0 {
                    if small_btn(ui, "Outros modelos").clicked() {
                        configuracoes = true;
                    }
                } else if small_btn(ui, "Configurações de voz").clicked() {
                    configuracoes = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if passo == 0 {
                        if progresso.is_some() {
                            if small_btn(ui, "Cancelar download").clicked() {
                                cancelar = true;
                            }
                        } else if primary(ui, if falha.is_some() { "Tentar de novo" } else { "Baixar modelo" }).clicked() {
                            baixar = true;
                        }
                    } else if primary(ui, "Começar a ditar").clicked() {
                        comecar = true;
                    }
                    if small_btn(ui, "Agora não").clicked() {
                        fechar = true;
                    }
                });
            });
        });
        if modal.should_close() {
            fechar = true;
        }
        if let Some(e) = escolhido {
            prefs.microfones = microfones::preferir(&ordem, &e);
            self.salvar_prefs_voz(prefs.clone());
        }
        if baixar {
            self.baixar_modelo(ctx, modelo);
        }
        if cancelar && let Some(p) = progresso {
            p.cancelar.store(true, Ordering::Relaxed);
        }
        if configuracoes {
            self.ag.ditado.assistente = None;
            self.abrir_secao_voz();
        } else if comecar {
            self.ag.ditado.assistente = None;
            let mut p = self.prefs_voz();
            if !p.ligado() {
                p.ligar();
                self.salvar_prefs_voz(p);
            }
            self.comecar_ditado_em(ctx, alvo);
        } else if fechar {
            self.ag.ditado.assistente = None;
        }
    }
}
