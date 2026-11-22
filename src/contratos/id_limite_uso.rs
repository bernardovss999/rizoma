//! Marca de origem do limite de uso (`usageLimitSourceId.ts`). Qualquer texto.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimitSourceId(pub String);

impl UsageLimitSourceId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}
