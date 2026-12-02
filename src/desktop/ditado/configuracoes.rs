//! Ditado › Configurações › Voz: download de modelos, diagnóstico, lista de modelos e teste do microfone.

use super::*;

impl Desktop {
    // ----------------------------------------------------------------------------------------------------------------
    // Configurações › Voz
    // ----------------------------------------------------------------------------------------------------------------

    pub(super) fn baixar_modelo(&mut self, ctx: &egui::Context, m: &'static modelos::Modelo) {
        let (Some(pasta), Some(curl)) = (self.pasta_modelos(), modelos::achar_curl()) else {
            self.ag.ditado.falhas.insert(m.id, "Sem pasta local ou sem curl nesta sessão: não dá para baixar.".into());
            return;
        };
        let progresso = Arc::new(modelos::Progresso::default());
        self.ag.ditado.downloads.insert(m.id, progresso.clone());
        self.ag.ditado.falhas.remove(m.id);
        self.background(ctx, move || modelos::baixar(m, &pasta, &curl, &progresso), move |d, resultado| {
            d.ag.ditado.downloads.remove(m.id);
            d.esquecer_modelos();
            match resultado {
                Ok(_) => {
                    // Como o T3: o primeiro modelo baixado vira o ativo.
                    let mut p = d.padroes();
                    if p.voice_model.is_empty() || modelos::por_id(&p.voice_model).is_none() {
                        p.voice_model = m.id.to_owned();
                        d.save_padroes(p);
                    }
                    d.notice(format!("{} baixado. O ditado já pode usar.", m.nome), false);
                }
                Err(erro) if erro == modelos::CANCELADO => {}
                Err(erro) => {
                    d.ag.ditado.falhas.insert(m.id, erro);
                }
            }
        });
    }

    pub(super) fn ler_diagnostico(&mut self, ctx: &egui::Context) {
        if self.ag.ditado.diagnosticando {
            return;
        }
        self.ag.ditado.diagnosticando = true;
        let candidatos = self.candidatos_python();
        self.background(ctx, move || voz::diagnosticar_candidatos(&candidatos), |d, diagnostico| {
            d.ag.ditado.diagnostico = Some(diagnostico);
            d.ag.ditado.diagnosticando = false;
        });
    }

