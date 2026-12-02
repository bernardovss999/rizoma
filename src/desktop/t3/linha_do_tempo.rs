//! A linha do tempo da conversa (`chat/MessagesTimeline.tsx`): bolha do usuário, resposta do agente e grupos de trabalho.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/MessagesTimeline.tsx).

use super::*;

/// Espaço entre mensagens (o padrão de 16 px do `MessagesTimeline` do t3code; antes 14).
const ENTRE_MENSAGENS: f32 = espaco::L;
/// Disco com o logo de quem respondeu.
const AVATAR: f32 = 28.0;
/// A partir de quantas mensagens a conversa nunca medida usa altura estimada nas mais antigas.
const ESTIMAR_A_PARTIR_DE: usize = 24;
/// Quantas mensagens de fora da tela, ainda sem medida, são medidas em cada quadro.
const MEDIDAS_POR_QUADRO: usize = 12;
/// As últimas mensagens são sempre desenhadas (o fim da conversa, onde a pessoa está).
const MENSAGENS_SEMPRE_DESENHADAS: usize = 12;

/// Altura de uma mensagem ainda não medida, pelo tamanho do texto e da coluna (só para pular o que está fora da tela).
pub(in crate::desktop) fn altura_estimada(message: &crate::threads::Message, lane: f32) -> f32 {
    let por_linha = (lane / 7.6).max(20.0);
    let linhas: f32 = message.text.split('\n').map(|l| (l.chars().count() as f32 / por_linha).ceil().max(1.0)).sum();
    match message.role {
        Role::User => 38.0 + 22.0 * linhas,
        Role::Note => 30.0,
        Role::Agent => 56.0 + 24.0 * linhas + 30.0 * message.tools.len() as f32 + if message.diff.is_empty() { 0.0 } else { 56.0 },
    }
}

