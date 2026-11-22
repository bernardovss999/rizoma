//! O que fazer com a sessão do provedor quando a seleção muda.
//! Origem: `apps/server/src/orchestration-v2/ProviderSessionTransitionPolicy.ts`.

use super::modelo::{Selecao, selecoes_iguais};
use crate::contratos::comandos::{InteractionMode, RuntimeMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identidade {
    pub driver: String,
    pub chave: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoSessao {
    pub driver: String,
    pub identidade: Identidade,
    pub selecao: Selecao,
    pub modo: RuntimeMode,
    pub interacao: InteractionMode,
    pub pasta: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanoSelecao {
    AplicarNoProximoTurno,
    ReiniciarSessao,
    CriarComHandoff,
    Recusar(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transicao {
    Reusar,
    TrocarModeloNaSessao,
    ReiniciarERetomar,
    CriarComHandoff,
    Recusar(String),
}

pub fn decidir(atual: Option<&EstadoSessao>, alvo: &EstadoSessao, disponivel: bool, plano: Option<&PlanoSelecao>) -> Transicao {
    if !disponivel {
        return Transicao::Recusar("A instância de destino do provedor não está disponível.".into());
    }
    let Some(atual) = atual else { return Transicao::CriarComHandoff };
    let compativel = atual.identidade.driver == alvo.identidade.driver && atual.identidade.chave == alvo.identidade.chave;
    if !compativel || atual.driver != alvo.driver {
        return Transicao::CriarComHandoff;
    }
    let instancia_mudou = atual.selecao.instancia != alvo.selecao.instancia;
    let modo_mudou = atual.modo != alvo.modo;
    let pasta_mudou = atual.pasta != alvo.pasta;
    let selecao_mudou = !selecoes_iguais(&atual.selecao, &alvo.selecao);
    if selecao_mudou && !instancia_mudou {
        match plano {
            Some(PlanoSelecao::CriarComHandoff) => return Transicao::CriarComHandoff,
            Some(PlanoSelecao::Recusar(motivo)) => return Transicao::Recusar(motivo.clone()),
            None => {
                return Transicao::Recusar("O adaptador do provedor não classificou a troca de seleção.".into());
            }
            Some(PlanoSelecao::AplicarNoProximoTurno | PlanoSelecao::ReiniciarSessao) => {}
        }
    }
    if instancia_mudou || modo_mudou || pasta_mudou {
        return Transicao::ReiniciarERetomar;
    }
    if selecao_mudou {
        return match plano {
            Some(PlanoSelecao::AplicarNoProximoTurno) => Transicao::TrocarModeloNaSessao,
            Some(PlanoSelecao::ReiniciarSessao) => Transicao::ReiniciarERetomar,
            _ => Transicao::Reusar,
        };
    }
    Transicao::Reusar
}
