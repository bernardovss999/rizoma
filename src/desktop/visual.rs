//! v0.2.2: os primitivos visuais do vídeo promocional (`ops/DESIGN-v022.md`), o único lugar onde se desenha a
//! linguagem nova: cartão que brilha no canto, segmentado com a pílula branca que desliza em mola, interruptor que
//! estica, barra fina, chips, botões redondos e em pílula, selo, campo, tecla, giro/✓ de estado, aviso (toast), logo
//! de provedor em cinza, logo R e o wordmark "rizoma.".
//!
//! As medidas são as do HTML/CSS que gerou o vídeo (`video-apresentacao/v2/index.html` e `cena.js`) divididas por 1,5
//! (o corpo de 21 px do vídeo é o de 14 px do app). As cores vêm de `tema::c_visual()` (escuro do vídeo e o claro
//! invertido). As molas são as de `cena.js` (`S(t, ω, ζ)`), integradas por `movimento::animar_mola`.
//!
//! Regra para as telas: nada de pílula, chip ou botão desenhado à mão fora daqui. Faltou um primitivo, peça em
//! `ops/fundacao/PEDIDOS.md`.

// Biblioteca de primitivos: o que nenhuma tela usa ainda fica disponível (ver a regra acima), por isso o `allow`.
#![allow(dead_code)]

use super::*;
use crate::ecosystem::Logo;
use crate::tema::{Visual, c_visual};
use eframe::egui::{Id, Mesh, Painter, Pos2, Response, Shape, TextureHandle, TextureOptions, epaint::Vertex};

mod aviso;
mod cartao;
mod chips_botoes;
mod interruptor_barra;
mod logos;
mod numeros_listas;
mod segmentado;
mod selo_campo_estado;
pub(in crate::desktop) use self::{aviso::*, cartao::*, chips_botoes::*, interruptor_barra::*, logos::*, numeros_listas::*, segmentado::*, selo_campo_estado::*};
// Explícito: `chip` também existe em `desktop` (vindo de `super::*`) e a glob sozinha ficaria ambígua.
pub(in crate::desktop) use self::chips_botoes::chip;

/// As medidas do vídeo, em px do app.
pub(in crate::desktop) mod medida {
    /// Raio do cartão.
    pub const CARTAO_RAIO: u8 = 18;
    /// Recuo interno do cartão: lados e alto.
    pub const CARTAO_RECUO_X: f32 = 28.0;
    pub const CARTAO_RECUO_Y: f32 = 24.0;
    /// Segmentado normal e compacto (barra de página).
    pub const SEGMENTADO: f32 = 40.0;
    pub const SEGMENTADO_COMPACTO: f32 = 32.0;
    /// Folga entre o trilho e a pílula branca.
    pub const SEGMENTADO_FOLGA: f32 = 3.0;
    /// Interruptor.
    pub const INTERRUPTOR_L: f32 = 50.0;
    pub const INTERRUPTOR_A: f32 = 28.0;
    pub const INTERRUPTOR_BOTAO: f32 = 22.0;
    /// Barra fina.
    pub const BARRA: f32 = 4.0;
    /// Chip e chip do agente.
    pub const CHIP: f32 = 32.0;
    pub const CHIP_AGENTE: f32 = 34.0;
    /// Logo de provedor no chip do agente e nas listas.
    pub const LOGO: f32 = 22.0;
    pub const LOGO_RAIO: u8 = 6;
    /// Botão redondo (compositor) e o do ditado.
    pub const REDONDO: f32 = 32.0;
    pub const REDONDO_DITADO: f32 = 30.0;
    /// Botão principal em pílula.
    pub const BOTAO: f32 = 38.0;
    /// Selo.
    pub const SELO: f32 = 26.0;
    /// Campo.
    pub const CAMPO: f32 = 38.0;
    pub const CAMPO_RAIO: u8 = 10;
    /// Tecla (kbd).
    pub const TECLA: f32 = 22.0;
    pub const TECLA_RAIO: u8 = 6;
    /// Aviso (toast).
    pub const AVISO: f32 = 64.0;
    /// Linha de lista em cartão.
    pub const LINHA: f32 = 46.0;
    /// Velocidade do giro, em graus por segundo.
    pub const GIRO_GRAUS_S: f32 = 420.0;
}

