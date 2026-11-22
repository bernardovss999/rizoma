//! Soltar de novo na mesma conversa somava por cima do primeiro arquivo, e o Ctrl+Enter numa conversa nova não seguia adiante.
use crate::anexos::FilaSoltura;
use crate::t3::composer::tirar_mencao;
use crate::t3::editor_rico::{self, IntencaoEnvio};

#[test]
fn soltura_na_barra_acumula_e_mencao_sai_do_texto() {
    let mut fila = FilaSoltura::default();
    fila.enfileirar("t1", vec!["a.png".into()]);
    fila.enfileirar("t1", vec!["b.png".into()]);
    assert_eq!(fila.consumir("t1"), Some(vec!["a.png".into(), "b.png".into()]));
    assert_eq!(fila.consumir("t1"), None);
    fila.enfileirar("t1", vec!["c.png".into()]);
    fila.limpar_thread("t1");
    assert_eq!(fila.consumir("t1"), None);
    assert_eq!(tirar_mencao("leia @src/a.rs agora", "src/a.rs"), "leia agora");
    assert_eq!(editor_rico::intencao_de_envio(true, false, true, false, false, true), Some(IntencaoEnvio::Fundo));
    assert_eq!(editor_rico::intencao_de_envio(true, false, false, true, false, false), None);
    assert_eq!(crate::anexos::contagem_de_miniaturas(5), (3, 2));
    assert_eq!(
        crate::t3::composer::conversas_para_mencao(Some("aberta"), [("aberta", "Esta", false), ("outra", "Revisão do contrato", false), ("velha", "Revisão antiga", true)], "revis"),
        vec!["outra"]
    );
}
