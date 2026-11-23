// "Pensando…" não aparece junto da resposta que está saindo; volta quando o agente chama ferramenta (T3 #41060).
use crate::t3::atividade::ToolCalls;
use crate::t3::resposta_saindo::{marcar, mostra_pensando, saindo};

#[test]
fn com_a_resposta_saindo_a_linha_pensando_some() {
    assert!(mostra_pensando(ToolCalls::None, true, false));
    assert!(!mostra_pensando(ToolCalls::None, true, true));
    assert!(!mostra_pensando(ToolCalls::Zen, true, true));
    assert!(!mostra_pensando(ToolCalls::None, false, false), "parado não pensa");
    assert!(!mostra_pensando(ToolCalls::All, true, false), "com o grupo à vista, o grupo mostra o trabalho");
}

#[test]
fn texto_marca_e_ferramenta_desmarca_por_conversa() {
    let ctx = eframe::egui::Context::default();
    assert!(!saindo(&ctx, "t1"));
    marcar(&ctx, "t1", true);
    assert!(saindo(&ctx, "t1"));
    assert!(!saindo(&ctx, "t2"), "cada conversa tem a sua");
    marcar(&ctx, "t1", false);
    assert!(!saindo(&ctx, "t1"));
}
