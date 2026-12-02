//! Ditado › telas: o vigia a cada quadro, a prévia no compositor, a pílula de gravação e o indicador global.

use super::*;

impl Desktop {
    // ----------------------------------------------------------------------------------------------------------------
    // A cada quadro
    // ----------------------------------------------------------------------------------------------------------------

    /// Vigia a captura, o atalho (Esc, soltar no modo segurar, Enter = ditar e enviar), o descarregar do modelo e o
    /// indicador global. Chamado uma vez por quadro (ENCAIXE em `desktop.rs`).
    pub(in crate::desktop) fn ditado_quadro(&mut self, ctx: &egui::Context) {
        // Sinais da captura: teto de 5 minutos ou microfone que caiu.
        if let Some(sinal) = self.ag.ditado.captura.as_ref().and_then(Captura::sinal) {
            match sinal {
                Sinal::Teto => self.parar_ditado(ctx),
                Sinal::Falha(f) => {
                    let e = self.ag.ditado.controle.interromper(Some(f));
                    self.ag.ditado.enviar_depois = false;
                    self.executar(ctx, e);
                }
            }
        }
        // O consentimento mudou no meio (outra janela, outro lugar): a gravação é abandonada.
        if let (Some(id), Some(p)) = (self.ag.ditado.concessao.clone(), self.ag.ditado.prefs.clone())
            && self.ditado_bloqueia_envio()
            && !preferencias::concessao_vale(&p.escolha, &id)
        {
            self.cancelar_ditado(ctx);
        }
        let fase = self.ag.ditado.controle.estado().fase;
        // Modo segurar/automático: soltar a tecla conclui.
        if let Some(press) = self.ag.ditado.atalho {
            let solta = ctx.input(|i| !(i.key_down(egui::Key::D) && i.modifiers.command && i.modifiers.shift));
            if solta {
                self.ag.ditado.atalho = None;
                let segurou = press.desde.elapsed().as_millis() as u64;
                if preferencias::termina_ao_soltar(press.modo, segurou) {
                    match fase {
                        Fase::Gravando => self.parar_ditado(ctx),
                        // Soltou antes de o microfone abrir: conclui assim que abrir.
                        Fase::Preparando => self.ag.ditado.atalho = Some(Pressionado { desde: press.desde, modo: ModoAtalho::Hold }),
                        _ => {}
                    }
                }
            }
        }
        if !matches!(fase, Fase::Parado | Fase::Erro) {
            // Esc cancela (fora das janelas que usam o Esc para fechar).
            if self.t3.palette.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.cancelar_ditado(ctx);
                return;
            }
            // Enter durante o ditado do compositor: para, insere e envia.
            if self.ditado_congela_editor() && fase != Fase::Preparando && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                self.ditado_enviar_depois(ctx);
            }
        }
        if fase == Fase::Gravando {
            let agora = Instant::now();
            if self.ag.ditado.ultimo_nivel.is_none_or(|t| agora.duration_since(t) >= Duration::from_millis(50)) {
                let n = self.ag.ditado.captura.as_ref().map(Captura::nivel).unwrap_or(0.0);
                self.ag.ditado.niveis.push(n);
                if self.ag.ditado.niveis.len() > BARRAS {
                    self.ag.ditado.niveis.remove(0);
                }
                self.ag.ditado.ultimo_nivel = Some(agora);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if fase == Fase::Parado && super::carga_bg::tentar(&self.ag.ditado.motor).is_some_and(|m| m.is_some()) {
            self.descarregar_se_preciso(ctx, true);
            ctx.request_repaint_after(Duration::from_secs(15));
        }
        // Pedidos pendentes de campos que saíram da tela continuam esperando; o assistente e o indicador.
        self.assistente_ui(ctx);
        self.indicador_global(ctx);
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Telas
    // ----------------------------------------------------------------------------------------------------------------

    /// A prévia do texto ao vivo dentro do compositor, abaixo do campo (a caixa "Live transcription" do T3).
    pub(in crate::desktop) fn ditado_indicador(&mut self, ui: &mut Ui) {
        if !self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono == DONO_COMPOSITOR) {
            return;
        }
        let Some(p) = self.ag.ditado.parcial.as_ref().and_then(|p| super::carga_bg::tentar(p).map(|g| g.clone())) else { return };
        if p.texto().is_empty() {
            return;
        }
        ui.add_space(espaco::XS);
        previa(ui, &p, "Transcrição ao vivo");
        ui.add_space(espaco::S);
    }

    /// Só nas capturas (`RIZOMA_PREVIEW_T3=ditado`): a pílula gravando no compositor, com uma onda de exemplo e sem
    /// abrir o microfone (os efeitos do controlador não rodam).
    #[cfg(feature = "preview")]
    pub(in crate::desktop) fn ditado_de_previa(&mut self) {
        self.ag.ditado.alvo = Some(Alvo { dono: DONO_COMPOSITOR.into(), rotulo: "Conversa nova".into() });
        let c = &mut self.ag.ditado.controle;
        c.comecar(Some(Rascunho::no_fim(DONO_COMPOSITOR, "")));
        let op = c.op();
        c.preparado(op, Ok("pt".into()));
        c.microfone_aberto(op, Ok(None), Some(Rascunho::no_fim(DONO_COMPOSITOR, "")));
        self.ag.ditado.gravando_desde = Some(Instant::now());
        self.ag.ditado.niveis = (0..BARRAS).map(|i| 0.35 + 0.6 * ((i as f32 * 0.7).sin().abs())).collect();
    }

    /// O microfone do rodapé do compositor; enquanto o ditado trabalha, a pílula ocupa o lugar dele.
    pub(in crate::desktop) fn botao_microfone(&mut self, ui: &mut Ui) {
        self.ag.ditado.quadro_compositor = ui.ctx().cumulative_frame_nr();
        let estado = self.ag.ditado.controle.estado().clone();
        let meu = self.ag.ditado.alvo.as_ref().is_none_or(|a| a.dono == DONO_COMPOSITOR);
        if estado.ativo() && meu {
            if let Some(pedido) = self.pilula(ui, &estado, false) {
                self.atender(ui.ctx(), pedido, DONO_COMPOSITOR);
            }
            return;
        }
        let ocupado = estado.ativo() && !meu;
        // v0.2.2: o microfone do vídeo, em botão redondo escuro com contorno.
        let r = super::t3::botao_redondo(ui, Icon::Mic, super::t3::REDONDO, false, false, !ocupado);
        let r = labeled(r, NOME_MIC).on_hover_text(dica_do_microfone(ocupado));
        if r.clicked() && !ocupado {
            let alvo = Alvo { dono: DONO_COMPOSITOR.into(), rotulo: self.rotulo_do_compositor() };
            let ctx = ui.ctx().clone();
            self.comecar_ditado_em(&ctx, alvo);
        }
    }

    pub(super) fn atender(&mut self, ctx: &egui::Context, pedido: Pedido, dono: &str) {
        match pedido {
            Pedido::Cancelar => self.cancelar_ditado(ctx),
            Pedido::Concluir => self.parar_ditado(ctx),
            Pedido::Pular => self.pular_limpeza(ctx),
            Pedido::Acao => match self.ag.ditado.controle.estado().acao {
                Some(AcaoErro::Configuracoes) => {
                    self.cancelar_ditado(ctx);
                    self.abrir_secao_voz();
                }
                _ => {
                    let rotulo = self.ag.ditado.alvo.as_ref().map(|a| a.rotulo.clone()).unwrap_or_else(|| self.rotulo_do_compositor());
                    self.comecar_ditado_em(ctx, Alvo { dono: dono.into(), rotulo });
                }
            },
        }
    }

    /// A cápsula de cada fase (`ComposerSpeechRecordingPill` e `VoiceInputErrorPill`).
    /// v0.2.2: o desenho do vídeo (q_021): pílula preta com contorno fino; gravando, ponto branco, tempo tabular, onda
    /// de barrinhas brancas, ✕ redondo escuro e ✓ redondo branco à direita. As outras fases usam a mesma cápsula, com
    /// o ✕ sempre na ponta direita.
    pub(super) fn pilula(&mut self, ui: &mut Ui, estado: &Estado, compacta: bool) -> Option<Pedido> {
        let h = if compacta { altura::PEQUENO } else { PILULA_ALTURA };
        let botao = if compacta { altura::MICRO } else { PILULA_BOTAO };
        let folga = (h - botao) / 2.0;
        let erro = estado.fase == Fase::Erro;
        let gravando = estado.fase == Fase::Gravando;
        let texto = if erro { estado.codigo.map(|c| c.rotulo()).unwrap_or("O ditado falhou").to_owned() } else { frase_da_fase(estado).unwrap_or_default() };
        let acao = if erro { acao_do_erro(estado) } else { None };
        let galeria = |s: &str, tam: f32, cor: Color32, ui: &Ui| ui.painter().layout_no_wrap(s.to_owned(), FontId::proportional(tam), cor);
        let largura_texto = galeria(&texto, tipo::CONTROLE, c_muted(), ui).size().x.min(220.0);
        let largura_acao = acao.map(|a| galeria(a, tipo::CONTROLE, c_ink(), ui).size().x + 20.0).unwrap_or(0.0);
        let largura_pular = galeria("Pular", tipo::CONTROLE, c_ink(), ui).size().x + 20.0;
        let onda_largura = if compacta { 48.0 } else { PILULA_ONDA };
        let (fonte_tempo, largura_tempo) = if compacta { (tipo::META, 30.0) } else { (tipo::CORPO, 36.0) };
        // Recuo esquerdo de 32 px de vídeo (≈ 14) antes do ponto; à direita, os botões a `folga` da borda.
        let inicio = if compacta { 8.0 } else { 14.0 };
        let miolo = if gravando {
            PONTO + 9.0 + largura_tempo + 8.0 + onda_largura + 8.0 + botao + 6.0 + botao
        } else if erro {
            14.0 + 6.0 + largura_texto + 6.0 + if acao.is_some() { largura_acao + 6.0 } else { 0.0 } + 2.0 + botao
        } else {
            16.0 + 8.0 + largura_texto + 8.0 + if estado.fase == Fase::Limpando { largura_pular + 6.0 } else { 0.0 } + botao
        };
        let largura = inicio + miolo + folga;
        let (rect, _) = ui.allocate_exact_size(vec2(largura, h), Sense::hover());
        let raio = (h / 2.0) as u8;
        // Preta de verdade (o vídeo põe a ilha em `#000` sobre o cartão), contorno fino; o erro só tinge a borda.
        let borda = if erro { mix(c_line(), c_perigo(), 0.45) } else { mix(c_card(), c_ink(), 0.14) };
        ui.painter().rect(rect, raio, c_paper(), Stroke::new(1.0_f32, borda), StrokeKind::Inside);
        let mut pedido = None;
        let mut x = rect.left() + inicio;
        let cy = rect.center().y;
        let botao_cancelar = |ui: &mut Ui, x: f32, pedido: &mut Option<Pedido>| {
            let r_x = Rect::from_center_size(pos2(x + botao / 2.0, cy), Vec2::splat(botao));
            let resp = ui.interact(r_x, ui.id().with(("ditado-x", compacta)), Sense::click());
            super::visual::pintar_botao_redondo(ui, &resp, r_x, Icon::Close, false);
            if resp.has_focus() {
                ui.painter().circle_stroke(r_x.center(), botao / 2.0 + 1.0, Stroke::new(1.5_f32, c_foco()));
            }
            let dica_x = if erro { "Dispensar (Esc)" } else { "Cancelar o ditado (Esc)" };
            if labeled(resp, if erro { "Dispensar o erro do ditado" } else { "Cancelar o ditado" }).on_hover_text(dica_x).clicked() {
                *pedido = Some(Pedido::Cancelar);
            }
        };
        if gravando {
            // O ponto acende e apaga devagar enquanto grava, como no vídeo.
            let s = self.ag.ditado.gravando_desde.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
            let pulso = if self.motion_on { 0.55 + 0.45 * (s * std::f32::consts::PI).cos().abs() } else { 1.0 };
            ui.painter().circle_filled(pos2(x + PONTO / 2.0, cy), PONTO / 2.0, c_ink().gamma_multiply(pulso));
            x += PONTO + 9.0;
            let r_tempo = Rect::from_min_size(pos2(x, cy - 10.0), vec2(largura_tempo, 20.0));
            ui.painter().text(pos2(x, cy), Align2::LEFT_CENTER, tempo(s as u64), FontId::proportional(fonte_tempo), c_ink());
            ui.interact(r_tempo, ui.id().with(("ditado-tempo", compacta)), Sense::hover())
                .on_hover_text(format!("Até {} por gravação", tempo(controle::LIMITE_GRAVACAO_S)));
            x += largura_tempo + 8.0;
            let onda = Rect::from_min_size(pos2(x, cy - h * 0.3), vec2(onda_largura, h * 0.6));
            onda_de_nivel(ui, onda, &self.ag.ditado.niveis, !self.motion_on);
            x += onda_largura + 8.0;
            botao_cancelar(ui, x, &mut pedido);
            x += botao + 6.0;
            let r_ok = Rect::from_center_size(pos2(x + botao / 2.0, cy), Vec2::splat(botao));
            let resp = ui.interact(r_ok, ui.id().with(("ditado-ok", compacta)), Sense::click());
            super::visual::pintar_botao_redondo(ui, &resp, r_ok, Icon::Check, true);
            if labeled(resp, "Concluir o ditado").on_hover_text(format!("Concluir o ditado ({ATALHO})")).clicked() {
                pedido = Some(Pedido::Concluir);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        } else if erro {
            icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, cy), Vec2::splat(14.0)), Icon::Alert, c_perigo());
            x += 14.0 + 6.0;
            let r_txt = Rect::from_min_size(pos2(x, cy - 9.0), vec2(largura_texto, 18.0));
            ui.painter().with_clip_rect(r_txt).text(pos2(x, cy), Align2::LEFT_CENTER, &texto, FontId::proportional(tipo::CONTROLE), c_ink());
            let completo = estado.erro.clone().unwrap_or_default();
            labeled(ui.interact(r_txt, ui.id().with(("ditado-erro", compacta)), Sense::hover()), &texto).on_hover_text(completo);
            x += largura_texto + 6.0;
            if let Some(a) = acao {
                let r_a = Rect::from_min_size(pos2(x, cy - botao / 2.0), vec2(largura_acao, botao));
                let resp = ui.interact(r_a, ui.id().with(("ditado-acao", compacta)), Sense::click());
                let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                ui.painter().rect(r_a, (botao / 2.0) as u8, mix(c_ink(), c_muted(), 0.25 * hover), Stroke::NONE, StrokeKind::Inside);
                ui.painter().text(r_a.center(), Align2::CENTER_CENTER, a, FontId::proportional(tipo::CONTROLE), c_paper());
                // O nome acessível do T3 (`aria-label`): "Open voice settings", "Retry transcription", "Record again".
                let nome = match estado.acao {
                    Some(AcaoErro::Configuracoes) => "Abrir as configurações de voz",
                    _ if estado.codigo == Some(controle::CodigoErro::TranscricaoFalhou) => "Tentar a transcrição de novo",
                    _ => "Gravar de novo",
                };
                if labeled(resp, nome).clicked() {
                    pedido = Some(Pedido::Acao);
                }
                x += largura_acao + 6.0;
            }
            x += 2.0;
            botao_cancelar(ui, x, &mut pedido);
        } else {
            super::t3::giro(ui, pos2(x + 8.0, cy), 14.0, c_muted());
            x += 16.0 + 8.0;
            let r_txt = Rect::from_min_size(pos2(x, cy - 9.0), vec2(largura_texto, 18.0));
            ui.painter().with_clip_rect(r_txt).text(pos2(x, cy), Align2::LEFT_CENTER, &texto, FontId::proportional(tipo::CONTROLE), c_muted());
            labeled(ui.interact(r_txt, ui.id().with(("ditado-fase", compacta)), Sense::hover()), &texto);
            x += largura_texto + 8.0;
            if estado.fase == Fase::Limpando {
                let r_p = Rect::from_min_size(pos2(x, cy - botao / 2.0), vec2(largura_pular, botao));
                let resp = ui.interact(r_p, ui.id().with(("ditado-pular", compacta)), Sense::click());
                let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                ui.painter().rect(r_p, (botao / 2.0) as u8, mix(c_paper(), c_ink(), 0.06 * hover), Stroke::new(1.0_f32, super::t3::c_contorno()), StrokeKind::Inside);
                ui.painter().text(r_p.center(), Align2::CENTER_CENTER, "Pular", FontId::proportional(tipo::CONTROLE), c_ink());
                if labeled(resp, "Pular a limpeza").clicked() {
                    pedido = Some(Pedido::Pular);
                }
                x += largura_pular + 6.0;
            }
            botao_cancelar(ui, x, &mut pedido);
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        }
        pedido
    }

    /// Enquanto o campo que grava está fora da tela, a pílula aparece no alto, com o nome do rascunho para voltar a ele
    /// (`GlobalVoiceInputIndicator`).
    pub(super) fn indicador_global(&mut self, ctx: &egui::Context) {
        let estado = self.ag.ditado.controle.estado().clone();
        let Some(alvo) = self.ag.ditado.alvo.clone() else { return };
        if !estado.ativo() {
            return;
        }
        let quadro = ctx.cumulative_frame_nr();
        let compositor_a_vista = alvo.dono == DONO_COMPOSITOR && quadro.saturating_sub(self.ag.ditado.quadro_compositor) <= 1;
        let campo_a_vista = alvo.dono != DONO_COMPOSITOR && self.ag.ditado.campos.contains_key(&alvo.dono);
        if compositor_a_vista || campo_a_vista || self.entrada.is_some() {
            return;
        }
        let mut pedido = None;
        let mut voltar = false;
        egui::Area::new(Id::new("ditado-indicador-global"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, vec2(0.0, 12.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(c_bright())
                    .stroke(Stroke::new(1.0_f32, c_line()))
                    .corner_radius(raio::BOLHA + 4)
                    .shadow(Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::BLACK.gamma_multiply(0.18) })
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = espaco::XS;
                            let rotulo: String = alvo.rotulo.chars().take(40).collect();
                            let r = ui.add(egui::Button::new(RichText::new(rotulo).size(tipo::CONTROLE).color(c_ink())).frame(false).min_size(vec2(0.0, altura::CONTROLE)));
                            if labeled(r, "Voltar ao rascunho que está ditando").on_hover_text("Voltar ao rascunho").clicked() {
                                voltar = true;
                            }
                            pedido = self.pilula(ui, &estado, false);
                        });
                    });
            });
        if voltar {
            self.page = Page::Home;
            self.t3.focus_composer = true;
        }
        if let Some(p) = pedido {
            self.atender(ctx, p, &alvo.dono);
        }
    }

    /// Microfone e pílula compactos para um campo de texto simples (`useTextFieldSpeech`). `id` é o do `TextEdit`
    /// (para ler o cursor). Devolve `true` se o texto mudou.
    pub(in crate::desktop) fn ditado_campo(&mut self, ui: &mut Ui, dono: &str, rotulo: &str, texto: &mut String, id: Id) -> bool {
        let mut mudou = false;
        if let Some((novo, selecao)) = self.ag.ditado.pendentes.remove(dono) {
            *texto = novo;
            let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(selecao.0))));
            st.store(ui.ctx(), id);
            ui.ctx().memory_mut(|m| m.request_focus(id));
            mudou = true;
        }
        let n = texto.chars().count();
        let selecao = egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range()).map(|r| (r.primary.index.min(r.secondary.index).min(n), r.primary.index.max(r.secondary.index).min(n))).unwrap_or((n, n));
        self.ag.ditado.campos.insert(dono.to_owned(), Rascunho { dono: dono.into(), texto: texto.clone(), selecao });
        let estado = self.ag.ditado.controle.estado().clone();
        let meu = self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono == dono);
        if estado.ativo() && meu {
            if let Some(p) = self.ag.ditado.parcial.as_ref().and_then(|p| super::carga_bg::tentar(p).map(|g| g.clone())).filter(|p| !p.texto().is_empty()) {
                previa(ui, &p, "Transcrição ao vivo");
            }
            if let Some(pedido) = self.pilula(ui, &estado, true) {
                self.atender(ui.ctx(), pedido, dono);
            }
        } else {
            let ocupado = estado.ativo();
            let r = labeled(botao_icone(ui, Icon::Mic, altura::PEQUENO, !ocupado), NOME_MIC).on_hover_text(if ocupado { "Outro campo está ditando".to_owned() } else { format!("Ditar por voz ({ATALHO})") });
            if r.clicked() && !ocupado {
                let ctx = ui.ctx().clone();
                self.comecar_ditado_em(&ctx, Alvo { dono: dono.into(), rotulo: rotulo.into() });
            }
        }
        mudou
    }
}
