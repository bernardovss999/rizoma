// Cada título e cada chip clonava a lista inteira de ids/vistos da resposta (custo quadrático). Agora a lista é compartilhada.
use super::*;

#[test]
fn ids_de_titulo_continuam_unicos_com_a_lista_compartilhada() {
    let ctx = egui::Context::default();
    let mut ids = Vec::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            preparar(ui, &[]);
            for _ in 0..300 {
                ids.push(reservar_id(ui, "Resumo"));
            }
            visto(ui, "um");
            visto(ui, "dois");
            assert_eq!(lista_de_vistos(ui), vec!["um".to_owned(), "dois".to_owned()]);
            // Outra resposta recomeça do zero.
            preparar(ui, &[]);
            assert!(lista_de_vistos(ui).is_empty());
            assert_eq!(reservar_id(ui, "Resumo"), ids[0], "o primeiro título da resposta nova volta a ser o simples");
        });
    });
    let unicos: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unicos.len(), 300, "300 títulos iguais, 300 ids diferentes");
}
