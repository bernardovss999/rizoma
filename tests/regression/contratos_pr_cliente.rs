// PR no cliente: dobras do diff (testes em grupo próprio), filtro de projetos por repositório, revisores e âncora de rolagem.
// Porte de pullRequestDiffFold.test.ts, pullRequestReviewers.test.ts e work-log/scrollAnchor.test.ts.
use crate::contratos::pr_cliente::*;
use crate::contratos::registro_e_voz::*;
use std::collections::HashMap;

fn esc(v: &[(&str, bool)]) -> EscolhasDobra {
    v.iter().map(|(k, b)| (k.to_string(), *b)).collect()
}

#[test]
fn dobra_por_arquivo_e_visto() {
    let e = esc(&[("a.ts", false), ("b.ts", true)]);
    assert!(!is_file_diff_collapsed("a.ts", None, &e, true), "escolha do leitor vence o Visto");
    assert!(is_file_diff_collapsed("b.ts", None, &e, false));
    assert!(is_file_diff_collapsed("c.ts", None, &e, true), "visto dobra sem escolha");
    assert!(!is_file_diff_collapsed("d.ts", None, &e, false));
    assert!(!is_file_diff_collapsed("x.ts", Some(DobraGeral::Expanded), &e, true));
    assert!(is_file_diff_collapsed("x.ts", Some(DobraGeral::Folded), &e, false));
    assert!(!is_file_diff_collapsed("c.ts", Some(DobraGeral::Folded), &esc(&[("c.ts", false)]), true));
    let f = with_file_diff_fold(&HashMap::new(), "a.ts", Some(true));
    assert_eq!(f.get("a.ts"), Some(&true));
    assert_eq!(with_file_diff_fold(&f, "a.ts", Some(true)), f);
    assert!(!with_file_diff_fold(&f, "a.ts", None).contains_key("a.ts"));
}

#[test]
fn dobrar_tudo_com_testes_ocultos() {
    for oculto in [false, true] {
        for geral in [DobraGeral::Folded, DobraGeral::Expanded] {
            let dobra = geral == DobraGeral::Folded;
            let d = DobrasPr {
                fonte: GrupoDobra { geral: None, escolhas: esc(&[("source", !dobra)]) },
                teste: GrupoDobra { geral: None, escolhas: esc(&[("revealed-test", !dobra), ("hidden-test", !dobra)]) },
            };
            let n = fold_all_pull_request_diffs(&d, geral, if oculto { Some(&["revealed-test"]) } else { None });
            let dobrado = |g: &GrupoDobra, k: &str, visto: bool| is_file_diff_collapsed(k, g.geral, &g.escolhas, visto);
            assert_eq!(dobrado(&n.fonte, "source", false), dobra);
            assert_eq!(dobrado(&n.fonte, "later-source", !dobra), dobra);
            assert_eq!(dobrado(&n.teste, "revealed-test", false), dobra);
            assert_eq!(dobrado(&n.teste, "hidden-test", false), if oculto { !dobra } else { dobra });
            assert_eq!(dobrado(&n.teste, "later-test", !dobra), if oculto { !dobra } else { dobra });
        }
    }
    let d = with_pull_request_diff_fold(&DobrasPr::default(), true, |e| with_file_diff_fold(e, "t.rs", Some(true)));
    assert!(d.fonte.escolhas.is_empty() && d.teste.escolhas["t.rs"]);
}

fn proj(id: &str, amb: &str, repo: Option<&str>, titulo: &str, raiz: &str) -> ProjetoFiltro {
    ProjetoFiltro { id: id.into(), ambiente: amb.into(), repositorio: repo.map(Into::into), titulo: titulo.into(), raiz: raiz.into() }
}

#[test]
fn filtro_de_projetos_dos_prs() {
    let ps = [
        proj("1", "local", Some("github.com/a/app"), "app", "C:\\a"),
        proj("2", "local", Some("GITHUB.COM/A/APP"), "app-worktree", "C:\\b"),
        proj("3", "local", None, "zeta", "C:\\z"),
        proj("4", "local", None, "zeta", "D:\\z"),
        proj("5", "local", None, "Beta", "C:\\beta"),
    ];
    let r = pull_request_filter_projects(&ps, &HashMap::new(), Some(("2", "local")));
    let t: Vec<&str> = r.iter().map(|p| p.titulo.as_str()).collect();
    assert_eq!(t, ["app-worktree", "Beta", "zeta · local · C:\\z", "zeta · local · D:\\z"]);
}

