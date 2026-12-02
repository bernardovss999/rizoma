//! PRs › selo do estado e os textos de revisão e de checagens da linha da lista.

use super::*;

/// O selo do estado na lista: "Aberto" em contorno, "Mesclado" na pílula branca (o estado final), como no vídeo.
pub(super) fn selo_estado(ui: &mut Ui, e: &Entrada) {
    let (t, final_) = match (e.estado, e.rascunho) {
        (EstadoLista::Merged, _) => ("Mesclado", true),
        (_, true) => ("Rascunho", false),
        (EstadoLista::Closed, _) => ("Fechado", false),
        _ => ("Aberto", false),
    };
    visual::selo(ui, t, final_);
}

pub(super) fn texto_revisao(r: Revisao) -> Option<&'static str> {
    match r {
        Revisao::Approved => Some("Aprovado"),
        Revisao::ChangesRequested => Some("Mudanças pedidas"),
        Revisao::Required => Some("Revisão pendente"),
        Revisao::None => None,
    }
}

pub(super) fn texto_checagens(c: Checagens) -> Option<&'static str> {
    match c {
        Checagens::Passing => Some("Checagens ok"),
        Checagens::Failing => Some("Checagens falharam"),
        Checagens::Pending => Some("Checagens em andamento"),
        Checagens::None => None,
    }
}
