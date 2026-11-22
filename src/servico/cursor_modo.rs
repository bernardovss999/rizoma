//! Como o Cursor traduz o modo de execução em auto-revisão e sandbox.
//! Origem: `packages/provider-cursor/src/server/adapter.ts` (`cursorRuntimeAgentPolicy`).

use crate::contratos::comandos::RuntimeMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Politica {
    pub auto_revisao: bool,
    pub sandbox: bool,
}

pub fn politica(modo: RuntimeMode, windows: bool, aprovacao: Option<&str>, sandbox: Option<&str>) -> Politica {
    let auto_revisao = match aprovacao {
        None => matches!(modo, RuntimeMode::ApprovalRequired | RuntimeMode::Auto),
        Some(valor) => valor != "never",
    };
    let sandbox = match sandbox {
        None => modo != RuntimeMode::FullAccess && !(windows && auto_revisao),
        Some(tipo) => tipo != "dangerFullAccess",
    };
    Politica { auto_revisao, sandbox }
}
