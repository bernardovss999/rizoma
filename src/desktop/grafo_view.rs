//! A visão do grafo de ferramentas (a seção Modelos da aba Bots e automações).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn graph_page(&mut self, ui: &mut Ui) {
        masthead_placa(ui, "Agentes", "", "", gravuras::Placa::Rede);
        content(ui, |ui| {
            // v0.2.1: sem os chips de seção (estão no segmentado da barra) e sem o selo "ao vivo".
            self.agentes_do_rizoma(ui);
            ui.add_space(espaco::XL);
            super::pagina::secao(ui, "Ferramentas");
            ui.add_space(espaco::S);
            self.lista_de_ferramentas(ui);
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
        for h in &harnesses {
            let largura = ui.available_width();
            let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 48.0), Sense::hover());
            let hover = motion::toggle(&ctx, resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
            ui.painter().rect_filled(linha, raio::LINHA, camada(estado::HOVER, hover));
            ui.painter().line_segment([pos2(linha.left(), linha.bottom()), pos2(linha.right(), linha.bottom())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.5)));
            icones::logo(ui.painter(), &self.logos, crate::ecosystem::harness_logo(&h.label), Rect::from_center_size(pos2(linha.left() + 18.0, linha.center().y), Vec2::splat(icone::PADRAO + 2.0)), 1.0);
            ui.painter().text(pos2(linha.left() + 40.0, linha.top() + 16.0), Align2::LEFT_CENTER, &h.label, font(tipo::CORPO, "dm-bold"), c_ink());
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
            clip.text(pos2(linha.left() + 40.0, linha.top() + 33.0), Align2::LEFT_CENTER, sub, font(tipo::META, "dm"), c_muted());
            let mut botoes = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(linha.right() - 220.0, linha.top()), pos2(linha.right() - 10.0, linha.bottom()))).layout(Layout::right_to_left(Align::Center)));
            if super::pagina::botao_texto(&mut botoes, None, "Abrir", false).clicked() {
                self.open_harness(&ctx, &h.label);
            }
            if inicio::provider_of(&h.label).is_some() && super::pagina::botao_texto(&mut botoes, None, "Conversar", false).clicked() {
                self.talk_to(Target::Cli { label: h.label.clone() });
            }
        }
    }
}
