// Memória em janela de 860 px: a ajuda da busca, os resultados e as ações da nota lida saíam da janela ou ficavam cortados.
use super::*;
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::Arc;

fn page(size: Vec2, setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
    let mut harness = Harness::builder().with_size(size).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.page = Page::Memory;
        app
    });
    setup(harness.state_mut());
    harness.run_steps(6);
    harness
}

fn index() -> (std::path::PathBuf, Arc<crate::busca::Index>) {
    let root = std::env::temp_dir().join(format!("rizoma-mem-ui-{}-{}", std::process::id(), crate::threads::now_ms()));
    let vault = root.join("vault");
    std::fs::create_dir_all(vault.join("clientes")).unwrap();
    std::fs::write(vault.join("clientes/padaria-com-um-nome-muito-comprido-para-testar-o-corte-na-lista-de-resultados.md"), "---\ntitle: Padaria Sabor com um título bem comprido para a janela estreita\n---\nSite da padaria com cardápio e pedidos pelo WhatsApp.").unwrap();
    let roots = vec![(crate::busca::Origin::Obsidian, vault)];
    let index = crate::busca::Index::build(None, &roots, &mut |_, _| {});
    (root, Arc::new(index))
}

fn inside(h: &Harness<'static, Desktop>, label: &str, width: f32) {
    let rect = h.get_by_label_contains(label).rect();
    assert!(rect.min.x >= 0.0 && rect.max.x <= width, "“{label}” fora da janela de {width}: {rect:?}");
}

#[test]
fn ajuda_da_busca_cabe_em_860() {
    for width in [860.0, 700.0] {
        // v0.2.1: a ajuda da busca foi para a dica do campo e a fonte para o segmentado da barra da página; o que
        // tem de caber agora são as ações da linha de fontes e o segmentado.
        let h = page(vec2(width, 620.0), |_| {});
        for rotulo in ["Projeto", "Memória", "Nota", "Tudo", "Obsidian"] {
            let rect = h.get_all_by_label(rotulo).map(|n| n.rect()).find(|r| r.width() > 0.0).unwrap_or_else(|| panic!("sem \"{rotulo}\""));
            assert!(rect.min.x >= 0.0 && rect.max.x <= width, "“{rotulo}” fora da janela de {width}: {rect:?}");
        }
    }
}

#[test]
fn resultados_e_nota_aberta_cabem_em_860() {
    let (root, index) = index();
    for width in [860.0, 1280.0] {
        let index = index.clone();
        let h = page(vec2(width, 700.0), move |app| {
            app.cb.index = Some(index);
            app.query = "padaria whatsapp".into();
            app.selected = Some(Selected {
                source: Source::Vault,
                note: crate::local::Note { path: "clientes/padaria.md".into(), title: "Padaria Sabor".into(), start: 1, text: "---\ntitle: x\n---\nSite da padaria.".into() },
            });
        });
        for label in ["Anexar à conversa", "Abrir no Obsidian", "Guardar no AI Memory"] {
            inside(&h, label, width);
        }
        // O cabeçalho de propriedades não aparece na leitura.
        assert!(h.query_by_label_contains("title: x").is_none());
        if width < 940.0 {
            inside(&h, "Voltar", width);
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}
