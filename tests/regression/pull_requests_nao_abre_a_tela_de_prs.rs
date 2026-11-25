// Bug (v0.2.0): "Pull requests" na barra lateral não fazia nada sem uma conversa aberta (só ligava o painel direito).
use super::clicar_em_issues_abre_automacoes::app_no_inicio;
use egui_kittest::kittest::Queryable;

#[test]
fn pull_requests_nao_abre_a_tela_de_prs() {
    let mut h = app_no_inicio();
    assert!(h.state().current.is_none(), "sem conversa aberta");
    assert_eq!(h.query_all_by_label("Pull requests").count(), 1, "só o item da barra lateral");
    h.get_by_label("Pull requests").click();
    h.run_steps(6);
    assert_eq!(h.query_all_by_label("Pull requests").count(), 2, "o item da barra e o título da tela de PRs");
    assert!(h.query_by_label("Adicionar pasta").is_some(), "sem repositório conhecido, a tela oferece escolher a pasta");
    // Abrir uma conversa nova sai da tela.
    h.get_by_label("Nova thread").click();
    h.run_steps(6);
    assert_eq!(h.query_all_by_label("Pull requests").count(), 1);
}
