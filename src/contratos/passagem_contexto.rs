//! Passagem de contexto entre provedores (T3 `packages/client-runtime/src/handoff.ts`).
//!
//! Quando a conversa troca de provedor, a linha do tempo mostra "de → para"; antes de enviar, o
//! rodapé mostra a passagem pendente, que some quando a corrida da passagem começa ou quando o
//! usuário volta ao provedor de origem. Contas do mesmo driver com o mesmo grupo de continuação não
//! precisam de passagem. A troca de modelo registrada só mostra o que mudou à vista (modelo e esforço).

use crate::contratos::tracos_modelo::{current_value, is_reasoning_select, Descritor, TipoDescritor, ValorOpcao, REASONING_EFFORT_OPTION_IDS};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelSelection {
    pub instance_id: String,
    pub model: String,
    /// Opções declaradas (id, valor em texto).
    pub options: Vec<(String, String)>,
}

impl ModelSelection {
    pub fn new(instance_id: &str, model: &str) -> Self {
        ModelSelection { instance_id: instance_id.into(), model: model.into(), options: Vec::new() }
    }
    /// `getModelSelectionStringOptionValue`.
    pub fn opcao(&self, id: &str) -> Option<&str> {
        self.options.iter().find(|(i, _)| i == id).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderModel {
    pub slug: String,
    pub descriptors: Vec<Descritor>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerProvider {
    pub instance_id: String,
    pub driver: Option<String>,
    pub continuation_group_key: Option<String>,
    pub models: Option<Vec<ProviderModel>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffRun {
    pub id: String,
    pub ordinal: u64,
    pub provider_instance_id: String,
    pub model_selection: ModelSelection,
    pub status: String,
    pub started_at: Option<String>,
    pub context_handoff_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub instance_id: String,
    pub model: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffEndpoints {
    pub from: Vec<Endpoint>,
    pub to: Endpoint,
}

fn ponta(s: &ModelSelection) -> Endpoint {
    Endpoint { instance_id: s.instance_id.clone(), model: Some(s.model.clone()) }
}

/// `resolvePendingHandoff`: a passagem que o envio faria, ou `None`.
pub fn resolve_pending_handoff(runs: &[HandoffRun], visible_turn_items: usize, selection: Option<&ModelSelection>, providers: &[ServerProvider]) -> Option<HandoffEndpoints> {
    if visible_turn_items == 0 {
        return None;
    }
    // A linha da passagem é gravada antes de o provedor começar: durante a partida, o destino dela vale.
    let from = &runs.iter().rev().find(|r| r.status != "rolled_back" && (r.started_at.is_some() || (r.status == "starting" && r.context_handoff_id.is_some())))?.model_selection;
    let selection = selection?;
    let origem = providers.iter().find(|p| p.instance_id == from.instance_id);
    let destino = providers.iter().find(|p| p.instance_id == selection.instance_id);
    let precisa = from.instance_id != selection.instance_id
        && match origem.and_then(|o| o.continuation_group_key.as_ref().map(|g| (o, g))) {
            None => true,
            Some((o, g)) => o.driver != destino.and_then(|d| d.driver.clone()) || Some(g) != destino.and_then(|d| d.continuation_group_key.as_ref()),
        };
    precisa.then(|| HandoffEndpoints { from: vec![ponta(from)], to: ponta(selection) })
}

/// O item `handoff` da linha do tempo (o que `resolveHandoffEndpoints` lê).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HandoffItem {
    pub run_id: Option<String>,
    pub from_model_selections: Option<Vec<Endpoint>>,
    pub from_provider_instance_ids: Vec<String>,
    pub to_model: Option<String>,
    pub to_provider_instance_id: String,
}

/// `resolveHandoffEndpoints`: modelos gravados no item; nos antigos, o da corrida da passagem e o da
/// última corrida anterior de cada origem. Nunca empresta o modelo de outro provedor.
pub fn resolve_handoff_endpoints(item: &HandoffItem, runs: &[HandoffRun]) -> HandoffEndpoints {
    let corrida = item.run_id.as_ref().and_then(|id| runs.iter().find(|r| &r.id == id));
    let to_model = item.to_model.clone().or_else(|| corrida.filter(|r| r.provider_instance_id == item.to_provider_instance_id).map(|r| r.model_selection.model.clone()));
    let from = match &item.from_model_selections {
        Some(v) if !v.is_empty() => v.clone(),
        _ => item
            .from_provider_instance_ids
            .iter()
            .map(|id| Endpoint { instance_id: id.clone(), model: ultimo_modelo_antes(runs, id, corrida.map(|r| r.ordinal)) })
            .collect(),
    };
    HandoffEndpoints { from, to: Endpoint { instance_id: item.to_provider_instance_id.clone(), model: to_model } }
}

fn ultimo_modelo_antes(runs: &[HandoffRun], instancia: &str, antes: Option<u64>) -> Option<String> {
    runs.iter().filter(|r| r.provider_instance_id == instancia && antes.is_none_or(|o| r.ordinal < o)).max_by_key(|r| r.ordinal).map(|r| r.model_selection.model.clone())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelSwitchChange {
    pub model_changed: bool,
    /// Rótulos do esforço, só quando ele mudou.
    pub effort: Option<(String, String)>,
}

fn esforco(sel: &ModelSelection, modelos: Option<&Vec<ProviderModel>>) -> Option<(String, String)> {
    let modelo = modelos.and_then(|ms| ms.iter().find(|m| m.slug == sel.model));
    let Some(modelo) = modelo else {
        // Sem catálogo, vale o esforço declarado (o Pi declara `thinking`).
        return REASONING_EFFORT_OPTION_IDS.iter().chain(std::iter::once(&"thinking")).find_map(|id| sel.opcao(id)).map(|v| (v.to_string(), v.to_string()));
    };
    let d = modelo.descriptors.iter().find(|d| is_reasoning_select(d))?;
    let valor = match sel.opcao(&d.id) {
        Some(v) => v.to_string(),
        None => match current_value(d, None)? {
            ValorOpcao::Texto(t) => t,
            ValorOpcao::Bool(_) => return None,
        },
    };
    let rotulo = match &d.tipo {
        TipoDescritor::Select { opcoes, .. } => opcoes.iter().find(|o| o.id == valor).map(|o| o.label.clone()),
        _ => None,
    }
    .unwrap_or_else(|| valor.clone());
    Some((valor, rotulo))
}

/// `resolveModelSwitchChange`: o que a troca registrada mudou à vista; esforço não declarado é o padrão do modelo.
pub fn resolve_model_switch_change(from: &ModelSelection, to: &ModelSelection, providers: &[ServerProvider]) -> Option<ModelSwitchChange> {
    let modelos = |s: &ModelSelection| providers.iter().find(|p| p.instance_id == s.instance_id).and_then(|p| p.models.as_ref());
    let (de, para) = (esforco(from, modelos(from)), esforco(to, modelos(to)));
    let model_changed = from.model != to.model;
    let effort = match (de, para) {
        (Some(a), Some(b)) if a.0 != b.0 => Some((a.1, b.1)),
        _ => None,
    };
    (model_changed || effort.is_some()).then_some(ModelSwitchChange { model_changed, effort })
}