impl Desktop {
    /// A conversa, como a timeline do t3code (`MessagesTimeline`): só as mensagens perto da área visível são
    /// desenhadas; as outras ocupam a altura medida da última vez. A thread não é mais copiada inteira a cada quadro:
    /// copia-se o cabeçalho dela e só as mensagens desenhadas.
    pub(in crate::desktop) fn t3_timeline(&mut self, ui: &mut Ui, index: usize) {
        crate::desktop::cartao_thread::atender(ui.ctx(), &self.threads); // ENCAIXE paridade-c (T3 #38895)
        let Some(index) = self.indice_aberto(index) else { return };
        let thread = self.cabecalho_da_thread(index);
        let count = self.threads[index].messages.len();
        // `mark_seen` só olha o id e quantas mensagens há: sem sonda nem cópia.
        self.mark_seen(&thread.id, count);
        let run_started = self.runs.get(&thread.id).map(|r| r.started);
        let now = motion::get(ui.ctx()).now;
        let mut drawn = 0;
        let ir_ao_fim = Id::new(("rolar-ao-fim", &thread.id));
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
            self.t3.busca.0 = true;
        }
        if self.t3.busca.0 && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.t3.busca = (false, String::new(), 0, false);
        }
        let achados = if self.t3.busca.0 { crate::t3::busca_conversa::achados(self.threads[index].messages.iter().map(|m| m.text.as_str()), &self.t3.busca.1) } else { Vec::new() };
        if self.t3.busca.0 {
            self.barra_de_busca(ui, &achados, index);
        }
        let achado_atual = achados.get(self.t3.busca.2.min(achados.len().saturating_sub(1))).copied();
        let rolar_ao_achado = std::mem::take(&mut self.t3.busca.3);
        self.estado_preparar_timeline(ui, index);
        // T3 #41184: a leitura fica no mesmo ponto quando a coluna muda de largura (painel lateral).
        let leitura_id = Id::new(("posicao-de-leitura", &thread.id));
        let leitura_antes: Option<crate::t3::posicao_de_leitura::Ancora> = ui.data(|d| d.get_temp(leitura_id));
        let mut leitura_nova: Option<crate::t3::posicao_de_leitura::Ancora> = None;
        let mut leitura_reserva: Option<crate::t3::posicao_de_leitura::Ancora> = None;
        // Como o T3 (`shouldPreserveReadingPosition`): com a busca aberta, a busca decide onde a conversa fica.
        let leitura_antes = leitura_antes.filter(|_| !self.t3.busca.0);
        let mut leitura_alvo: Option<f32> = None;
        let mut largura_da_coluna = 0.0_f32;
        let mut medidas_do_quadro = MEDIDAS_POR_QUADRO;
        let mut falta_medir = false;
        // No quadro depois de voltar à leitura, o fim não puxa: a coluna mais larga encolhe o conteúdo e o egui
        // marcaria "no fim" ao cortar o deslocamento antigo.
        let leitura_voltou = Id::new(("posicao-de-leitura-voltou", &thread.id));
        let segura_o_fim = !ui.data(|d| d.get_temp::<bool>(leitura_voltou)).unwrap_or(false);
        let saida = egui::ScrollArea::vertical()
            .id_salt(("t3-conversa", &thread.id))
            .stick_to_bottom(segura_o_fim)
            .auto_shrink([false, false])
            // v0.1.6: rolagem inercial; grudada no fim, cada linha nova da resposta desliza em vez de saltar.
            .suave(ui, ("t3-conversa", &thread.id))
            .show_viewport(ui, |ui, viewport| {
                self.note_glide(ui);
                let top = ui.max_rect().top();
                // Uma margem acima e abaixo da área visível: a rolagem não mostra buraco antes do quadro seguinte.
                let wanted = viewport.expand2(vec2(0.0, 600.0));
                let full = ui.available_width();
                let lane = (full - 40.0).min(LANE);
                largura_da_coluna = lane;
                ui.horizontal_top(|ui| {
                    ui.add_space(((full - lane) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(lane);
                        ui.add_space(super::fade_lista::ALTURA_CABECALHO);
                        self.group_tabs(ui, index);
                        self.faixa_eventos(ui, index);
                        if count == 0 {
                            ui.label(RichText::new("Envie uma mensagem para começar a conversa.").color(c_muted()));                        }
                        for at in 0..count {
                            if self.estado_antes_da_mensagem(ui, at) {
                                continue;
                            }
                            let key = format!("{}#{at}", thread.id);
                            let last = at + 1 == count;
                            // A assinatura não leva a largura: arrastar a borda da janela não joga fora as alturas medidas (as
                            // mensagens à vista se medem de novo; as de fora ficam com a altura de antes até aparecerem).
                            let sig = timeline_sig(&self.threads[index].messages[at], 0.0);
                            let y = ui.cursor().top() - top;
                            let guardada = self.t3.heights.get(&key).copied();
                            let cached = guardada.filter(|(s, _)| *s == sig).map(|(_, h)| h);
                            // Conversa longa aberta pela primeira vez: sem altura medida, estima pelo tamanho do texto (como o
                            // `estimateSize` do `LegendList` do T3) em vez de desenhar todas as mensagens no primeiro quadro.
                            let estimada = if guardada.is_none() && count >= ESTIMAR_A_PARTIR_DE && at + MENSAGENS_SEMPRE_DESENHADAS < count {
                                Some(altura_estimada(&self.threads[index].messages[at], lane))
                            } else {
                                None
                            };
                            let pular = self.t3.estado.pular == Some(at);
                            let fora = at + 2 < count && cached.or(estimada).is_some_and(|h| y + h < wanted.top() || y > wanted.bottom());
                            // As de fora da tela ainda sem medida são medidas aos poucos, algumas por quadro: em poucos
                            // quadros as alturas são reais, sem desenhar tudo de uma vez.
                            let medir_agora = fora && cached.is_none() && medidas_do_quadro > 0;
                            if medir_agora {
                                medidas_do_quadro -= 1;
                            }
                            if fora
                                && !medir_agora
                                && let Some(height) = cached.or(estimada)
                            {
                                falta_medir |= cached.is_none();
                                let (r, _) = ui.allocate_exact_size(vec2(lane, height), Sense::hover());
                                if (rolar_ao_achado && achado_atual == Some(at)) || pular {
                                    ui.scroll_to_rect(r, Some(Align::Center));
                                    if pular {
                                        self.t3.estado.pular = None;
                                    }
                                }
                                ui.add_space(ENTRE_MENSAGENS);
                                continue;
                            }
                            drawn += 1;
                            let message = self.threads[index].messages[at].clone();
                            let before = ui.cursor().top();
                            // Cada mensagem nova sobe e aparece (as que já estavam na tela não animam).
                            let t = self.appear(ui, &thread.id, &key);
                            crate::t3::posicao_de_leitura::abrir_coleta(ui.ctx());
                            ui.scope(|ui| {
                                ui.multiply_opacity(t);
                                ui.add_space(10.0 * (1.0 - t));
                                match message.role {
                                    Role::User => self.user_bubble(ui, &message, lane, &key, if run_started.is_none() { Some(at) } else { None }, &thread.id, crate::t3::selecao::pedido_enviando(self.threads[index].messages.get(at + 1))),
                                    Role::Note => self.divisor_de_nota(ui, &message.text),
                                    Role::Agent => self.agent_message(ui, index, &thread, at, &message, last, lane, if last { run_started.map(|s| (now - s).max(0.0)) } else { None }),
                                }
                            });
                            if achados.contains(&at) {
                                let r = Rect::from_min_max(pos2(ui.max_rect().left() - 6.0, before), pos2(ui.max_rect().right(), ui.cursor().top()));
                                let forte = achado_atual == Some(at);
                                ui.painter().rect_stroke(r, raio::LINHA, Stroke::new(if forte { 1.5_f32 } else { 1.0_f32 }, if forte { c_ink() } else { c_line() }), egui::StrokeKind::Outside);
                                if (rolar_ao_achado && forte) || pular {
                                    ui.scroll_to_rect(r, Some(Align::Center));
                                    if pular {
                                        self.t3.estado.pular = None;
                                    }
                                }
                            } else if pular {
                                ui.scroll_to_rect(Rect::from_min_max(pos2(ui.max_rect().left(), before), pos2(ui.max_rect().right(), ui.cursor().top())), Some(Align::Center));
                                self.t3.estado.pular = None;
                            }
                            if t >= 1.0 {
                                self.t3.heights.insert(key, (sig, ui.cursor().top() - before));
                            }
                            let (y0, altura) = (before - top, ui.cursor().top() - before);
                            let blocos: Vec<(f32, f32)> = crate::t3::posicao_de_leitura::fechar_coleta(ui.ctx()).into_iter().map(|(a, b)| (a - top, b - top)).collect();
                            if let Some(antes) = &leitura_antes
                                && leitura_alvo.is_none()
                                && let Some(alvo) = match antes.bloco {
                                    Some(_) => crate::t3::posicao_de_leitura::restaurar_no_bloco(antes, lane, at, &blocos),
                                    None => crate::t3::posicao_de_leitura::restaurar(antes, lane, at, y0, altura),
                                }
                            {
                                leitura_alvo = Some(alvo);
                                leitura_nova = Some(crate::t3::posicao_de_leitura::Ancora { largura: lane, ..*antes });
                            }
                            if leitura_nova.is_none() {
                                leitura_nova = crate::t3::posicao_de_leitura::capturar_no_bloco(lane, at, &blocos, viewport.top(), viewport.height());
                            }
                            if leitura_reserva.is_none() {
                                leitura_reserva = crate::t3::posicao_de_leitura::capturar(lane, at, y0, altura, viewport.top(), false);
                            }
                            ui.add_space(ENTRE_MENSAGENS);
                        }
                        self.estado_fim_da_timeline(ui, index);
                        let altura = ui.data(|d| d.get_temp::<f32>(super::fade_lista::id_altura()).unwrap_or(0.0));
                        ui.add_space(super::fade_lista::espaco_rodape(altura));
                        ui.add_space(6.0);
                    });
                });
                super::fade_lista::pintar_topo(ui);
                if ui.data_mut(|d| d.remove_temp::<bool>(ir_ao_fim)).unwrap_or(false) || self.t3.estado.ir_ao_fim {
                    self.t3.estado.ir_ao_fim = false;
                    ui.scroll_to_cursor(Some(Align::BOTTOM));
                }
            });
        self.estado_minimapa(ui, index, saida.inner_rect);
        let longe = saida.content_size.y - (saida.state.offset.y + saida.inner_rect.height());
        // O compositor (desenhado antes da conversa) pode pedir o descarte deste quadro quando a linha de chips muda de
        // nível, o que acontece justamente quando a coluna muda de largura. Restaurar a leitura num quadro descartado
        // gravava a âncora nova e o deslocamento medidos num layout que ia ser refeito: o parágrafo lido saía do lugar.
        // Num quadro descartado, nada de leitura é gravado; o quadro refeito restaura com o layout assentado.
        if !ui.ctx().will_discard() {
            if let Some(alvo) = leitura_alvo {
                let mut estado = saida.state;
                estado.offset.y = alvo;
                estado.store(ui.ctx(), saida.id);
                ui.ctx().request_repaint();
            }
            ui.data_mut(|d| d.insert_temp(leitura_voltou, leitura_alvo.is_some()));
            match leitura_nova.or(leitura_reserva) {
                Some(mut ancora) => {
                    ancora.no_fim = leitura_alvo.is_none() && longe < 4.0;
                    ui.data_mut(|d| d.insert_temp(leitura_id, ancora));
                }
                None if largura_da_coluna > 0.0 => ui.data_mut(|d| d.remove::<crate::t3::posicao_de_leitura::Ancora>(leitura_id)),
                None => {}
            }
        }
        if falta_medir {
            ui.ctx().request_repaint();
        }
        if longe > 240.0 {
            let pos = pos2(saida.inner_rect.center().x, saida.inner_rect.bottom() - 14.0);
            egui::Area::new(Id::new(("rolar-ao-fim-botao", &thread.id))).order(egui::Order::Foreground).fixed_pos(pos).pivot(Align2::CENTER_BOTTOM).show(ui.ctx(), |ui| {
                Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::BOLHA).inner_margin(margem(espaco::S, 0.0)).show(ui, |ui| {
                    let esperando = self.threads[index].messages.last().map(|m| crate::t3::subagentes::running(&m.subagents)).filter(|n| *n > 0).map(crate::t3::subagentes::waiting_label);
                    let resumo = crate::t3::estado_conversa::resumo_ao_fim(esperando.as_deref(), self.threads[index].queue.len());
                    let rotulo = resumo.map_or("Rolar até o fim".to_string(), |r| format!("Rolar até o fim · {r}"));
                    if ghost_button(ui, Icon::ChevronDown, &rotulo).clicked() {
                        ui.data_mut(|d| d.insert_temp(ir_ao_fim, true));
                        ui.ctx().request_repaint();
                    }
                });
            });
        }
        self.t3.drawn = drawn;
    }

    /// A mensagem de quem pede, como o `TimelineUserMessageRow` do t3code: bolha à direita, até 80% da coluna, raio de
    /// 16 px e só o texto dentro. A hora e "Editar" ficam embaixo da bolha, em cinza. Até a v0.1.4 iam dentro dela, em
    /// cor de link, e uma frase curta virava uma bolha com o dobro da altura.
    /// `editable`: a posição do pedido quando dá para editar ("Editar daqui", como o t3code).
    pub(in crate::desktop) fn user_bubble(&mut self, ui: &mut Ui, message: &crate::threads::Message, lane: f32, key: &str, editable: Option<usize>, thread_id: &str, enviando: bool) {
        if !message.scheduled_task.is_empty() {
            return self.mensagem_de_automacao(ui, message, lane, key, thread_id, editable);
        }
        // Como o t3code (`group-hover:opacity-100`): a hora e "Editar" só aparecem com o mouse sobre a mensagem.
        let visivel = revelar(ui, key, false);
        let texto = crate::t3::selecao::texto_da_bolha(&message.text);
        self.cabecalho_da_bolha(ui, message, enviando);
        let linha = ui.scope(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let r = raio::BOLHA;
                Frame::new().fill(crate::tema::c_bubble()).corner_radius(CornerRadius { nw: r, ne: r, sw: r, se: raio::LINHA }).inner_margin(margem(espaco::M + espaco::XXS, espaco::S + espaco::XXS)).show(ui, |ui| {
                    ui.set_max_width(lane * 0.8 - 28.0);
                    self.anexos_da_bolha(ui, &message.text, key);
                    self.chips_da_bolha(ui, &message.text);
                    if !texto.is_empty() && crate::t3::pedido_chips::tem_chip(&texto) {
                        let mut job = egui::text::LayoutJob::default();
                        job.wrap.max_width = ui.available_width();
                        for trecho in crate::t3::pedido_chips::dividir(&texto) {
                            let chip = !matches!(trecho, crate::t3::pedido_chips::Trecho::Texto(_));
                            let mut formato = egui::text::TextFormat::simple(if chip { FontId::monospace(tipo::LEITURA - 1.5) } else { FontId::proportional(tipo::LEITURA) }, c_ink());
                            if chip {
                                formato.background = crate::tema::c_md().codigo_bg;
                            }
                            job.append(&trecho.rotulo(), 0.0, formato);
                        }
                        ui.add(egui::Label::new(job).wrap().selectable(true));
                    } else if self.t3.busca.0 {
                        super::estado_ui::texto_realcado(ui, &message.text, &self.t3.busca.1, tipo::LEITURA);
                    } else if !texto.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&texto).size(tipo::LEITURA).color(c_ink())).wrap().selectable(true));
                    }
                });
            });
            ui.add_space(-espaco::XXS);
            // Dentro de um `horizontal` (altura da linha): direto na coluna, o `Align::Center` centralizava na altura
            // ilimitada da rolagem e mandava a linha para longe, esticando a conversa.
            ui.horizontal(|ui| {
                ui.multiply_opacity(visivel);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::XS;
                    ui.add_space(espaco::XS);
                    ui.label(RichText::new(clock(&message.at)).size(tipo::META).color(c_muted()));
                    self.botao_link_do_prompt(ui, &message.text);
                    if ghost_button_rotulado(ui, Icon::Copy, "Copiar", "Copiar este pedido").clicked() {
                        ui.ctx().copy_text(crate::t3::conversa_extras::texto_para_copiar(&message.text).to_owned());
                        self.notice("Pedido copiado.", false);
                    }
                    if let Some(at) = editable
                        && ghost_button_rotulado(ui, Icon::Pencil, "Editar", "Editar este pedido").on_hover_text("Editar este pedido e refazer a conversa a partir dele").clicked()
                    {
                        self.start_edit(at);
                    }
                    if let Some(at) = editable
                        && ghost_button_rotulado(ui, Icon::Branch, "Voltar até aqui", "Voltar a conversa até esta mensagem").clicked()
                    {
                        self.pedir_volta(thread_id, at);
                    }
                });
            });
        });
        lembrar(ui, key, linha.response.rect);
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::desktop) fn agent_message(&mut self, ui: &mut Ui, thread_index: usize, thread: &Thread, at: usize, message: &crate::threads::Message, last: bool, lane: f32, running: Option<f64>) {
        let key = format!("{}#{at}", thread.id);
        let live = running.is_some() && message.ok.is_none();
        let visivel = revelar(ui, &key, last);
        let fila = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::M;
            // Quem respondeu (o Rizoma conversa com vários agentes): logo do agente num disco neutro de 28 px. O T3 não
            // tem avatar; aqui ele fica, mas discreto: o disco menta de 36 px disputava com o botão de enviar, a única
            // superfície cheia de menta.
            // v0.2.2: o ladrilho do vídeo (logo cinza num quadrado arredondado), no lugar do disco.
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(AVATAR), Sense::hover());
            // Chat de várias IAs: quem falou nesta mensagem (o alvo da conversa é só o da vez).
            let quem = if message.author.is_empty() { thread.target.clone() } else { Target::Cli { label: message.author.clone() } };
            super::ladrilho_do_logo(ui.painter(), target_logo(&quem), tile);
            ui.vertical(|ui| {
                ui.set_width(lane - AVATAR - espaco::M);
                ui.horizontal(|ui| {
                    ui.set_min_height(AVATAR);
                    ui.label(RichText::new(quem.label()).font(font(tipo::TITULO_SECAO, "dm-bold")).color(c_ink()));
                    if let Some(origem) = crate::t3::selecao::rotulo_de_origem(crate::threads::Role::Agent, None) {
                        ui.label(RichText::new(origem).size(tipo::META).color(c_muted()));
                    }
                    ui.label(RichText::new(clock(&message.at)).size(tipo::META).color(c_muted()));
                    if message.ok == Some(false) {
                        tag(ui, "com erro", c_perigo().gamma_multiply(0.22), DEEP);
                    }
                    if !message.model.is_empty() {
                        tag(ui, &crate::t3::models::versioned_label(&message.model, ""), PALE.gamma_multiply(0.6), DEEP);
                    }
                    if message.tool_failures > 0 {
                        tag(ui, &format!("{} {}", message.tool_failures, if message.tool_failures == 1 { "falha de ferramenta" } else { "falhas de ferramenta" }), c_perigo().gamma_multiply(0.22), DEEP);
                    }
                    if message.reverted {
                        tag(ui, "desfeito", c_aviso().gamma_multiply(0.25), DEEP);
                    }
                    // v0.2.2: "◌ Rodando há 23s" à direita do nome, como no vídeo (q_033–035).
                    if live {
                        let secs = running.unwrap_or(0.0) as u64;
                        super::super::relogio::a_cada(ui.ctx(), super::super::relogio::SEGUNDO, stamp_ms(&crate::local::now_stamp()) as i64);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("Rodando há {}", elapsed_label(secs))).size(tipo::CORPO).color(c_muted()));
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(icone::PADRAO), Sense::hover());
                            super::giro(ui, r.center(), icone::PADRAO, c_muted());
                        });
                    }
                });
                if !message.aviso.is_empty() {
                    ui.label(RichText::new(&message.aviso).size(tipo::SECUNDARIO).color(c_aviso()));
                }
                for texto in &message.orientations {
                    orientacao(ui, texto, true);
                }
                if let Some(texto) = &message.pending_orientation {
                    orientacao(ui, texto, false);
                }
                self.thinking_ui(ui, &key, message, live);
                // Grupo de trabalho: recolhido depois de pronto, aberto enquanto trabalha.
                let steps = message.tools.len();
                if crate::t3::resposta_saindo::mostra_pensando(self.t3.rec.tools, live, crate::t3::resposta_saindo::saindo(ui.ctx(), &thread.id)) {
                    // v0.1.6: o orbe vivo do agente pensando (respira e dá um pulo quando chega passo ou texto).
                    pensando(ui, &key, "Pensando…", (message.tools.len() + message.text.len() + message.thinking.len()) as u64);
                }
                let ok_do_grupo = crate::t3::atividade::ToolCalls::resultado_para_grupo(message.ok, crate::t3::timeline::is_usage_limit(&message.text));
                if self.t3.rec.tools.shows_group(steps, live, ok_do_grupo) {
                    let open = if live { !self.t3.closed_groups.contains(&key) } else { self.t3.open_groups.contains(&key) };
                    let label = if live {
                        // v0.2.2: o tempo foi para o cabeçalho ("Rodando há 23s"); aqui fica só a contagem de passos.
                        if steps > 0 { passos(steps) } else { "Começando…".to_owned() }
                    } else {
                        let tipos: Vec<_> = message.tools.iter().map(|t| { let (n, d) = t.split_once(" · ").unwrap_or((t.as_str(), "")); step_title(n, d, false).0 }).collect();
                        let resumo = crate::t3::conversa_extras::resumo_agrupado(&tipos);
                        let base = if message.secs > 0.0 { format!("Trabalhou por {}", duration_label((message.secs * 1000.0) as u64)) } else { "Trabalhou".to_owned() };
                        if resumo.is_empty() { format!("{base} · {}", passos(steps)) } else { format!("{base} · {resumo}") }
                    };
                    // Linha "Trabalhou por…" do `TimelineWorkGroupRows` do t3code: fantasma, seta e texto cinza que vira
                    // tinta no hover (antes era um botão contornado de 32 px que pesava mais que a resposta).
                    let galley = ui.painter().layout_no_wrap(label, FontId::proportional(tipo::CORPO), c_muted());
                    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 36.0, altura::PEQUENO), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
                    let cor = mix(c_muted(), c_ink(), if open { 0.5 + 0.5 * hover } else { hover });
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), Vec2::splat(icone::MINI)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, cor);
                    // v0.1.6: brilho num cosseno liso a 30 fps (o `|sin|` tinha quina e só redesenhava a 4 fps).
                    let shine = if live { movimento::brilho_vivo(ui.ctx(), 1.05, 0.55) } else { 1.0 };
                    ui.painter().galley_with_override_text_color(pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0), galley, if live { c_ink().gamma_multiply(shine) } else { cor });
                    if response.clicked() {
                        let (set, other) = if live { (&mut self.t3.closed_groups, open) } else { (&mut self.t3.open_groups, !open) };
                        if other {
                            set.insert(key.clone());
                        } else {
                            set.remove(&key);
                        }
                    }
                    if open {
                        let skip = steps.saturating_sub(60);
                        for (i, tool) in message.tools.iter().enumerate().skip(skip) {
                            let ativo = live && i + 1 == steps;
                            self.passo_de_atividade(ui, &key, i, tool, message.atividade.get(i), ativo, &message.diff);
                        }
                    } else {
                        if message.tool_failures > 0 {
                            ui.label(RichText::new(crate::t3::atividade_blocos::FALHA_DA_FERRAMENTA).size(tipo::SECUNDARIO).color(c_perigo()));
                        }
                        if let Some(aviso) = message.tools.iter().find_map(|tool| {
                            let (_, detail) = tool.split_once(" · ").unwrap_or((tool.as_str(), ""));
                            crate::t3::atividade_blocos::texto_limite(detail)
                        }) {
                            ui.label(RichText::new(aviso).size(tipo::SECUNDARIO).color(c_aviso()));
                        }
                    }
                    ui.add_space(4.0);
                }
                self.linha_de_compactacao(ui, message);
                self.cartao_de_plano(ui, &key, message, &thread.cwd);
                self.linha_de_aprovacao(ui, &thread.id);
                if let Some(v) = &message.verification {
                    let falhou = v.failed();
                    tag(ui, &crate::t3::atividade_blocos::selo_verificacao(v), if falhou { c_perigo().gamma_multiply(0.22) } else { c_bright() }, if falhou { c_perigo() } else { c_ink() });
                }
                self.linhas_de_evento(ui, thread_index, at, message);
                self.subagents_ui(ui, &key, message, live);
                self.resto_da_fatia(ui, thread_index, at, message);
                self.todos_ui(ui, message);
                if message.text.is_empty() && live {
                    if steps == 0 && message.thinking.is_empty() {
                        pensando(ui, &key, "Esperando a primeira resposta…", 0);
                    }
                } else {
                    let context = ui.ctx().clone();
                    let cwd = thread.cwd.clone();
                    ui.data_mut(|d| d.insert_temp(super::inicio::pasta_do_markdown_id(), cwd.clone()));
                    let mut open_link = |href: &str| {
                        let Some(target) = crate::t3::markdown::resolve_link_target(href, &cwd) else { return };
                        let context = context.clone();
                        self.background(
                            &context,
                            move || super::inicio::open_markdown_target(target),
                            |desktop, result| {
                                if let Err(error) = result {
                                    desktop.notice(format!("Não consegui abrir o link: {error}"), true);
                                }
                            },
                        );
                    };
                    let (corpo, erro) = crate::t3::conversa_extras::separar_erro(&message.text);
                    if corpo.trim().is_empty() && erro.is_none() && !live && message.ok == Some(true) && steps == 0 {
                        ui.label(RichText::new("(resposta vazia)").size(tipo::CORPO).color(c_muted()));
                    } else if !corpo.trim().is_empty() {
                        markdown(ui, corpo, &mut open_link);
                        // ENCAIXE: chip de thread (`t3-thread://`) pede para abrir a conversa.
                        if let Some(thread_id) = ui.data(|d| d.get_temp::<String>(Id::new("markdown-abrir-thread"))) {
                            ui.data_mut(|d| d.insert_temp(Id::new("markdown-abrir-thread"), String::new()));
                            if !thread_id.is_empty() {
                                self.open_thread(&thread_id);
                            }
                        }
                        self.camada_de_selecao(ui, &thread.id, at, corpo);
                    }
                    if let Some(erro) = erro {
                        self.error_banner(ui, thread, at, &key, erro);
                    }
                }
                // Arquivos alterados, com +/− quando há diff.
                let (files, diff_total) = self.parsed_diff_total(&key, &message.diff);
                let mut paths: Vec<String> = files.iter().map(|f| f.path().to_owned()).collect();
                for file in &message.files {
                    let short = file.replace('\\', "/");
                    if !paths.iter().any(|p| short.ends_with(p.as_str()) || p.ends_with(short.as_str())) {
                        paths.push(short);
                    }
                }
                if !paths.is_empty() {
                    // Cartão de arquivos alterados (`ChangedFilesTree` do t3code): raio de 8, cabeçalho de 13 px em
                    // negrito, linhas de 28 px com o caminho em mono.
                    ui.add_space(espaco::LINHA);
                    // v0.2.2: o rodapé do vídeo (q_035): ícone de arquivo, "3 arquivos alterados" em 500, "+134" em branco e
                    // "−3" em cinza (sem verde/vermelho) e "Ver diff ›" à direita.
                    let cartao = Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, super::c_contorno())).corner_radius(raio::CARTAO).inner_margin(margem(espaco::L, espaco::S)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.set_min_height(altura::PADRAO);
                            ui.spacing_mut().item_spacing.x = espaco::S;
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(icone::PADRAO), Sense::hover());
                            icon(ui.painter(), r, Icon::File, c_ink());
                            ui.label(RichText::new(if paths.len() == 1 { "1 arquivo alterado".to_owned() } else { format!("{} arquivos alterados", paths.len()) }).font(font(tipo::CORPO, "medio")).color(c_ink()));
                            let total = diff_total;
                            if !total.is_zero() {
                                // ENCAIXE: o cabeçalho do cartão usa o +1.2k compacto.
                                let (mais, menos) = crate::t3::markdown_conversa::rotulo_diff(total.additions as u64, total.deletions as u64);
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(RichText::new(mais).monospace().size(tipo::SECUNDARIO + 0.5).color(c_ink()));
                                ui.label(RichText::new(menos).monospace().size(tipo::SECUNDARIO + 0.5).color(c_muted()));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if !files.is_empty() && super::link_ver_diff(ui).clicked() {
                                    self.t3.diff_open = true;
                                    self.t3.diff.live = false;
                                    crate::desktop::diff_turno::escolher(ui.ctx(), &thread.id, Some(at)); // ENCAIXE paridade-c: abre o diff deste turno
                                }
                            });
                        });
                        let entradas: Vec<(String, Option<diff::Stat>)> = paths
                            .iter()
                            .map(|path| (path.clone(), files.iter().find(|f| f.path() == path).filter(|f| !f.binary).map(|f| diff::Stat { additions: f.additions, deletions: f.deletions })))
                            .collect();
                        let linhas = crate::t3::arquivos_alterados::linhas(&entradas);
                        let estado_id = Id::new(("arquivos-fechados", &key));
                        let mut fechadas: HashSet<String> = ui.data(|d| d.get_temp(estado_id)).unwrap_or_default();
                        if linhas.iter().any(|l| l.is_dir) {
                            ui.horizontal(|ui| {
                                if ghost_button(ui, Icon::ChevronDown, "Expandir tudo").clicked() {
                                    fechadas.clear();
                                }
                                if ghost_button(ui, Icon::ChevronRight, "Recolher tudo").clicked() {
                                    fechadas = crate::t3::arquivos_alterados::todas_as_pastas(&linhas);
                                }
                            });
                        }
                        for linha in diff::visible_rows(&linhas, &fechadas).into_iter().take(80) {
                            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), altura::CONTROLE), Sense::click());
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                            ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
                            let x = rect.left() + 12.0 + linha.depth as f32 * 14.0;
                            if linha.is_dir {
                                let aberta = !fechadas.contains(&linha.path);
                                icon(ui.painter(), Rect::from_center_size(pos2(x, rect.center().y), Vec2::splat(icone::PEQUENO)), if aberta { Icon::ChevronDown } else { Icon::ChevronRight }, c_muted());
                            } else {
                                icon(ui.painter(), Rect::from_center_size(pos2(x, rect.center().y), Vec2::splat(icone::PEQUENO)), Icon::File, c_muted());
                            }
                            let mut nome = linha.name.clone();
                            let reserva = if linha.stat.is_some() { 110.0 } else { 20.0 };
                            let maximo = (rect.right() - x - 16.0 - reserva).max(40.0);
                            while nome.chars().count() > 8 && ui.painter().layout_no_wrap(nome.clone(), FontId::monospace(tipo::MONO), c_ink()).size().x > maximo {
                                let corte = nome.chars().count() / 2;
                                nome = format!("…{}", nome.chars().skip(nome.chars().count() - corte + 1).collect::<String>());
                            }
                            ui.painter().text(pos2(x + 16.0, rect.center().y), Align2::LEFT_CENTER, nome, FontId::monospace(tipo::MONO), if linha.is_dir { c_muted() } else { c_ink() });
                            if let Some(stat) = linha.stat {
                                // v0.2.2: monocromático, como no vídeo.
                                let del = ui.painter().text(pos2(rect.right() - 6.0, rect.center().y), Align2::RIGHT_CENTER, format!("−{}", diff::compact_count(stat.deletions as u64)), FontId::monospace(tipo::META), c_muted());
                                ui.painter().text(pos2(del.left() - 8.0, rect.center().y), Align2::RIGHT_CENTER, format!("+{}", diff::compact_count(stat.additions as u64)), FontId::monospace(tipo::META), c_ink());
                            }
                            if response.clicked() {
                                if linha.is_dir {
                                    if !fechadas.remove(&linha.path) {
                                        fechadas.insert(linha.path.clone());
                                    }
                                } else if linha.stat.is_some() {
                                    self.t3.diff_open = true;
                                    self.t3.diff.live = false;
                                    crate::desktop::diff_turno::escolher(ui.ctx(), &thread.id, Some(at)); // ENCAIXE paridade-c: abre o diff deste turno
                                    self.t3.diff.picked = Some(linha.path.clone());
                                }
                            }
                        }
                        ui.data_mut(|d| d.insert_temp(estado_id, fechadas));
                        if linhas.len() > 80 {
                            ui.label(RichText::new(format!("mais {} no diff completo", linhas.len() - 80)).size(tipo::SECUNDARIO).color(c_muted()));
                        }
                    });
                    super::brilho_do_canto(ui.painter(), cartao.response.rect, raio::CARTAO as f32);
                }
                if message.ok.is_some() {
                    ui.add_space(espaco::XXS);
                    // Regressão v0.1.5: a linha não quebrava e, na janela mínima, o uso do turno saía da coluna. Agora
                    // quebra como a linha de meta do t3code (`TimelineAssistantRows`), sem cortar nada.
                    ui.horizontal_wrapped(|ui| {
                        ui.multiply_opacity(visivel);
                        ui.spacing_mut().item_spacing = vec2(espaco::XXS, espaco::XXS);
                        if ghost_button(ui, Icon::Copy, "Copiar").clicked() {
                            ui.ctx().copy_text(message.text.clone());
                            self.notice("Resposta copiada.", false);
                        }
                        if ghost_button(ui, Icon::Branch, "Bifurcar").on_hover_text("Abre uma conversa nova com o histórico até esta mensagem; a original não muda.").clicked()
                            && let Some(index) = self.threads.iter().position(|t| t.id == thread.id)
                        {
                            self.fork_thread(index, at);
                        }
                        if ghost_button(ui, Icon::Copy, "Citar").on_hover_text("Cita esta resposta no compositor").clicked() {
                            self.composer = crate::t3::rascunho::quote_into(&self.composer, &message.text, 40);
                            self.t3.focus_composer = true;
                        }
                        self.botao_responder(ui, &thread.id, at, &message.text);
                        if last && ghost_button(ui, Icon::Memory, "Guardar na memória").clicked() {
                            self.draft = Some(Draft {
                                memory: true,
                                memory_project: Some(thread.project.clone()),
                                title: format!("{} — {}", thread.title, thread.target.label()),
                                body: message.text.clone(),
                                source: format!("Rizoma / Início / thread {}", thread.id),
                            });
                        }
                        if let Some(index) = self.threads.iter().position(|t| t.id == thread.id) {
                            self.revert_button(ui, index, at);
                        }
                        super::meta_uso::mostrar(ui, &message.usage, message.usage_details.as_ref());
                    });
                }
            });
        });
        lembrar(ui, &key, fila.response.rect);
    }
}

