//! Orçamento do buffer de eventos ao vivo. Origem: `apps/server/src/orchestration-v2/LiveStreamBudget.ts`.

pub const MAX_ITENS: usize = 1_000;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

pub const MENSAGEM_CHEIO: &str = "O buffer de eventos ao vivo encheu. Retome a partir da última sequência recebida.";

#[derive(Clone, Debug)]
pub struct Orcamento {
    max_itens: usize,
    max_bytes: usize,
    itens: usize,
    bytes: usize,
    falhou: bool,
}

impl Default for Orcamento {
    fn default() -> Self {
        Self::padrao()
    }
}

impl Orcamento {
    pub fn novo(max_itens: usize, max_bytes: usize) -> Self {
        Self { max_itens, max_bytes, itens: 0, bytes: 0, falhou: false }
    }

    pub fn padrao() -> Self {
        Self::novo(MAX_ITENS, MAX_BYTES)
    }

    pub fn reter(&mut self, bytes: usize) -> Result<(), String> {
        self.reservar(self.itens + 1, self.bytes + bytes)?;
        self.itens += 1;
        self.bytes += bytes;
        Ok(())
    }

    /// Troca itens já retidos por outros, sem contar duas vezes os que saem.
    pub fn substituir(&mut self, sai: &[(usize, usize)], entra: &[usize]) -> Result<(), String> {
        let mut itens = self.itens + entra.len();
        let mut bytes = self.bytes + entra.iter().sum::<usize>();
        for (n, tamanho) in sai {
            let n = (*n).min(self.itens);
            itens = itens.saturating_sub(n);
            bytes = bytes.saturating_sub(*tamanho);
        }
        self.reservar(itens, bytes)?;
        self.itens = itens;
        self.bytes = bytes;
        Ok(())
    }

    pub fn soltar(&mut self, itens: usize, bytes: usize) {
        self.itens = self.itens.saturating_sub(itens);
        self.bytes = self.bytes.saturating_sub(bytes);
    }

    fn reservar(&mut self, itens: usize, bytes: usize) -> Result<(), String> {
        if self.falhou || itens > self.max_itens || bytes > self.max_bytes {
            self.falhou = true;
            Err(MENSAGEM_CHEIO.to_owned())
        } else {
            Ok(())
        }
    }
}
