//! "Diagnosticar um problema" (o Triage do t3code, `docs/user/triage.md` e `.github/triage/PLAYBOOK.md`): abre uma
//! conversa nova, sem projeto, com o roteiro de investigação e os fatos desta máquina (versão, pasta de dados, logs).
//! O roteiro é texto fixo adaptado para o Rizoma; nada aqui chama modelo. O agente pergunta antes de aplicar uma
//! correção ou de publicar qualquer coisa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use std::path::Path;

/// Os arquivos que o Rizoma grava e que ajudam a diagnosticar, relativos à pasta de dados.
pub const LOG_FILES: [&str; 4] = ["falhas.log", "travamentos.log", "ai-memory.log", "harness-threads.json"];

/// Uma linha com tamanho e data de um arquivo, ou "não existe".
fn describe(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => format!("{} ({} bytes)", path.display(), meta.len()),
        Err(_) => format!("{} (não existe)", path.display()),
    }
}

/// O pedido que vai para o compositor. `data_dir` é a pasta de dados do Rizoma; `problem` é o que a pessoa já
/// escreveu (pode estar vazio: o agente então pergunta).
pub fn prompt(version: &str, data_dir: &Path, problem: &str) -> String {
    let mut files = String::new();
    for name in LOG_FILES {
        files.push_str(&format!("- {}\n", describe(&data_dir.join(name))));
    }
    let relato = if problem.trim().is_empty() {
        "A pessoa ainda não descreveu o problema: sua primeira mensagem pergunta o que deu errado, nas palavras dela.".to_owned()
    } else {
        format!("O que a pessoa relatou:\n{}", problem.trim())
    };
    format!(
        "Você é o suporte técnico do Rizoma (app desktop em Rust, egui) e está numa sessão no computador de quem usa. \
Descubra o que deu errado, destrave a pessoa se puder e, se valer a pena, ajude a escrever uma boa issue.\n\n\
## Fatos desta máquina\n\
- Versão do Rizoma: {version}\n\
- Sistema: {os}\n\
- Pasta de dados: {data}\n\
Arquivos úteis:\n{files}\n\
## Roteiro\n\
1. {relato}\n\
2. Leia `falhas.log` (pânicos, com a mensagem e o local) e `travamentos.log` (a etapa em curso quando a janela ficou mais de 2 s parada). As últimas entradas são as que importam.\n\
3. Pergunte em qual versão, aparelho e tela o problema aconteceu antes de supor; se não souberem, diga que a versão é desconhecida. Não chute.\n\
4. Investigue: relacione cada linha de log e cada mensagem de erro com o código. Diagnóstico com base no código vale mais que palpite.\n\
5. Procure se o problema já é conhecido (issues do repositório e o histórico de versões no README).\n\
6. Explique a causa provável, o que a pessoa pode fazer agora e o que é preciso mudar no código.\n\n\
## Regras\n\
- Pergunte antes de aplicar qualquer correção e antes de publicar qualquer coisa (issue, comentário, push).\n\
- Não leia nem copie arquivos de credencial (`.credentials.json`, `auth.json`, `.env`). Tire dados pessoais antes de colar um log numa issue.\n\
- Se pedir para reiniciar o Rizoma, dê os passos; não reinicie você mesmo.\n\
- Responda em português do Brasil.",
        os = std::env::consts::OS,
        data = data_dir.display(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roteiro_traz_versao_pasta_e_logs_e_pergunta_quando_nao_ha_relato() {
        let dir = std::env::temp_dir().join(format!("rizoma-triage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("falhas.log"), "panico").unwrap();
        let text = prompt("0.0.13", &dir, "   ");
        assert!(text.contains("Versão do Rizoma: 0.0.13"));
        assert!(text.contains("falhas.log") && text.contains("(6 bytes)"));
        assert!(text.contains("travamentos.log") && text.contains("(não existe)"));
        assert!(text.contains("ainda não descreveu o problema"));
        assert!(text.contains("Pergunte antes de aplicar qualquer correção"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn relato_da_pessoa_entra_no_roteiro() {
        let text = prompt("0.0.13", Path::new("C:/dados"), "A janela congela ao abrir a conversa");
        assert!(text.contains("O que a pessoa relatou:\nA janela congela ao abrir a conversa"));
        assert!(!text.contains("ainda não descreveu"));
    }
}
