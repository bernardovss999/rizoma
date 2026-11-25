// Bug (v0.2.0): numa pasta sem repositório no GitHub a aba de PRs mostrava só o texto cru do gh, em inglês.
use eframe::egui;
use crate::desktop::paineis::{EstadoPr, desenhar_prs};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::{Arc, Mutex};

#[test]
fn pr_erro_cru_sem_remoto() {
    for (cru, explicado) in [
        ("no git remotes found", "Esta pasta não tem repositório no GitHub."),
        ("gh indisponível: program not found", "O GitHub CLI (gh) não está instalado."),
        ("To get started with GitHub CLI, please run:  gh auth login", "O gh não está conectado à sua conta do GitHub."),
    ] {
        let estado = Arc::new(Mutex::new(EstadoPr { cwd: "pasta".into(), pedido: "pasta".into(), carregado_do_disco: true, nota: cru.into(), ..Default::default() }));
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar_prs(ui, &estado, "pasta", false)
        });
        h.run();
        assert!(h.query_by_label(explicado).is_some(), "falta a explicação para: {cru}");
        assert!(h.query_by_label(cru).is_none(), "o texto cru fica só na dica do mouse: {cru}");
    }
}
