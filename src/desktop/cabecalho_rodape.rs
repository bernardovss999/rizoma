//! O cabeçalho da janela, o seletor de projeto e o rodapé de estado.

use super::*;

/// O que o rodapé guarda à esquerda da legenda do capítulo: o ponto e o estado do Vault mais uma frase curta de retorno.
#[allow(dead_code)]
const FOLGA_DO_ESTADO: f32 = 260.0;

impl Desktop {
    /// Barra de cima no ritmo do t3code (`--workspace-topbar-height`, controles de 28 px): marca pequena à esquerda,
    /// abas num grupo segmentado neutro no centro. Sem pílulas em menta nem anel pulsando.
    pub(in crate::desktop) fn header(&mut self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let painter = ui.painter();
        painter.text(pos2(rect.left() + 24.0, rect.center().y - 1.0), Align2::LEFT_CENTER, "rizoma", font(20.0, "space"), c_ink());
        let word_width = painter.layout_no_wrap("rizoma".into(), font(20.0, "space"), c_ink()).size().x;
        // O ponto menta é a assinatura da marca: fica, parado e pequeno.
        painter.circle_filled(pos2(rect.left() + 28.0 + word_width, rect.center().y + 5.0), 3.0, c_destaque());
        let wide = rect.width() >= 1040.0;
        let text_font = font(13.0, "dm-bold");
        let widths: Vec<f32> = NAV.iter().map(|(_, label)| painter.layout_no_wrap((*label).to_owned(), text_font.clone(), c_ink()).size().x + if wide { 28.0 } else { 20.0 }).collect();
        let gap = 2.0;
        let total: f32 = widths.iter().sum::<f32>() + gap * (NAV.len() as f32 - 1.0);
        let mut x = (rect.center().x - total / 2.0).max(rect.left() + 48.0 + word_width);
        let group = Rect::from_min_size(pos2(x - 3.0, rect.center().y - 16.0), vec2(total + 6.0, 32.0));
        ui.painter().rect_filled(group, CONTROL_RADIUS + 1, mix(c_paper(), c_ink(), 0.05));
        let mut clicked = None;
        let mut pilulas = [Rect::NOTHING; NAV.len()];
        for (index, pill) in pilulas.iter_mut().enumerate() {
            *pill = Rect::from_min_size(pos2(x, rect.center().y - 13.0), vec2(widths[index], 26.0));
            x += widths[index] + gap;
        }
        self.aba_acesa(ui, &pilulas);
        for (index, (page, label)) in NAV.into_iter().enumerate() {
            let pill = pilulas[index];
            let response = ui.interact(pill, ui.id().with(("nav", index)), Sense::click());
            let on = motion::toggle(ui.ctx(), ui.id().with(("nav-on", index)), nav_page(self.page) == page, 0.22);
            let hover = motion::toggle(ui.ctx(), ui.id().with(("nav-hover", index)), response.hovered() && nav_page(self.page) != page, 0.14);
            if hover > 0.0 {
                ui.painter().rect_filled(pill, CONTROL_RADIUS - 2, c_card().gamma_multiply(hover * 0.5));
            }
            ui.painter().text(pill.center(), Align2::CENTER_CENTER, label, text_font.clone(), mix(c_muted(), c_ink(), on.max(hover)));
            if response.clicked() {
                clicked = Some(page);
            }
        }
        // Configurações como botão de ícone do t3code (`icon` de 32 px, fantasma): ligado fica como a aba acesa (fundo
        // de cartão e borda fina), sem o círculo menta, que disputava com o botão de enviar.
        let gear = Rect::from_center_size(pos2(rect.right() - 36.0, rect.center().y), Vec2::splat(altura::PADRAO));
        let gear_response = labeled(ui.interact(gear, ui.id().with("ajustes"), Sense::click()), "Configurações").on_hover_text("Configurações (Ctrl+,)");
        let on = self.page == Page::Settings;
        let hover = motion::toggle(ui.ctx(), ui.id().with("ajustes-hover"), gear_response.hovered() && !on, estado::TRANSICAO);
        ui.painter().rect_filled(gear, CONTROL_RADIUS, if on { c_card() } else { camada(estado::HOVER, hover) });
        if on {
            ui.painter().rect_stroke(gear, CONTROL_RADIUS, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
        }
        icon(ui.painter(), Rect::from_center_size(gear.center(), Vec2::splat(icone::PADRAO + 2.0)), Icon::Gear, if on { c_ink() } else { mix(c_muted(), c_ink(), 0.55 + 0.45 * hover) });
        if gear_response.clicked() {
            clicked = Some(Page::Settings);
        }
        self.nav_pos = NAV.iter().position(|(page, _)| *page == nav_page(self.page)).unwrap_or(0) as f32;
        if let Some(page) = clicked {
            self.page = page;
            self.forja.fechar(); // ENCAIXE v021-bugs: "Início" volta para a conversa.
        }
    }

    /// v0.1.6: a aba acesa é uma pílula só, que desliza na curva da gaveta até a aba nova, em vez de cada aba acender e
    /// apagar no lugar (`movimento`). Fora das abas (Configurações), ela some em fade; ao voltar, nasce já na aba certa.
    /// Mudança só de lugar (a janela mudou de tamanho) acompanha na hora, sem rastro.
    fn aba_acesa(&self, ui: &Ui, pilulas: &[Rect; NAV.len()]) {
        let ctx = ui.ctx();
        let id = ui.id().with("nav-acesa");
        let (id_x, id_w) = (id.with("x"), id.with("w"));
        let acesa = NAV.iter().position(|(page, _)| *page == nav_page(self.page));
        let antes: Option<Option<usize>> = ui.data(|d| d.get_temp(id));
        ui.data_mut(|d| d.insert_temp(id, acesa));
        let presenca = movimento::animar(ctx, id.with("presenca"), if acesa.is_some() { 1.0 } else { 0.0 }, 0.22, movimento::Curva::Sai);
        let (x, w) = match acesa {
            Some(i) => {
                let alvo = pilulas[i];
                let nasce = antes.is_none() || presenca < 0.02;
                let mesma = antes == Some(Some(i)) && !movimento::em_movimento(ctx, id_x);
                if nasce || mesma {
                    movimento::pular_para(ctx, id_x, alvo.left());
                    movimento::pular_para(ctx, id_w, alvo.width());
                }
                (movimento::animar(ctx, id_x, alvo.left(), 0.32, movimento::Curva::Gaveta), movimento::animar(ctx, id_w, alvo.width(), 0.32, movimento::Curva::Gaveta))
            }
            None => (movimento::valor_de(ctx, id_x).unwrap_or(0.0), movimento::valor_de(ctx, id_w).unwrap_or(0.0)),
        };
        if presenca <= 0.01 || w <= 0.0 {
            return;
        }
        let pill = Rect::from_min_size(pos2(x, pilulas[0].top()), vec2(w, pilulas[0].height()));
        ui.painter().rect_filled(pill, CONTROL_RADIUS - 2, c_card().gamma_multiply(presenca));
        ui.painter().rect_stroke(pill, CONTROL_RADIUS - 2, Stroke::new(1.0_f32, c_line().gamma_multiply(presenca)), StrokeKind::Inside);
    }

    pub(in crate::desktop) fn project_picker(&mut self, ui: &mut Ui) {
        let selected = self
            .projects
            .iter()
            .find(|p| p.id == self.project)
            .map(|p| p.title.as_str())
            .unwrap_or(&self.project)
            .to_owned();
        egui::ComboBox::from_id_salt("project-list").selected_text(selected).width(225.0).show_ui(ui, |ui| {
            // `ProjectComboboxRow.tsx`: campo de busca no alto da lista, com a inicial do projeto em cada linha.
            let key = ui.id().with("project-filter");
            let mut filter: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            // T3 #33110: clicar na margem da linha de busca também foca o campo.
            let linha = key.with("linha");
            let focar = super::clique_na_linha_de_busca(ui, linha);
            let campo = egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 3)).show(ui, |ui| ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Buscar projeto").desired_width(f32::INFINITY)));
            super::guardar_linha_de_busca(ui, linha, campo.response.rect);
            if focar {
                campo.inner.request_focus();
            }
            ui.data_mut(|d| d.insert_temp(key, filter.clone()));
            let wanted = crate::t3::keys::fold_query(&filter);
            for entry in &self.projects {
                if !wanted.is_empty() && !crate::t3::keys::fold_query(&entry.title).contains(&wanted) {
                    continue;
                }
                let initial = entry.title.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
                let label = format!("[{initial}]  {} · {}", entry.title, entry.origins.join(" / "));
                ui.selectable_value(&mut self.project, entry.id.clone(), label);
            }
        });
    }

