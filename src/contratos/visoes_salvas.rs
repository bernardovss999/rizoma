//! Visões salvas (`packages/client-runtime/src/savedViews.ts`): nome obrigatório, até 80 caracteres e sem repetir.

pub const SAVED_VIEW_NAME_MAX_LENGTH: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedViewIdentity {
    pub id: String,
    pub name: String,
}

impl SavedViewIdentity {
    /// O schema exige id e nome não vazios e nome com até 80 caracteres.
    pub fn valida(&self) -> bool {
        !self.id.is_empty() && !self.name.is_empty() && self.name.encode_utf16().count() <= SAVED_VIEW_NAME_MAX_LENGTH
    }
}

/// Erro de nome mostrado ao salvar ou renomear uma visão; `None` quando o nome serve.
pub fn saved_view_name_error(nome: &str, visoes: &[SavedViewIdentity], editando: Option<&str>) -> Option<String> {
    let aparado = nome.trim();
    if aparado.is_empty() {
        return Some("Dê um nome a esta visão.".into());
    }
    if aparado.encode_utf16().count() > SAVED_VIEW_NAME_MAX_LENGTH {
        return Some(format!("Use até {SAVED_VIEW_NAME_MAX_LENGTH} caracteres."));
    }
    let repetido = visoes
        .iter()
        .any(|v| Some(v.id.as_str()) != editando && v.name.to_lowercase() == aparado.to_lowercase());
    repetido.then(|| "Já existe uma visão com este nome.".into())
}
