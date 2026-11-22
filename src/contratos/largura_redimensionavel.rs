//! Largura de painel redimensionável e arrasto de borda. Espelha `useResizableWidth.ts` e `useResizeDrag.ts`.

pub const RESIZABLE_WIDTH_PROPERTY: &str = "--resizable-width";
/// Deslocamento a partir do qual o gesto conta como arrasto.
pub const DRAG_MOVED_THRESHOLD: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Right,
}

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

pub struct ResizeDrag {
    start_x: f32,
    start_width: f32,
    edge: Edge,
    min: f32,
    max: f32,
    pub moved: bool,
    pub width: f32,
}

impl ResizeDrag {
    pub fn begin(start_x: f32, start_width: f32, edge: Edge, min: f32, max: f32) -> Self {
        Self { start_x, start_width, edge, min, max, moved: false, width: start_width }
    }

    pub fn move_to(&mut self, x: f32) -> f32 {
        let sinal = if self.edge == Edge::Left { -1.0 } else { 1.0 };
        let delta = (x - self.start_x) * sinal;
        if delta.abs() > DRAG_MOVED_THRESHOLD {
            self.moved = true;
        }
        self.width = (self.start_width + delta).min(self.max).max(self.min);
        self.width
    }

    /// Limites mudam no meio do arrasto (barra lateral abre, janela estreita): reaplica a posição.
    pub fn refresh(&mut self, x: f32, min: f32, max: f32) -> f32 {
        self.min = min;
        self.max = max;
        self.move_to(x)
    }

    /// `Ok(largura)` a gravar quando houve arrasto; `Err(largura de partida)` a restaurar.
    pub fn finish(&self) -> Result<f32, f32> {
        if self.moved { Ok(self.width) } else { Err(self.start_width) }
    }
}
