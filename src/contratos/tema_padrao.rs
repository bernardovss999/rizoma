//! Adoção do tema padrão do ambiente, uma vez por geração. Espelha `useDefaultTheme.ts`.

pub fn default_theme_generation(theme: &str, set_at: &str) -> String {
    if set_at.is_empty() { theme.to_owned() } else { format!("{theme}@{set_at}") }
}

pub struct DefaultThemeInput<'a> {
    pub environment_id: Option<&'a str>,
    pub default_theme: &'a str,
    pub default_theme_set_at: &'a str,
    pub applied_generation: Option<&'a str>,
    pub resolves: bool,
}

pub fn default_theme_to_apply(input: &DefaultThemeInput) -> Option<String> {
    input.environment_id?;
    if input.default_theme.is_empty() && input.default_theme_set_at.is_empty() {
        return None;
    }
    let generation = default_theme_generation(input.default_theme, input.default_theme_set_at);
    if input.applied_generation == Some(generation.as_str()) || !input.resolves {
        return None;
    }
    Some(generation)
}

/// Tema de uma aparência só define o próprio modo, salvo modo escolhido junto ou depois dele.
pub fn theme_sets_own_mode(default_theme_set_at: &str, default_appearance: &str, default_appearance_set_at: &str) -> bool {
    default_appearance.is_empty() || default_appearance_set_at < default_theme_set_at
}
