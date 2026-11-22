//! Mais três hooks do T3 sem tela própria, com o tempo passado de fora: a releitura viva de uma tela (nunca dentro
//! de 10 s da anterior, a cada 5 min enquanto alguém mexe, nada depois de 6 min parado, e a tela que ninguém leu
//! nesta sessão não relê ao chegar), o "ambiente indisponível há 20 s" que recomeça a contar a cada troca, e o campo
//! que só grava ao sair (mudança de fora durante o foco não é atropelada pelo rascunho antigo).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useLiveRefresh.ts`,
//! `useEnvironmentDisconnectDelay.ts` e `useCommitOnBlur.ts`.

use std::collections::HashMap;

pub const PISO_MS: i64 = 10_000;
pub const INTERVALO_PADRAO_MS: i64 = 5 * 60_000;
pub const OCIOSO_APOS_MS: i64 = 6 * 60_000;
pub const ESPERA_DESCONECTADO_MS: i64 = 20_000;

/// `useLiveRefresh`: o estado compartilhado entre as telas (sobrevive a desmontar e montar de novo).
#[derive(Clone, Debug, Default)]
pub struct ReleituraViva {
    ultima_por_tela: HashMap<String, i64>,
    pub ultima_interacao: i64,
    /// Próximo disparo do temporizador de cada tela habilitada (`None` = sem temporizador).
    temporizadores: HashMap<String, (Option<i64>, Option<i64>)>,
}

impl ReleituraViva {
    /// A tela foi habilitada (montou ou voltou a aparecer). Devolve se deve ler agora.
    pub fn habilitar(&mut self, tela: &str, agora: i64, intervalo: Option<i64>, reler_ao_mostrar: bool, visivel: bool) -> bool {
        if self.temporizadores.is_empty() {
            self.ultima_interacao = agora;
        }
        let ler = if reler_ao_mostrar {
            self.ultima_por_tela.get(tela).is_none_or(|u| agora - u >= PISO_MS)
        } else {
            self.ao_chegar(tela, agora, visivel)
        };
        if ler {
            self.ultima_por_tela.insert(tela.to_owned(), agora);
        }
        let proximo = intervalo.filter(|_| visivel).map(|i| agora + i);
        self.temporizadores.insert(tela.to_owned(), (intervalo, proximo));
        ler
    }

    pub fn habilitada(&self, tela: &str) -> bool {
        self.temporizadores.contains_key(tela)
    }

    /// Quando dispara o próximo temporizador (para pedir o redesenho).
    pub fn proximo_disparo(&self) -> Option<i64> {
        self.temporizadores.values().filter_map(|(_, p)| *p).min()
    }

    pub fn desabilitar(&mut self, tela: &str) {
        self.temporizadores.remove(tela);
    }

    /// Foco da janela ou volta da visibilidade: só relê tela já lida, fora do piso, com alguém mexendo.
    pub fn ao_chegar(&mut self, tela: &str, agora: i64, visivel: bool) -> bool {
        if agora - self.ultima_interacao >= OCIOSO_APOS_MS {
            return false;
        }
        match self.ultima_por_tela.get(tela) {
            None => {
                // Ninguém leu nesta sessão: montar já faz a leitura; reler cancelaria a que está em voo.
                self.ultima_por_tela.insert(tela.to_owned(), agora);
                false
            }
            Some(u) => {
                let ler = visivel && agora - u >= PISO_MS;
                if ler {
                    self.ultima_por_tela.insert(tela.to_owned(), agora);
                }
                ler
            }
        }
    }

    pub fn interagiu(&mut self, agora: i64) {
        self.ultima_interacao = agora;
    }

    /// Avança os temporizadores até `agora` e devolve as telas lidas, em ordem, com repetição.
    pub fn avancar(&mut self, agora: i64, visivel: bool) -> Vec<String> {
        let mut lidas = Vec::new();
        loop {
            let proximo = self.temporizadores.iter().filter_map(|(t, (_, p))| p.filter(|p| *p <= agora).map(|p| (p, t.clone()))).min();
            let Some((quando, tela)) = proximo else { break };
            let intervalo = self.temporizadores[&tela].0;
            self.temporizadores.insert(tela.clone(), (intervalo, intervalo.map(|i| quando + i)));
            let ultima = self.ultima_por_tela.get(&tela).copied().unwrap_or(quando);
            let ativa = quando - self.ultima_interacao < OCIOSO_APOS_MS;
            if visivel && ativa && quando - ultima >= PISO_MS {
                self.ultima_por_tela.insert(tela.clone(), quando);
                lidas.push(tela);
            }
        }
        lidas
    }
}

/// `useEnvironmentStateHeldFor`: o mesmo ambiente (não nulo) ficou parado `espera_ms`? Toda troca recomeça.
#[derive(Debug, Default)]
pub struct AmbienteParado {
    atual: Option<String>,
    prazo: i64,
}

impl AmbienteParado {
    pub fn observar(&mut self, ambiente: Option<&str>, agora: i64, espera_ms: i64) -> bool {
        if self.atual.as_deref() != ambiente || (self.prazo == 0 && ambiente.is_some()) {
            self.atual = ambiente.map(str::to_owned);
            self.prazo = agora + espera_ms;
        }
        ambiente.is_some() && agora >= self.prazo
    }
}

/// `useCommitOnBlur`: o campo mostra o rascunho durante o foco e grava ao sair, só se a pessoa mudou algo.
#[derive(Clone, Debug, Default)]
pub struct RascunhoAoSair {
    rascunho: Option<String>,
    valor_no_foco: String,
}

impl RascunhoAoSair {
    pub fn mostrado<'a>(&'a self, valor: &'a str) -> &'a str {
        self.rascunho.as_deref().unwrap_or(valor)
    }

    pub fn focar(&mut self, valor: &str) {
        self.valor_no_foco = valor.to_owned();
        self.rascunho = Some(valor.to_owned());
    }

    /// Cada mudança é normalizada contra o rascunho anterior (ex.: colar um caminho em cima de outro).
    pub fn mudar(&mut self, valor: &str, novo: &str, normalizar: Option<&dyn Fn(&str, &str) -> String>) {
        let anterior = self.rascunho.clone().unwrap_or_else(|| valor.to_owned());
        self.rascunho = Some(match normalizar {
            Some(n) => n(&anterior, novo),
            None => novo.to_owned(),
        });
    }

    /// Sair do campo (ou Enter): devolve o que gravar, se a pessoa mudou algo e difere do valor atual.
    pub fn sair(&mut self, valor: &str) -> Option<String> {
        let proximo = self.rascunho.take().unwrap_or_else(|| valor.to_owned());
        (proximo != self.valor_no_foco && proximo != valor).then_some(proximo)
    }
}
