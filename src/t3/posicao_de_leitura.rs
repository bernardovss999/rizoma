//! T3 #41184 (`preserveReadingPosition.ts`): quando um painel lateral abre, fecha ou muda de largura, a coluna
//! da conversa muda de largura e o texto quebra em outras linhas. A conversa guarda onde estava a leitura (a
//! mensagem no topo da área e a fração dela já passada) e, na largura nova, volta a esse mesmo ponto.
//! Grudada no fim, continua no fim (o `stick_to_bottom` cuida).

/// O que o quadro anterior viu: a largura da coluna, a mensagem no topo e a fração dela acima do topo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ancora {
    pub largura: f32,
    pub mensagem: usize,
    pub fracao: f32,
    pub no_fim: bool,
}

/// A mensagem `at` começa em `y` e tem `altura`; com o topo visível em `topo`, ela é a âncora se cruza o topo.
pub fn capturar(largura: f32, at: usize, y: f32, altura: f32, topo: f32, no_fim: bool) -> Option<Ancora> {
    (y + altura > topo && y <= topo + 1.0).then(|| Ancora { largura, mensagem: at, fracao: ((topo - y) / altura.max(1.0)).clamp(0.0, 1.0), no_fim })
}

/// Na largura nova, o deslocamento que põe a mesma leitura no topo (`None` se nada mudou ou se estava no fim).
pub fn restaurar(antes: &Ancora, largura: f32, at: usize, y: f32, altura: f32) -> Option<f32> {
    ((antes.largura - largura).abs() > 0.5 && !antes.no_fim && antes.mensagem == at).then(|| (y + antes.fracao * altura).max(0.0))
}
