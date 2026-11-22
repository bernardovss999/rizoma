//! A parte pura do relógio do T3, com o tempo passado de fora (testável sem dormir): o tique que cai na virada do
//! segundo/minuto do relógio de parede (todos os inscritos mudam no mesmo quadro), o minuto ISO, o prazo que vira
//! uma vez só e fica virado (um temporizador por prazo, reagendado além do limite de 32 bits, e `refresh` para quem
//! viu o prazo passar antes do temporizador atrasado), e a diferença do relógio de cada ambiente.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/client-runtime/src/clock.ts`.

use std::collections::HashMap;

/// `setTimeout` dispara na hora para esperas acima de um inteiro de 32 bits com sinal.
pub const MAX_ESPERA_MS: i64 = 2_147_483_647;

/// `secondTick`: ms desde a época arredondados para baixo no segundo.
pub fn segundo(agora_ms: i64) -> i64 {
    agora_ms.div_euclid(1000) * 1000
}

/// `minuteTick`: `AAAA-MM-DDTHH:mm` em UTC.
pub fn minuto_iso(agora_ms: i64) -> String {
    let segundos = agora_ms.div_euclid(1000);
    let (dias, resto) = (segundos.div_euclid(86_400), segundos.rem_euclid(86_400));
    // Dias civis a partir da época (algoritmo de Howard Hinnant).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    format!("{ano:04}-{mes:02}-{dia:02}T{:02}:{:02}", resto / 3600, resto % 3600 / 60)
}

/// Quanto falta para a próxima virada de `periodo_ms` no relógio de parede.
pub fn espera_ate_a_virada(agora_ms: i64, periodo_ms: i64) -> i64 {
    periodo_ms - agora_ms.rem_euclid(periodo_ms)
}

/// `makeTickStore`: guarda o valor enquanto há inscritos e só avisa quando muda. Um só temporizador.
#[derive(Debug)]
pub struct Tique {
    periodo_ms: i64,
    ler: fn(i64) -> i64,
    valor: i64,
    pub inscritos: usize,
    /// Quando o temporizador dispara (`None` = desarmado).
    pub dispara_em: Option<i64>,
}

impl Tique {
    pub fn segundos() -> Self {
        Tique { periodo_ms: 1000, ler: segundo, valor: 0, inscritos: 0, dispara_em: None }
    }

    pub fn inscrever(&mut self, agora_ms: i64) {
        if self.inscritos == 0 {
            self.valor = (self.ler)(agora_ms);
            self.dispara_em = Some(agora_ms + espera_ate_a_virada(agora_ms, self.periodo_ms));
        }
        self.inscritos += 1;
    }

    pub fn sair(&mut self) {
        self.inscritos = self.inscritos.saturating_sub(1);
        if self.inscritos == 0 {
            self.dispara_em = None;
        }
    }

    pub fn valor(&mut self, agora_ms: i64) -> i64 {
        if self.dispara_em.is_none() {
            self.valor = (self.ler)(agora_ms);
        }
        self.valor
    }

    /// Avança o tempo até `agora_ms`. Devolve quantos avisos saíram (um por virada com valor novo). Quem sai
    /// durante o aviso para o relógio; quem entra no lugar mantém um único temporizador.
    pub fn avancar(&mut self, agora_ms: i64, mut no_aviso: impl FnMut(&mut Tique, i64)) -> usize {
        let mut avisos = 0;
        while let Some(quando) = self.dispara_em.filter(|q| *q <= agora_ms) {
            self.dispara_em = None;
            let novo = (self.ler)(quando);
            if novo != self.valor {
                self.valor = novo;
                avisos += 1;
                no_aviso(self, quando);
            }
            if self.inscritos > 0 && self.dispara_em.is_none() {
                self.dispara_em = Some(quando + espera_ate_a_virada(quando, self.periodo_ms));
            }
        }
        avisos
    }
}

#[derive(Debug)]
struct Prazo {
    inscritos: usize,
    passou: bool,
    dispara_em: Option<i64>,
}

