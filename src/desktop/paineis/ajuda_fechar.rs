//! `useRightPanelSurfaceClose` do T3 no painel direito: o botão X no fim da faixa de abas fecha o painel (o clique),
//! como `rightPanel.close` (`mod+w`, a tecla, já ligada em `atalhos_extra`). O plano de fechar vem do contrato
//! `painel_direito::planejar`: no Rizoma as abas são fixas e nenhuma prende processo (o terminal mora embaixo e a
//! prévia é só um endereço), então fechar não pede confirmação nem libera nada; a ativa sai por último e o painel
//! fica sem aba ativa, isto é, fechado.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useRightPanelSurfaceClose.ts).

use crate::contratos::painel_direito::{Pedido, Permissoes, Plano, Superficie, planejar};
use crate::desktop::*;

/// Rótulo (acessível e da dica) do botão.
pub(in crate::desktop) const ROTULO: &str = "Fechar painel";

/// O plano de fechar o painel inteiro com `ativa` em cima: cada aba é uma superfície que não prende nada.
pub(in crate::desktop) fn plano_de_fechar(ativa: super::AbaDireita) -> Plano {
    let superficies: Vec<Superficie> = super::AbaDireita::TODAS.iter().map(|a| Superficie::Outra { id: a.rotulo().to_owned() }).collect();
    planejar(&superficies, Some(ativa.rotulo()), Pedido::Todas, Permissoes::default(), str::to_owned)
}

/// O X quadrado (ícone Lucide `x`, 24 px, fantasma). Devolve `true` no clique.
pub(in crate::desktop) fn botao_fechar(ui: &mut Ui) -> bool {
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(altura::PEQUENO), Sense::click());
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(icone::MINI)), Icon::Close, mix(c_muted(), c_ink(), hover));
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, ROTULO));
    resposta.on_hover_text(ROTULO).clicked()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn fechar_o_painel_nao_pergunta_nem_libera_e_a_ativa_sai_por_ultimo() {
        let plano = plano_de_fechar(super::super::AbaDireita::Arquivos);
        assert_eq!(plano.confirmar_navegador, None);
        assert_eq!(plano.confirmar_terminais, None);
        assert!(plano.liberar.is_empty());
        assert_eq!(plano.fechar.last().map(String::as_str), Some("Arquivos"));
        assert_eq!(plano.fechar.len(), 6);
        assert_eq!(plano.ativa_depois, None, "nenhuma aba fica: o painel fecha");
    }
}
