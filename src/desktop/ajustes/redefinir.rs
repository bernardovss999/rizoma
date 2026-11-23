//! O botão de redefinir de cada ajuste (`SettingResetButton` do T3, `settingsLayout.tsx`).
//!
//! Aparece ao lado do título quando o valor difere do padrão; o clique volta ao padrão. Como no T3 #30925, o botão
//! some com o próprio clique e o foco fica ao lado do ajuste (na chave da mesma linha), sem rolar a página até outro
//! controle. A linha tem a mesma altura com e sem o botão, para nada embaixo dela pular.

use super::*;

/// Lado do botão (`size="icon-micro"`) e do ícone `Undo2` (`size-3`).
const BOTAO: f32 = 18.0;
const ICONE: f32 = 12.0;

/// O rótulo de acessibilidade do botão, como o `ariaLabel` do T3.
pub(in crate::desktop) fn rotulo_redefinir(titulo: &str) -> String {
    format!("Redefinir {titulo} para o padrão")
}

/// O botão fantasma com o ícone `Undo2` e a dica "Redefinir para o padrão".
pub(super) fn botao_redefinir(ui: &mut Ui, titulo: &str) -> egui::Response {
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(BOTAO), Sense::click());
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(ICONE)), Icon::Undo2, mix(c_muted(), c_ink(), hover));
    let rotulo = rotulo_redefinir(titulo);
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &rotulo));
    resposta.on_hover_text("Redefinir para o padrão")
}

/// [`linha_chave`] com o padrão do ajuste: o botão de redefinir aparece quando `*valor != padrao`.
pub(super) fn linha_chave_padrao(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, rotulo: &str, valor: &mut bool, padrao: bool) {
    linha_corpo(ui, linhas, |ui| {
        let total = ui.available_width();
        let mut redefinir = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::XXL;
            let texto = (total - CHAVE.x - espaco::XXL).max(120.0);
            ui.vertical(|ui| {
                ui.set_width(texto);
                ui.spacing_mut().item_spacing.y = espaco::XS;
                let mudou = *valor != padrao;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = espaco::XS;
                    // A linha do título reserva a altura do botão sempre: aparecer ou sumir não empurra nada.
                    ui.set_min_height(BOTAO);
                    let sobra = if mudou { BOTAO + espaco::XS } else { 0.0 };
                    texto_mudo(ui, titulo, font(tipo::CORPO, "dm-bold"), c_ink(), (texto - sobra).max(60.0));
                    if mudou && botao_redefinir(ui, titulo).clicked() {
                        redefinir = true;
                    }
                });
                if !descricao.is_empty() {
                    texto_mudo(ui, descricao, font(tipo::SECUNDARIO, "dm"), c_muted(), texto);
                }
            });
            ui.allocate_ui_with_layout(vec2(CHAVE.x, altura::CONTROLE), Layout::right_to_left(Align::Center), |ui| {
                if redefinir {
                    *valor = padrao;
                }
                let resposta = chave(ui, valor, rotulo);
                if redefinir {
                    // O botão sumiu com o clique: o foco fica na chave do mesmo ajuste, sem rolar a página.
                    resposta.request_focus();
                }
            });
        });
    });
}
