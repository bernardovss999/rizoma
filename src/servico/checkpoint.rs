//! Restaurar arquivos só é seguro numa worktree isolada.
//! Origem: `apps/server/src/orchestration-v2/CheckpointRestoreSafety.ts`.

pub const MENSAGEM_PASTA_COMPARTILHADA: &str = "Restaurar arquivos exige uma worktree isolada. Esta pasta pode ter mudanças de outra conversa ou de um chat lateral. Rebobine a conversa sem restaurar arquivos, ou apague os chats laterais que não precisa mais.";

/// `true` quando `filho` é `pai` ou está dentro dele. Os caminhos já devem estar normalizados
/// com `/` e sem `.` nem `..`.
pub fn contem(pai: &str, filho: &str) -> bool {
    let pai = barra(pai);
    let filho = barra(filho);
    filho == pai || filho.starts_with(&(pai.clone() + "/"))
}

fn barra(caminho: &str) -> String {
    let mut s = caminho.replace('\\', "/");
    while s.ends_with('/') && s.len() > 1 {
        s.pop();
    }
    s
}

#[derive(Clone, Debug)]
pub struct OutraConversa<'a> {
    pub id: &'a str,
    pub apagada: bool,
    pub pasta: Option<&'a str>,
    pub pastas_de_checkpoint: &'a [&'a str],
    pub sessoes_vivas: &'a [&'a str],
    pub chat_lateral_ocioso_sem_toque: bool,
}

/// A restauração é isolada quando a conversa tem worktree, o ponto está nela e nenhuma outra
/// conversa viva cobre a mesma pasta. Chat lateral ocioso que só respondeu pergunta não conta.
pub fn restauracao_isolada(worktree: Option<&str>, pasta_do_ponto: &str, outras: &[OutraConversa<'_>]) -> bool {
    let Some(worktree) = worktree else { return false };
    if !mesmo(worktree, pasta_do_ponto) {
        return false;
    }
    let cwd = barra(pasta_do_ponto);
    for outra in outras {
        if outra.apagada || outra.chat_lateral_ocioso_sem_toque {
            continue;
        }
        let mut caminhos = Vec::new();
        if let Some(pasta) = outra.pasta {
            caminhos.push(barra(pasta));
        }
        caminhos.extend(outra.pastas_de_checkpoint.iter().map(|p| barra(p)));
        caminhos.extend(outra.sessoes_vivas.iter().map(|p| barra(p)));
        if caminhos.iter().any(|c| contem(&cwd, c) || contem(c, &cwd)) {
            return false;
        }
    }
    true
}

fn mesmo(a: &str, b: &str) -> bool {
    barra(a) == barra(b)
}
