// Bug: o nome da IA ("Claude Code") e o título da linha de conversa passavam da área dos botões fixar/arquivar e da bolinha.
use super::linha::{dispor_meta, geometria};
use eframe::egui::{self, FontId, Rect, pos2, vec2};

fn medidor() -> impl Fn(&str) -> f32 {
    let ctx = egui::Context::default();
    let _ = ctx.run(Default::default(), |_| {});
    move |texto: &str| ctx.fonts(|f| f.layout_no_wrap(texto.to_owned(), FontId::proportional(11.5), egui::Color32::WHITE).size().x)
}

#[test]
fn metadados_e_titulo_nunca_invadem_botoes_nem_bolinha() {
    let medir = medidor();
    // Da largura mínima da barra à arrastada até o máximo; nenhum caso pode passar da reserva.
    for largura in [170.0_f32, 200.0, 224.0, 256.0, 300.0, 420.0] {
        for fixada in [false, true] {
            for hover in [false, true] {
                let rect = Rect::from_min_size(pos2(0.0, 100.0), vec2(largura, 44.0));
                let g = geometria(rect, fixada, hover);
                let pecas = dispor_meta(&medir, &["Trabalhando", "agora", "Claude Code"], g.texto_x, g.meta_max);
                assert!(!pecas.is_empty(), "largura {largura}: a linha de metadados sumiu");
                let ultima = pecas.last().unwrap();
                let bolinha = rect.right() - 17.0;
                assert!(ultima.x + ultima.largura <= bolinha, "largura {largura}: o texto da meta ({}) passa da bolinha ({bolinha})", ultima.x + ultima.largura);
                // Faixa vertical da meta (centro a 34 px, fonte de ~12): não cruza a dos botões (top+7 a top+27).
                let meta = Rect::from_min_max(pos2(g.texto_x, rect.top() + 28.0), pos2(ultima.x + ultima.largura, rect.top() + 40.0));
                assert!(!meta.intersects(g.fixar) && !meta.intersects(g.arquivar), "largura {largura}: a meta cruza os botões");
                if hover {
                    // O título (faixa do topo) acaba antes do botão de fixar, que é o mais à esquerda.
                    let titulo = Rect::from_min_max(pos2(g.texto_x, rect.top() + 7.0), pos2(g.texto_x + g.titulo_max, rect.top() + 27.0));
                    assert!(!titulo.intersects(g.fixar) && !titulo.intersects(g.arquivar), "largura {largura}: o título cruza os botões do hover");
                }
            }
        }
    }
}
