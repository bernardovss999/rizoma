// Passagem de contexto entre provedores: pontas gravadas ou recuperadas, prévia pendente que some ao começar ou ao voltar, troca de modelo mostra só o que mudou (porte do handoff.test.ts).
use crate::contratos::passagem_contexto::*;
use crate::contratos::tracos_modelo::{Descritor, OpcaoSelect, TipoDescritor};

const FROM: &str = "codex_personal";
const TO: &str = "claudeAgent";

fn run(id: &str, ordinal: u64, inst: &str, model: &str) -> HandoffRun {
    HandoffRun { id: id.into(), ordinal, provider_instance_id: inst.into(), model_selection: ModelSelection::new(inst, model), status: "completed".into(), started_at: Some("2026-10-11T00:00:00Z".into()), context_handoff_id: None }
}

fn item() -> HandoffItem {
    HandoffItem { run_id: Some("target".into()), from_provider_instance_ids: vec![FROM.into()], to_provider_instance_id: TO.into(), ..Default::default() }
}

fn ep(inst: &str, model: Option<&str>) -> Endpoint {
    Endpoint { instance_id: inst.into(), model: model.map(str::to_string) }
}

#[test]
fn pontas_gravadas_e_recuperadas() {
    let gravadas = vec![ep(FROM, Some("source-a")), ep(FROM, Some("source-b"))];
    let it = HandoffItem { from_model_selections: Some(gravadas.clone()), to_model: Some("destination".into()), ..item() };
    assert_eq!(resolve_handoff_endpoints(&it, &[run("target", 2, TO, "later-model")]), HandoffEndpoints { from: gravadas, to: ep(TO, Some("destination")) });
    let runs = [run("later", 4, FROM, "wrong-later-model"), run("old", 1, FROM, "old-model"), run("target", 3, TO, "destination"), run("source", 2, FROM, "source-model")];
    assert_eq!(resolve_handoff_endpoints(&item(), &runs), HandoffEndpoints { from: vec![ep(FROM, Some("source-model"))], to: ep(TO, Some("destination")) });
    assert_eq!(resolve_handoff_endpoints(&item(), &[]), HandoffEndpoints { from: vec![ep(FROM, None)], to: ep(TO, None) });
    assert_eq!(resolve_handoff_endpoints(&item(), &[run("target", 2, FROM, "wrong-model")]).to.model, None);
}

fn base() -> Vec<HandoffRun> {
    vec![run("source", 1, FROM, "source")]
}

fn prov(inst: &str) -> ServerProvider {
    ServerProvider { instance_id: inst.into(), ..Default::default() }
}

#[test]
fn previa_some_quando_a_passagem_comeca() {
    let sel = ModelSelection::new(TO, "destination");
    let providers = [prov(FROM)];
    let mut starting = base();
    starting.push(HandoffRun { status: "starting".into(), started_at: None, context_handoff_id: Some("handoff".into()), ..run("target", 2, TO, "destination") });
    assert!(resolve_pending_handoff(&base(), 1, Some(&sel), &providers).is_some());
    assert!(resolve_pending_handoff(&starting, 1, Some(&sel), &providers).is_none());
    assert_eq!(
        resolve_pending_handoff(&starting, 1, Some(&ModelSelection::new(FROM, "source")), &providers),
        Some(HandoffEndpoints { from: vec![ep(TO, Some("destination"))], to: ep(FROM, Some("source")) })
    );
    for status in ["preparing", "queued", "failed", "cancelled", "rolled_back"] {
        let mut unstarted = base();
        unstarted.push(HandoffRun { status: status.into(), started_at: None, context_handoff_id: Some("handoff".into()), ..run("target", 2, TO, "destination") });
        assert_eq!(resolve_pending_handoff(&unstarted, 1, Some(&sel), &[]), Some(HandoffEndpoints { from: vec![ep(FROM, Some("source"))], to: ep(TO, Some("destination")) }), "{status}");
    }
}

