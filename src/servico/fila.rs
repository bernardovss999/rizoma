//! Ordem de entrega da fila. Origem: `apps/server/src/orchestration-v2/QueuedRunOrder.ts`.
//! Conclusões automáticas e mensagens da pessoa mantêm a ordem interna de cada grupo e se intercalam
//! pela hora do pedido, para um grupo não segurar o outro.

#[derive(Clone, Copy, Debug)]
pub struct ItemFila {
    pub indice: usize,
    pub automatico: bool,
    pub pedido_em_ms: i64,
    pub ordem: u64,
}

pub fn ordem_de_entrega(itens: &[ItemFila]) -> Vec<usize> {
    let mut ordenados = itens.to_vec();
    ordenados.sort_by(|a, b| a.ordem.cmp(&b.ordem).then(a.indice.cmp(&b.indice)));
    let mut conclusoes: Vec<&ItemFila> = ordenados.iter().filter(|i| i.automatico).collect();
    let mut mensagens: Vec<&ItemFila> = ordenados.iter().filter(|i| !i.automatico).collect();
    let mut saida = Vec::with_capacity(ordenados.len());
    while !conclusoes.is_empty() && !mensagens.is_empty() {
        if conclusoes[0].pedido_em_ms <= mensagens[0].pedido_em_ms {
            saida.push(conclusoes.remove(0).indice);
        } else {
            saida.push(mensagens.remove(0).indice);
        }
    }
    saida.extend(conclusoes.into_iter().chain(mensagens).map(|i| i.indice));
    saida
}

pub fn indice_da_proxima(itens: &[ItemFila]) -> Option<usize> {
    ordem_de_entrega(itens).into_iter().next()
}
