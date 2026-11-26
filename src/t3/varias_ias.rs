//! "Perguntar a várias IAs": o mesmo pedido vai em paralelo para 2 ou 3 agentes, uma conversa por agente, ligadas
//! por um grupo. A conversa mostra abas com as respostas de cada um e "Continuar com esta" arquiva as outras.
//!
//! Adaptado do t3code (relações entre threads e trabalho paralelo: `apps/web/src/components/chat/
//! ThreadRelationshipsControl.tsx`, `ThreadLineageWorkflowRow.tsx`), Copyright (c) 2026 T3 Tools Inc., MIT.
//! No Rizoma tudo roda dentro do app (cada conversa no executor local de turnos), sem servidor.

pub const MAX: usize = 3;

/// Liga ou desliga um destino na escolha, com no máximo `MAX`. Devolve se mudou.
pub fn toggle(selected: &mut Vec<String>, label: &str) -> bool {
    if let Some(at) = selected.iter().position(|s| s == label) {
        selected.remove(at);
        return true;
    }
    if selected.len() >= MAX {
        return false;
    }
    selected.push(label.to_owned());
    true
}

/// Só vale com dois ou mais destinos ainda instalados, na ordem escolhida.
pub fn targets(selected: &[String], available: &[String]) -> Vec<String> {
    let list: Vec<String> = selected.iter().filter(|s| available.contains(s)).take(MAX).cloned().collect();
    if list.len() >= 2 { list } else { Vec::new() }
}

/// As conversas do grupo, na ordem em que foram criadas.
pub fn members<T>(threads: &[T], group: &str, group_of: impl Fn(&T) -> &str) -> Vec<usize> {
    if group.is_empty() {
        return Vec::new();
    }
    threads.iter().enumerate().filter(|(_, t)| group_of(t) == group).map(|(i, _)| i).collect()
}

/// O rótulo do botão no compositor (v0.2.2: "Várias IAs · 3", como no vídeo).
pub fn button_label(selected: usize) -> String {
    if selected >= 2 { format!("Várias IAs · {selected}") } else { "Várias IAs".into() }
}

pub fn new_group(nanos: u128) -> String {
    format!("g{nanos}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escolhe_no_maximo_tres_e_desliga_no_segundo_clique() {
        let mut s = Vec::new();
        for label in ["Claude Code", "Codex CLI", "Grok CLI", "OpenCode CLI"] {
            toggle(&mut s, label);
        }
        assert_eq!(s, ["Claude Code", "Codex CLI", "Grok CLI"]);
        assert!(toggle(&mut s, "Codex CLI"));
        assert_eq!(s, ["Claude Code", "Grok CLI"]);
    }

    #[test]
    fn so_vale_com_dois_destinos_instalados() {
        let available = vec!["Claude Code".to_string(), "Codex CLI".to_string()];
        assert!(targets(&["Claude Code".into()], &available).is_empty());
        assert!(targets(&["Claude Code".into(), "Sumiu".into()], &available).is_empty());
        assert_eq!(targets(&["Codex CLI".into(), "Claude Code".into()], &available), ["Codex CLI", "Claude Code"]);
    }

    #[test]
    fn membros_do_grupo_em_ordem() {
        let threads = ["g1", "", "g1", "g2"];
        assert_eq!(members(&threads, "g1", |t| t), vec![0, 2]);
        assert!(members(&threads, "", |t| t).is_empty());
        assert_eq!(button_label(0), "Várias IAs");
        // v0.2.2: o rótulo do vídeo ("Várias IAs · 3").
        assert_eq!(button_label(3), "Várias IAs · 3");
    }
}