/// As molas de `cena.js` (ω em rad/s, ζ amortecimento).
mod molas {
    /// A borda que vai na frente corre…
    pub const FRENTE: (f32, f32) = (30.0, 0.86);
    /// …e a de trás segue (segmentado).
    pub const TRAS: (f32, f32) = (15.0, 0.92);
    /// A borda de trás do botão do interruptor (estica no meio do caminho).
    pub const TRAS_INTERRUPTOR: (f32, f32) = (14.0, 0.88);
    /// Cor do interruptor.
    pub const COR: (f32, f32) = (24.0, 1.0);
    /// Largura de chip que aparece (Várias IAs).
    pub const LARGURA: (f32, f32) = (20.0, 0.86);
}

fn medio(tamanho: f32) -> FontId {
    font(tamanho, "medio")
}
fn negrito(tamanho: f32) -> FontId {
    font(tamanho, "dm-bold")
}
fn normal(tamanho: f32) -> FontId {
    font(tamanho, "dm")
}
/// A fonte mono do app (código, cron, ramos, caminhos).
pub(in crate::desktop) fn mono(tamanho: f32) -> FontId {
    FontId::monospace(tamanho)
}

/// Raio de pílula para uma altura.
fn pilula(altura: f32) -> u8 {
    (altura / 2.0).round().min(255.0) as u8
}

/// Opacidade de controle desabilitado (`estado::DESABILITADO`) quando o `ui` está desabilitado.
fn alfa_do_ui(ui: &Ui) -> f32 {
    if ui.is_enabled() { 1.0 } else { estado::DESABILITADO }
}

fn galeria(ui: &Ui, texto: &str, fonte: FontId, cor: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(texto.to_owned(), fonte, cor)
}


/// A cor de uma página: as cores do vídeo do tema atual (atalho para as telas).
pub(in crate::desktop) fn cores() -> Visual {
    c_visual()
}

