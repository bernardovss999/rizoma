// Porte de useHandleNewThread.test.ts do T3: o projeto padrão é o último usado (senão o primeiro vivo), e abrir o rascunho depois da espera desiste, reaproveita ou cria sem pisar no texto digitado.
use crate::contratos::nova_conversa::*;

fn p(amb: &str, arquivado: bool) -> ProjetoDoAmbiente {
    ProjetoDoAmbiente { id: "project".into(), ambiente: amb.into(), pasta: format!("/{amb}"), arquivado }
}

#[test]
fn ultimo_usado_no_seu_ambiente_e_queda_quando_some() {
    let projetos = [p("first", false), p("last-used", false)];
    assert_eq!(projeto_padrao(&projetos, &[], Some("last-used:project"), true), Some(("last-used".into(), "project".into())));
    assert_eq!(projeto_padrao(&projetos[..1], &[], Some("last-used:project"), false), None);
    assert_eq!(projeto_padrao(&projetos[..1], &[], Some("last-used:project"), true), Some(("first".into(), "project".into())));
    assert_eq!(projeto_padrao(&[p("first", false), p("last-used", true)], &[], Some("last-used:project"), true), Some(("first".into(), "project".into())));
}

#[test]
fn ordem_preferida_vale_pela_chave_ou_pela_pasta_antiga() {
    let projetos = [p("a", false), p("b", false), p("c", false)];
    assert_eq!(projeto_padrao(&projetos, &["cwd:/c".into(), "b:project".into()], None, true), Some(("c".into(), "project".into())));
    let ordem = ordenar_por_preferencia(&[1, 2, 3], &["3".into(), "x".into(), "1".into()], |n| vec![n.to_string()]);
    assert_eq!(ordem, [3, 1, 2]);
}

#[test]
fn abrir_depois_da_espera() {
    let base = DepoisDaEspera { projeto_existe: true, ..Default::default() };
    assert_eq!(decidir(&DepoisDaEspera { saiu_da_tela: true, ..base.clone() }, false), Abertura::Desistir);
    assert_eq!(decidir(&DepoisDaEspera { projeto_existe: false, ..base.clone() }, false), Abertura::Desistir);
    assert_eq!(decidir(&DepoisDaEspera { saiu_da_tela: true, rascunho_na_tela: Some("draft-home".into()), ..base.clone() }, false), Abertura::JaAberto("draft-home".into()));
    assert_eq!(decidir(&base, true), Abertura::Criar { semear: true });
    // Rascunho que ganhou texto enquanto esperava: mantém o texto.
    assert_eq!(decidir(&DepoisDaEspera { rascunho_do_projeto: Some(("draft-raced".into(), true)), ..base.clone() }, true), Abertura::Reaproveitar { rascunho: "draft-raced".into(), semear: false });
    // Rascunho vazio já aberto: recebe o pedido.
    assert_eq!(decidir(&DepoisDaEspera { rascunho_do_projeto: Some(("draft-open".into(), false)), ..base }, true), Abertura::Reaproveitar { rascunho: "draft-open".into(), semear: true });
}
