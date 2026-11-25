//! Testes dos cartões da aba Uso.

use super::*;
#[cfg(test)]
mod tests {
    use super::*;

    /// A página Uso mostra tokens, mensagens e sessões do Grok lidos de `~/.grok`, junto do plano.
    #[test]
    fn uso_mostra_os_tokens_do_grok() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        use egui_kittest::kittest::Queryable;
        crate::tema::definir_escuro(false);
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Apps;
            let mut fontes = crate::fontes::Fontes::default();
            fontes.subs.grok = Some(crate::fontes::Grok { plan: "SuperGrok Plus".into(), ..Default::default() });
            app.fontes = Some(fontes);
            app.grok_uso = Some(crate::grok::Uso { sessoes: 4, mensagens: 31, entrada: 12_400, saida: 950, modelos: vec![], ultimo: String::new() });
            app
        });
        harness.run_steps(8);
        let node = harness.get_by_label_contains("de entrada · 950 de saída · 31 mensagens em 4 sessões");
        assert!(node.rect().max.x <= 1280.0);
    }
}
