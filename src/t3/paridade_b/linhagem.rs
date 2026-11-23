//! Linhagem da conversa (conversas filhas: bifurcações e subagentes). Origem: apps/web/src/components/chat/
//! ThreadRelationshipsControl.tsx (`ThreadLineageGroup`, `ThreadLineageRowList`), com a correção T3 #31295: o
//! "Mostrar mais" não corta a última linha e, na última página, o foco vai para a lista em vez de se perder.

/// `THREAD_LINEAGE_INITIAL_COUNT`.
pub const INICIAL: usize = 6;
/// `THREAD_LINEAGE_PAGE_COUNT`.
pub const PAGINA: usize = 12;

/// `resolveThreadLineageWindow`: quantas linhas aparecem e quantas ficam escondidas.
pub fn janela(total: usize, visiveis: usize) -> (usize, usize) {
    let mostrar = total.min(visiveis);
    (mostrar, total - mostrar)
}

/// O botão some na última página: o foco tem de ir para a lista.
pub fn esgota(escondidas: usize) -> bool {
    escondidas <= PAGINA
}

pub fn rotulo_mais(escondidas: usize) -> String {
    format!("Mostrar mais {}", escondidas.min(PAGINA))
}

/// "Linhagem" ou "Linhagem · N rodando".
pub fn titulo(rodando: usize) -> String {
    if rodando > 0 { format!("Linhagem · {rodando} rodando") } else { "Linhagem".to_owned() }
}
