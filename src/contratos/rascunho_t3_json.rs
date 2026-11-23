//! A conversa nova abre sem esperar o `t3.json` (`useHandleNewThread.ts`, T3 #41070): o rascunho aparece na hora com
//! o modo provisório (local) e o `defaultThreadEnvMode` do arquivo chega depois, a menos que a pessoa já tenha
//! escolhido outro espaço de trabalho; um envio antes disso espera a leitura (`readPendingWorkspaceDefault`).

use std::path::Path;

/// `defaultThreadEnvMode` do `t3.json` da pasta (`local` ou `worktree`); sem arquivo, inválido ou sem o campo, `None`.
pub fn modo_do_t3_json(cwd: &Path) -> Option<String> {
    let bruto = std::fs::read_to_string(cwd.join("t3.json")).ok()?;
    let lido = crate::contratos::arquivo_t3::parse_t3_project_file(&bruto)?;
    lido.get("defaultThreadEnvMode")?.as_str().map(str::to_owned)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Provisorio {
    geracao: u64,
    cwd: String,
    worktree_inicial: bool,
}

/// A leitura do `t3.json` do rascunho aberto, se ainda não terminou.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pendente {
    geracao: u64,
    aberto: Option<Provisorio>,
    /// Um envio esperou a leitura: recomeça quando ela terminar.
    pub enviar_ao_concluir: bool,
}

impl Pendente {
    /// Um rascunho novo em `cwd`, com o modo provisório já na tela. Devolve o número desta leitura.
    pub fn abrir(&mut self, cwd: &str, worktree_inicial: bool) -> u64 {
        self.geracao += 1;
        self.enviar_ao_concluir = false;
        self.aberto = Some(Provisorio { geracao: self.geracao, cwd: cwd.to_owned(), worktree_inicial });
        self.geracao
    }

    /// `keepsProvisionalWorkspace`: ainda é o mesmo rascunho, na mesma pasta, e ninguém mexeu no espaço de trabalho.
    fn mantem(&self, cwd: &str, worktree_atual: bool) -> bool {
        self.aberto.as_ref().is_some_and(|p| p.cwd == cwd && p.worktree_inicial == worktree_atual)
    }

    /// `readPendingWorkspaceDefault`: o envio deve esperar a leitura?
    pub fn aguardando(&self, cwd: &str, worktree_atual: bool) -> bool {
        self.mantem(cwd, worktree_atual)
    }

    /// Fim da leitura `geracao`. Devolve o valor de "usar worktree" a aplicar, só se o rascunho ainda for provisório
    /// e o arquivo pedir outro modo. Uma leitura superada (outro rascunho abriu) não faz nada.
    pub fn concluir(&mut self, geracao: u64, cwd: &str, worktree_atual: bool, modo: Option<&str>) -> Option<bool> {
        if self.aberto.as_ref().is_none_or(|p| p.geracao != geracao) {
            return None;
        }
        let mantem = self.mantem(cwd, worktree_atual);
        self.aberto = None;
        let do_arquivo = modo == Some("worktree");
        (mantem && do_arquivo != worktree_atual).then_some(do_arquivo)
    }

    /// A conversa saiu do rascunho (abriu outra, enviou): nada mais a aplicar.
    pub fn cancelar(&mut self) {
        self.aberto = None;
        self.enviar_ao_concluir = false;
    }
}
