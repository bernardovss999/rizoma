//! Sugestão do próximo pedido no campo do compositor (worker paridade-b, v0.1.9): a dica vira o pedido previsto, com o
//! botão "⇥ Tab" logo depois do texto; Tab ou o botão o inserem no campo vazio, Esc dispensa.
//! Origens no T3: `ChatComposer.tsx` (#28047, #39488), `composerCommandKey.ts`, `ComposerPromptEditorTiptap.tsx`
//! (#40654: a dica quebrada empurra o rodapé em vez de cobri-lo; #40841: o botão recebe o clique mesmo com a dica de uma
//! linha). Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::{c_ink, c_line, c_muted, raio, tipo, Desktop};
use crate::t3::paridade_b::sugestao_pedido::{self as sp, Campo};
use crate::threads::Role;
use eframe::egui::{self, FontId, Key, Modifiers, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// Folga do `TextEdit` (padrão do egui: 4 px dos lados, 2 em cima e embaixo); a dica é desenhada dentro dela.
const FOLGA: Vec2 = vec2(4.0, 2.0);
const RASCUNHO_BOTAO: &str = "⇥ Tab";

impl Desktop {
    /// A sugestão que o campo oferece agora, ou `None`.
    pub(in crate::desktop) fn sugestao_oferecida(&self) -> Option<String> {
        let id = self.current.as_deref()?;
        let thread = self.threads.iter().find(|t| t.id == id)?;
        let ultima = thread.messages.last();
        let campo = Campo {
            ligada: self.t3.padroes.as_ref().is_some_and(|p| p.extras.laboratorio_sugestao_pedido),
            rodando: self.runs.contains_key(id),
            ditado_congela: self.ditado_congela_editor(),
            fichas: self.contexts.len() + self.comp.arquivos.len(),
            pergunta_pendente: ultima.is_some_and(|m| m.role == Role::Agent && !m.questions.is_empty()),
            sessao_nova: thread.session.is_none(),
            ultima_do_agente_ok: ultima.is_some_and(|m| m.role == Role::Agent && m.ok == Some(true)),
        };
        sp::oferecida(campo, sp::do_turno(id, thread.messages.len()))
    }

    /// Tab aceita e Esc dispensa, antes do recuo de lista (que também usa o Tab). `true` = a tecla foi usada.
    pub(super) fn sugestao_teclas(&mut self, ui: &mut Ui, sugestao: Option<&str>) -> bool {
        let Some(sugestao) = sugestao else { return false };
        if !self.composer.is_empty() {
            return false;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if let Some(id) = self.current.clone() {
                sp::dispensar(&id);
            }
            return true;
        }
        if let Some(texto) = sp::para_aceitar(Some(sugestao), &self.composer)
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab))
        {
            self.aceitar_sugestao(ui.ctx(), &texto);
            return true;
        }
        false
    }

    fn aceitar_sugestao(&mut self, ctx: &egui::Context, texto: &str) {
        let Some(texto) = sp::para_aceitar(Some(texto), &self.composer) else { return };
        self.composer = texto;
        let id = egui::Id::new(crate::desktop::agentico::COMPOSER_ID);
        let fim = egui::text::CCursor::new(self.composer.chars().count());
        let mut estado = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        estado.cursor.set_char_range(Some(egui::text::CCursorRange::one(fim)));
        estado.store(ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
    }

    /// A dica medida na largura do campo, com o botão "⇥ Tab" depois do texto quando há sugestão.
    fn sugestao_layout(ui: &Ui, dica: &str, largura: f32, com_botao: bool) -> (std::sync::Arc<egui::Galley>, Option<Rect>, f32) {
        let fonte = FontId::proportional(super::TEXTO_DO_CAMPO);
        let galeria = ui.fonts(|f| f.layout(dica.to_owned(), fonte.clone(), c_muted(), largura.max(1.0)));
        let linha = ui.fonts(|f| f.row_height(&fonte));
        if !com_botao {
            let altura = galeria.size().y;
            return (galeria, None, altura);
        }
        let botao = Self::tamanho_botao(ui);
        let ultima = galeria.rows.last().map(|r| r.rect()).unwrap_or(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, linha)));
        let x = if galeria.rows.is_empty() || dica.is_empty() { 0.0 } else { ultima.max.x + 8.0 };
        let (x, y) = if x + botao.x <= largura { (x, ultima.min.y) } else { (0.0, ultima.max.y) };
        let alvo = Rect::from_min_size(pos2(x, y + (linha - botao.y) * 0.5), botao);
        let altura = galeria.size().y.max(y + linha);
        (galeria, Some(alvo), altura)
    }

    fn tamanho_botao(ui: &Ui) -> Vec2 {
        let largura = ui.fonts(|f| f.layout_no_wrap(RASCUNHO_BOTAO.into(), FontId::proportional(tipo::META), c_muted()).size().x);
        vec2(largura + 10.0, tipo::META + 6.0)
    }

    /// Linhas que o campo pede: a dica quebrada (mais o botão) cabe inteira, sem passar por cima do rodapé (#40654).
    pub(super) fn linhas_do_campo(&self, ui: &Ui, dica: &str, sugestao: bool) -> usize {
        if !self.composer.is_empty() {
            return 2;
        }
        let largura = ui.available_width() - FOLGA.x * 2.0;
        let (_, _, altura) = Self::sugestao_layout(ui, dica, largura, sugestao);
        let linha = ui.fonts(|f| f.row_height(&FontId::proportional(super::TEXTO_DO_CAMPO)));
        sp::linhas_para_dica(altura, linha, 2)
    }

    /// O botão "⇥ Tab" logo depois da dica. A dica não recebe clique (vai ao campo); só o botão (#40841).
    pub(super) fn sugestao_botao(&mut self, ui: &mut Ui, campo: &egui::Response, dica: &str, sugestao: &str) {
        if !self.composer.is_empty() {
            return;
        }
        // O egui solta o foco no Esc antes do quadro; com a sugestão à vista o Esc é do campo, que a dispensa.
        let filtro = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, tab: false, escape: true };
        ui.memory_mut(|m| m.set_focus_lock_filter(campo.id, filtro));
        let interno = campo.rect.shrink2(FOLGA);
        let (_, alvo, _) = Self::sugestao_layout(ui, dica, interno.width(), true);
        let Some(alvo) = alvo else { return };
        let rect = alvo.translate(interno.min.to_vec2());
        let resposta = ui.interact(rect, campo.id.with("sugestao-tab"), Sense::click());
        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, sp::ROTULO_BOTAO));
        let cor = if resposta.hovered() { c_ink() } else { c_muted() };
        let pintor = ui.painter();
        pintor.rect_stroke(rect, raio::SELO, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
        pintor.text(rect.center(), egui::Align2::CENTER_CENTER, RASCUNHO_BOTAO, FontId::proportional(tipo::META), cor);
        let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resposta.clicked() {
            self.aceitar_sugestao(ui.ctx(), sugestao);
        }
    }
}