    pub(in crate::desktop) fn footer(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = self
                    .engine_version
                    .as_ref()
                    .map(|version| format!("AI Memory {version}  ·  local"))
                    .unwrap_or_else(|| "AI Memory · local".into());
                let text = format!("Rizoma v{}  ·  {text}", env!("CARGO_PKG_VERSION"));
                ui.label(RichText::new(text).size(11.5).color(c_muted()));
                if let Some(fontes) = &self.fontes {
                    ui.label(RichText::new(format!("ao vivo · {}", fontes.read_at)).size(11.5).color(c_muted()));
                }
                // v0.1.6: o fólio da folha, a legenda do capítulo (`atelier::legenda`). Deixa sempre lugar para o estado
                // do Vault e o retorno da última ação, à esquerda.
                // v0.2.1: sem a legenda do capítulo com epígrafe ("VI · O portal — Cada conta é uma porta…"): o rodapé
                // só diz estado, como uma barra de estado.
                ui.add_space(espaco::M);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.0, if self.vault_ready { c_sucesso() } else { c_line() });
                    ui.add(egui::Label::new(RichText::new(if self.vault_ready { "Vault conectado" } else { "Vault a verificar" }).size(11.5).color(c_muted())).truncate());
                    let mut dismiss = false;
                    if let Some((text, log)) = &self.incident {
                        // Botões primeiro (largura certa), depois a frase ocupa só o que sobrou.
                        let open = ui.add(egui::Button::new(RichText::new("Abrir log").size(12.0).color(c_ink())).small().fill(Color32::TRANSPARENT).stroke(egui::Stroke::new(1.0_f32, c_line())));
                        if open.on_hover_text(log.display().to_string()).clicked() {
                            let log = log.clone();
                            std::thread::spawn(move || {
                                let _ = std::process::Command::new("explorer.exe").arg(&log).spawn();
                            });
                        }
                        dismiss = ui.add(egui::Button::new(RichText::new("Dispensar").size(12.0).color(c_ink())).small().fill(Color32::TRANSPARENT).stroke(egui::Stroke::new(1.0_f32, c_line()))).clicked();
                        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(c_perigo())).truncate());
                    } else if self.pending.is_some() {
                        ui.spinner();
                    } else if !self.feedback.is_empty() {
                        let m = motion::get(ui.ctx());
                        let shown = if m.on { ease_out_cubic(progress(m.now, self.feedback_at, 0.4)) } else { 1.0 };
                        ui.add_space(12.0 * (1.0 - shown));
                        let color = if self.failed { c_perigo() } else { c_muted() };
                        ui.add(egui::Label::new(RichText::new(&self.feedback).size(12.0).color(color.gamma_multiply(shown))).truncate());
                    }
                    if dismiss {
                        self.incident = None;
                    }
                });
            });
        });
    }
}
