//! A fila de gravação dos ajustes do cliente como a do T3: nada é gravado antes de ler o que já está salvo (um
//! ajuste pedido antes espera e entra por cima do salvo, numa leitura só); leitura que falha recusa o que esperava e
//! não grava os padrões por cima do salvo; as gravações saem na ordem pedida, uma por vez; um ajuste simples aparece
//! na hora (otimista), uma atualização esperada só aparece depois de gravada, e o que mudou enquanto ela gravava não
//! se perde; e quando outra janela grava, o próximo ajuste parte do que ela gravou.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useSettings.ts`
//! (`ensureClientSettingsHydrated`, `persistClientSettingsPatch`, `persistClientSettingsUpdate`).

use serde_json::Value;
use std::collections::VecDeque;

#[cfg(test)]
type Funcao = Box<dyn Fn(&Value) -> Value>;

enum Op {
    Ajuste(Value),
    #[cfg(test)]
    Atualizacao(Funcao),
}

struct Registro {
    seq: u64,
    op: Op,
    gravada: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leitura {
    NaoLida,
    Lendo,
    Lida,
}

pub struct FilaAjustes {
    padrao: Value,
    base: Option<Value>,
    pub leitura: Leitura,
    pub leituras: usize,
    ops: Vec<Registro>,
    pendentes: Vec<Registro>,
    fila: VecDeque<(u64, Value)>,
    em_voo: Option<(u64, Value)>,
    seq: u64,
}

/// Junta `patch` por cima de `base` (as chaves do ajuste vencem).
pub fn juntar(base: &Value, patch: &Value) -> Value {
    let mut out = base.clone();
    if let (Some(o), Some(p)) = (out.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            o.insert(k.clone(), v.clone());
        }
    }
    out
}

impl FilaAjustes {
    pub fn new(padrao: Value) -> Self {
        FilaAjustes { padrao, base: None, leitura: Leitura::NaoLida, leituras: 0, ops: Vec::new(), pendentes: Vec::new(), fila: VecDeque::new(), em_voo: None, seq: 0 }
    }

    fn aplicar(base: &Value, ops: &[Registro], #[cfg_attr(not(test), allow(unused_variables))] so_visiveis: bool) -> Value {
        ops.iter().fold(base.clone(), |acc, r| match &r.op {
            Op::Ajuste(p) => juntar(&acc, p),
            #[cfg(test)]
            Op::Atualizacao(f) if !so_visiveis || r.gravada => f(&acc),
            #[cfg(test)]
            Op::Atualizacao(_) => acc,
        })
    }

    /// `getClientSettings`: sem leitura, os padrões; depois, o salvo com os ajustes e as atualizações já gravadas.
    pub fn publicado(&self) -> Value {
        match &self.base {
            None => self.padrao.clone(),
            Some(b) => Self::aplicar(b, &self.ops, true),
        }
    }

    fn alvo(&self) -> Value {
        Self::aplicar(self.base.as_ref().unwrap_or(&self.padrao), &self.ops, false)
    }

    fn registrar(&mut self, op: Op) -> u64 {
        self.seq += 1;
        let r = Registro { seq: self.seq, op, gravada: false };
        if self.leitura == Leitura::Lida {
            self.ops.push(r);
            let alvo = self.alvo();
            self.fila.push_back((self.seq, alvo));
        } else {
            self.pendentes.push(r);
            if self.leitura == Leitura::NaoLida {
                self.leitura = Leitura::Lendo;
                self.leituras += 1;
            }
        }
        self.seq
    }

    /// `persistClientSettingsPatch`.
    pub fn ajuste(&mut self, patch: Value) -> u64 {
        self.registrar(Op::Ajuste(patch))
    }

    /// `persistClientSettingsUpdate`: aparece só depois de gravada (só os testes enfileiram hoje).
    #[cfg(test)]
    pub fn atualizacao(&mut self, f: impl Fn(&Value) -> Value + 'static) -> u64 {
        self.registrar(Op::Atualizacao(Box::new(f)))
    }

    /// `ensureClientSettingsHydrated` sem nada pendente.
    pub fn hidratar(&mut self) {
        if self.leitura == Leitura::NaoLida {
            self.leitura = Leitura::Lendo;
            self.leituras += 1;
        }
    }

    /// A leitura do salvo chegou: o que esperava entra por cima, na ordem, e cada um pede sua gravação.
    pub fn leitura_ok(&mut self, salvo: Value) {
        self.base = Some(salvo);
        self.leitura = Leitura::Lida;
        for r in std::mem::take(&mut self.pendentes) {
            let seq = r.seq;
            self.ops.push(r);
            let alvo = self.alvo();
            self.fila.push_back((seq, alvo));
        }
    }

    /// A leitura falhou: o que esperava é recusado (devolve os números) e nada é gravado; a próxima tenta ler de novo.
    pub fn leitura_falhou(&mut self) -> Vec<u64> {
        self.leitura = Leitura::NaoLida;
        std::mem::take(&mut self.pendentes).into_iter().map(|r| r.seq).collect()
    }

    /// A próxima gravação a fazer (uma por vez, na ordem pedida).
    pub fn proxima_gravacao(&mut self) -> Option<Value> {
        if self.em_voo.is_some() {
            return None;
        }
        let g = self.fila.pop_front()?;
        let valor = g.1.clone();
        self.em_voo = Some(g);
        Some(valor)
    }

    /// A gravação em voo terminou: tudo até ela conta como gravado.
    pub fn gravacao_ok(&mut self) {
        if let Some((seq, _)) = self.em_voo.take() {
            for r in self.ops.iter_mut().filter(|r| r.seq <= seq) {
                r.gravada = true;
            }
        }
    }
}

#[cfg(test)]
impl FilaAjustes {
    /// Outra janela gravou: o salvo dela vira a base; o que já foi gravado aqui está nela.
    pub fn outra_janela(&mut self, salvo: Value) {
        self.ops.retain(|r| !r.gravada);
        self.base = Some(salvo);
        self.leitura = Leitura::Lida;
    }
}
