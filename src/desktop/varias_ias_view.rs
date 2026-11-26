//! "Perguntar a várias IAs" na janela (lógica em `src/t3/varias_ias.rs`): o botão do compositor, o envio em paralelo
//! (uma conversa por agente, cada uma no executor local de turnos) e as abas no topo da conversa do grupo.

use super::*;
use crate::t3::varias_ias;
use eframe::egui::{Popup, RectAlign};

impl Desktop {
    /// Os agentes de código instalados (destinos que aceitam o mesmo pedido).
    fn cli_labels(&self) -> Vec<String> {
        self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect()
    }

    /// Botão "Várias IAs" no compositor (só em conversa nova): escolhe de 2 a 3 agentes.
    pub(super) fn many_button(&mut self, ui: &mut Ui) {
        let labels = self.cli_labels();
        if labels.len() < 2 {
            return;
        }
        let chosen = varias_ias::targets(&self.t3.varias, &labels).len();
        let text = varias_ias::button_label(chosen);
        // v0.2.2: chip do vídeo: contorno quando desligado, pílula branca "Várias IAs · 3" quando há escolha.
        let pill = super::t3::chip_varias(ui, &text, chosen >= 2)
            .on_hover_text("Perguntar a várias IAs: o mesmo pedido vai em paralelo para 2 ou 3 agentes, cada um na sua conversa.");
        Popup::menu(&pill).align(RectAlign::TOP_END).gap(6.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(240.0);
            ui.label(bold("Perguntar a várias IAs", 12.5, c_muted()));
            for label in &labels {
                let on = self.t3.varias.contains(label);
                if ui.selectable_label(on, label.as_str()).clicked() && !varias_ias::toggle(&mut self.t3.varias, label) {
                    self.notice(format!("No máximo {} agentes por pedido.", varias_ias::MAX), true);
                }
            }
            ui.label(RichText::new("Escolha de 2 a 3. Cada um responde na sua conversa; as abas mostram as respostas lado a lado.").size(12.0).color(c_muted()));
            if !self.t3.varias.is_empty() && small_btn(ui, "Só um agente").clicked() {
                self.t3.varias.clear();
                ui.close();
            }
        });
    }

    /// Se a escolha vale, envia o pedido para todos e devolve `true`; senão o envio normal segue.
    pub(super) fn send_many(&mut self, ctx: &egui::Context) -> bool {
        if self.current.is_some() {
            return false;
        }
        let targets = varias_ias::targets(&self.t3.varias, &self.cli_labels());
        if targets.is_empty() || self.composer.trim().is_empty() {
            return false;
        }
        // Um `/comando` roda uma vez só e não gasta a escolha das IAs.
        if let Some((name, arg)) = crate::t3::composer::parse_command(self.composer.trim())
            && self.run_command(ctx, &name, &arg)
        {
            self.composer.clear();
            return true;
        }
        if self.cb.bg.t3_json.aguardando(&self.cwd, self.t3.new_worktree) {
            self.cb.bg.t3_json.enviar_ao_concluir = true;
            self.notice("Lendo o t3.json do projeto…", false);
            return true;
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let group = varias_ias::new_group(nanos);
        // Os anexos viram contexto uma vez, antes do laço: todas as IAs recebem os mesmos.
        self.compositor_fundir();
        let (text, contexts, images) = (self.composer.clone(), self.contexts.clone(), self.ag.images.clone());
        let (target, model) = (self.target.clone(), self.t3.model.clone());
        let mut first = None;
        for label in targets {
            self.current = None;
            self.t3.new_worktree = false;
            self.target = Some(Target::Cli { label: label.clone() });
            // O modelo escolhido por último neste agente (padrões), senão o padrão que ele declara.
            self.t3.model = self.padroes().models.get(&label).cloned().unwrap_or_default();
            self.composer = text.clone();
            self.contexts = contexts.clone();
            self.ag.images = images.clone();
            self.send(ctx);
            if let Some(id) = self.current.clone()
                && let Some(i) = self.thread_index(&id)
            {
                self.threads[i].group = group.clone();
                first.get_or_insert(id);
            }
        }
        self.target = target;
        self.t3.model = model;
        self.t3.varias.clear();
        if let Some(id) = first {
            self.open_thread(&id);
        }
        self.save_threads();
        true
    }

    /// "Perguntar a várias IAs" no topo de uma conversa do grupo (v0.2.2, q_025–029): cartão com o título, o pedido
    /// entre aspas e uma linha por agente (logo, nome, barra fina e o estado: giro "Rodando", ✓ "Pronto · 38s" ou ✕).
    /// Clicar numa linha abre a resposta daquele agente; "Continuar com esta" arquiva as outras.
    pub(super) fn group_tabs(&mut self, ui: &mut Ui, index: usize) {
        let group = self.threads[index].group.clone();
        let members = varias_ias::members(&self.threads, &group, |t| t.group.as_str());
        if members.len() < 2 {
            return;
        }
        let mut open = None;
        let mut keep = false;
        let agora = motion::get(ui.ctx()).now;
        let pedido = self.threads[index].messages.iter().find(|m| m.role == crate::threads::Role::User).map(|m| crate::t3::selecao::texto_da_bolha(&m.text)).unwrap_or_default();
        let cartao = Frame::new()
            .fill(c_card())
            .stroke(Stroke::new(1.0_f32, super::t3::c_contorno()))
            .corner_radius(super::t3::RAIO_CARTAO)
            .inner_margin(Margin { left: 20, right: 20, top: 18, bottom: 10 })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::hover());
                    icon(ui.painter(), r, Icon::Layers, c_ink());
                    ui.label(RichText::new("Perguntar a várias IAs").font(font(tipo::TITULO_PAGINA, "dm-bold")).color(c_ink()));
                });
                if !pedido.trim().is_empty() {
                    ui.add_space(2.0);
                    let linha = pedido.lines().next().unwrap_or_default();
                    ui.add(egui::Label::new(RichText::new(format!("“{}”", linha.trim())).size(tipo::CORPO).color(c_muted())).truncate());
                }
                ui.add_space(espaco::M);
                for &i in &members {
                    let thread = &self.threads[i];
                    let rodando = self.runs.get(&thread.id).map(|r| r.started);
                    let ultima = thread.messages.iter().rev().find(|m| m.role == crate::threads::Role::Agent);
                    let estado = if rodando.is_some() || thread.running() {
                        Estado::Rodando
                    } else if ultima.is_some_and(|m| m.ok == Some(false)) {
                        Estado::Erro
                    } else {
                        Estado::Pronto(ultima.map(|m| m.secs).unwrap_or(0.0))
                    };
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LINHA), Sense::click());
                    ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0_f32, c_line()));
                    let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), estado::TRANSICAO);
                    let aberta = i == index;
                    if aberta || hover > 0.0 {
                        ui.painter().rect_filled(rect.shrink2(vec2(-8.0, 1.0)), 10, camada(estado::HOVER, if aberta { 1.0 } else { hover }));
                    }
                    let cy = rect.center().y;
                    let logo = Rect::from_center_size(pos2(rect.left() + 13.0, cy), Vec2::splat(26.0));
                    super::t3::ladrilho_do_logo(ui.painter(), super::inicio::target_logo(&thread.target), logo);
                    let nome = thread.target.label().to_owned();
                    ui.painter().text(pos2(logo.right() + 12.0, cy), Align2::LEFT_CENTER, &nome, font(tipo::TITULO_SECAO, "medio"), c_ink());
                    // Estado à direita (largura fixa) e a barra fina entre o nome e o estado.
                    let largura_estado = 150.0;
                    let barra = Rect::from_min_max(pos2(rect.left() + 26.0 + 12.0 + 150.0, cy - 2.0), pos2(rect.right() - largura_estado - 24.0, cy + 2.0));
                    if barra.width() > 40.0 {
                        ui.painter().rect_filled(barra, 2, c_line());
                        match estado {
                            Estado::Pronto(_) => {
                                ui.painter().rect_filled(barra, 2, c_ink());
                            }
                            Estado::Erro => {}
                            Estado::Rodando => {
                                // Sem progresso de verdade para mostrar: um trecho branco que corre, sem número inventado.
                                let t = if self.motion_on { (agora as f32 * 0.55).fract() } else { 0.35 };
                                let w = barra.width() * 0.28;
                                let x0 = barra.left() - w + (barra.width() + w) * t;
                                let trecho = Rect::from_min_max(pos2(x0.max(barra.left()), barra.top()), pos2((x0 + w).min(barra.right()), barra.bottom()));
                                if trecho.width() > 0.0 {
                                    ui.painter().rect_filled(trecho, 2, c_ink());
                                }
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                            }
                        }
                    }
                    let direita = pos2(rect.right() - 4.0, cy);
                    let (icone_x, texto, cor) = match estado {
                        Estado::Rodando => (None, "Rodando".to_owned(), c_muted()),
                        Estado::Pronto(secs) if secs > 0.0 => (Some(Icon::Check), format!("Pronto · {}", crate::t3::timeline::duration_label((secs * 1000.0) as u64)), c_ink()),
                        Estado::Pronto(_) => (Some(Icon::Check), "Pronto".to_owned(), c_ink()),
                        Estado::Erro => (Some(Icon::Close), "Com erro".to_owned(), c_perigo()),
                    };
                    let r_texto = ui.painter().text(direita, Align2::RIGHT_CENTER, &texto, FontId::proportional(tipo::CORPO), cor);
                    let centro_icone = pos2(r_texto.left() - 8.0 - 8.0, cy);
                    match icone_x {
                        Some(qual) => icon(ui.painter(), Rect::from_center_size(centro_icone, Vec2::splat(icone::PADRAO)), qual, cor),
                        None => super::t3::giro(ui, centro_icone, icone::PADRAO, c_muted()),
                    }
                    let rotulo = format!("{nome} · {texto}");
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, aberta, &rotulo));
                    if resp.on_hover_text(if aberta { "Resposta aberta" } else { "Abrir esta resposta" }).clicked() && !aberta {
                        open = Some(thread.id.clone());
                    }
                }
                ui.add_space(espaco::XS);
                // Numa faixa da altura do botão: solto na coluna, o `right_to_left` centrava na altura da rolagem.
                ui.allocate_ui_with_layout(vec2(ui.available_width(), altura::CONTROLE), Layout::right_to_left(Align::Center), |ui| {
                    if small_btn(ui, "Continuar com esta").on_hover_text("Arquiva as outras respostas deste pedido e segue só nesta conversa.").clicked() {
                        keep = true;
                    }
                });
            });
        super::t3::brilho_do_canto(ui.painter(), cartao.response.rect, super::t3::RAIO_CARTAO as f32);
        ui.add_space(espaco::L);
        if let Some(id) = open {
            self.open_thread(&id);
        }
        if keep {
            for &i in &members {
                if i != index {
                    // Arquivada não pode seguir trabalhando (e gastando) fora da vista.
                    if self.threads[i].running() || self.runs.contains_key(&self.threads[i].id) {
                        self.stop_run(i);
                    }
                    self.threads[i].archived = true;
                }
                self.threads[i].group.clear();
            }
            self.save_threads();
            self.notice("As outras respostas foram arquivadas. A conversa segue só aqui.", false);
        }
    }
}

