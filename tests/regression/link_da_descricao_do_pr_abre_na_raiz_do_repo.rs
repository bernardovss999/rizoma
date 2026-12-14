// T3 #41073 (`ChatMarkdown.browser.test.tsx`): o link de arquivo na descrição do PR abre na aba Arquivos resolvido
// na raiz do repositório do PR quando ela não é a pasta da conversa (aqui, conversa numa subpasta). Clique real, git real.
use crate::contratos::link_descricao_pr::{caminho_no_painel, e_endereco_web, mesma_pasta};
use crate::desktop::paineis::{EstadoPr, desenhar_prs};
use crate::regression::paridade_d::painel_git_fazer_pull::git;
use crate::t3::paineis::pr_detalhe::{Aba, Detalhe};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::{Arc, Mutex};

#[test]
fn caminho_resolvido_so_quando_a_raiz_do_pr_difere() {
    assert_eq!(caminho_no_painel("src/main.rs:10", "C:/repo", "C:\\repo\\app"), "C:/repo/src/main.rs:10");
    assert_eq!(caminho_no_painel("./docs/a.md", "C:/repo/", "D:/outra"), "C:/repo/docs/a.md");
    assert_eq!(caminho_no_painel("src/main.rs", "C:/repo", "C:\\repo\\"), "src/main.rs", "mesma pasta: segue relativo");
    assert_eq!(caminho_no_painel("src/main.rs", "", "C:/repo"), "src/main.rs", "sem raiz do PR");
    assert_eq!(caminho_no_painel("C:/fora/a.rs", "C:/repo", "C:/x"), "C:/fora/a.rs", "absoluto fica");
    assert!(mesma_pasta("C:/Repo/", "C:\\Repo") && !mesma_pasta("C:/repo", "C:/repo/app"));
    assert!(e_endereco_web("https://github.com/o/r/pull/1") && !e_endereco_web("src/a.rs"));
}

#[test]
fn clique_no_link_da_descricao_abre_o_arquivo_da_raiz_do_repo() {
    let raiz = std::env::temp_dir().join(format!("rizoma-pr-link-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(raiz.join("app").join("src")).unwrap();
    std::fs::create_dir_all(raiz.join("src")).unwrap();
    git(&raiz, &["init", "-q"]);
    std::fs::write(raiz.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    let topo = crate::gitops::git_output(&raiz, &["rev-parse", "--show-toplevel"]).unwrap();
    let cwd = raiz.join("app").to_string_lossy().into_owned();
    let estado: Arc<Mutex<EstadoPr>> = Arc::new(Mutex::new(EstadoPr {
        cwd: cwd.clone(),
        pedido: cwd.clone(),
        carregado_do_disco: true,
        selecionado: Some(7),
        detalhe_em: 1.0e9,
        aba: Some(Aba::Resumo),
        gravar_comandos: Some(Vec::new()),
        detalhe: Some(Detalhe { numero: 7, titulo: "Sete".into(), estado: "OPEN".into(), corpo: "Veja [o principal](src/main.rs) e **pronto**.".into(), ..Default::default() }),
        ..Default::default()
    }));
    let (e2, c2) = (estado.clone(), cwd.clone());
    let mut h = Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            return;
        }
        desenhar_prs(ui, &e2, &c2, false)
    });
    // Quadros contados, e não `run()`: ele roda quantos a máquina carregada pedir, e com quatro entre apertar e soltar
    // o egui já não conta o clique (ou `run()` estoura o teto de quadros).
    h.run_steps(4);
    // O link de arquivo vira o prefixo ("o principal") e o chip "main.rs" logo à direita, como na conversa; clique de
    // ponteiro de verdade no chip.
    let prefixo = h.get_by_label_contains("o principal").rect();
    let pos = egui::pos2(prefixo.right() + 4.0 + 14.0, prefixo.center().y);
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.step();
    }
    // O `git rev-parse` roda noutra thread: espera por prazo.
    let pedido = egui::Id::new("t3-arquivos-abrir");
    let prazo = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut destino = None;
    while destino.is_none() && std::time::Instant::now() < prazo {
        h.step();
        destino = h.ctx.data(|d| d.get_temp::<String>(pedido));
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(destino.as_deref(), Some(format!("{}/src/main.rs", topo.trim().trim_end_matches('/')).as_str()));
    let _ = crate::gitops::remove_tree(&raiz, std::time::Duration::from_secs(10));
}