    /// Seção "Voz" das Configurações, nas seções do `VoiceSettingsPanel` do T3.
    pub(in crate::desktop) fn secao_voz(&mut self, ui: &mut Ui, p: &mut crate::padroes::Padroes) {
        if self.ag.ditado.ir_para_voz {
            ui.scroll_to_cursor(Some(Align::TOP));
            self.ag.ditado.ir_para_voz = false;
        }
        section_title(ui, "Voz", "Ditado neste computador: o microfone do compositor grava e um modelo Whisper local transcreve. Nada sai da máquina, e o modelo só é baixado quando você pede.");
        if self.ag.ditado.diagnostico.is_none() {
            self.ler_diagnostico(ui.ctx());
        }
        if self.ag.ditado.dispositivos.is_none() {
            self.atualizar_microfones_em_fundo(ui.ctx());
        }
        let mut prefs = self.prefs_voz();
        let antes = prefs.clone();

        subtitulo(ui, "Entrada");
        grupo(ui, |ui| {
            let dispositivos = self.ag.ditado.dispositivos.clone().unwrap_or_default();
            let ordem = microfones::ordem(&prefs.microfones, "");
            let mut atualizar = false;
            linha(ui, "Microfone", "O ditado usa o primeiro microfone conectado desta lista.", |ui| {
                let r = labeled(botao_icone(ui, Icon::Refresh, altura::CONTROLE, !self.ag.ditado.listando), "Atualizar microfones").on_hover_text("Atualizar microfones");
                atualizar = r.clicked();
            });
            if let Some(nova) = lista_de_microfones(ui, &ordem, &dispositivos) {
                prefs.microfones = nova;
            }
            if atualizar {
                self.ag.ditado.dispositivos = None;
                self.atualizar_microfones_em_fundo(ui.ctx());
            }
            divisor(ui);
            self.teste_de_microfone(ui, &prefs);
            divisor(ui);
            linha(ui, "Atalho do ditado", &format!("{}. Tecla: {ATALHO}.", prefs.modo_atalho.dica()), |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-modo-atalho").selected_text(prefs.modo_atalho.rotulo()).show_ui(ui, |ui| {
                    for m in ModoAtalho::TODOS {
                        ui.selectable_value(&mut prefs.modo_atalho, m, m.rotulo()).on_hover_text(m.dica());
                    }
                });
                labeled(r.response, "Escolher o modo do atalho");
            });
        });

        subtitulo(ui, "Transcrição");
        grupo(ui, |ui| {
            linha(ui, "Transcrever com", "Onde sua fala vira texto. O áudio nunca sai deste computador.", |ui| {
                let atual = match prefs.escolha {
                    Escolha::Local { .. } => "Este computador",
                    Escolha::Desligado => "Desligado",
                    Escolha::Nenhuma => "Não escolhido",
                };
                let r = egui::ComboBox::from_id_salt("ditado-destino").selected_text(atual).show_ui(ui, |ui| {
                    if ui.selectable_label(prefs.ligado(), "Este computador").clicked() && !prefs.ligado() {
                        prefs.ligar();
                    }
                    if ui.selectable_label(prefs.escolha == Escolha::Desligado, "Desligado").clicked() {
                        prefs.escolha = Escolha::Desligado;
                    }
                });
                labeled(r.response, "Escolher onde transcrever");
            });
            divisor(ui);
            let sistema = preferencias::idiomas_do_sistema();
            linha(ui, "Idioma do ditado", "O português vem primeiro; depois os idiomas do Windows.", |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-idioma").selected_text(preferencias::nome_do_idioma(&p.voice_language)).height(320.0).show_ui(ui, |ui| {
                    for codigo in preferencias::ordem_do_seletor(&sistema) {
                        if ui.selectable_label(p.voice_language == codigo, preferencias::nome_do_idioma(codigo)).clicked() {
                            p.voice_language = codigo.to_owned();
                        }
                    }
                });
                labeled(r.response, "Escolher o idioma do ditado");
            });
            divisor(ui);
            linha(ui, "Traduzir para o inglês", "Fale em qualquer idioma e receba o texto em inglês.", |ui| {
                interruptor(ui, &mut prefs.traduzir, "Traduzir para o inglês");
            });
            divisor(ui);
            linha(ui, "Filtrar silêncio", "Pula silêncio e ruído de fundo antes de transcrever.", |ui| {
                interruptor(ui, &mut prefs.filtrar_silencio, "Filtrar silêncio");
            });
            divisor(ui);
            linha(ui, "Remover palavras de preenchimento", "Tira “hã” e “hum” do texto.", |ui| {
                interruptor(ui, &mut prefs.remover_preenchimento, "Remover palavras de preenchimento");
            });
            divisor(ui);
            linha(ui, "Transcrição ao vivo", "Mostra o texto enquanto você fala; ao concluir, o texto final entra no rascunho.", |ui| {
                interruptor(ui, &mut prefs.ao_vivo, "Transcrição ao vivo");
            });
            divisor(ui);
            linha(ui, "Hardware", "O automático usa a placa de vídeo (CUDA) quando houver e volta para o processador se ela falhar.", |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-hardware").selected_text(prefs.aceleracao.rotulo()).show_ui(ui, |ui| {
                    for a in Aceleracao::TODAS {
                        ui.selectable_value(&mut prefs.aceleracao, a, a.rotulo());
                    }
                });
                labeled(r.response, "Escolher o hardware da transcrição");
            });
            divisor(ui);
            linha(ui, "Descarregar modelo", "Libera a memória do modelo depois que ele fica parado.", |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-descarregar").selected_text(prefs.descarregar.rotulo()).show_ui(ui, |ui| {
                    for dsc in Descarregar::TODOS {
                        ui.selectable_value(&mut prefs.descarregar, dsc, dsc.rotulo());
                    }
                });
                labeled(r.response, "Escolher quando descarregar o modelo");
            });
            divisor(ui);
            self.lista_de_modelos(ui, p);
            divisor(ui);
            linha(ui, "Testar transcrição", "Clique no microfone, fale e veja o texto chegar neste campo.", |_| {});
            let mut texto = std::mem::take(&mut self.ag.ditado.teste_transcricao);
            let id = Id::new("ditado-teste-transcricao");
            ui.horizontal(|ui| {
                let largura = ui.available_width() - altura::PEQUENO - espaco::S;
                ui.add_sized(vec2(largura.max(120.0), altura::CONTROLE), egui::TextEdit::singleline(&mut texto).id(id).hint_text("O texto ditado aparece aqui"));
                self.ditado_campo(ui, "configuracoes:teste", "Testar transcrição", &mut texto, id);
            });
            self.ag.ditado.teste_transcricao = texto;
        });

        subtitulo(ui, "Dicionário");
        grupo(ui, |ui| {
            linha(ui, "Seu dicionário", "Nomes e termos escritos do seu jeito, guardados neste computador. Grafias erradas viram o termo.", |_| {});
            dicionario_ui(ui, "pessoal", &mut prefs.dicionario);
            let projeto = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone());
            if let Some(nome) = projeto {
                divisor(ui);
                linha(ui, "Dicionário do projeto", &format!("Vale para quem dita em “{nome}” e passa na frente do seu."), |_| {});
                let lista = prefs.dicionarios_de_projeto.entry(self.project.clone()).or_default();
                dicionario_ui(ui, "projeto", lista);
                if lista.is_empty() {
                    prefs.dicionarios_de_projeto.remove(&self.project);
                }
            }
        });

        subtitulo(ui, "Limpeza");
        grupo(ui, |ui| {
            linha(ui, "Limpar transcrições", "Arruma pontuação falada, maiúscula no começo e correções faladas, neste computador e sem IA.", |ui| {
                interruptor(ui, &mut prefs.limpar, "Limpar transcrições");
            });
            if prefs.limpar {
                divisor(ui);
                linha(ui, "Frase de correção", "A frase que você diz para corrigir um erro, como “apaga isso”.", |ui| {
                    ui.add_sized(vec2(180.0, altura::CONTROLE), egui::TextEdit::singleline(&mut prefs.frase_correcao).hint_text("apaga isso"));
                });
            }
        });

        subtitulo(ui, "O que o ditado precisa");
        self.diagnostico_ui(ui);

        if prefs != antes {
            prefs.dicionario = limpeza::normalizar(&prefs.dicionario);
            self.salvar_prefs_voz(prefs);
        }
    }

    pub(super) fn diagnostico_ui(&mut self, ui: &mut Ui) {
        let python = self.python_do_ditado();
        grupo(ui, |ui| {
            let mut verificar = false;
            linha(ui, "Peças deste computador", "Python com faster-whisper, microfone e curl (para baixar os modelos).", |ui| {
                if self.ag.ditado.diagnosticando {
                    ui.spinner();
                } else if small_btn(ui, "Verificar de novo").clicked() {
                    verificar = true;
                }
            });
            if verificar {
                self.ag.ditado.diagnostico = None;
                self.esquecer_modelos();
            }
            let Some(d) = self.ag.ditado.diagnostico.clone() else {
                ui.label(RichText::new("Procurando Python, faster-whisper, microfone e curl…").size(tipo::SECUNDARIO).color(c_muted()));
                return;
            };
            let item = |ui: &mut Ui, ok: bool, peca: &str, detalhe: String| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    icon(ui.painter(), r, if ok { Icon::Check } else { Icon::Close }, if ok { c_ink() } else { c_perigo() });
                    ui.allocate_ui_with_layout(vec2(120.0, 20.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(120.0);
                        ui.label(RichText::new(peca).size(tipo::CONTROLE).color(c_ink()));
                    });
                    ui.add(egui::Label::new(RichText::new(detalhe).size(tipo::SECUNDARIO).color(c_muted())).truncate());
                });
            };
            let faltas = d.faltas(&python);
            if faltas.is_empty() {
                // Tudo pronto: uma linha só, como as linhas de estado do T3.
                let resumo = format!("Tudo pronto: {}, faster-whisper {}, {} e curl.", d.python.clone().unwrap_or_default(), d.faster_whisper.clone().unwrap_or_default(), d.microfones.first().cloned().unwrap_or_default());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    icon(ui.painter(), r, Icon::Check, c_ink());
                    ui.add(egui::Label::new(RichText::new(resumo).size(tipo::SECUNDARIO).color(c_muted())).truncate());
                });
                return;
            }
            item(ui, d.python.is_some(), "Python", d.python.clone().unwrap_or_else(|| "não encontrado".into()));
            item(ui, d.faster_whisper.is_some(), "faster-whisper", d.faster_whisper.clone().map(|v| format!("versão {v}")).unwrap_or_else(|| "não instalado".into()));
            item(ui, !d.microfones.is_empty(), "Microfone", d.microfones.first().cloned().unwrap_or_else(|| "nenhum".into()));
            item(ui, d.curl.is_some(), "curl", d.curl.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "não encontrado".into()));
            for falta in faltas {
                ui.add(egui::Label::new(RichText::new(format!("{}: {}", falta.peca, falta.instrucao)).size(tipo::SECUNDARIO).color(c_perigo())).wrap());
            }
        });
    }

    /// Os modelos no formato do navegador do T3 (`speechModelBrowser`): busca, só os baixados, ordem, selos e a
    /// comparação; cada modelo numa linha com baixar (progresso e cancelar), usar e apagar.
    pub(super) fn lista_de_modelos(&mut self, ui: &mut Ui, p: &mut crate::padroes::Padroes) {
        linha(ui, "Modelos de transcrição", "Whisper local (faster-whisper), baixado do Hugging Face quando você pede. Velocidade comparada ao large; qualidade medida em português.", |_| {});
        let instalados = self.instalados();
        let ativo = modelos::ativo(&p.voice_model, |m| instalados.iter().any(|(id, _)| *id == m.id)).map(|m| m.id);
        let pasta = self.pasta_modelos();
        let tem_curl = self.ag.ditado.diagnostico.as_ref().is_none_or(|d| d.curl.is_some());
        let (mut baixar, mut apagar, mut cancelar) = (None, None, None);
        if pasta.is_none() {
            ui.label(RichText::new("Sem pasta local nesta sessão: não dá para baixar modelos.").size(tipo::SECUNDARIO).color(c_perigo()));
        }
        let ids = (Id::new("ditado-modelos-busca"), Id::new("ditado-modelos-baixados"), Id::new("ditado-modelos-ordem"));
        let mut busca = ui.data_mut(|d| d.get_temp::<String>(ids.0)).unwrap_or_default();
        let mut so_baixados = ui.data_mut(|d| d.get_temp::<bool>(ids.1)).unwrap_or(false);
        let mut ordem = ui.data_mut(|d| d.get_temp::<modelos::Ordem>(ids.2)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add_sized(vec2(220.0, altura::CONTROLE), egui::TextEdit::singleline(&mut busca).hint_text("Buscar modelos"));
            ui.checkbox(&mut so_baixados, "Só os baixados");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = egui::ComboBox::from_id_salt("ditado-modelos-ordem").selected_text(ordem.rotulo()).show_ui(ui, |ui| {
                    for o in modelos::Ordem::TODAS {
                        ui.selectable_value(&mut ordem, o, o.rotulo());
                    }
                });
                labeled(r.response, "Ordenar os modelos");
            });
        });
        ui.data_mut(|d| {
            d.insert_temp(ids.0, busca.clone());
            d.insert_temp(ids.1, so_baixados);
            d.insert_temp(ids.2, ordem);
        });
        let lista = modelos::navegar(&busca, so_baixados, ordem, |m| instalados.iter().any(|(id, _)| *id == m.id));
        Frame::new().stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if lista.is_empty() {
                Frame::new().inner_margin(Margin::same(espaco::M as i8)).show(ui, |ui| {
                    ui.label(RichText::new("Nenhum modelo com esse filtro.").size(tipo::SECUNDARIO).color(c_muted()));
                });
            }
            for (i, m) in lista.iter().enumerate() {
                if i > 0 {
                    divisor(ui);
                }
                let onde = instalados.iter().find(|(id, _)| *id == m.id).map(|(_, o)| o.clone());
                let progresso = self.ag.ditado.downloads.get(m.id).cloned();
                Frame::new().inner_margin(Margin::symmetric(espaco::M as i8, espaco::XS as i8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = espaco::S;
                                ui.label(bold(m.nome, tipo::CORPO, c_ink()));
                                if let Some(selo) = modelos::selo(m) {
                                    tag(ui, selo, c_ink().gamma_multiply(0.08), c_ink());
                                }
                                if ativo == Some(m.id) {
                                    tag(ui, "Em uso", c_ink().gamma_multiply(0.16), c_ink());
                                }
                                if m.so_ingles {
                                    tag(ui, "Só inglês", c_ink().gamma_multiply(0.05), c_muted());
                                }
                            });
                            ui.label(RichText::new(format!("Português: {} · {} · {}", m.qualidade_pt, m.velocidade, modelos::formatar_bytes(m.tamanho()))).size(tipo::META).color(c_muted()))
                                .on_hover_text(m.nota);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(progresso) = &progresso {
                                if labeled(botao_icone(ui, Icon::Close, altura::CONTROLE, true), &format!("Cancelar o download de {}", m.nome)).on_hover_text("Cancelar").clicked() {
                                    cancelar = Some(progresso.clone());
                                }
                                let pct = modelos::percentual(progresso.feito.load(Ordering::Relaxed), m.tamanho());
                                ui.label(RichText::new(format!("{pct}%")).size(tipo::SECUNDARIO).color(c_muted()));
                                ui.add(egui::ProgressBar::new(pct as f32 / 100.0).desired_width(120.0).desired_height(6.0).fill(c_ink()));
                                ui.ctx().request_repaint_after(Duration::from_millis(300));
                            } else {
                                match &onde {
                                    Some(onde) => {
                                        if matches!(onde, modelos::Onde::Rizoma(_)) {
                                            if small_btn(ui, "Apagar").on_hover_text("Apaga os arquivos do modelo desta máquina.").clicked() {
                                                apagar = Some(**m);
                                            }
                                        } else {
                                            ui.label(RichText::new("no cache do Hugging Face").size(tipo::META).color(c_muted()));
                                        }
                                        if ativo != Some(m.id) && small_btn(ui, "Usar este").clicked() {
                                            p.voice_model = m.id.to_owned();
                                        }
                                    }
                                    None => {
                                        let pode = pasta.is_some() && tem_curl;
                                        if ui.add_enabled(pode, egui::Button::new(RichText::new(format!("Baixar {}", modelos::formatar_bytes(m.tamanho()))).size(tipo::CONTROLE).color(c_ink())).fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).min_size(vec2(0.0, altura::CONTROLE))).clicked() {
                                            baixar = Some(**m);
                                        }
                                    }
                                }
                            }
                        });
                    });
                    if let Some(falha) = self.ag.ditado.falhas.get(m.id) {
                        ui.add(egui::Label::new(RichText::new(falha).size(tipo::SECUNDARIO).color(c_perigo())).wrap());
                    }
                });
            }
        });
        // A comparação lado a lado (`SpeechModelComparison`), recolhida.
        egui::CollapsingHeader::new(RichText::new("Comparar modelos").size(tipo::CONTROLE).color(c_ink())).id_salt("ditado-comparar").default_open(false).show(ui, |ui| {
            egui::Grid::new("ditado-comparacao").striped(true).spacing(vec2(espaco::L, espaco::XS)).show(ui, |ui| {
                for cab in ["Modelo", "Português", "Velocidade", "Tamanho", "Idiomas"] {
                    ui.label(RichText::new(cab).size(tipo::META).color(c_muted()));
                }
                ui.end_row();
                for m in modelos::CATALOGO.iter() {
                    ui.label(RichText::new(m.nome).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(format!("{} ({}/5)", m.qualidade_pt, m.nota_pt)).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(m.velocidade).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(modelos::formatar_bytes(m.tamanho())).size(tipo::CONTROLE).color(c_ink()));
                    ui.label(RichText::new(if m.so_ingles { "só inglês" } else { "99 idiomas" }).size(tipo::CONTROLE).color(c_ink()));
                    ui.end_row();
                }
            });
        });
        if let Some(progresso) = cancelar {
            progresso.cancelar.store(true, Ordering::Relaxed);
        }
        if let Some(m) = baixar
            && let Some(m) = modelos::por_id(m.id)
        {
            self.baixar_modelo(ui.ctx(), m);
        }
        if let Some(m) = apagar
            && let Some(pasta) = &pasta
        {
            if let Err(e) = modelos::apagar(pasta, &m) {
                self.ag.ditado.falhas.insert(m.id, format!("Não consegui apagar: {e}"));
            }
            if p.voice_model == m.id {
                p.voice_model.clear();
            }
            self.esquecer_modelos();
        }
    }

    /// Gravar dez segundos e tocar de volta, sem sair do computador (`MicrophoneTest`).
    pub(super) fn teste_de_microfone(&mut self, ui: &mut Ui, prefs: &PrefsVoz) {
        let mut acao: Option<u8> = None; // 0 gravar, 1 parar, 2 tocar, 3 pausar, 4 descartar
        let fase = std::mem::take(&mut self.ag.ditado.teste);
        let descricao = match &fase {
            Teste::Erro(e) => e.clone(),
            _ => "Grave dez segundos e ouça de volta. O áudio fica neste computador.".into(),
        };
        linha(ui, "Testar microfone", &descricao, |ui| match &fase {
            Teste::Parado | Teste::Erro(_) => {
                if small_btn(ui, "Gravar").clicked() {
                    acao = Some(0);
                }
            }
            Teste::Abrindo => {
                ui.spinner();
                ui.label(RichText::new("Abrindo o microfone…").size(tipo::SECUNDARIO).color(c_muted()));
            }
            Teste::Gravando(c, desde) => {
                if small_btn(ui, "Parar").clicked() {
                    acao = Some(1);
                }
                let (r, _) = ui.allocate_exact_size(vec2(90.0, 6.0), Sense::hover());
                ui.painter().rect_filled(r, 3, c_line());
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * c.nivel().clamp(0.0, 1.0), r.height())), 3, c_ink());
                ui.label(RichText::new(tempo(desde.elapsed().as_secs())).size(tipo::META).color(c_muted()));
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
            Teste::Pronto(_) => {
                if labeled(botao_icone(ui, Icon::Close, altura::CONTROLE, true), "Descartar a gravação").clicked() {
                    acao = Some(4);
                }
                if small_btn(ui, "Gravar de novo").clicked() {
                    acao = Some(0);
                }
                if labeled(botao_icone(ui, Icon::Play, altura::CONTROLE, true), "Ouvir a gravação").on_hover_text("Ouvir").clicked() {
                    acao = Some(2);
                }
            }
            Teste::Tocando { progresso, .. } => {
                if labeled(botao_icone(ui, Icon::Pause, altura::CONTROLE, true), "Pausar a gravação").clicked() {
                    acao = Some(3);
                }
                let p = progresso.load(Ordering::Relaxed) as f32 / 1000.0;
                ui.add(egui::ProgressBar::new(p).desired_width(120.0).desired_height(6.0).fill(c_ink()));
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            }
        });
        self.ag.ditado.teste = match (fase, acao) {
            (Teste::Gravando(c, desde), a) if a == Some(1) || desde.elapsed().as_secs_f32() >= TESTE_S => {
                let audio = c.parar();
                if audio.len() < audio::TAXA as usize / 4 { Teste::Erro("Nenhum áudio foi gravado. Tente de novo.".into()) } else { Teste::Pronto(Arc::new(audio)) }
            }
            (Teste::Tocando { audio, parar, progresso }, a) => {
                if a == Some(3) || progresso.load(Ordering::Relaxed) >= 1000 {
                    parar.store(true, Ordering::SeqCst);
                    Teste::Pronto(audio)
                } else {
                    Teste::Tocando { audio, parar, progresso }
                }
            }
            (Teste::Pronto(audio), Some(2)) => {
                let (parar, progresso) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
                let (a, pa, pr) = (audio.clone(), parar.clone(), progresso.clone());
                std::thread::spawn(move || {
                    if captura::tocar(&a, &pa, &pr).is_err() {
                        pr.store(1000, Ordering::Relaxed);
                    }
                });
                Teste::Tocando { audio, parar, progresso }
            }
            (Teste::Pronto(_), Some(4)) => Teste::Parado,
            (_, Some(0)) => {
                let ordem = microfones::ordem(&prefs.microfones, "");
                let dispositivos = self.ag.ditado.dispositivos.clone().unwrap_or_default();
                let id = microfones::id_preferido(&ordem, &dispositivos);
                let ctx = ui.ctx().clone();
                let redesenhar = ctx.clone();
                self.background(&ctx, move || captura::iniciar(captura::Fonte::Microfone(id), false, move || redesenhar.request_repaint()), |d, r| {
                    d.ag.ditado.teste = match r {
                        Ok(c) => Teste::Gravando(c, Instant::now()),
                        Err(f) => Teste::Erro(f.mensagem),
                    };
                });
                Teste::Abrindo
            }
            (outra, _) => outra,
        };
    }
}
