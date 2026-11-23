// A prévia de RTF mostra o texto do documento, inclusive em Mac Roman, e não deixa editar o código (T3 #39846).
use crate::contratos::rtf_texto::rtf_para_texto;
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn mac_roman_e_windows_1252() {
    for cabecalho in [r"\mac", r"\mac\ansicpg10000"] {
        let rtf = format!(r"{{\rtf1{cabecalho} Caf\'8e Cr\'8fme}}");
        assert_eq!(rtf_para_texto(rtf.as_bytes()).unwrap(), "Café Crème");
    }
    assert_eq!(rtf_para_texto(br"{\rtf1\ansi\ansicpg1252 Caf\'e9\par Linha 2}").unwrap(), "Café\nLinha 2");
}

#[test]
fn destinos_somem_e_unicode_aparece() {
    let rtf = br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\colortbl;\red0\green0\blue0;}{\*\generator Word;}\f0 Ol\u225?! \{chave\}\tab fim}";
    assert_eq!(rtf_para_texto(rtf).unwrap(), "Olá! {chave}\tfim");
    assert!(rtf_para_texto(b"texto comum").is_err());
}

#[test]
fn visualizador_mostra_o_texto_sem_editar() {
    let dir = std::env::temp_dir().join(format!("rz-rtf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("carta.rtf"), br"{\rtf1\mac Caf\'8e Cr\'8fme}").unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-rtf", "title": "RTF", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-rtf");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("carta.rtf").click();
    h.run_steps(3);
    h.get_by_label_contains("Café Crème");
    assert!(h.query_by_label("Editar").is_none(), "RTF convertido não abre no editor");
    let _ = std::fs::remove_dir_all(&dir);
}
