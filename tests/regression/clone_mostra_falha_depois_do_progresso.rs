// T3 #40951 (`clone-failure-after-dismissing-progress.e2e.ts`): "Clonando {nome}" aparece enquanto o clone roda e a
// falha ("Falha ao clonar {nome}: …") aparece mesmo que outro aviso tenha tomado o lugar do progresso. Git real.
use crate::desktop::*;
use crate::regression::paridade_d::painel_git_fazer_pull::git;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn espera(h: &mut Harness<'static, Desktop>, o_que: &str, mut pronto: impl FnMut(&Harness<'static, Desktop>) -> bool) {
    for _ in 0..600 {
        h.run_steps(1);
        if pronto(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("não apareceu: {o_que}");
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.feedback.clear();
        app.failed = false;
        app
    });
    h.run_steps(3);
    h
}

#[test]
fn falha_do_clone_aparece_mesmo_depois_de_outro_aviso() {
    let raiz = std::env::temp_dir().join(format!("rizoma-clone-falha-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    let mut h = app();
    let ctx = h.ctx.clone();
    let origem = raiz.join("nao-existe.git").to_string_lossy().into_owned();
    h.state_mut().clonar_na_pasta(&ctx, raiz.clone(), origem, "projeto".into());
    h.run_steps(1);
    assert!(h.state().feedback == "Clonando projeto" || h.state().feedback.starts_with("Falha ao clonar"), "{}", h.state().feedback);
    // Outro aviso toma o lugar do progresso (como fechar o toast no T3): a falha ainda tem de aparecer.
    h.state_mut().feedback = "Outro aviso".into();
    espera(&mut h, "Falha ao clonar", |h| h.query_by_label_contains("Falha ao clonar projeto").is_some());
    assert!(h.state().failed, "o aviso sai como erro");
    assert!(!raiz.join("projeto").exists());
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn clone_que_da_certo_abre_a_conversa_na_pasta() {
    let raiz = std::env::temp_dir().join(format!("rizoma-clone-ok-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    git(&raiz, &["init", "--bare", "-q", "origem.git"]);
    let mut h = app();
    let ctx = h.ctx.clone();
    let origem = raiz.join("origem.git").to_string_lossy().into_owned();
    h.state_mut().clonar_na_pasta(&ctx, raiz.clone(), origem, "copia".into());
    espera(&mut h, "copia clonado", |h| h.query_by_label_contains("copia clonado").is_some());
    assert!(!h.state().failed);
    assert_eq!(h.state().cwd, raiz.join("copia").to_string_lossy());
    assert!(raiz.join("copia").join(".git").exists());
    drop(h);
    let _ = crate::gitops::remove_tree(&raiz, std::time::Duration::from_secs(30));
}
