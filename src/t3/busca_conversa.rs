//! Busca na conversa (Ctrl+F) e rótulos de orientação (steer).
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (ThreadFindBar.tsx, useThreadFind*.ts, TimelineUserMessageRow.tsx).

/// Posições (índice da mensagem) cujo texto contém a consulta, sem distinguir maiúsculas. Consulta vazia não acha nada.
pub fn achados<'a>(textos: impl IntoIterator<Item = &'a str>, consulta: &str) -> Vec<usize> {
    let q = consulta.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    textos.into_iter().enumerate().filter(|(_, t)| t.to_lowercase().contains(&q)).map(|(i, _)| i).collect()
}

/// Avança (`+1`) ou volta (`-1`) entre os achados, dando a volta nas pontas. `atual` é a posição na lista de achados.
pub fn passo(atual: usize, total: usize, delta: i32) -> usize {
    if total == 0 {
        return 0;
    }
    ((atual as i64 + delta as i64).rem_euclid(total as i64)) as usize
}

/// "2 de 5" como a barra do T3; "Sem resultados" quando não acha.
pub fn rotulo_contagem(atual: usize, total: usize) -> String {
    if total == 0 { "Sem resultados".to_owned() } else { format!("{} de {}", atual + 1, total) }
}

/// Rótulo da orientação enviada no meio do turno: "Orientação · aguardando leitura" até o agente aceitar.
pub fn rotulo_orientacao(aceita: bool) -> &'static str {
    if aceita { "Conduziu o turno" } else { "Orientação · aguardando leitura" }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_sem_ligar_para_maiusculas() {
        assert_eq!(achados(["Olá Mundo", "nada", "mundo novo"], "MUNDO"), vec![0, 2]);
        assert!(achados(["a"], "  ").is_empty());
    }

    #[test]
    fn passo_da_a_volta() {
        assert_eq!(passo(2, 3, 1), 0);
        assert_eq!(passo(0, 3, -1), 2);
        assert_eq!(passo(0, 0, 1), 0);
    }

    #[test]
    fn contagem_e_rotulos() {
        assert_eq!(rotulo_contagem(1, 5), "2 de 5");
        assert_eq!(rotulo_contagem(0, 0), "Sem resultados");
        assert_eq!(rotulo_orientacao(true), "Conduziu o turno");
    }
}