/// `deadlineStore`: um temporizador por prazo distinto, dividido entre os inscritos; uma vez passado, fica.
#[derive(Debug, Default)]
pub struct Prazos {
    prazos: HashMap<i64, Prazo>,
}

impl Prazos {
    /// Inscreve no prazo (`None` nunca passa e não arma nada). Devolve se já passou.
    pub fn inscrever(&mut self, prazo: Option<i64>, agora_ms: i64) -> bool {
        let Some(prazo) = prazo else { return false };
        let entrada = self.prazos.entry(prazo).or_insert_with(|| {
            let passou = agora_ms >= prazo;
            Prazo { inscritos: 0, passou, dispara_em: (!passou).then(|| agora_ms + (prazo - agora_ms).min(MAX_ESPERA_MS)) }
        });
        entrada.inscritos += 1;
        entrada.passou
    }

    pub fn sair(&mut self, prazo: Option<i64>) {
        let Some(prazo) = prazo else { return };
        if let Some(e) = self.prazos.get_mut(&prazo) {
            e.inscritos = e.inscritos.saturating_sub(1);
            if e.inscritos == 0 {
                self.prazos.remove(&prazo);
            }
        }
    }

    pub fn passou(&self, prazo: Option<i64>, agora_ms: i64) -> bool {
        let Some(prazo) = prazo else { return false };
        self.prazos.get(&prazo).map(|e| e.passou).unwrap_or(agora_ms >= prazo)
    }

    /// Temporizadores armados agora.
    pub fn temporizadores(&self) -> usize {
        self.prazos.values().filter(|e| e.dispara_em.is_some()).count()
    }

    /// Dispara o que venceu até `agora_ms` (reagendando o que estava além do limite de 32 bits). Devolve os prazos
    /// que viraram: cada inscrito deles recebe um aviso.
    pub fn avancar(&mut self, agora_ms: i64) -> Vec<i64> {
        let mut viraram = Vec::new();
        for (prazo, e) in self.prazos.iter_mut() {
            while let Some(quando) = e.dispara_em.filter(|q| *q <= agora_ms) {
                if quando >= *prazo {
                    e.dispara_em = None;
                    e.passou = true;
                    viraram.push(*prazo);
                } else {
                    e.dispara_em = Some(quando + (prazo - quando).min(MAX_ESPERA_MS));
                }
            }
        }
        viraram.sort_unstable();
        viraram
    }

    /// `refresh`: o relógio de parede já passou do prazo mas o temporizador atrasou (sono, estrangulamento).
    pub fn conferir(&mut self, prazo: Option<i64>, agora_ms: i64) -> bool {
        let Some(prazo) = prazo else { return false };
        match self.prazos.get_mut(&prazo) {
            Some(e) if !e.passou && agora_ms >= prazo => {
                e.passou = true;
                e.dispara_em = None;
                true
            }
            _ => false,
        }
    }
}

/// `recordServerClock`/`toServerClock`: quanto o relógio de cada ambiente corre à frente deste.
#[derive(Debug, Default)]
pub struct RelogiosDosAmbientes {
    diferencas: HashMap<String, i64>,
}

impl RelogiosDosAmbientes {
    /// O host carimbou `servidor_ms` entre o pedido e a resposta, então a diferença está nessa janela; fica a mais
    /// perto de 0, para relógios que concordam não deslocarem todo temporizador pela latência.
    pub fn registrar(&mut self, ambiente: &str, servidor_ms: Option<f64>, pedido_ms: i64, resposta_ms: i64) {
        let Some(servidor) = servidor_ms.filter(|s| s.is_finite()) else {
            self.diferencas.remove(ambiente);
            return;
        };
        let servidor = servidor as i64;
        let diferenca = if servidor > resposta_ms {
            servidor - resposta_ms
        } else if servidor < pedido_ms {
            servidor - pedido_ms
        } else {
            0
        };
        self.diferencas.insert(ambiente.to_owned(), diferenca);
    }

    pub fn no_servidor(&self, ambiente: &str, cliente_ms: i64) -> i64 {
        cliente_ms + self.diferencas.get(ambiente).copied().unwrap_or(0)
    }
}