/// Orientação enviada no meio do turno (steer): linha discreta com o rótulo e o texto.
fn orientacao(ui: &mut Ui, texto: &str, aceita: bool) {
    Frame::new().fill(c_card()).corner_radius(raio::LINHA).inner_margin(margem(espaco::S, espaco::XS)).show(ui, |ui| {
        ui.label(RichText::new(crate::t3::selecao::rotulo_steer(aceita)).size(tipo::META).color(c_muted())).on_hover_text(crate::t3::selecao::dica_steer(aceita));
        ui.add(egui::Label::new(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink())).wrap().selectable(true));
    });
    ui.add_space(espaco::XXS);
}

impl Desktop {
    /// Barra de busca da conversa (`ThreadFindBar`): campo, "n de m", anterior, próximo e fechar.
    fn barra_de_busca(&mut self, ui: &mut Ui, achados: &[usize], index: usize) {
        let total = achados.len();
        ui.horizontal(|ui| {
            let campo = ui.add(egui::TextEdit::singleline(&mut self.t3.busca.1).hint_text("Buscar na conversa").desired_width(220.0));
            if campo.changed() {
                self.t3.busca.2 = 0;
                self.t3.busca.3 = true;
            }
            if !campo.has_focus() && self.t3.busca.1.is_empty() {
                campo.request_focus();
            }
            let enter = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let shift = ui.input(|i| i.modifiers.shift);
            ui.label(RichText::new(crate::t3::busca_conversa::rotulo_contagem(self.t3.busca.2.min(total.saturating_sub(1)), if self.t3.busca.1.trim().is_empty() { 0 } else { total })).size(tipo::META).color(c_muted()));
            let mut delta = 0;
            if ghost_button(ui, Icon::ChevronDown, "Próximo").clicked() || (enter && !shift) {
                delta = 1;
            }
            if ghost_button(ui, Icon::ChevronRight, "Anterior").clicked() || (enter && shift) {
                delta = -1;
            }
            if delta != 0 {
                self.t3.busca.2 = crate::t3::busca_conversa::passo(self.t3.busca.2, total, delta);
                self.t3.busca.3 = true;
            }
            if ghost_button(ui, Icon::Close, "Fechar").clicked() {
                self.t3.busca = (false, String::new(), 0, false);
            }
        });
        if let Some(at) = achados.get(self.t3.busca.2.min(total.saturating_sub(1))).copied()
            && let Some(janela) = crate::t3::estado_conversa::trecho(&self.threads[index].messages[at].text, &self.t3.busca.1)
        {
            super::estado_ui::realcar_trecho(ui, &janela, &self.t3.busca.1);
        }
    }

