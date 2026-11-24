//! Junta pedaços de texto do provedor antes de emitir, para não redesenhar a cada token.
//! Origem: `apps/server/src/orchestration-v2/Adapters/ProviderTextDeltaCoalescer.ts`.

use std::collections::BTreeMap;