fn rev(login: &str) -> CandidatoRevisor {
    CandidatoRevisor { tipo: "user".into(), id: login.into(), login: login.into(), nome: None }
}

#[test]
fn candidatos_a_revisor() {
    let mut grace = rev("grace");
    grace.nome = Some("Grace Hopper".into());
    let carregados = vec![rev("ada"), grace.clone()];
    assert_eq!(merge_reviewer_candidates(&carregados, &[], "HOP").iter().map(|c| c.login.as_str()).collect::<Vec<_>>(), ["grace"]);
    let buscados = vec![rev("ada"), rev("adam")];
    assert_eq!(merge_reviewer_candidates(&carregados, &buscados, "ada").iter().map(|c| c.login.as_str()).collect::<Vec<_>>(), ["ada", "adam"]);
    assert_eq!(merge_reviewer_candidates(&carregados, &[rev("ada")], "ada"), vec![rev("ada")]);
    let truncada = ListaRevisores { candidatos: carregados.clone(), truncada: true };
    let e = BuscaRevisor { carregados: Some(&truncada), pesquisavel: true, busca: "zed", busca_adiada: "zed" };
    assert_eq!(host_reviewer_query(&e).as_deref(), Some("zed"));
    let v = reviewer_candidate_view(&e, None, true, None);
    assert!(v.busca_pendente && v.candidatos.is_empty());
    let achados = ListaRevisores { candidatos: vec![rev("zed")], truncada: true };
    let v = reviewer_candidate_view(&e, Some(&achados), false, None);
    assert_eq!((v.candidatos.len(), v.corte), (1, Some(CorteRevisores::SearchTruncated)));
    assert_eq!(reviewer_candidate_view(&e, None, false, Some("caiu")).corte, Some(CorteRevisores::SearchFailed));
    let vazio = BuscaRevisor { busca: "", busca_adiada: "", ..e };
    assert_eq!(reviewer_candidate_view(&vazio, None, false, None).corte, Some(CorteRevisores::Searchable));
    let sem_busca = BuscaRevisor { pesquisavel: false, ..vazio };
    assert_eq!(reviewer_candidate_view(&sem_busca, None, false, None).corte, Some(CorteRevisores::Unsearchable));
    let completa = ListaRevisores { candidatos: carregados, truncada: false };
    assert_eq!(host_reviewer_query(&BuscaRevisor { carregados: Some(&completa), pesquisavel: true, busca: "x", busca_adiada: "x" }), None);
}

#[test]
fn ancora_da_rolagem() {
    let ids = ["a", "b", "c"];
    let topos = [0.0, 100.0, 250.0];
    let a = resolve_work_group_scroll_anchor(&ids, 130.0, |i| topos.get(i).copied()).unwrap();
    assert_eq!((a.linha.as_str(), a.deslocamento_na_linha, a.rolagem), ("b", 30.0, 130.0));
    assert_eq!(resolve_work_group_scroll_anchor(&ids, -5.0, |i| topos.get(i).copied()).unwrap().linha, "a");
    assert_eq!(resolve_work_group_scroll_anchor(&ids, 900.0, |i| topos.get(i).copied()).unwrap().linha, "c");
    assert!(resolve_work_group_scroll_anchor(&[], 1.0, |_| Some(0.0)).is_none());
    assert!(resolve_work_group_scroll_anchor(&ids, f64::NAN, |_| Some(0.0)).is_none());
    assert!(resolve_work_group_scroll_anchor(&ids, 10.0, |i| (i == 0).then_some(0.0)).is_none());
    assert_eq!(throw_if_voice_transcription_aborted(true).unwrap_err().codigo.codigo(), "cancelled");
    assert!(throw_if_voice_transcription_aborted(false).is_ok());
    assert_eq!(CodigoErroTranscricao::parse("unsupported-locale"), Some(CodigoErroTranscricao::UnsupportedLocale));
}