#[test]
fn aparece_atualiza_e_some_ao_voltar_e_fica_oculta_sem_linha_do_tempo() {
    let r = base();
    assert_eq!(resolve_pending_handoff(&r, 1, Some(&ModelSelection::new(TO, "first")), &[]), Some(HandoffEndpoints { from: vec![ep(FROM, Some("source"))], to: ep(TO, Some("first")) }));
    assert_eq!(resolve_pending_handoff(&r, 1, Some(&ModelSelection::new(TO, "second")), &[]).unwrap().to.model.as_deref(), Some("second"));
    assert!(resolve_pending_handoff(&r, 1, Some(&ModelSelection::new(FROM, "source")), &[]).is_none());
    assert!(resolve_pending_handoff(&r, 1, Some(&ModelSelection::new(FROM, "other")), &[]).is_none());
    assert!(resolve_pending_handoff(&r, 0, Some(&ModelSelection::new(TO, "first")), &[]).is_none());
    assert!(resolve_pending_handoff(&r, 1, None, &[]).is_none());
    let mesma_conta = [FROM, TO].map(|i| ServerProvider { instance_id: i.into(), driver: Some("codex".into()), continuation_group_key: Some("shared".into()), models: None });
    assert!(resolve_pending_handoff(&r, 1, Some(&ModelSelection::new(TO, "target")), &mesma_conta).is_none());
}

fn sel(model: &str, opts: &[(&str, &str)]) -> ModelSelection {
    ModelSelection { instance_id: FROM.into(), model: model.into(), options: opts.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect() }
}

fn catalogo() -> Vec<ServerProvider> {
    let d = vec![
        Descritor { id: "serviceTier".into(), label: "Tier".into(), tipo: TipoDescritor::Select { opcoes: vec![OpcaoSelect { id: "fast".into(), label: "Fast".into(), padrao: false }], atual: None, papel_raciocinio: false, injetados_no_texto: vec![] } },
        Descritor {
            id: "thought_level".into(),
            label: "Thought".into(),
            tipo: TipoDescritor::Select {
                opcoes: vec![OpcaoSelect { id: "medium".into(), label: "Medium".into(), padrao: true }, OpcaoSelect { id: "high".into(), label: "High".into(), padrao: false }],
                atual: None,
                papel_raciocinio: true,
                injetados_no_texto: vec![],
            },
        },
    ];
    vec![ServerProvider { instance_id: FROM.into(), models: Some(["gpt", "mini"].iter().map(|s| ProviderModel { slug: (*s).into(), descriptors: d.clone() }).collect()), ..Default::default() }]
}

#[test]
fn troca_de_modelo_mostra_so_o_que_mudou() {
    let p = catalogo();
    assert_eq!(resolve_model_switch_change(&sel("gpt", &[]), &sel("gpt", &[("thought_level", "high")]), &p), Some(ModelSwitchChange { model_changed: false, effort: Some(("Medium".into(), "High".into())) }));
    assert_eq!(resolve_model_switch_change(&sel("gpt", &[]), &sel("mini", &[]), &p), Some(ModelSwitchChange { model_changed: true, effort: None }));
    assert_eq!(resolve_model_switch_change(&sel("gpt", &[]), &sel("gpt", &[("thought_level", "medium")]), &p), None);
    assert_eq!(resolve_model_switch_change(&sel("gpt", &[]), &sel("gpt", &[("serviceTier", "fast")]), &p), None);
    let sem_controle = [ServerProvider { instance_id: FROM.into(), models: Some(vec![ProviderModel { slug: "plain".into(), descriptors: vec![] }]), ..Default::default() }];
    assert_eq!(resolve_model_switch_change(&sel("plain", &[("reasoningEffort", "low")]), &sel("plain", &[("reasoningEffort", "high")]), &sem_controle), None);
    assert_eq!(resolve_model_switch_change(&sel("gpt", &[("reasoningEffort", "low")]), &sel("gpt", &[("reasoningEffort", "high")]), &[]), Some(ModelSwitchChange { model_changed: false, effort: Some(("low".into(), "high".into())) }));
    assert_eq!(resolve_model_switch_change(&sel("pi", &[("thinking", "low")]), &sel("pi", &[("thinking", "high")]), &[]), Some(ModelSwitchChange { model_changed: false, effort: Some(("low".into(), "high".into())) }));
    assert_eq!(resolve_model_switch_change(&sel("gpt", &[]), &sel("gpt", &[("reasoningEffort", "high")]), &[]), None);
}
