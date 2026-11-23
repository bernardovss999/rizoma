// Seletor de arquivos destaca as letras digitadas, certo também depois de İ (ProjectFilePicker.logic.test.ts, T3 #41216).
use crate::t3::seletor_arquivos::{LIMITE_RESULTADOS, casamentos};

#[test]
fn letras_em_ordem_com_saltos() {
    let caminhos = ["src/TestFlags.tsx", "src/SubtestFlow.tsx", "src/useSubtestFlags.ts", "src/useSubtestFlags/useTabActivity.ts"];
    let nomes: Vec<String> = casamentos(&caminhos, "testf", LIMITE_RESULTADOS).into_iter().map(|c| c.nome).collect();
    assert_eq!(nomes, ["TestFlags.tsx", "SubtestFlow.tsx", "useSubtestFlags.ts", "useTabActivity.ts"]);
    let primeiro = &casamentos(&caminhos, "tsfl", LIMITE_RESULTADOS)[0];
    assert_eq!(primeiro.indices_nome, [0, 2, 4, 5]);
    assert_eq!(primeiro.indices_caminho, [4, 6, 8, 9]);
}

#[test]
fn prefixo_de_caminho_normalizado() {
    assert_eq!(casamentos(&["src/index.ts"], "@/src", LIMITE_RESULTADOS)[0].indices_caminho, [0, 1, 2]);
}

#[test]
fn destaque_volta_ao_caractere_original_quando_a_minuscula_cresce() {
    let c = |q: &str| {
        let m = casamentos(&["icons/İ-logo.svg"], q, LIMITE_RESULTADOS).remove(0);
        (m.indices_nome, m.indices_caminho)
    };
    assert_eq!(c("logo"), (vec![2, 3, 4, 5], vec![8, 9, 10, 11]));
    assert_eq!(c("İ"), (vec![0], vec![0, 6]));
}