    /// Banner de erro da thread (`ThreadErrorBanner`): mensagem, "Dispensar" e "Tentar de novo" (reenvia o pedido anterior).
    fn error_banner(&mut self, ui: &mut Ui, thread: &Thread, at: usize, key: &str, erro: &str) {
        let id = Id::new(("erro-dispensado", key));
        if ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
            return;
        }
        // `thread` chega só com o cabeçalho (mensagens esvaziadas): o pedido anterior vem da thread guardada.
        let pedido = self
            .threads
            .iter()
            .find(|t| t.id == thread.id)
            .and_then(|t| t.messages.get(..at.min(t.messages.len())))
            .and_then(|anteriores| anteriores.iter().rev().find(|m| m.role == Role::User))
            .map(|m| m.text.clone());
        Frame::new().fill(c_perigo().gamma_multiply(0.12)).stroke(Stroke::new(1.0_f32, c_perigo().gamma_multiply(0.5))).corner_radius(CONTROL_RADIUS).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(erro).size(tipo::CORPO).color(c_ink())).wrap().selectable(true));
            ui.horizontal(|ui| {
                if let Some(pedido) = pedido
                    && ghost_button(ui, Icon::Refresh, "Tentar de novo").clicked()
                {
                    if self.composer.trim().is_empty() {
                        self.composer = pedido;
                        self.send(ui.ctx());
                    } else {
                        self.notice("Envie ou limpe o rascunho do compositor para tentar de novo.", true);
                    }
                }
                if ghost_button(ui, Icon::Close, "Dispensar").clicked() {
                    ui.data_mut(|d| d.insert_temp(id, true));
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/acoes_da_resposta_saem_da_coluna_em_860.rs"]
mod acoes_da_resposta_saem_da_coluna_em_860;

/// Quanto das ações de uma mensagem aparece (0 a 1): o t3code as esconde (`opacity-0`) e mostra no hover da mensagem
/// (`group-hover`) ou com o foco dentro. Usa o retângulo da mensagem no quadro anterior (veja [`lembrar`]); `sempre`
/// as deixa à vista (a última resposta, para quem não sabe que dá para passar o mouse).
fn revelar(ui: &Ui, chave: &str, sempre: bool) -> f32 {
    let id = Id::new(("acoes-visiveis", chave));
    let dentro = ui.data(|d| d.get_temp::<Rect>(id)).zip(ui.input(|i| i.pointer.hover_pos())).is_some_and(|(r, p)| r.contains(p));
    motion::toggle(ui.ctx(), id.with("t"), sempre || dentro, 0.2)
}

/// Uma linha de "pensando" (v0.1.6): o orbe vivo na tinta e o rótulo com o brilho que pulsa. `novidade` muda quando
/// chega passo ou texto (o orbe reage).
fn pensando(ui: &mut Ui, chave: &str, rotulo: &str, novidade: u64) {
    let fonte = FontId::proportional(tipo::CORPO);
    let galley = ui.painter().layout_no_wrap(rotulo.to_owned(), fonte, c_muted());
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, altura::PEQUENO), Sense::hover());
    movimento::orbe(ui, Id::new(("orbe", chave)), pos2(rect.left() + 6.0, rect.center().y), 3.5, c_ink(), novidade);
    let brilho = movimento::brilho_vivo(ui.ctx(), 1.6, 0.6);
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 18.0, rect.center().y - galley.size().y / 2.0), galley, c_muted().gamma_multiply(brilho));
}

/// Guarda onde a mensagem ficou, para o [`revelar`] do quadro seguinte.
fn lembrar(ui: &Ui, chave: &str, rect: Rect) {
    ui.data_mut(|d| d.insert_temp(Id::new(("acoes-visiveis", chave)), rect));
}

#[cfg(test)]
#[path = "../../../tests/regression/chat-acoes-da-mensagem-so-no-hover.rs"]
mod chat_acoes_da_mensagem_so_no_hover;
