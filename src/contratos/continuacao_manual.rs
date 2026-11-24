//! A execução de origem cuja mensagem ainda não foi entregue quando uma continuação manual começa: segue a corrente de
//! continuações até achar uma origem sem tentativa aceita, ou com um reinício por orientação depois da aceita.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/shared/src/
//! orchestrationV2ManualContinuation.ts` (`unsentManualContinuationSource`) e `isDeliveredProviderTurn`.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Execucao {
    pub id: String,
    pub continuacao_manual_de: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tentativa {
    pub id: String,
    pub execucao: String,
    pub ordem: u32,
    /// `initial`, `steering_restart`…
    pub motivo: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnoDoProvedor {
    pub tentativa: Option<String>,
    /// O provedor descartou o pedido (`promptDropped`): não conta como entregue.
    pub pedido_descartado: bool,
}

/// `unsentManualContinuationSource`.
pub fn origem_nao_enviada<'a>(execucao: Option<&Execucao>, execucoes: &'a [Execucao], tentativas: &[Tentativa], turnos: &[TurnoDoProvedor]) -> Option<&'a Execucao> {
    let mut origem = execucao?.continuacao_manual_de.clone()?;
    let por_id: HashMap<&str, &Execucao> = execucoes.iter().map(|e| (e.id.as_str(), e)).collect();
    let aceitas: HashSet<&str> = turnos.iter().filter(|t| !t.pedido_descartado).filter_map(|t| t.tentativa.as_deref()).collect();
    let ultima = |id: &str, casa: &dyn Fn(&Tentativa) -> bool| tentativas.iter().filter(|t| t.execucao == id && casa(t)).map(|t| t.ordem).max().unwrap_or(0);
    let mut visitadas: HashSet<String> = HashSet::new();
    while visitadas.insert(origem.clone()) {
        let fonte = *por_id.get(origem.as_str())?;
        let aceita = ultima(&origem, &|t| aceitas.contains(t.id.as_str()));
        // Uma tentativa aceita entregou tudo antes dela; só a mensagem de um reinício por orientação depois fica sem envio.
        let reiniciada = ultima(&origem, &|t| t.motivo == "steering_restart");
        if reiniciada > aceita {
            return Some(fonte);
        }
        if aceita > 0 {
            return None;
        }
        match &fonte.continuacao_manual_de {
            None => return Some(fonte),
            Some(proxima) => origem = proxima.clone(),
        }
    }
    None
}
