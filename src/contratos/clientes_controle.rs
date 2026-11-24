//! Lado cliente do registro de controle de código: `sourceControlClients`, a entrada de link de
//! pedido de mudança (`pullRequestLinkInput`) e o alvo de um link de issue (`issueLinks`).
//!
//! Portions adapted from t3code (`packages/client-runtime/src/sourceControlClients.ts`,
//! `pullRequestLinkInput.ts` e `issueLinks.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::issues::{parse_linear_url, LINEAR_HOST};
use std::sync::OnceLock;

// ---------------------------------------------------------------------------------------------
// pullRequestLinkInput
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// issueLinks
// ---------------------------------------------------------------------------------------------

