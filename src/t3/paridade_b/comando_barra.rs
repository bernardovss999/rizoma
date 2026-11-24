//! Comando de barra durante o turno. Origem: packages/shared/src/composerTrigger.ts `isSlashCommand` e
//! apps/server/src/orchestration-v2/CommandPolicy.ts (T3 #40316): `/compact`, `/context`… mandados com um turno em
//! andamento esperam na fila em vez de entrar como orientação (steer), que trocava a tarefa pelo comando.

/// `isSlashCommand`: a mensagem inteira (sem anexos) é `/nome` seguido de espaço ou do fim.
pub fn e_comando_de_barra(texto: &str, tem_anexos: bool) -> bool {
    if tem_anexos {
        return false;
    }
    let t = texto.trim();
    let Some(resto) = t.strip_prefix('/') else { return false };
    let nome: String = resto.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':' || *c == '-').collect();
    !nome.is_empty() && resto[nome.len()..].chars().next().is_none_or(char::is_whitespace)
}
