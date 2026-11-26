//! Bots e automações: a seção Agentes (os agentes do Rizoma). As rotinas ficam em `rotinas_pagina.rs` (v0.2.1).
//! v0.2.2: os agentes num cartão do vídeo, um por linha (logo do CLI em cinza, nome, CLI e instrução), com
//! "Novo agente" em pílula branca.

use super::*;
use crate::desktop::visual;
use crate::tema::c_visual;

impl Desktop {
    /// As rotinas (a lista e o detalhe desenham sem a rolagem da página; ver `rotinas_pagina.rs`).
    pub(in crate::desktop) fn automations(&mut self, ui: &mut Ui) {
        // A gravura do capítulo V (as mãos) vai para o espaço livre do fim do detalhe e do vazio.
        super::super::pagina::guardar_placa(ui.ctx(), Some(gravuras::Placa::Maos));
        self.rotinas_pagina(ui);
    }

    /// Os agentes do Rizoma: um CLI com modelo e instruções próprios.
    pub(in crate::desktop) fn agentes_do_rizoma(&mut self, ui: &mut Ui) {
        let v = c_visual();
        let agentes = self.agents.clone();
        let mut conversar = None;
        visual::cartao(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let largura = ui.available_width();
            let (topo, _) = ui.allocate_exact_size(vec2(largura, visual::medida::BOTAO), Sense::hover());
            icon(ui.painter(), Rect::from_center_size(pos2(topo.left() + 10.0, topo.center().y), Vec2::splat(20.0)), Icon::Bot, v.texto);
            ui.painter().text(pos2(topo.left() + 32.0, topo.center().y), Align2::LEFT_CENTER, "Agentes do Rizoma", font(20.0, "dm-bold"), v.texto);
            if !self.t3.agent_draft {
                let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(topo).layout(Layout::right_to_left(Align::Center)));
                if visual::botao_principal(&mut filho, Some(Icon::Plus), "Novo agente").on_hover_text("Um agente do Rizoma com CLI, modelo e instruções próprios.").clicked() {
                    self.t3.agent_draft = true;
                    if self.t3.agent_cli.is_empty() {
                        self.t3.agent_cli = "Claude Code".into();
                    }
                }
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Um CLI deste computador com modelo e instruções próprios.").font(font(14.0, "dm")).color(v.texto_2));
            if !agentes.is_empty() {
                ui.add_space(espaco::M);
            }
            for (i, a) in agentes.iter().enumerate() {
                if i > 0 {
                    visual::divisor(ui);
                }
                let largura = ui.available_width();
                let (linha, _) = ui.allocate_exact_size(vec2(largura, 56.0), Sense::hover());
                visual::logo_cinza(ui.painter(), crate::ecosystem::harness_logo(&a.cli), Rect::from_center_size(pos2(linha.left() + 11.0, linha.center().y), Vec2::splat(visual::medida::LOGO)), 1.0);
                ui.painter().text(pos2(linha.left() + 36.0, linha.top() + 19.0), Align2::LEFT_CENTER, &a.name, font(15.0, "medio"), v.texto);
                let mut meta = a.cli.clone();
                if !a.model.is_empty() {
                    meta.push_str(&format!(" · {}", crate::ecosystem::pretty(&a.model)));
                }
                if let Some(primeira) = a.instructions.lines().map(str::trim).find(|l| !l.is_empty()) {
                    meta.push_str(&format!(" · {primeira}"));
                }
                let clip = ui.painter().with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 130.0, linha.bottom())));
                clip.text(pos2(linha.left() + 36.0, linha.top() + 38.0), Align2::LEFT_CENTER, meta, font(12.5, "dm"), v.texto_2);
                let mut botoes = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(linha.right() - 130.0, linha.top()), linha.max)).layout(Layout::right_to_left(Align::Center)));
                if visual::chip(&mut botoes, Some(Icon::Chat), "Conversar").clicked() {
                    conversar = Some(Target::Agent { id: a.id.clone(), name: a.name.clone(), cli: a.cli.clone() });
                }
            }
        });
        if let Some(alvo) = conversar {
            self.talk_to(alvo);
        }
        if self.t3.agent_draft {
            ui.add_space(espaco::L);
            self.agent_card(ui);
        }
    }
}