/// v0.2.2: o estado de cada agente no cartão "Perguntar a várias IAs".
#[derive(Clone, Copy)]
enum Estado {
    Rodando,
    Pronto(f32),
    Erro,
}

/// Altura de uma linha do cartão (100 px de vídeo ≈ 66; 48 na coluna da conversa).
const LINHA: f32 = 48.0;

/// Fundo e texto do botão "Várias IAs". O fundo era `Color32::WHITE` fixo com o texto do tema: no escuro o texto
/// claro ficava quase invisível sobre o branco. Agora o fundo acompanha o tema.
/// v0.2.2: as cores vêm do chip do vídeo (`cores_do_chip`): pílula branca com texto preto quando ligado.
fn many_colors(chosen: usize) -> (Color32, Color32) {
    super::t3::cores_do_chip(chosen >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    /// Bug visto na captura do escuro: o botão "Várias IAs" tinha fundo branco fixo e texto claro (quase ilegível).
    #[test]
    fn botao_varias_ias_tem_contraste_nos_dois_temas() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        for dark in [false, true] {
            crate::tema::definir_escuro(dark);
            for chosen in [0, 1, 2, 3] {
                let (fill, ink) = many_colors(chosen);
                let (a, b) = (luminance(fill).max(luminance(ink)), luminance(fill).min(luminance(ink)));
                let ratio = (a + 0.05) / (b + 0.05);
                assert!(ratio >= 4.5, "contraste {ratio:.1} com {chosen} escolhidas (escuro={dark})");
            }
        }
        crate::tema::definir_escuro(false);
    }
}
