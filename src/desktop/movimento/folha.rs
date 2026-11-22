//! Virar a página (a história do app, `HISTORIA.md`): trocar de tela é a mesma folha com outro capítulo, nunca outra
//! tela. O conteúdo novo entra com fade, sobe uns pixels e desliza um pouco na direção da leitura: indo para um
//! capítulo adiante, vem da direita; voltando, da esquerda. Cabeçalho, rodapé e barra lateral não se mexem (são a
//! folha). Na conversa, trocar de thread vira a página do mesmo jeito.

use super::curvas::sai;
use super::reduzido;
use crate::desktop::Page;
use eframe::egui::{Context, Id, Ui, UiBuilder, vec2};

/// Duração da virada (s).
pub const VIRADA: f32 = 0.42;
/// Deslocamento lateral no começo da virada (px).
pub const DESLOCAMENTO: f32 = 14.0;
/// Quanto o conteúdo sobe ao assentar (px).
pub const SUBIDA: f32 = 6.0;

/// Como a folha está agora: opacidade e deslocamento do conteúdo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Folha {
    pub alfa: f32,
    pub dx: f32,
    pub dy: f32,
}

impl Folha {
    pub const ASSENTADA: Folha = Folha { alfa: 1.0, dx: 0.0, dy: 0.0 };
}

#[derive(Clone, Copy, Debug)]
struct Virada {
    inicio: f64,
    /// +1 adiante (vem da direita), -1 voltando (vem da esquerda).
    direcao: f32,
}

/// O capítulo de cada tela, na ordem da história (`HISTORIA.md`): I a semente (Início e conversa), IV a rede (bots e
/// grafo), V as mãos (automações), VI o portal (uso), VII o arquivo (memória). As Configurações ficam depois do fim.
pub fn capitulo(pagina: Page) -> u8 {
    match pagina {
        Page::Home => 1,
        Page::Graph => 4,
        Page::Auto => 5,
        Page::Apps => 6,
        Page::Memory => 7,
        Page::Settings => 10,
    }
}

fn chave_geral() -> Id {
    Id::new("rizoma-folha")
}

/// A tela mudou de `de` para `para` (capítulos): começa a virada.
pub fn virar(ctx: &Context, de: u8, para: u8) {
    if de == para || reduzido(ctx) {
        return;
    }
    let inicio = ctx.input(|i| i.time);
    let direcao = if para > de { 1.0 } else { -1.0 };
    ctx.data_mut(|d| d.insert_temp(chave_geral(), Virada { inicio, direcao }));
    ctx.request_repaint();
}

/// A folha da tela inteira (páginas).
pub fn folha(ctx: &Context) -> Folha {
    folha_de(ctx, chave_geral())
}

/// A folha de uma área cujo conteúdo troca por `chave` (a conversa aberta): quando a chave muda, vira para a frente.
pub fn folha_por_chave(ctx: &Context, id: Id, chave: u64) -> Folha {
    let id_chave = id.with("chave");
    let antes: Option<u64> = ctx.data(|d| d.get_temp(id_chave));
    if antes != Some(chave) {
        let inicio = ctx.input(|i| i.time);
        ctx.data_mut(|d| {
            d.insert_temp(id_chave, chave);
            if antes.is_some() {
                d.insert_temp(id, Virada { inicio, direcao: 1.0 });
            }
        });
    }
    folha_de(ctx, id)
}

fn folha_de(ctx: &Context, id: Id) -> Folha {
    if reduzido(ctx) {
        return Folha::ASSENTADA;
    }
    let Some(virada) = ctx.data(|d| d.get_temp::<Virada>(id)) else { return Folha::ASSENTADA };
    let t = ((ctx.input(|i| i.time) - virada.inicio) as f32 / VIRADA).clamp(0.0, 1.0);
    if t >= 1.0 {
        return Folha::ASSENTADA;
    }
    ctx.request_repaint();
    let k = sai(t);
    // A tinta aparece um pouco antes de a folha parar de deslizar.
    Folha { alfa: sai((t * 1.4).min(1.0)), dx: virada.direcao * DESLOCAMENTO * (1.0 - k), dy: SUBIDA * (1.0 - k) }
}

/// Desenha `add` deslocado `dx` na horizontal, sem mudar a largura de nada: o filho tem o tamanho do espaço livre e o
/// pai reserva o lugar de repouso (o deslocamento não alarga a página).
pub fn deslocar<R>(ui: &mut Ui, dx: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let livre = ui.available_rect_before_wrap();
    let mut filho = ui.new_child(UiBuilder::new().max_rect(livre.translate(vec2(dx, 0.0))).layout(*ui.layout()));
    let inner = add(&mut filho);
    ui.advance_cursor_after_rect(filho.min_rect().translate(vec2(-dx, 0.0)));
    inner
}
