//! O diff de um turno escolhido, não só o do último (`DiffPanel.tsx` do T3: o submenu "Turn" com "Turn N" e a hora,
//! do mais novo ao mais velho, e "Latest turn" quando o escolhido é o último). O "Abrir diff" do cartão de arquivos
//! alterados abre o diff daquele turno, como o `selectedRunId` do T3.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::*;
use crate::threads::Message;

/// Um turno com diff: a posição da resposta na conversa, o número do turno (1 = o primeiro) e a hora curta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Turno {
    pub indice: usize,
    pub numero: usize,
    pub hora: String,
}

fn tem_diff(m: &Message) -> bool {
    m.ok.is_some() && (!m.checkpoint.is_empty() || !m.diff.is_empty())
}

/// "HH:MM" do carimbo `AAAA-MM-DD HH:MM:SS` (vazio se o carimbo não tiver hora).
pub(crate) fn hora_curta(at: &str) -> String {
    at.get(11..16).filter(|h| h.as_bytes().get(2) == Some(&b':')).unwrap_or("").to_owned()
}

/// Os turnos com diff, do mais novo ao mais velho (`orderedTurnDiffSummaries`).
pub(crate) fn turnos(mensagens: &[Message]) -> Vec<Turno> {
    let mut lista: Vec<Turno> = mensagens.iter().enumerate().filter(|(_, m)| tem_diff(m)).enumerate().map(|(n, (i, m))| Turno { indice: i, numero: n + 1, hora: hora_curta(&m.at) }).collect();
    lista.reverse();
    lista
}

fn id_escolhido(conversa: &str) -> egui::Id {
    egui::Id::new(("t3-diff-turno", conversa))
}

/// O turno escolhido à mão (`None` = o último).
pub(in crate::desktop) fn escolhido(ctx: &egui::Context, conversa: &str) -> Option<usize> {
    ctx.data(|d| d.get_temp::<Option<usize>>(id_escolhido(conversa))).flatten()
}

pub(in crate::desktop) fn escolher(ctx: &egui::Context, conversa: &str, indice: Option<usize>) {
    ctx.data_mut(|d| d.insert_temp(id_escolhido(conversa), indice));
}

/// A resposta cujo diff o painel mostra: a escolhida, se ainda tiver diff, senão a última com diff.
pub(in crate::desktop) fn resposta_do_diff<'a>(ctx: &egui::Context, conversa: &str, mensagens: &'a [Message]) -> Option<(usize, &'a Message)> {
    escolhido(ctx, conversa)
        .and_then(|i| mensagens.get(i).filter(|m| tem_diff(m)).map(|m| (i, m)))
        .or_else(|| mensagens.iter().enumerate().rev().find(|(_, m)| tem_diff(m)))
}

/// O rótulo do escopo: "Última resposta" no último turno, "Turno N" num anterior (`Latest turn` / `Turn N`).
pub(crate) fn rotulo(lista: &[Turno], escolhido: Option<usize>) -> String {
    match escolhido.and_then(|i| lista.iter().position(|t| t.indice == i)) {
        Some(p) if p > 0 => format!("Turno {}", lista[p].numero),
        _ => "Última resposta".to_owned(),
    }
}

/// O chip do turno no lugar de "Última resposta": clique volta ao turno mostrado; a seta abre a lista de turnos.
pub(in crate::desktop) fn chip_turno(ui: &mut Ui, conversa: &str, mensagens: &[Message], live: &mut bool, commits: &mut bool) {
    let lista = turnos(mensagens);
    let atual = escolhido(ui.ctx(), conversa);
    let ligado = !*live && !*commits;
    if chip(ui, &rotulo(&lista, atual), ligado).clicked() {
        *live = false;
        *commits = false;
    }
    if lista.len() < 2 {
        return;
    }
    let seta = ui.add(egui::Button::new(RichText::new("Turno ▾").size(tipo::META).color(c_muted())).frame(false));
    let seta = labeled(seta, "Escolher o turno do diff");
    let mut nova: Option<Option<usize>> = None;
    egui::Popup::menu(&seta).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
        ui.set_min_width(180.0);
        let mostrado = atual.filter(|i| lista.iter().any(|t| t.indice == *i)).unwrap_or(lista[0].indice);
        for (p, t) in lista.iter().enumerate() {
            let nome = format!("Turno {}", t.numero);
            ui.horizontal(|ui| {
                let largura = ui.available_width() - 44.0;
                if ui.add_sized([largura.max(80.0), 22.0], egui::Button::selectable(ligado && mostrado == t.indice, nome)).clicked() {
                    nova = Some(if p == 0 { None } else { Some(t.indice) });
                    ui.close();
                }
                ui.label(RichText::new(&t.hora).size(tipo::META).color(c_muted()));
            });
        }
    });
    if let Some(n) = nova {
        escolher(ui.ctx(), conversa, n);
        *live = false;
        *commits = false;
    }
}
