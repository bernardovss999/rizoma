//! `useLiveRegion` do T3 no painel direito: uma região "educada" que o leitor de tela lê sem roubar o foco. Ela não
//! aparece na tela (só na árvore de acessibilidade); o anúncio some depois de 7 s (`CLEAR_SPOKEN_AFTER_MS`) e um
//! anúncio igual ao anterior ganha um espaço inquebrável no fim para contar como novo. O painel anuncia o que faz sem
//! mudar a tela por si: link do PR copiado e script mandado ao terminal.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useLiveRegion.ts e
//! apps/web/src/lib/announce.ts).

use eframe::egui::{self, Id, Sense, Ui, vec2};

/// `CLEAR_SPOKEN_AFTER_MS` do T3, em segundos.
pub(in crate::desktop) const LIMPAR_DEPOIS: f64 = 7.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::desktop) struct RegiaoViva {
    pub texto: String,
    /// Relógio do egui (s) em que o texto some.
    pub limpar_em: f64,
}

impl RegiaoViva {
    /// `announce`: repetir o mesmo texto acrescenta um NBSP, para o leitor de tela falar de novo.
    pub(in crate::desktop) fn anunciar(&mut self, texto: &str, agora: f64) {
        self.texto = if self.texto == texto { format!("{texto}\u{00A0}") } else { texto.to_owned() };
        self.limpar_em = agora + LIMPAR_DEPOIS;
    }

    /// O texto falado agora (vazio depois do prazo).
    pub(in crate::desktop) fn atual(&mut self, agora: f64) -> &str {
        if !self.texto.is_empty() && agora >= self.limpar_em {
            self.texto.clear();
        }
        &self.texto
    }
}

fn id() -> Id {
    Id::new("t3-painel-direito-regiao-viva")
}

/// Anuncia `texto` na região do painel.
pub(in crate::desktop) fn anunciar(ctx: &egui::Context, texto: &str) {
    let agora = ctx.input(|i| i.time);
    let mut r: RegiaoViva = ctx.data(|d| d.get_temp(id())).unwrap_or_default();
    r.anunciar(texto, agora);
    ctx.data_mut(|d| d.insert_temp(id(), r));
    ctx.request_repaint();
}

/// O texto anunciado agora (para os testes e para quem quiser ler).
pub(in crate::desktop) fn texto_atual(ctx: &egui::Context) -> String {
    let agora = ctx.input(|i| i.time);
    let mut r: RegiaoViva = ctx.data(|d| d.get_temp(id())).unwrap_or_default();
    let t = r.atual(agora).to_owned();
    ctx.data_mut(|d| d.insert_temp(id(), r));
    t
}

/// A região: um nó de acessibilidade sem pintura (o `sr-only` do T3). Enquanto há texto, o quadro volta no prazo.
pub(in crate::desktop) fn desenhar(ui: &mut Ui) {
    let texto = texto_atual(ui.ctx());
    if texto.is_empty() {
        return;
    }
    let limpar_em: f64 = ui.ctx().data(|d| d.get_temp::<RegiaoViva>(id())).map_or(0.0, |r| r.limpar_em);
    let falta = (limpar_em - ui.ctx().input(|i| i.time)).max(0.0);
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(falta));
    let (_, resposta) = ui.allocate_exact_size(vec2(0.0, 0.0), Sense::hover());
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, texto.as_str()));
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn repetir_ganha_nbsp_e_some_depois_de_sete_segundos() {
        let mut r = RegiaoViva::default();
        r.anunciar("Link do PR copiado.", 1.0);
        assert_eq!(r.atual(2.0), "Link do PR copiado.");
        r.anunciar("Link do PR copiado.", 3.0);
        assert_eq!(r.atual(3.0), "Link do PR copiado.\u{00A0}", "repetido conta como novo");
        assert_eq!(r.atual(9.9), "Link do PR copiado.\u{00A0}", "o prazo conta do último anúncio");
        assert_eq!(r.atual(10.0), "", "limpo depois de 7 s");
    }
}
