// Fechar o último PR aberto tira ele da lista de abertos, que responde vazia (T3 #29438).
use crate::t3::paineis::pr_lista::{grupos, Checagens, Entrada, EstadoLista, Preferencias, Revisao};
use crate::t3::paineis::pr_lista_apos_acao::{aplicar_acao, estado_apos, respondeu_vazia};

fn pr(n: u64, estado: EstadoLista) -> Entrada {
    Entrada { numero: n, titulo: format!("PR {n}"), estado, rascunho: false, autor: "ana".into(), rotulos: vec![], revisao: Revisao::None, checagens: Checagens::None, atualizado: String::new(), criado: String::new(), adicoes: 1, remocoes: 0, revisores: vec![], ramo: "b".into(), base: "main".into(), url: String::new() }
}

fn a(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn fechar_o_ultimo_aberto_esvazia_a_lista_de_abertos() {
    let mut lista = vec![pr(7, EstadoLista::Open), pr(8, EstadoLista::Merged)];
    let abertos = Preferencias::default();
    assert_eq!(grupos(&lista, &abertos, "ana").iter().map(|g| g.itens.len()).sum::<usize>(), 1);
    assert!(aplicar_acao(&mut lista, &a(&["pr", "close", "7"])));
    let visiveis: usize = grupos(&lista, &abertos, "ana").iter().map(|g| g.itens.len()).sum();
    assert_eq!(visiveis, 0, "o PR fechado não pode ficar na lista de abertos");
    assert!(respondeu_vazia(visiveis, false, false));
}

#[test]
fn reabrir_e_mesclar_tambem_mudam_o_estado() {
    assert_eq!(estado_apos(&a(&["pr", "reopen", "3"])), Some((3, EstadoLista::Open)));
    assert_eq!(estado_apos(&a(&["pr", "merge", "3", "--squash"])), Some((3, EstadoLista::Merged)));
    assert_eq!(estado_apos(&a(&["pr", "edit", "3", "--title", "x"])), None);
}

#[test]
fn erro_de_um_projeto_nao_impede_a_lista_vazia() {
    // Igual ao T3: só carregando ou erro geral impedem a resposta "vazia".
    assert!(respondeu_vazia(0, false, false));
    assert!(!respondeu_vazia(0, true, false));
    assert!(!respondeu_vazia(0, false, true));
    assert!(!respondeu_vazia(1, false, false));
}
