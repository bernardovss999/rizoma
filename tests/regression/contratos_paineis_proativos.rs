// Painel direito proativo: abre o PR ligado ou o diff do turno concluído, segue o PR trocado e respeita a escolha posterior do usuário (lógica de useProactivePanels do T3).
use crate::contratos::paineis_proativos::*;
use crate::contratos::pedidos_conversa::PedidoLigadoLegado;

#[derive(Default)]
struct Painel {
    revisao: u64,
    aberta: Option<SuperficieAberta>,
    aberturas: Vec<(SuperficieProativa, u64, bool)>,
    escopo_ramo: u32,
}

impl PainelDireitoProativo for Painel {
    fn user_action_revision(&self) -> u64 {
        self.revisao
    }
    fn superficie_ativa(&self) -> Option<SuperficieAberta> {
        self.aberta.clone()
    }
    fn open_proactive(&mut self, s: SuperficieProativa, revisao: u64, seguir: bool) -> bool {
        // Como o rightPanelStore: uma ação do usuário depois da revisão vence.
        if revisao < self.revisao {
            return false;
        }
        if let SuperficieProativa::PullRequest(l) = &s {
            self.aberta = Some(SuperficieAberta { kind: "pull-request".into(), project_id: l.project_id.clone(), repository: l.repository.clone(), number: l.number });
        }
        self.aberturas.push((s, revisao, seguir));
        true
    }
    fn select_git_scope_branch(&mut self) {
        self.escopo_ramo += 1;
    }
}

fn pr(n: u64) -> PedidoLigadoLegado {
    PedidoLigadoLegado { project_id: "p".into(), repository: "Org/Repo".into(), number: n, url: format!("https://github.com/org/repo/pull/{n}") }
}

fn arquivos(n: usize, linhas: u64) -> Vec<ArquivoCheckpoint> {
    (0..n).map(|i| ArquivoCheckpoint { path: format!("f{i}"), kind: "modified".into(), additions: linhas, deletions: 0 }).collect()
}

fn diff(run: &str, n: usize, linhas: u64) -> ResumoDiffTurno {
    ResumoDiffTurno { run_id: run.into(), status: "ready".into(), files: arquivos(n, linhas), files_total: None }
}

fn base() -> EntradaProativa {
    EntradaProativa {
        thread_key: Some("env:t1".into()),
        enabled: true,
        settings_hydrated: true,
        is_git_repo: Some(true),
        pull_requests_capability_known: true,
        ..Default::default()
    }
}

#[test]
fn totais_do_checkpoint_usam_o_total_guardado_ou_somam() {
    let a = arquivos(2, 7);
    assert_eq!(checkpoint_file_totals(&a, None), TotaisCheckpoint { count: 2, additions: 14, deletions: 0 });
    let t = TotaisCheckpoint { count: 40, additions: 1, deletions: 2 };
    assert_eq!(checkpoint_file_totals(&a, Some(t)), t);
}

#[test]
fn acao_do_diff_adia_ignora_ou_abre_pelos_limiares() {
    assert_eq!(resolve_proactive_turn_diff_action(None, Some(true)), "defer");
    let mut faltando = diff("r", 3, 1);
    faltando.status = "missing".into();
    assert_eq!(resolve_proactive_turn_diff_action(Some(&faltando), Some(true)), "defer");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 3, 1)), None), "defer");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 3, 1)), Some(false)), "ignore");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 0, 1)), Some(true)), "ignore");
    let mut erro = diff("r", 3, 1);
    erro.status = "error".into();
    assert_eq!(resolve_proactive_turn_diff_action(Some(&erro), Some(true)), "ignore");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 3, 1)), Some(true)), "open");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 2, 24)), Some(true)), "ignore");
    assert_eq!(resolve_proactive_turn_diff_action(Some(&diff("r", 2, 25)), Some(true)), "open");
    let mut prefixo = diff("r", 1, 1);
    prefixo.files_total = Some(TotaisCheckpoint { count: 9, additions: 0, deletions: 0 });
    assert_eq!(resolve_proactive_turn_diff_action(Some(&prefixo), Some(true)), "open");
}

