//! Nome provisório de uma conversa criada sem título nem pedido.
//! Origem: `apps/server/src/orchestration-v2/placeholderThreadTitle.ts`.

pub fn placeholder(titulo_pai: &str, indice: usize) -> String {
    format!("{titulo_pai} thread {}", indice + 1)
}

pub fn eh_placeholder(titulo: &str) -> bool {
    let Some(resto) = titulo.rsplit_once(" thread ") else { return false };
    let n = resto.1;
    !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
}
