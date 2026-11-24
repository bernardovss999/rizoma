//! `useResizableWidth` + `useResizeDrag` do T3 no painel direito: a pessoa arrasta a borda esquerda do painel (o
//! `SidePanel` do egui faz o arrasto e prende nos limites `diff_width_range`), e a largura escolhida é guardada **no
//! fim do arrasto**, não a cada quadro. Sem largura guardada vale o padrão atual; a guardada volta passando pelos
//! limites de agora (`ResizableWidth::resolve`), também depois de reabrir o app (pela fila de `ajuda_ajustes`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useResizableWidth.ts).

use super::ajuda_ajustes;
use crate::contratos::largura_redimensionavel::ResizableWidth;
use eframe::egui::{self, Id, containers::panel::PanelState};
use std::path::PathBuf;

/// Padrão do T3 para o painel direito (o mesmo `470` do `SidePanel`).
pub(in crate::desktop) const PADRAO: f32 = 470.0;

fn id_painel() -> Id {
    Id::new("t3-diff")
}

fn id_guardada() -> Id {
    Id::new("t3-diff-largura-guardada")
}

fn id_aplicar() -> Id {
    Id::new("t3-diff-largura-aplicar")
}

fn id_lida() -> Id {
    Id::new("t3-diff-largura-lida")
}

/// A largura que ficou guardada nesta sessão (a última gravada no fim de um arrasto).
pub(in crate::desktop) fn guardada(ctx: &egui::Context) -> Option<f32> {
    ctx.data(|d| d.get_temp(id_guardada()))
}

/// Roda dentro do painel aberto, a cada quadro. `arquivo` é o dos ajustes do painel (sem pasta local, só na memória).
pub(in crate::desktop) fn cuidar(ctx: &egui::Context, arquivo: Option<PathBuf>, faixa: (f32, f32)) {
    let limites = ResizableWidth { default_width: PADRAO.clamp(faixa.0, faixa.1), min_width: faixa.0, max_width: faixa.1 };
    ajuda_ajustes::bombear(ctx, arquivo);
    // Primeira vez: a largura guardada (memória ou ajustes salvos) volta ao painel, passando pelos limites de agora.
    if !ctx.data(|d| d.get_temp::<bool>(id_lida()).unwrap_or(false)) {
        // O painel ainda não guardou o retângulo dele (primeiro quadro aberto), ou os ajustes ainda não foram lidos.
        let salva_na_memoria = guardada(ctx);
        let Some(mut estado) = PanelState::load(ctx, id_painel()) else {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        };
        // A leitura vem de uma thread que acorda a janela ao terminar: não precisa pedir quadro em laço. Arquivo
        // estragado conta como lido (vale o padrão).
        if salva_na_memoria.is_none() && !ajuda_ajustes::terminou_de_ler(ctx) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        ctx.data_mut(|d| d.insert_temp(id_lida(), true));
        let salva = salva_na_memoria.or_else(|| ajuda_ajustes::publicado(ctx).get("largura").and_then(|v| v.as_f64()).map(|v| v as f32));
        if let Some(largura) = salva {
            let largura = limites.resolve(Some(largura));
            estado.rect.set_left(estado.rect.right() - largura);
            // O `SidePanel` grava o retângulo dele ao fim do `show`, depois deste conteúdo: a largura guardada entra
            // no fim da passada, por cima do que o painel gravou.
            ctx.data_mut(|d| {
                d.insert_temp(id_aplicar(), estado);
                d.insert_temp(id_guardada(), largura);
            });
            ctx.on_end_pass(
                "rizoma-largura-do-painel-direito",
                std::sync::Arc::new(|ctx: &egui::Context| {
                    let pendente = ctx.data_mut(|d| {
                        let v = d.get_temp::<PanelState>(id_aplicar());
                        d.remove::<PanelState>(id_aplicar());
                        v
                    });
                    if let Some(estado) = pendente {
                        ctx.data_mut(|d| d.insert_persisted(id_painel(), estado));
                    }
                }),
            );
            ctx.request_repaint();
        }
        return;
    }
    // Durante o arrasto nada é gravado; ao soltar, a largura nova (já dentro dos limites) é gravada uma vez. Só o
    // arrasto da borda grava: a janela que encolhe aperta o painel sem mudar a escolha da pessoa.
    let id_arrastou = Id::new("t3-diff-largura-arrastou");
    if ctx.read_response(id_painel().with("__resize")).is_some_and(|r| r.dragged()) {
        ctx.data_mut(|d| d.insert_temp(id_arrastou, true));
    }
    if ctx.input(|i| i.pointer.any_down()) || !ctx.data(|d| d.get_temp::<bool>(id_arrastou).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id_arrastou, false));
    let Some(estado) = PanelState::load(ctx, id_painel()) else { return };
    let atual = estado.rect.width();
    let anterior = guardada(ctx).unwrap_or(limites.default_width);
    if (atual - anterior).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(id_guardada(), atual));
        ajuda_ajustes::ajustar(ctx, serde_json::json!({ "largura": atual }));
    }
}