#[test]
fn observacao_renova_a_revisao_so_em_turno_novo_ou_outra_conversa() {
    let o = observe_proactive_panel_user_choice(None, "a", None, 1);
    assert_eq!((o.running_turn_id.clone(), o.target_key.clone(), o.user_action_revision), (None, None, 1));
    let o2 = observe_proactive_panel_user_choice(Some(&o), "a", None, 5);
    assert_eq!(o2.user_action_revision, 1);
    let o3 = observe_proactive_panel_user_choice(Some(&o2), "a", Some("r1"), 6);
    assert_eq!((o3.user_action_revision, o3.user_action_turn_id.as_deref()), (6, Some("r1")));
    let o4 = observe_proactive_panel_user_choice(Some(&o3), "a", Some("r1"), 9);
    assert_eq!(o4.user_action_revision, 6);
    let o5 = observe_proactive_panel_user_choice(Some(&o4), "b", None, 9);
    assert_eq!((o5.user_action_revision, o5.user_action_turn_id.clone()), (9, None));
}

#[test]
fn regras_puras_de_pedido_e_turno() {
    assert!(should_open_proactive_pull_request(None, Some("k")));
    assert!(should_open_proactive_pull_request(Some(None), Some("k")));
    assert!(!should_open_proactive_pull_request(Some(Some("k")), Some("k")));
    assert!(!should_open_proactive_pull_request(None, None));
    assert!(should_open_proactive_turn_diff(None, None, Some("r"), true));
    assert!(should_open_proactive_turn_diff(Some(Some("r")), None, Some("r"), true));
    assert!(!should_open_proactive_turn_diff(Some(Some("x")), None, Some("r"), true));
    assert!(!should_open_proactive_turn_diff(Some(None), None, Some("r"), true));
    assert!(!should_open_proactive_turn_diff(None, Some("r2"), Some("r"), true));
    assert!(!should_open_proactive_turn_diff(None, None, Some("r"), false));
    let s = SuperficieAberta { kind: "pull-request".into(), project_id: "p".into(), repository: "org/repo".into(), number: 1 };
    assert!(should_retarget_thread_pull_request_panel(Some(&pr(1)), Some(&pr(2)), Some(&s)));
    assert!(!should_retarget_thread_pull_request_panel(Some(&pr(1)), Some(&pr(1)), Some(&s)));
    assert!(!should_retarget_thread_pull_request_panel(Some(&pr(3)), Some(&pr(2)), Some(&s)));
    assert!(!should_retarget_thread_pull_request_panel(None, Some(&pr(2)), Some(&s)));
    let diff_aberto = SuperficieAberta { kind: "diff".into(), ..s };
    assert!(!should_retarget_thread_pull_request_panel(Some(&pr(1)), Some(&pr(2)), Some(&diff_aberto)));
}

#[test]
fn abre_o_pr_ligado_uma_vez_e_a_lista_quando_ha_varios() {
    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e = base();
    e.linked_pull_request = Some(pr(1));
    e.has_linked_pull_request_detail = true;
    e.supports_pull_requests = true;
    e.pull_requests_surface_available = true;
    e.visible_pull_request_count = 1;
    e.pull_requests_key = Some("k1".into());
    g.passo(&e, &mut p);
    assert_eq!(p.aberturas, vec![(SuperficieProativa::PullRequest(pr(1)), 0, false)]);
    g.passo(&e, &mut p);
    assert_eq!(p.aberturas.len(), 1, "a mesma chave não reabre");
    e.visible_pull_request_count = 2;
    e.pull_requests_key = Some("k2".into());
    g.passo(&e, &mut p);
    assert_eq!(p.aberturas[1].0, SuperficieProativa::PullRequests);
}

#[test]
fn adia_o_link_ate_saber_a_capacidade_e_respeita_o_desligado() {
    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e = base();
    e.linked_pull_request = Some(pr(1));
    e.has_linked_pull_request_detail = true;
    e.supports_pull_requests = true;
    e.pull_requests_key = Some("k".into());
    e.pull_requests_capability_known = false;
    g.passo(&e, &mut p);
    assert!(p.aberturas.is_empty());
    e.pull_requests_capability_known = true;
    g.passo(&e, &mut p);
    assert_eq!(p.aberturas.len(), 1, "abre quando a capacidade chega");

    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    e.enabled = false;
    g.passo(&e, &mut p);
    assert!(p.aberturas.is_empty());
    e.enabled = true;
    e.settings_hydrated = false;
    g.passo(&e, &mut p);
    assert!(p.aberturas.is_empty());
}

