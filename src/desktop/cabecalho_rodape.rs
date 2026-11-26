//! O cabeçalho da janela, o seletor de projeto e o rodapé de estado.

use super::*;

/// O que o rodapé guarda à esquerda da legenda do capítulo: o ponto e o estado do Vault mais uma frase curta de retorno.
#[allow(dead_code)]
const FOLGA_DO_ESTADO: f32 = 260.0;

impl Desktop {
    /// Barra de cima. v0.2.2 (vídeo): o wordmark "rizoma." com o ponto redondo à esquerda; a navegação no centro é um
    /// segmentado de pílula (trilho escuro, contorno finíssimo) com a pílula branca que desliza em mola até a aba nova;
    /// Configurações é um botão redondo à direita. Até a v0.2.1, grupo cinza com a aba acesa em cartão escuro.
    pub(in crate::desktop) fn header(&mut self, ui: &mut Ui) {
        let v = crate::tema::c_visual();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), altura::BARRA), Sense::hover());
        let marca = visual::wordmark(ui.painter(), pos2(rect.left() + 24.0, rect.center().y - 1.0), 20.0, v.texto);
        let wide = rect.width() >= 1040.0;
        let text_font = font(13.0, "medio");
        let folga = if wide { 16.0 } else { 11.0 };
        let widths: Vec<f32> = NAV.iter().map(|(_, label)| ui.painter().layout_no_wrap((*label).to_owned(), text_font.clone(), v.texto).size().x + 2.0 * folga).collect();
        let total: f32 = widths.iter().sum::<f32>();
        let borda = visual::medida::SEGMENTADO_FOLGA;
        let x0 = (rect.center().x - total / 2.0).max(marca.right() + 24.0);
        let trilho = Rect::from_min_size(pos2(x0 - borda, rect.center().y - visual::medida::SEGMENTADO_COMPACTO / 2.0), vec2(total + 2.0 * borda, visual::medida::SEGMENTADO_COMPACTO));
        let raio_trilho = (trilho.height() / 2.0) as u8;
        ui.painter().rect_filled(trilho, raio_trilho, v.trilho);
        ui.painter().rect_stroke(trilho, raio_trilho, Stroke::new(1.0_f32, v.trilho_contorno), StrokeKind::Inside);
        let mut clicked = None;
        let mut pilulas = [Rect::NOTHING; NAV.len()];
        let mut x = x0;
        for (index, pill) in pilulas.iter_mut().enumerate() {
            *pill = Rect::from_min_size(pos2(x, trilho.top() + borda), vec2(widths[index], trilho.height() - 2.0 * borda));
            x += widths[index];
        }
        let acesa = self.aba_acesa(ui, &pilulas);
        for (index, (page, label)) in NAV.into_iter().enumerate() {
            let pill = pilulas[index];
            let response = ui.interact(pill, ui.id().with(("nav", index)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let hover = motion::toggle(ui.ctx(), ui.id().with(("nav-hover", index)), response.hovered() && nav_page(self.page) != page, 0.14);
            // Quanto da pílula branca cobre a aba (o rótulo escurece enquanto ela passa por cima).
            let cobre = acesa.map(|(l, r, presenca)| ((r.min(pill.right()) - l.max(pill.left())) / pill.width()).clamp(0.0, 1.0) * presenca).unwrap_or(0.0);
            let cor = mix(mix(v.texto_2, v.texto, hover * 0.8), v.sobre_principal, cobre);
            ui.painter().text(pill.center(), Align2::CENTER_CENTER, label, text_font.clone(), cor);
            if response.clicked() {
                clicked = Some(page);
            }
        }
        // Configurações: botão redondo de 32 (`.btn-c` do vídeo); ligado, fica elevado com o contorno.
        let gear = Rect::from_center_size(pos2(rect.right() - 36.0, rect.center().y), Vec2::splat(altura::PADRAO));
        let gear_response = labeled(ui.interact(gear, ui.id().with("ajustes"), Sense::click()), "Configurações").on_hover_text("Configurações (Ctrl+,)");
        let on = self.page == Page::Settings;
        let hover = motion::toggle(ui.ctx(), ui.id().with("ajustes-hover"), gear_response.hovered() && !on, estado::TRANSICAO);
        let ligado = motion::toggle(ui.ctx(), ui.id().with("ajustes-on"), on, 0.2);
        let fundo = mix(v.elevado.gamma_multiply(hover), v.elevado, ligado);
        ui.painter().circle_filled(gear.center(), gear.width() / 2.0, fundo);
        if ligado > 0.0 {
            ui.painter().circle_stroke(gear.center(), gear.width() / 2.0 - 0.5, Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(ligado)));
        }
        icon(ui.painter(), Rect::from_center_size(gear.center(), Vec2::splat(icone::PADRAO + 1.0)), Icon::Gear, mix(mix(v.texto_2, v.texto, hover), v.texto, ligado));
        if gear_response.clicked() {
            clicked = Some(Page::Settings);
        }
        self.nav_pos = NAV.iter().position(|(page, _)| *page == nav_page(self.page)).unwrap_or(0) as f32;
        if let Some(page) = clicked {
            self.page = page;
            self.forja.fechar(); // ENCAIXE v021-bugs: "Início" volta para a conversa.
        }
    }

    /// A pílula branca da aba acesa: uma só, que desliza em mola até a aba nova (a borda da frente corre, a de trás
    /// segue, como o segmentado do vídeo). Fora das abas (Configurações), some em fade; ao voltar, nasce já na aba certa.
    /// Devolve as bordas pintadas e a presença, para o rótulo de cada aba trocar de cor enquanto ela passa.
    fn aba_acesa(&self, ui: &Ui, pilulas: &[Rect; NAV.len()]) -> Option<(f32, f32, f32)> {
        let ctx = ui.ctx();
        let id = ui.id().with("nav-acesa");
        let acesa = NAV.iter().position(|(page, _)| *page == nav_page(self.page));
        let presenca = movimento::animar(ctx, id.with("presenca"), if acesa.is_some() { 1.0 } else { 0.0 }, 0.22, movimento::Curva::Sai);
        // As bordas em px a partir do começo do trilho: a janela que muda de tamanho não faz a pílula deslizar.
        let base = pilulas[0].left();
        let (l, r) = match acesa {
            Some(i) => {
                let (al, ar) = (pilulas[i].left() - base, pilulas[i].right() - base);
                let antes: Option<usize> = ui.data(|d| d.get_temp(id.with("aba")));
                if antes.is_none() || presenca < 0.02 {
                    visual::pular_bordas(ctx, id, al, ar);
                }
                ui.data_mut(|d| d.insert_temp(id.with("aba"), i));
                visual::bordas_em_mola(ctx, id, al, ar)
            }
            None => {
                let ultima: Option<usize> = ui.data(|d| d.get_temp(id.with("aba")));
                let i = ultima.unwrap_or(0).min(NAV.len() - 1);
                (pilulas[i].left() - base, pilulas[i].right() - base)
            }
        };
        if presenca <= 0.01 {
            return None;
        }
        let pill = Rect::from_min_max(pos2(base + l, pilulas[0].top()), pos2(base + r, pilulas[0].bottom()));
        ui.painter().rect_filled(pill, (pill.height() / 2.0) as u8, crate::tema::c_visual().principal.gamma_multiply(presenca));
        Some((pill.left(), pill.right(), presenca))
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
