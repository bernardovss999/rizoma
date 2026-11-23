//! Alvos de consulta do estado do cliente do T3, no app local (sem ambiente remoto):
//! - `packages/client-runtime/src/state/composerPathSearch.ts` (entrada e alvo da busca de caminho do compositor);
//! - `packages/client-runtime/src/state/vcsRef.ts` (alvo da lista de refs);
//! - `packages/client-runtime/src/state/vcsCommandScheduler.ts` (comandos de VCS em série por pasta).

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoEntrada {
    File,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposerPathSearchEntry {
    pub path: String,
    pub kind: TipoEntrada,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ComposerPathSearchTarget {
    pub cwd: Option<String>,
    pub query: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VcsRefTarget {
    pub cwd: Option<String>,
    pub query: Option<String>,
}

/// Chave de concorrência: comandos de VCS na mesma pasta rodam em série; pastas diferentes, em paralelo.
/// No T3 a chave é `JSON.stringify([environmentId, cwd])`; aqui o ambiente é sempre o local.
pub fn vcs_command_key(cwd: &str) -> String {
    serde_json::json!(["local", cwd]).to_string()
}

/// Fila em série por chave, como o `createAtomCommandScheduler` em modo `serial`.
#[derive(Debug, Default)]
pub struct AgendadorSerial {
    ocupadas: std::collections::HashSet<String>,
    fila: std::collections::VecDeque<(String, u64)>,
}

impl AgendadorSerial {
    /// Pede para rodar o comando `id` na chave; devolve `true` se pode começar já.
    pub fn pedir(&mut self, chave: &str, id: u64) -> bool {
        if self.ocupadas.insert(chave.to_string()) {
            true
        } else {
            self.fila.push_back((chave.to_string(), id));
            false
        }
    }

    /// Termina o comando da chave e devolve o próximo id da mesma chave, se houver.
    pub fn terminar(&mut self, chave: &str) -> Option<u64> {
        if let Some(pos) = self.fila.iter().position(|(k, _)| k == chave) {
            return self.fila.remove(pos).map(|(_, id)| id);
        }
        self.ocupadas.remove(chave);
        None
    }
}
