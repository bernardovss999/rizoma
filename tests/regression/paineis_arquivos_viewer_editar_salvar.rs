// Aba Arquivos pela entrada real: abrir pasta (lembrada em disco), abrir arquivo, migalhas, editar e salvar no arquivo real.
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::{NodeT, Queryable}};

fn app_com_pasta(dir: &std::path::Path) -> Harness<'static, Desktop> {
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-v", "title": "Arquivos", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-v");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h
}

#[test]
fn abrir_pasta_ver_migalhas_editar_e_salvar() {
    let dir = std::env::temp_dir().join(format!("rz-arq-viewer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/a.txt"), "linha um\nlinha dois\n").unwrap();
    let mut h = app_com_pasta(&dir);
    h.get_by_label("sub").click();
    h.run_steps(3);
    // v0.2.0: o estado do painel mora na pasta de dados do app (gravado em segundo plano), nunca em `<projeto>/.rizoma/`.
    let guardado = crate::desktop::estado_da_interface::pasta_do_projeto(&dir).join("arquivos-abertas.json");
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !guardado.exists() && std::time::Instant::now() < fim {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let lembradas = std::fs::read_to_string(&guardado).unwrap();
    assert!(lembradas.contains("sub"), "a pasta aberta foi lembrada: {lembradas}");
    assert!(!dir.join(".rizoma").exists(), "nada de `.rizoma` dentro do projeto do usuário");
    h.get_by_label("a.txt").click();
    h.run_steps(3);
    h.get_by_label_contains("linha um");
    h.get_by_label("a.txt"); // migalha do arquivo
    h.get_by_label("Editar").click();
    h.run_steps(3);
    h.get_by_label("Salvar");
    h.get_by_label("Descartar").click();
    h.run_steps(3);
    h.get_by_label("Editar").click();
    h.run_steps(3);
    // O texto do editor muda pela entrada real: clica no campo e digita.
    h.get_all_by_role(egui::accesskit::Role::MultilineTextInput).find(|n| n.accesskit_node().value().is_some_and(|v| v.contains("linha um"))).expect("campo do editor").click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("NOVO ".into()));
    h.run_steps(3);
    h.get_by_label("Salvar").click();
    h.run_steps(3);
    let salvo = std::fs::read_to_string(dir.join("sub/a.txt")).unwrap();
    assert!(salvo.contains("NOVO "), "arquivo salvo no disco: {salvo:?}");
    assert!(salvo.contains("linha dois"));
    let _ = std::fs::remove_dir_all(&dir);
}

// Abrir na linha (`fileLineReveal`): o pedido `b.txt:2` abre o arquivo e as linhas aparecem numeradas.
#[test]
fn abrir_na_linha_mostra_o_arquivo_numerado() {
    let dir = std::env::temp_dir().join(format!("rz-arq-linha-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("b.txt"), "um\ndois\ntres\n").unwrap();
    let mut h = app_com_pasta(&dir);
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-arquivos-abrir"), "b.txt:2".to_owned()));
    h.run_steps(4);
    h.get_by_label_contains("   2  dois");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn texto_grande_corta_e_carregar_mais_le_o_resto() {
    let dir = std::env::temp_dir().join(format!("rz-arq-grande-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // ~400 KiB: passa do corte de 256 KiB e cabe em 1 MiB (o primeiro "Carregar mais").
    let linhas: String = (0..40000).map(|i| format!("linha-{i:06}\n")).collect();
    std::fs::write(dir.join("grande.txt"), &linhas).unwrap();
    let mut h = app_com_pasta(&dir);
    h.get_by_label("grande.txt").click();
    h.run_steps(3);
    h.get_by_label("Carregar mais").click();
    h.run_steps(4);
    assert!(h.query_by_label("Carregar mais").is_none(), "o arquivo inteiro cabe: o botão some");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn comentario_em_arquivo_digitado_vai_para_o_compositor() {
    let dir = std::env::temp_dir().join(format!("rz-arq-coment-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("c.txt"), "um\ndois\ntres\n").unwrap();
    let mut h = app_com_pasta(&dir);
    h.get_by_label("c.txt").click();
    h.run_steps(3);
    let campo = h.get_all_by_role(egui::accesskit::Role::TextInput).max_by(|a, b| a.rect().min.x.partial_cmp(&b.rect().min.x).unwrap()).expect("campo do comentário");
    campo.click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("troque o dois".into()));
    h.run_steps(3);
    h.get_all_by_label("Enviar").max_by(|a, b| a.rect().min.x.partial_cmp(&b.rect().min.x).unwrap()).unwrap().click();
    h.run_steps(3);
    assert!(h.state().composer.contains("troque o dois"), "o comentário foi para o compositor: {:?}", h.state().composer);
    let _ = std::fs::remove_dir_all(&dir);
}
