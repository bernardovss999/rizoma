//! Janela de saída do terminal: no máximo oito pedaços ou 64 KiB, com 128 bytes de envelope.
//! Origem: `apps/server/src/terminal/OutputProtocol.ts`.

pub const MAX_PEDACOS: usize = 8;
pub const MAX_BYTES: usize = 64 * 1024;
pub const SOBRECARGA: usize = 128;

pub fn janela_cheia(tamanhos: &[usize]) -> bool {
    tamanhos.len() >= MAX_PEDACOS || tamanhos.iter().sum::<usize>() >= MAX_BYTES
}

pub fn tamanho_da_saida(dados: &str) -> usize {
    SOBRECARGA + dados.len()
}

pub fn tamanho_do_erro(mensagem: &str) -> usize {
    SOBRECARGA + mensagem.len()
}

pub fn tamanho_do_retrato(conversa: &str, terminal: &str, historico: &str, pasta: &str, rotulo: &str) -> usize {
    SOBRECARGA + conversa.len() + terminal.len() + historico.len() + pasta.len() + rotulo.len()
}

/// Fluxos que limitam por byte. Os outros limitam só pela contagem.
pub fn limita_por_byte(metodo: &str) -> bool {
    matches!(metodo, "terminal.attach" | "terminal.observe")
}
