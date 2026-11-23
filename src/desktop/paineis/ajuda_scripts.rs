//! `useT3ProjectFileScripts` do T3 na aba Scripts: os scripts compartilhados do `t3.json` da raiz do projeto vêm
//! primeiro (com o ícone do arquivo), antes dos detectados em `package.json`/`Cargo.toml` e dos próprios.
//! O estado segue `useT3ProjectFileState`: ausente não mostra nada, inválido mostra um aviso.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useT3ProjectFileScripts.ts).

use crate::contratos::projeto_t3::{self, Estado};
use std::path::Path;

/// Texto do aviso quando o `t3.json` existe mas não passa no esquema.
pub(in crate::desktop) const AVISO_INVALIDO: &str = "t3.json inválido: os scripts compartilhados não foram lidos.";

/// Um script do `t3.json` pronto para a aba: nome, comando e o ícone do arquivo (`play` quando não vem).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct ScriptDoProjeto {
    pub nome: String,
    pub comando: String,
    pub icone: String,
}

/// Os scripts do `t3.json` de `cwd` e, se o arquivo for inválido, o aviso.
pub(in crate::desktop) fn scripts_do_t3(cwd: &Path) -> (Vec<ScriptDoProjeto>, Option<&'static str>) {
    let pasta = (!cwd.as_os_str().is_empty()).then_some(cwd);
    match projeto_t3::estado_da_pasta(pasta) {
        Estado::Invalido => (Vec::new(), Some(AVISO_INVALIDO)),
        estado => (
            estado.scripts().iter().map(|s| ScriptDoProjeto { nome: s.name.clone(), comando: s.command.clone(), icone: s.icone().to_owned() }).collect(),
            None,
        ),
    }
}
