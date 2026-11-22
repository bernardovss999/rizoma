//! Regressão v0.1.5: o título da página (17 px), os títulos de seção (17 px) e os títulos de cartão (16–17 px) saíam do
//! mesmo tamanho, e nada marcava a hierarquia das páginas (Uso, Memória, Bots e automações, Configurações).

use super::*;

fn tamanho(texto: RichText) -> f32 {
    let mut job = egui::text::LayoutJob::default();
    texto.append_to(&mut job, &egui::Style::default(), egui::FontSelection::Default, Align::Center);
    job.sections.first().map(|s| s.format.font_id.size).unwrap_or(0.0)
}

#[test]
fn regressao_v015_titulos_de_pagina_secao_e_cartao_tem_tamanhos_distintos() {
    // O cabeçalho da página pede `bold(…, tipo::TITULO_PAGINA)`; as seções pedem `display(…, 18–30)`; os cartões
    // pediam `bold(…, 15–18)`.
    let pagina = tamanho(bold("Uso", tipo::TITULO_PAGINA, c_ink()));
    assert_eq!(pagina, tipo::TITULO_PAGINA);
    for pedido_de_secao in [18.0, 22.0, 25.0, 30.0, tipo::TITULO_SECAO] {
        let secao = tamanho(display("Histórico de uso", pedido_de_secao, c_ink()));
        assert!(pagina - secao >= 4.0, "a página ({pagina}) se destaca da seção ({secao}, pedida com {pedido_de_secao})");
        for pedido_de_cartao in [14.0, 15.0, 15.5, 16.0, 17.0, 18.0] {
            let cartao = tamanho(bold("Contas do Claude", pedido_de_cartao, c_ink()));
            assert!(secao > cartao, "a seção ({secao}) é maior que o título de cartão ({cartao}, pedido com {pedido_de_cartao})");
        }
    }
}
