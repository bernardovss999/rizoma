//! Bug (v0.1.8): o Início mostrava a gravura da oficina e o grão do papel da abertura (mesmas texturas).

use super::*;
use crate::desktop::atelier::Imagem;
use crate::desktop::atelier::testes::{carregar_agora, formas, id_da_textura, trechos};
use eframe::egui::{Shape, TextureId};
use egui_kittest::kittest::Queryable;

#[test]
fn depois_da_abertura_o_inicio_nao_tem_nada_dela() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = true;
        carregar_agora(&cc.egui_ctx);
        app.entrada = Some(Entrada::nova(0.0, Imagens::carregar_agora(&cc.egui_ctx)));
        app
    });
    h.run_steps(1);
    // As texturas da abertura (e as da folha que reaproveitam as imagens dela: oficina e grão).
    let mut da_abertura: Vec<TextureId> = h.state_mut().entrada.as_ref().unwrap().imagens.ids();
    da_abertura.extend([Imagem::Oficina, Imagem::Grao].into_iter().filter_map(|i| id_da_textura(&h.ctx, i)));
    assert!(da_abertura.len() >= 3, "as imagens embutidas abriram: {da_abertura:?}");
    for _ in 0..400 {
        if h.state_mut().entrada.is_none() {
            break;
        }
        h.step();
    }
    assert!(h.state_mut().entrada.is_none() && h.state_mut().page == Page::Home);
    h.run_steps(4);
    // Na árvore: nem a camada, nem os textos da abertura.
    for rotulo in [textos::ROTULO, textos::MARCA, textos::TITULO_2, textos::SUBTITULO, textos::PILULA_IA] {
        assert!(h.query_by_label_contains(rotulo).is_none(), "{rotulo} ficou no Início");
    }
    // No quadro: nenhuma textura da abertura desenhada e nenhum texto dela.
    let quadro = formas(&h.output().shapes);
    let usadas: Vec<TextureId> = quadro.iter().filter_map(|f| match f {
        Shape::Mesh(m) => Some(m.texture_id),
        Shape::Rect(r) => r.brush.as_ref().map(|b| b.fill_texture_id),
        _ => None,
    }).collect();
    let vazou: Vec<_> = usadas.iter().filter(|id| da_abertura.contains(id)).collect();
    let nomes: Vec<String> = vazou.iter().map(|id| h.ctx.tex_manager().read().meta(**id).map(|m| m.name.clone()).unwrap_or_default()).collect();
    assert!(vazou.is_empty(), "textura da abertura desenhada no Início: {nomes:?}");
    let textos_do_quadro: Vec<String> = trechos(&quadro).into_iter().map(|t| t.texto).collect();
    for texto in [textos::MARCA, textos::TITULO_2, textos::SUBTITULO, textos::PILULA_IA, "raiz só"] {
        assert!(!textos_do_quadro.iter().any(|t| t == texto), "o texto da abertura {texto:?} ficou no Início");
    }
}
