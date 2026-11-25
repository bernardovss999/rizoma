//! Largura de painel redimensionável e arrasto de borda. Espelha `useResizableWidth.ts` e `useResizeDrag.ts`.

#[derive(Clone, Copy, Debug)]
pub struct ResizableWidth {
    pub default_width: f32,
    pub min_width: f32,
    pub max_width: f32,
}

impl ResizableWidth {
    /// Valor não finito volta ao padrão; o resto fica entre mínimo e máximo.
    pub fn clamp(&self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.default_width;
        }
        value.min(self.max_width).max(self.min_width)
    }

    /// Sem largura guardada usa o padrão atual; a guardada passa pelos limites atuais.
    pub fn resolve(&self, stored: Option<f32>) -> f32 {
        self.clamp(stored.unwrap_or(self.default_width))
    }
}

