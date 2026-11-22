//! Campo que só grava ao perder o foco. Espelha `useCommitOnBlur.ts`.

pub struct CommitOnBlur {
    draft: Option<String>,
    value_on_focus: String,
}

impl CommitOnBlur {
    pub fn new(value: &str) -> Self {
        Self { draft: None, value_on_focus: value.to_owned() }
    }

    pub fn value<'a>(&'a self, value: &'a str) -> &'a str {
        self.draft.as_deref().unwrap_or(value)
    }

    pub fn on_focus(&mut self, value: &str) {
        self.value_on_focus = value.to_owned();
        self.draft = Some(value.to_owned());
    }

    pub fn on_change(&mut self, value: &str, next: &str, normalize: Option<&dyn Fn(&str, &str) -> String>) {
        let previous = self.draft.as_deref().unwrap_or(value);
        self.draft = Some(match normalize {
            Some(f) => f(previous, next),
            None => next.to_owned(),
        });
    }

    /// Texto a gravar: só se mudou desde o foco e difere do valor atual.
    pub fn on_blur(&mut self, value: &str) -> Option<String> {
        let next = self.draft.take().unwrap_or_else(|| value.to_owned());
        (next != self.value_on_focus && next != value).then_some(next)
    }
}

/// Enter confirma (tira o foco), exceto durante composição de IME (keyCode 229).
pub fn enter_commits(key: &str, is_composing: bool, key_code: u32) -> bool {
    !(is_composing || key_code == 229) && key == "Enter"
}
