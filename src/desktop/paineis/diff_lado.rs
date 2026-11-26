//! Diff lado a lado e comentário de revisão por arquivo (`components/diffs/**` e `reviewCommentContext` do T3).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::diff_extra::{Lado, build_file_review_comment, pair_split, review_comment_prompt};
use crate::desktop::*;
use crate::t3::diff::{FileDiff, LineKind};

fn cor_da_celula(tipo: Lado) -> (Color32, Color32) {
    match tipo {
        // v0.2.2: monocromático, como o diff do vídeo.
        Lado::Add => (crate::desktop::commits::fundo_somada(), crate::desktop::commits::cor_mais()),
        Lado::Del => (crate::desktop::commits::fundo_removida(), crate::desktop::commits::cor_menos()),
        Lado::Ctx => (Color32::TRANSPARENT, c_ink()),
    }
}

/// As linhas de todos os trechos do arquivo, antigas à esquerda e novas à direita.
pub(in crate::desktop) fn linhas_lado_a_lado(ui: &mut Ui, file: &FileDiff, id: impl std::hash::Hash, limite: usize) {
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let mono = FontId::monospace(tipo::MONO);
        let metade = (ui.available_width() / 2.0).max(160.0);
        let mut mostradas = 0usize;
        for hunk in &file.hunks {
            let entrada: Vec<(Lado, Option<u32>, Option<u32>, String)> = hunk
                .lines
                .iter()
                .map(|l| {
                    let tipo = match l.kind {
                        LineKind::Add => Lado::Add,
                        LineKind::Del => Lado::Del,
                        LineKind::Context => Lado::Ctx,
                    };
                    (tipo, l.old_no.map(|n| n as u32), l.new_no.map(|n| n as u32), l.text.clone())
                })
                .collect();
            for par in pair_split(&entrada) {
                mostradas += 1;
                if mostradas > limite {
                    break;
                }
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                for (lado, celula) in [(0.0, &par.esq), (1.0, &par.dir)] {
                    let area = Rect::from_min_size(pos2(rect.left() + lado * metade, rect.top()), vec2(metade, rect.height()));
                    let Some(c) = celula else { continue };
                    let (fundo, cor) = cor_da_celula(c.tipo);
                    if fundo != Color32::TRANSPARENT {
                        ui.painter().rect_filled(area, 0, fundo);
                    }
                    let p = ui.painter().with_clip_rect(area);
                    p.text(pos2(area.left() + 40.0, area.center().y), Align2::RIGHT_CENTER, c.no.map(|n| n.to_string()).unwrap_or_default(), FontId::monospace(tipo::META), c_muted());
                    p.text(pos2(area.left() + 48.0, area.center().y), Align2::LEFT_CENTER, &c.texto, mono.clone(), cor);
                }
            }
        }
        if mostradas > limite {
            ui.label(RichText::new("   Diff longo: mostrando só o começo.").size(tipo::SECUNDARIO).color(c_muted()));
        }
    });
}

/// Campo de comentário sobre um arquivo do diff; devolve o texto pronto para o compositor quando enviado.
pub(in crate::desktop) fn caixa_de_comentario(ui: &mut Ui, cwd: &str, caminho: &str) -> Option<String> {
    let id = egui::Id::new(("t3-comentario-revisao", caminho));
    let mut texto: String = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let mut enviar = None;
    ui.add_space(espaco::XS);
    let faixa = crate::desktop::commits::linhas_escolhidas(ui.ctx(), caminho);
    if let Some((a, b)) = faixa {
        ui.horizontal(|ui| {
            ui.label(RichText::new(if a == b { format!("Comentando a linha {a}") } else { format!("Comentando as linhas {a} a {b}") }).size(tipo::META).color(c_muted()));
            if ui.small_button("Comentar o arquivo todo").clicked() {
                crate::desktop::commits::limpar_linhas(ui.ctx());
            }
        });
    }
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut texto).id(egui::Id::new(("t3-comentario-campo", caminho))).hint_text(if faixa.is_some() { "Comentar estas linhas para o agente" } else { "Comentar este arquivo para o agente" }).desired_width((ui.available_width() - 90.0).max(80.0)));
        if ui.button("Enviar").clicked() && !texto.trim().is_empty() {
            let alvo = super::diff_extra::resolve_diff_path_for_workspace(cwd, caminho);
            let conteudo = std::fs::read_to_string(&alvo).unwrap_or_default();
            let total = conteudo.lines().count().max(1);
            let (ini, fim) = faixa.unwrap_or((1, total.min(40)));
            let c = build_file_review_comment(&format!("{caminho}:{ini}-{fim}:{}", texto.len()), caminho, ini, fim, &texto, &conteudo);
            enviar = Some(review_comment_prompt(&c));
            texto.clear();
            crate::desktop::commits::limpar_linhas(ui.ctx());
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, texto));
    enviar
}

#[cfg(test)]
#[path = "../../../tests/regression/diff-comentario-e-abas-do-painel.rs"]
mod diff_comentario_e_abas_do_painel;
