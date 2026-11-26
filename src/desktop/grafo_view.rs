//! A visão do grafo de ferramentas (a seção Modelos da aba Bots e automações).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn graph_page(&mut self, ui: &mut Ui) {
        masthead_placa(ui, "Agentes", "", "", gravuras::Placa::Rede);
        content(ui, |ui| {
            // v0.2.2: os agentes e as ferramentas em cartões do vídeo (logo em cinza, linhas com divisor, chips).
            ui.spacing_mut().item_spacing.y = 0.0;
            self.agentes_do_rizoma(ui);
            ui.add_space(espaco::L);
            super::visual::cartao(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                super::visual::titulo_de_cartao(ui, None, "Ferramentas", Some("Os CLIs e apps de agente deste computador."));
                ui.add_space(espaco::M);
                self.lista_de_ferramentas(ui);
            });
            ui.add_space(espaco::XXL);
        });
    }

    #[allow(dead_code)]
    pub(in crate::desktop) fn ecosystem_view(&mut self, ui: &mut Ui) {
        let Some(eco) = self.eco.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Lendo ferramentas e modelos…");
            });
            return;
        };
        if let Some(warning) = &eco.warning {
            ui.label(RichText::new(warning).size(13.0).color(c_muted()));
        }
        let width = ui.available_width();
        let side = if self.eco_pick.is_some() { (width * 0.36).clamp(340.0, 470.0) } else { 0.0 };
        let mut picked = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width - side - if side > 0.0 { 14.0 } else { 0.0 });
                if !eco.harnesses.is_empty() {
                    picked = ecosystem::show(ui, &eco, &self.logos, self.eco_at, self.eco_pick.as_ref());
                }
            });
            if side > 0.0 {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.pick_panel(ui, &eco);
                });
            }
        });
        if let Some(pick) = picked {
            self.eco_pick = if self.eco_pick.as_ref() == Some(&pick) { None } else { Some(pick) };
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Fontes, lidas ao vivo e só para leitura: modelo dos CLIs do arquivo de configuração de cada um · plano e uso do Claude e do Codex dos arquivos que eles mesmos guardam · “padrão da conta” = sem modelo fixado no arquivo.",
            )
            .size(12.5)
            .color(c_muted()),
        );
    }

    /// v0.2.1: as ferramentas numa lista densa (logo, nome, tipo, modelo, versão e as ações no fim da linha), no lugar
    /// do grafo com blocos brancos e título em menta.
    pub(in crate::desktop) fn lista_de_ferramentas(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let harnesses = self.harnesses.clone();
        if harnesses.is_empty() {
            super::pagina::apoio(ui, "Nenhum CLI de agente encontrado neste computador.");
            return;
        }
        let modelos = self.cli_models.clone();
        let v = crate::tema::c_visual();
        for (i, h) in harnesses.iter().enumerate() {
            if i > 0 {
                super::visual::divisor(ui);
            }
            let largura = ui.available_width();
            let (linha, _) = ui.allocate_exact_size(vec2(largura, 56.0), Sense::hover());
            super::visual::logo_cinza(ui.painter(), crate::ecosystem::harness_logo(&h.label), Rect::from_center_size(pos2(linha.left() + 11.0, linha.center().y), Vec2::splat(super::visual::medida::LOGO)), 1.0);
            ui.painter().text(pos2(linha.left() + 36.0, linha.top() + 19.0), Align2::LEFT_CENTER, &h.label, font(15.0, "medio"), v.texto);
            let tipo_txt = match &h.delivery {
                harness::Delivery::Cli { .. } => "CLI de agente",
                harness::Delivery::App(_) => "App de desktop",
            };
            let modelo = match (&h.delivery, modelos.get(&h.label)) {
                (harness::Delivery::Cli { .. }, Some(m)) => crate::ecosystem::pretty(m),
                (harness::Delivery::Cli { .. }, None) => "modelo padrão da conta".into(),
                (harness::Delivery::App(_), _) => "modelo escolhido no app".into(),
            };
            let versao = self.inventory.apps.iter().find(|a| a.name == h.label || a.name.starts_with(&h.label)).map(|a| a.detail.clone()).unwrap_or_default();
            let mut sub = format!("{tipo_txt} · {modelo}");
            if !versao.is_empty() {
                sub.push_str(&format!(" · {versao}"));
            }
            let clip = ui.painter().with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 220.0, linha.bottom())));
            clip.text(pos2(linha.left() + 36.0, linha.top() + 38.0), Align2::LEFT_CENTER, sub, font(12.5, "dm"), v.texto_2);
            let mut botoes = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(linha.right() - 220.0, linha.top()), linha.max)).layout(Layout::right_to_left(Align::Center)));
            botoes.spacing_mut().item_spacing.x = espaco::S;
            if super::visual::chip(&mut botoes, Some(Icon::External), "Abrir").clicked() {
                self.open_harness(&ctx, &h.label);
            }
            if inicio::provider_of(&h.label).is_some() && super::visual::chip(&mut botoes, Some(Icon::Chat), "Conversar").clicked() {
                self.talk_to(Target::Cli { label: h.label.clone() });
            }
        }
    }
}
