//! Resumo agrupado de passos e banner de erro da conversa.
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (TimelineWorkGroupRows.logic.ts, ThreadErrorBanner.tsx).

use super::timeline::StepKind;

fn plural(n: usize, um: &str, varios: &str) -> String {
    if n == 1 { format!("1 {um}") } else { format!("{n} {varios}") }
}

/// "Leu 4 arquivos, rodou 2 comandos": uma frase por categoria, na ordem em que aparecem; anotações não contam.
pub fn resumo_agrupado(kinds: &[StepKind]) -> String {
    let ordem = [StepKind::Read, StepKind::Search, StepKind::Edit, StepKind::Command, StepKind::Web, StepKind::Delegate, StepKind::Plan, StepKind::Denied, StepKind::Other];
    let mut partes: Vec<String> = Vec::new();
    for kind in ordem {
        let n = kinds.iter().filter(|k| **k == kind).count();
        if n == 0 {
            continue;
        }
        partes.push(match kind {
            StepKind::Read => format!("leu {}", plural(n, "arquivo", "arquivos")),
            StepKind::Search => format!("fez {}", plural(n, "busca", "buscas")),
            StepKind::Edit => format!("editou {}", plural(n, "arquivo", "arquivos")),
            StepKind::Command => format!("rodou {}", plural(n, "comando", "comandos")),
            StepKind::Web => format!("consultou {}", plural(n, "página", "páginas")),
            StepKind::Delegate => format!("delegou {}", plural(n, "tarefa", "tarefas")),
            StepKind::Plan => "atualizou as tarefas".to_owned(),
            StepKind::Denied => format!("{}", plural(n, "ação negada", "ações negadas")),
            _ => format!("usou {}", plural(n, "ferramenta", "ferramentas")),
        });
    }
    let mut texto = partes.join(", ");
    if let Some(primeira) = texto.chars().next() {
        texto.replace_range(..primeira.len_utf8(), &primeira.to_uppercase().to_string());
    }
    texto
}

/// O erro que o turno anexou ao texto ("Erro: ..." depois do último parágrafo): devolve (texto sem o erro, mensagem).
pub fn separar_erro(texto: &str) -> (&str, Option<&str>) {
    match texto.rfind("Erro: ") {
        Some(0) => ("", Some(texto[6..].trim())),
        Some(i) if texto[..i].ends_with("\n\n") => (texto[..i].trim_end(), Some(texto[i + 6..].trim())),
        _ => (texto, None),
    }
}

/// Texto do botão de copiar do pedido do usuário no T3 (`MessageCopyButton`): o pedido como foi escrito.
pub fn texto_para_copiar(texto: &str) -> &str {
    texto.trim_end()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn agrupa_por_categoria() {
        let k = [StepKind::Read, StepKind::Read, StepKind::Command, StepKind::Read, StepKind::Note, StepKind::Command];
        assert_eq!(resumo_agrupado(&k), "Leu 3 arquivos, rodou 2 comandos");
        assert_eq!(resumo_agrupado(&[StepKind::Edit]), "Editou 1 arquivo");
        assert_eq!(resumo_agrupado(&[StepKind::Note]), "");
    }

    #[test]
    fn separa_o_erro_do_fim() {
        assert_eq!(separar_erro("ok\n\nErro: falhou"), ("ok", Some("falhou")));
        assert_eq!(separar_erro("Erro: só isso"), ("", Some("só isso")));
        assert_eq!(separar_erro("fale sobre o Erro: x"), ("fale sobre o Erro: x", None));
    }
}