#[test]
fn segue_o_pr_trocado_mesmo_com_proativos_desligados() {
    let mut g = PaineisProativos::default();
    let mut p = Painel { aberta: Some(SuperficieAberta { kind: "pull-request".into(), project_id: "p".into(), repository: "org/repo".into(), number: 1 }), ..Default::default() };
    let mut e = base();
    e.enabled = false;
    e.linked_pull_request = Some(pr(1));
    g.passo(&e, &mut p);
    assert!(p.aberturas.is_empty());
    e.linked_pull_request = Some(pr(2));
    g.passo(&e, &mut p);
    assert_eq!(p.aberturas, vec![(SuperficieProativa::PullRequest(pr(2)), 0, true)]);
}

#[test]
fn link_ausente_durante_o_carregamento_nao_apaga_o_ultimo_visto() {
    let mut g = PaineisProativos::default();
    let mut p = Painel { aberta: Some(SuperficieAberta { kind: "pull-request".into(), project_id: "p".into(), repository: "org/repo".into(), number: 1 }), ..Default::default() };
    let mut e = base();
    e.enabled = false;
    e.linked_pull_request = Some(pr(1));
    g.passo(&e, &mut p);
    e.linked_pull_request = None;
    e.thread_detail_loading = true;
    g.passo(&e, &mut p);
    assert_eq!(g.pedidos_vistos.get("env:t1"), Some(&Some(pr(1))));
    e.thread_detail_loading = false;
    e.linked_pull_request = Some(pr(2));
    g.passo(&e, &mut p);
    assert_eq!(p.aberturas.len(), 1, "seguiu do 1 para o 2");
}

#[test]
fn abre_o_diff_do_turno_concluido_e_seleciona_o_escopo_do_ramo() {
    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e = base();
    e.running_turn_id = Some("r1".into());
    g.passo(&e, &mut p);
    e.running_turn_id = None;
    e.latest_run = Some(("r1".into(), "completed".into()));
    e.latest_run_settled = true;
    e.turn_diff_summaries = vec![diff("r1", 3, 1)];
    assert!(g.passo(&e, &mut p));
    assert_eq!(p.aberturas, vec![(SuperficieProativa::Diff { turn_id: "r1".into() }, 0, false)]);
    assert_eq!(p.escopo_ramo, 1);
    assert!(!g.passo(&e, &mut p), "o mesmo turno não reabre");
}

#[test]
fn diff_espera_o_checkpoint_e_nao_abre_turno_pequeno_ou_com_pr() {
    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e = base();
    e.running_turn_id = Some("r1".into());
    g.passo(&e, &mut p);
    e.running_turn_id = None;
    e.latest_run = Some(("r1".into(), "completed".into()));
    e.latest_run_settled = true;
    assert!(!g.passo(&e, &mut p), "sem checkpoint: adia");
    e.turn_diff_summaries = vec![diff("r1", 3, 1)];
    assert!(g.passo(&e, &mut p), "o checkpoint chegou: abre");

    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e2 = base();
    e2.running_turn_id = Some("r1".into());
    g.passo(&e2, &mut p);
    e2.running_turn_id = None;
    e2.latest_run = Some(("r1".into(), "completed".into()));
    e2.latest_run_settled = true;
    e2.turn_diff_summaries = vec![diff("r1", 1, 1)];
    assert!(!g.passo(&e2, &mut p), "turno pequeno");

    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e3 = e.clone();
    e3.running_turn_id = Some("r1".into());
    g.passo(&e3, &mut p);
    e3.running_turn_id = None;
    e3.pull_requests_key = Some("k".into());
    e3.supports_pull_requests = true;
    assert!(!g.passo(&e3, &mut p), "com PR ligado o painel fica com o PR");
}

#[test]
fn escolha_do_usuario_depois_vence() {
    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    let mut e = base();
    e.running_turn_id = Some("r1".into());
    g.passo(&e, &mut p);
    p.revisao = 3; // o usuário fechou o painel durante o turno
    e.running_turn_id = None;
    e.latest_run = Some(("r1".into(), "completed".into()));
    e.latest_run_settled = true;
    e.turn_diff_summaries = vec![diff("r1", 5, 10)];
    assert!(!g.passo(&e, &mut p));
    assert!(p.aberturas.is_empty());
    assert_eq!(p.escopo_ramo, 0);
}

#[test]
fn sem_conversa_zera_a_observacao() {
    let mut g = PaineisProativos::default();
    let mut p = Painel::default();
    g.passo(&base(), &mut p);
    assert!(g.observacao.is_some());
    g.passo(&EntradaProativa::default(), &mut p);
    assert!(g.observacao.is_none());
}
