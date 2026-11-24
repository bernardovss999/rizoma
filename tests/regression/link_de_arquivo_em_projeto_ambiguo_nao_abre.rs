// Link da conversa para um nome que um projeto deixa ambíguo (só pela caixa) não abre o arquivo de outro projeto (T3 #40986).
use crate::contratos::link_arquivo_workspace::{EntradaWorkspace, pick_project_link_match};

fn e(path: &str) -> EntradaWorkspace {
    EntradaWorkspace { path: path.into(), arquivo: true }
}

#[test]
fn projeto_ambiguo_pela_caixa_tambem_conta() {
    let buscas = vec![
        ("/reports".to_string(), vec![e("notes/HANDOFF.txt")]),
        ("/support".to_string(), vec![e("current/Handoff.txt"), e("archive/HANDOFF.txt")]),
    ];
    assert_eq!(pick_project_link_match("handoff.txt", &buscas), None, "três candidatos em dois projetos: não abre nenhum");
}

#[test]
fn um_unico_projeto_com_o_nome_abre() {
    let buscas = vec![("/reports".to_string(), vec![e("notes/HANDOFF.txt")]), ("/support".to_string(), vec![e("outro.txt")])];
    assert_eq!(pick_project_link_match("HANDOFF.txt", &buscas).as_deref(), Some("/reports/notes/HANDOFF.txt"));
}
