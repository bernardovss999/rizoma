//! Linha de uso do turno: o número fica na meta e o detalhe (cache, raciocínio) no hover.

use super::*;

pub(in crate::desktop) fn mostrar(ui: &mut Ui, uso: &str, detalhes: Option<&crate::sessions::TokenDetails>) {
    if uso.is_empty() {
        return;
    }
    ui.add_space(espaco::S);
    let rotulo = ui.label(RichText::new(uso).size(tipo::META).color(c_muted()));
    if let Some(d) = detalhes {
        let texto = crate::t3::polimento::meta::detalhe(d);
        if !texto.is_empty() {
            rotulo.on_hover_text(texto);
        }
    }
}
