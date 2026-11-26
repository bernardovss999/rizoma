// Bug: o campo "Grafias erradas" do dicionário do ditado apagava o espaço e a vírgula assim que eram digitados.
use super::*;
use egui_kittest::{Harness, kittest::Queryable};

/// O estado é a lista do dicionário; o primeiro quadro só instala as fontes do app.
fn dicionario() -> Harness<'static, Vec<limpeza::Termo>> {
    let mut com_fontes = false;
    let mut h = Harness::builder().with_size(vec2(600.0, 300.0)).build_ui_state(
        move |ui, lista: &mut Vec<limpeza::Termo>| {
            if !com_fontes {
                crate::desktop::install_fonts(ui.ctx());
                com_fontes = true;
                return;
            }
            dicionario_ui(ui, "pessoal", lista);
        },
        vec![limpeza::Termo { termo: "colega".into(), apelidos: Vec::new() }],
    );
    h.run_steps(3);
    // O primeiro campo é o de termos novos; o segundo, o das grafias do termo.
    h.get_all_by_role(egui::accesskit::Role::TextInput).nth(1).expect("campo das grafias").focus();
    h.run_steps(2);
    h
}

/// Uma tecla por quadro, como quem digita.
fn digitar(h: &mut Harness<'static, Vec<limpeza::Termo>>, texto: &str) {
    for c in texto.chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
        h.run_steps(1);
    }
    h.run_steps(1);
}

fn campo(h: &Harness<'static, Vec<limpeza::Termo>>) -> String {
    h.get_all_by_role(egui::accesskit::Role::TextInput).nth(1).unwrap().value().unwrap_or_default()
}

#[test]
fn grafia_com_espaco_fica_como_foi_digitada() {
    let mut h = dicionario();
    digitar(&mut h, "bom dia");
    assert_eq!(campo(&h), "bom dia");
    assert_eq!(h.state()[0].apelidos, ["bom dia"]);
}

#[test]
fn virgula_separa_as_grafias_e_o_campo_se_arruma_ao_sair() {
    let mut h = dicionario();
    digitar(&mut h, "colega,outra , ");
    assert_eq!(campo(&h), "colega,outra , ", "enquanto se digita o texto não é reescrito");
    assert_eq!(h.state()[0].apelidos, ["colega", "outra"]);
    h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().focus();
    h.run_steps(3);
    assert_eq!(campo(&h), "colega, outra");
}

#[test]
fn mudanca_vinda_de_fora_aparece_no_campo() {
    let mut h = dicionario();
    digitar(&mut h, "colega ");
    h.state_mut()[0].apelidos = vec!["parceiro".into()];
    h.run_steps(2);
    assert_eq!(campo(&h), "parceiro");
}
