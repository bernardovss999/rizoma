//! Junta pedaços de texto do provedor antes de emitir, para não redesenhar a cada token.
//! Origem: `apps/server/src/orchestration-v2/Adapters/ProviderTextDeltaCoalescer.ts`.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Atualizacao {
    pub turno: String,
    pub item: String,
    pub texto: String,
    pub completo: bool,
}

#[derive(Clone, Debug)]
struct Buf {
    turno: String,
    item: String,
    texto: String,
    sujo: bool,
}

pub struct Coalescedor {
    intervalo_ms: u64,
    buffers: BTreeMap<String, Buf>,
    proximo_ms: Option<u64>,
}

impl Coalescedor {
    pub fn novo(intervalo_ms: u64) -> Self {
        Self { intervalo_ms, buffers: BTreeMap::new(), proximo_ms: None }
    }

    pub fn acrescentar(&mut self, agora_ms: u64, turno: &str, item: &str, delta: &str) {
        let chave = format!("{turno}\u{0}{item}");
        self.buffers.entry(chave).and_modify(|b| {
            b.texto.push_str(delta);
            b.sujo = true;
        }).or_insert_with(|| Buf { turno: turno.to_owned(), item: item.to_owned(), texto: delta.to_owned(), sujo: true });
        if self.proximo_ms.is_none() {
            self.proximo_ms = Some(agora_ms + self.intervalo_ms);
        }
    }

    pub fn completar(&mut self, turno: &str, item: &str, texto_final: Option<&str>) -> String {
        let chave = format!("{turno}\u{0}{item}");
        let mut buf = self.buffers.remove(&chave).unwrap_or(Buf { turno: turno.to_owned(), item: item.to_owned(), texto: String::new(), sujo: false });
        if let Some(final_texto) = texto_final {
            buf.texto = final_texto.to_owned();
        }
        if self.buffers.is_empty() {
            self.proximo_ms = None;
        }
        buf.texto
    }

    /// Emite o que está sujo quando o intervalo venceu. O texto permanece no buffer até completar.
    pub fn esvaziar_vencidos(&mut self, agora_ms: u64) -> Vec<Atualizacao> {
        if self.proximo_ms.is_some_and(|quando| agora_ms < quando) {
            return Vec::new();
        }
        let mut saida = Vec::new();
        for buf in self.buffers.values_mut() {
            if !buf.sujo {
                continue;
            }
            buf.sujo = false;
            saida.push(Atualizacao { turno: buf.turno.clone(), item: buf.item.clone(), texto: buf.texto.clone(), completo: false });
        }
        self.proximo_ms = None;
        saida
    }
}
