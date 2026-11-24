//! Registro dos hosts de controle de código do T3: o que cliente e servidor sabem de cada forja.
//!
//! Portions adapted from t3code (`packages/source-control-core/src/shared/definition.ts`,
//! `packages/source-control-definitions/src/registry.ts` e `packages/source-control-*/src/shared/definition.ts`),
//! Copyright (c) 2026 T3 Tools Inc., MIT.
//!
//! As sete definições embutidas (GitHub, Cursor Origin, GitLab, GitCafe, Forgejo, Bitbucket e
//! Azure DevOps) e o host desconhecido, com as mesmas rotas de URL, a mesma ordem de reivindicação
//! de links e a mesma ordem de reconhecimento de remotos. As regex do T3 viraram casadores manuais
//! (o projeto não tem crate de regex). Ficam de fora os ícones SVG, os esquemas de configuração do
//! servidor, os autolinks de referência e as URLs de mídia (precisam do servidor que busca a mídia).



// ---------------------------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// Ajudantes de URL (o `URL` do JS sobre `contratos::url`)
// ---------------------------------------------------------------------------------------------

macro_rules! rota {
    ($repo:expr, [$($m:expr),*], $valor:expr, $livre:expr, $guloso:expr, $ci:expr) => {
        Rota { repo: $repo, marca: &[$($m),*], valor: $valor, fim_livre: $livre, guloso: $guloso, ci: $ci }
    };
}

// ---------------------------------------------------------------------------------------------
// shared/git: chave do remoto
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// Casadores das referências de pedido (as regex `CHANGE_REQUEST_REFERENCE`)
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// Hosts
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// Registro
// ---------------------------------------------------------------------------------------------