#[cfg(test)]
#[path = "../../tests/regression/campo-do-visual-sobrepoe-o-vizinho.rs"]
mod campo_do_visual_sobrepoe_o_vizinho;

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    /// Contexto com as fontes do app (as famílias `medio`, `dm-bold`, `space`).
    fn contexto() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx
    }

    fn quadro(f: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let ctx = contexto();
        let mut f = f;
        ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| f(ui));
        })
    }

    #[test]
    fn medidas_do_video_divididas_por_um_e_meio() {
        // `.seg` 60 → 40; `.tog` 76 × 42 → 50 × 28; `.chip` 48 → 32; `.btn-c` 48 → 32; `.kbd` 34 → 22; toast 96 → 64.
        assert_eq!(medida::SEGMENTADO, 40.0);
        assert_eq!((medida::INTERRUPTOR_L, medida::INTERRUPTOR_A), (50.0, 28.0));
        assert_eq!((medida::CHIP, medida::REDONDO, medida::TECLA, medida::AVISO), (32.0, 32.0, 22.0, 64.0));
        assert_eq!(medida::CARTAO_RAIO, 18);
        assert_eq!(pilula(40.0), 20, "pílula: raio = metade da altura");
    }

    #[test]
    fn segmentado_tem_itens_de_largura_igual_e_a_pilula_no_escolhido() {
        let mut trilho = Rect::NOTHING;
        let _ = quadro(|ui| {
            let antes = ui.cursor().min;
            segmentado(ui, "t", &["Manual", "Ao abrir o app", "Cron"], 2);
            trilho = Rect::from_min_max(antes, pos2(ui.min_rect().right(), antes.y + medida::SEGMENTADO));
        });
        assert!(trilho.width() > 3.0 * 80.0, "três itens com o rótulo mais largo: {}", trilho.width());
        // Sem movimento (contexto de teste), a pílula já está no alvo.
        let ctx = egui::Context::default();
        let (a, b) = bordas_da_pilula(&ctx, Id::new("x"), 2);
        assert_eq!((a, b), (2.0, 3.0));
    }

    #[test]
    fn interruptor_troca_e_avisa_mudanca() {
        let mut ligado = false;
        let ctx = contexto();
        let mut rect = Rect::NOTHING;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| rect = interruptor(ui, &mut ligado, "Modo rápido").rect);
        });
        assert_eq!(rect.size(), vec2(50.0, 28.0));
        let clique = |pressed| egui::Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let entrada = egui::RawInput { events: vec![egui::Event::PointerMoved(rect.center()), clique(true), clique(false)], ..Default::default() };
        let mut mudou = false;
        let _ = ctx.run(entrada, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| mudou = interruptor(ui, &mut ligado, "Modo rápido").changed());
        });
        assert!(ligado && mudou, "o clique liga e marca a mudança");
    }

    #[test]
    fn logos_em_cinza_e_pretos_invertidos() {
        let mut px = vec![232, 115, 76, 255, 0, 0, 0, 255];
        pixels_em_cinza(&mut px, false);
        assert!(px[0] == px[1] && px[1] == px[2], "laranja do Claude vira cinza");
        let mut preto = vec![0, 0, 0, 255];
        pixels_em_cinza(&mut preto, true);
        assert_eq!(&preto[..3], &[255, 255, 255], "logo preto (OpenAI) fica branco no escuro");
        for logo in [Logo::Claude, Logo::OpenAi, Logo::Xai, Logo::Hermes, Logo::OpenCode] {
            assert!(crate::ecosystem::bytes_do_logo(logo).is_some(), "{logo:?} tem arquivo");
        }
        assert!(crate::ecosystem::bytes_do_logo(Logo::Initial('Z')).is_none());
    }

    #[test]
    fn aviso_aparece_fica_e_some() {
        assert_eq!(presenca_do_aviso(0.0, 1.0, 4.0), 0.0, "antes de começar");
        assert!(presenca_do_aviso(1.1, 1.0, 4.0) > 0.0 && presenca_do_aviso(1.1, 1.0, 4.0) < 1.0, "entrando");
        assert_eq!(presenca_do_aviso(3.0, 1.0, 4.0), 1.0, "inteiro");
        assert_eq!(presenca_do_aviso(5.5, 1.0, 4.0), 0.0, "sumiu");
    }

    #[test]
    fn primitivos_desenham_sem_panico_nos_dois_temas() {
        for escuro in [true, false] {
            crate::tema::definir_escuro(escuro);
            let mut texto = String::new();
            let mut ligado = true;
            let saida = quadro(|ui| {
                cartao(ui, |ui| {
                    titulo_de_cartao(ui, Some(Icon::Calendar), "Execuções · novembro", Some("18 concluídas"));
                    segmentado_compacto(ui, "c", &["Custo", "Tokens", "Limites"], 1);
                    interruptor_com_estado(ui, &mut ligado, "Rotina", "Ativa", "Pausada");
                    barra_fina_com_porcentagem(ui, "b", 0.96, 300.0);
                    ui.horizontal(|ui| {
                        chip(ui, Some(Icon::Shield), "Acesso total");
                        chip_ligado(ui, None, "Várias IAs · 3");
                        chip_agente(ui, Logo::Claude, "Claude Code");
                        botao_redondo(ui, Icon::Mic, "Ditar", medida::REDONDO, false);
                        botao_redondo(ui, Icon::ArrowUp, "Enviar", medida::REDONDO, true);
                        botao_redondo_fantasma(ui, Icon::ChevronLeft, "Mês anterior", 28.0);
                    });
                    ui.horizontal(|ui| {
                        botao_principal(ui, Some(Icon::PullRequest), "Mesclar");
                        selo(ui, "Aberto", false);
                        selo(ui, "Mesclado", true);
                        tecla(ui, "Esc");
                        estado_de_etapa(ui, false, 16.0);
                        estado_de_etapa(ui, true, 16.0);
                    });
                    campo(ui, &mut texto, "0 9 * * 1-5", 200.0, true);
                    aviso(ui, &Aviso::novo(Icon::Check, "Rotina concluída", "412 testes passaram"));
                    numero_grande(ui, "3,2 bi", "tokens em 30 dias");
                    let r = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(40.0));
                    logo_r(ui.painter(), r, 1.0);
                    wordmark(ui.painter(), pos2(60.0, 30.0), 20.0, cores().texto);
                    logo_cinza(ui.painter(), Logo::Initial('Z'), r, 1.0);
                });
            });
            assert!(!saida.shapes.is_empty());
        }
        crate::tema::definir_escuro(false);
    }
}
