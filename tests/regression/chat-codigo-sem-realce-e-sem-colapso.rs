// Bug: o código dos blocos saía sem realce e um bloco de 500 linhas ocupava a coluna inteira (T3: realce + colapso).
use crate::t3::{markdown_blocos, realce};

#[test]
fn rust_tem_palavra_texto_e_comentario_distintos() {
    let linha = realce::linhas("rust", "let a = \"x\"; // fim").remove(0);
    let tons: Vec<realce::Tom> = linha.iter().map(|(t, _)| *t).collect();
    for esperado in [realce::Tom::Palavra, realce::Tom::Texto, realce::Tom::Comentario] {
        assert!(tons.contains(&esperado), "{esperado:?} em {linha:?}");
    }
}

#[test]
fn bloco_longo_abre_recolhido() {
    assert!(markdown_blocos::linhas_visiveis(500, false) < 500);
    assert_eq!(markdown_blocos::linhas_visiveis(500, true), 500);
}
