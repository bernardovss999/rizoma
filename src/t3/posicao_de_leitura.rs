//! T3 #41184 (`preserveReadingPosition.ts`): quando um painel lateral abre, fecha ou muda de largura, a coluna
//! da conversa muda de largura e o texto quebra em outras linhas. A conversa guarda onde estava a leitura e, na
//! largura nova, volta a esse mesmo ponto. Grudada no fim, continua no fim (o `stick_to_bottom` cuida).
//!
//! Como o T3, a âncora é um ponto do texto perto do topo (de 24 a 64 px abaixo dele, de 8 em 8, para não cair no
//! espaço entre parágrafos): aqui, o bloco do Markdown (parágrafo, título, item, código) que cobre esse ponto e a
//! fração dele acima do ponto. Na largura nova, o mesmo bloco e a mesma fração voltam à mesma distância do topo.
//! Sem bloco à vista (bolha do pedido, passos), a âncora é a mensagem que cruza o topo e a fração dela.

use eframe::egui;

/// O que o quadro anterior viu: a largura da coluna, a mensagem e o bloco ancorados, a fração dele acima do ponto
/// e a distância do ponto ao topo da área.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ancora {
    pub largura: f32,
    pub mensagem: usize,
    pub fracao: f32,
    pub no_fim: bool,
    /// `None`: âncora na mensagem inteira (sem blocos de texto à vista).
    pub bloco: Option<usize>,
    pub recuo: f32,
}

/// A mensagem `at` começa em `y` e tem `altura`; com o topo visível em `topo`, ela é a âncora se cruza o topo.
pub fn capturar(largura: f32, at: usize, y: f32, altura: f32, topo: f32, no_fim: bool) -> Option<Ancora> {
    (y + altura > topo && y <= topo + 1.0).then(|| Ancora { largura, mensagem: at, fracao: ((topo - y) / altura.max(1.0)).clamp(0.0, 1.0), no_fim, bloco: None, recuo: 0.0 })
}

/// Na largura nova, o deslocamento que põe a mesma leitura no topo (`None` se nada mudou ou se estava no fim).
pub fn restaurar(antes: &Ancora, largura: f32, at: usize, y: f32, altura: f32) -> Option<f32> {
    ((antes.largura - largura).abs() > 0.5 && !antes.no_fim && antes.mensagem == at).then(|| (y + antes.fracao * altura - antes.recuo).max(0.0))
}

/// Os pontos procurados abaixo do topo (`preserveReadingPosition`: de min(24, h/2) até min(64, h), de 8 em 8).
pub fn recuos(altura_da_area: f32) -> impl Iterator<Item = f32> {
    let fim = 64.0_f32.min(altura_da_area);
    let mut r = 24.0_f32.min(altura_da_area / 2.0);
    std::iter::from_fn(move || {
        (r < fim).then(|| {
            let atual = r;
            r += 8.0;
            atual
        })
    })
}

/// `blocos`: (topo, base) de cada bloco da mensagem `at`, nas coordenadas do conteúdo. A âncora é o bloco mais
/// justo que cobre o primeiro ponto de [`recuos`] abaixo de `topo`.
pub fn capturar_no_bloco(largura: f32, at: usize, blocos: &[(f32, f32)], topo: f32, altura_da_area: f32) -> Option<Ancora> {
    recuos(altura_da_area).find_map(|recuo| {
        let y = topo + recuo;
        blocos
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| *a <= y && y < *b)
            .min_by(|(_, (a1, b1)), (_, (a2, b2))| (b1 - a1).total_cmp(&(b2 - a2)))
            .map(|(i, (a, b))| Ancora { largura, mensagem: at, fracao: ((y - a) / (b - a).max(1.0)).clamp(0.0, 1.0), no_fim: false, bloco: Some(i), recuo })
    })
}

/// Na largura nova, o deslocamento que põe o mesmo ponto do mesmo bloco à mesma distância do topo.
pub fn restaurar_no_bloco(antes: &Ancora, largura: f32, at: usize, blocos: &[(f32, f32)]) -> Option<f32> {
    if (antes.largura - largura).abs() <= 0.5 || antes.no_fim || antes.mensagem != at {
        return None;
    }
    let (a, b) = *blocos.get(antes.bloco?)?;
    Some((a + antes.fracao * (b - a) - antes.recuo).max(0.0))
}

fn id_coleta() -> egui::Id {
    egui::Id::new("posicao-de-leitura-blocos")
}

/// A linha do tempo abre a coleta antes de desenhar uma mensagem; o Markdown anota cada bloco desenhado.
pub fn abrir_coleta(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Vec<(f32, f32)>>>(id_coleta(), Some(Vec::new())));
}

/// Anota um bloco (em coordenadas da tela) se houver coleta aberta. Fora da conversa, não faz nada.
pub fn anotar_bloco(ctx: &egui::Context, topo: f32, base: f32) {
    ctx.data_mut(|d| {
        if let Some(blocos) = d.get_temp_mut_or_default::<Option<Vec<(f32, f32)>>>(id_coleta()) {
            blocos.push((topo, base));
        }
    });
}

/// Fecha a coleta e devolve os blocos anotados (em coordenadas da tela).
pub fn fechar_coleta(ctx: &egui::Context) -> Vec<(f32, f32)> {
    ctx.data_mut(|d| d.remove_temp::<Option<Vec<(f32, f32)>>>(id_coleta()).flatten().unwrap_or_default())
}
