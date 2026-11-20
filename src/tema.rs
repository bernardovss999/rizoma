//! Tema claro, escuro ou do sistema (as `Appearance` do T3 Code: `theme` = `light` | `dark` | `system`).
//!
//! O Rizoma desenha com poucas cores nomeadas. As que mudam de um tema para o outro (texto, cartão, linha, fundo da
//! página) são lidas daqui por `c_ink()`, `c_muted()`, `c_card()`, `c_line()`, `c_paper()` e `c_bright()`; as que não
//! mudam (menta, verde-água, coral, o azul da barra lateral e o `DEEP` do texto sobre menta) continuam constantes.
//! O padrão é o escuro (pedido do Bernardo para a v0.1.3); `padroes.rs` migra uma vez quem tinha o claro gravado pelo
//! padrão antigo.

use eframe::egui::Color32;
use std::sync::atomic::{AtomicBool, Ordering};

pub const MODOS: [&str; 3] = ["light", "dark", "system"];

#[cfg_attr(test, allow(dead_code))]
static ESCURO: AtomicBool = AtomicBool::new(true);

/// Testes que trocam o tema global (processo único) pegam esta trava para não pisar uns nos outros.
#[cfg(test)]
pub static TRAVA_DE_TESTE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paleta {
    pub paper: Color32,
    pub card: Color32,
    pub bright: Color32,
    pub line: Color32,
    pub ink: Color32,
    pub muted: Color32,
}

/// Neutros no ritmo do t3code (`--background` zinc-25, `--card` branco, `--border` zinc-200): o papel só guarda um
/// toque quente e a tinta continua o azul-marinho do Rizoma.
pub const CLARA: Paleta = Paleta {
    paper: Color32::from_rgb(250, 249, 246),
    card: Color32::from_rgb(255, 255, 253),
    bright: Color32::WHITE,
    line: Color32::from_rgb(226, 226, 221),
    ink: Color32::from_rgb(7, 28, 45),
    muted: Color32::from_rgb(88, 102, 110),
};

/// Escuro do t3code (`--background` quase preto, `--card` neutral-950, borda branca a 8 %), levemente azulado.
pub const ESCURA: Paleta = Paleta {
    paper: Color32::from_rgb(11, 13, 15),
    card: Color32::from_rgb(18, 21, 24),
    bright: Color32::from_rgb(28, 32, 36),
    line: Color32::from_rgb(44, 49, 54),
    ink: Color32::from_rgb(236, 238, 239),
    muted: Color32::from_rgb(156, 163, 168),
};

/// O tema de uma instalação nova e de um valor ausente ou inválido.
pub const PADRAO: &str = "dark";

/// `light`, `dark` ou `system`; qualquer outra coisa (arquivo antigo, editado à mão) vira o padrão, `dark`.
pub fn normalizar(modo: &str) -> &'static str {
    MODOS.iter().copied().find(|m| *m == modo.trim()).unwrap_or(PADRAO)
}

/// Nome em português para a tela de Configurações.
pub fn rotulo(modo: &str) -> &'static str {
    match normalizar(modo) {
        "light" => "Claro",
        "system" => "Sistema",
        _ => "Escuro",
    }
}

/// O tema que vale agora: o escolhido, ou o do sistema operacional quando o modo é `system`.
pub fn escuro_para(modo: &str, sistema_escuro: bool) -> bool {
    match normalizar(modo) {
        "light" => false,
        "system" => sistema_escuro,
        _ => true,
    }
}

// Nos testes, cada thread de teste tem o próprio tema: os testes de interface rodam em paralelo e um voltava o tema
// global para claro no meio do teste que tinha escolhido Escuro. No app, o tema é um só.
#[cfg(test)]
thread_local! {
    static ESCURO_DO_TESTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn definir_escuro(escuro: bool) {
    #[cfg(test)]
    ESCURO_DO_TESTE.with(|c| c.set(escuro));
    #[cfg(not(test))]
    ESCURO.store(escuro, Ordering::Relaxed);
}

pub fn escuro() -> bool {
    #[cfg(test)]
    return ESCURO_DO_TESTE.with(|c| c.get());
    #[cfg(not(test))]
    ESCURO.load(Ordering::Relaxed)
}

pub fn ativa() -> Paleta {
    if escuro() { ESCURA } else { CLARA }
}

pub fn c_paper() -> Color32 {
    ativa().paper
}
pub fn c_card() -> Color32 {
    ativa().card
}
pub fn c_bright() -> Color32 {
    ativa().bright
}
pub fn c_line() -> Color32 {
    ativa().line
}
pub fn c_ink() -> Color32 {
    ativa().ink
}
pub fn c_muted() -> Color32 {
    ativa().muted
}

/// A barra lateral e o terminal: o azul-marinho do Rizoma no claro; no escuro, o `--sidebar` do t3code
/// (`var(--card)`), um cinza quase preto levemente azulado, para não virar um bloco azul ao lado do preto.
pub fn sidebar(escuro: bool) -> Color32 {
    if escuro { Color32::from_rgb(16, 19, 23) } else { Color32::from_rgb(4, 44, 62) }
}

pub fn c_sidebar() -> Color32 {
    sidebar(escuro())
}

/// A cor de texto que se lê sobre `fundo`: a pedida, se tem contraste de leitura (4,5:1); senão a tinta do tema, o
/// azul-escuro fixo ou o branco, o que contrastar mais. As pílulas usavam texto `DEEP` sobre menta translúcida, que no
/// escuro virava azul-escuro sobre quase preto.
pub fn texto_legivel(pedida: Color32, fundo: Color32) -> Color32 {
    if contraste(pedida, fundo) >= 4.5 {
        return pedida;
    }
    let opcoes = [ativa().ink, Color32::from_rgb(7, 28, 45), Color32::WHITE];
    opcoes.into_iter().max_by(|a, b| contraste(*a, fundo).total_cmp(&contraste(*b, fundo))).unwrap_or(pedida)
}

/// Fundo e texto de um selo (pílula) que se leem no tema atual. As cores de selo foram pensadas para o claro (texto
/// `DEEP` sobre menta translúcida); no escuro o fundo translúcido vira um tom médio onde nem texto escuro nem claro
/// alcança 4,5:1, então o fundo é atenuado até o texto ler, como os `badge` do t3code no `.dark` (cor a 16 %).
pub fn selo(fill: Color32, texto: Color32, base: Color32) -> (Color32, Color32) {
    let mut fill = fill;
    for _ in 0..6 {
        let fundo = sobre(fill, base);
        let cor = texto_legivel(texto, fundo);
        if contraste(cor, fundo) >= 4.5 {
            return (fill, cor);
        }
        fill = fill.gamma_multiply(0.6);
    }
    (fill, texto_legivel(texto, sobre(fill, base)))
}

/// A cor que se vê de `cor` (talvez translúcida, pré-multiplicada como no egui) pintada sobre `base` opaca.
pub fn sobre(cor: Color32, base: Color32) -> Color32 {
    let a = cor.a() as f32 / 255.0;
    let canal = |c: u8, b: u8| (c as f32 + b as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(canal(cor.r(), base.r()), canal(cor.g(), base.g()), canal(cor.b(), base.b()))
}

/// Cores de apoio que também trocam com o tema (balão do pedido, diff, links, selo do Obsidian).
#[derive(Clone, Copy)]
pub struct Apoio {
    pub bubble: Color32,
    pub add_fg: Color32,
    pub del_fg: Color32,
    pub add_bg: Color32,
    pub del_bg: Color32,
    pub link: Color32,
    pub obsidian: Color32,
}

pub fn apoio(escuro: bool) -> Apoio {
    let rgb = Color32::from_rgb;
    if escuro {
        Apoio { bubble: rgb(34, 38, 42), add_fg: rgb(92, 230, 160), del_fg: rgb(255, 150, 130), add_bg: rgb(14, 54, 42), del_bg: rgb(70, 30, 26), link: rgb(120, 205, 220), obsidian: rgb(58, 46, 92) }
    } else {
        Apoio { bubble: rgb(237, 236, 231), add_fg: rgb(4, 120, 87), del_fg: rgb(185, 50, 36), add_bg: rgb(214, 245, 229), del_bg: rgb(252, 225, 219), link: rgb(30, 110, 130), obsidian: rgb(226, 214, 245) }
    }
}

/// Cores do Markdown das respostas (código, blocos, fórmulas) que acompanham o tema, no lugar de cores fixas
/// que sumiam no escuro.
#[derive(Clone, Copy)]
pub struct CoresMarkdown {
    pub codigo_fg: Color32,
    pub codigo_bg: Color32,
    pub bloco_bg: Color32,
    pub formula_bg: Color32,
}

pub fn cores_markdown(escuro: bool) -> CoresMarkdown {
    let rgb = Color32::from_rgb;
    if escuro {
        CoresMarkdown { codigo_fg: rgb(128, 222, 200), codigo_bg: rgb(30, 50, 48), bloco_bg: rgb(24, 28, 32), formula_bg: rgb(21, 25, 28) }
    } else {
        CoresMarkdown { codigo_fg: rgb(20, 110, 98), codigo_bg: rgb(232, 242, 238), bloco_bg: rgb(236, 240, 236), formula_bg: rgb(244, 246, 243) }
    }
}

pub fn c_md() -> CoresMarkdown {
    cores_markdown(escuro())
}

pub fn c_bubble() -> Color32 {
    apoio(escuro()).bubble
}
pub fn c_add_fg() -> Color32 {
    apoio(escuro()).add_fg
}
pub fn c_del_fg() -> Color32 {
    apoio(escuro()).del_fg
}
pub fn c_add_bg() -> Color32 {
    apoio(escuro()).add_bg
}
pub fn c_del_bg() -> Color32 {
    apoio(escuro()).del_bg
}
pub fn c_link() -> Color32 {
    apoio(escuro()).link
}
pub fn c_obsidian() -> Color32 {
    apoio(escuro()).obsidian
}

/// Luminância relativa (WCAG), para provar contraste nos testes.
pub fn luminancia(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

pub fn contraste(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminancia(a), luminancia(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    // v0.1.3: o padrão mudou de propósito do claro para o escuro (pedido do Bernardo); a paleta clara continua igual.
    #[test]
    fn padrao_e_o_escuro_e_a_paleta_clara_continua() {
        assert_eq!(normalizar(""), "dark");
        assert_eq!(normalizar("azul"), "dark");
        assert_eq!(normalizar(" light "), "light");
        assert!(!escuro_para("light", true));
        assert!(escuro_para("", false), "valor ausente vale como escuro");
        // v0.1.2 (D1): neutros do t3code; a tinta azul-marinho do Rizoma continua.
        assert_eq!(CLARA.ink, Color32::from_rgb(7, 28, 45));
        assert_eq!(CLARA.paper, Color32::from_rgb(250, 249, 246));
        assert_eq!(CLARA.card, Color32::from_rgb(255, 255, 253));
    }

    #[test]
    fn sistema_segue_o_sistema_operacional() {
        assert!(escuro_para("system", true));
        assert!(!escuro_para("system", false));
        assert!(escuro_para("dark", false));
        assert_eq!((rotulo("light"), rotulo("dark"), rotulo("system"), rotulo("x")), ("Claro", "Escuro", "Sistema", "Escuro"));
    }

    #[test]
    fn cores_de_apoio_leem_nos_dois_temas() {
        for (escuro, p) in [(false, CLARA), (true, ESCURA)] {
            let a = apoio(escuro);
            assert!(contraste(p.ink, a.bubble) >= 7.0, "balão");
            assert!(contraste(p.ink, a.add_bg) >= 7.0 && contraste(a.add_fg, a.add_bg) >= 3.0, "diff adicionado");
            assert!(contraste(p.ink, a.del_bg) >= 7.0 && contraste(a.del_fg, a.del_bg) >= 3.0, "diff removido");
            assert!(contraste(a.link, p.paper) >= 3.0, "link");
            assert!(contraste(p.ink, a.obsidian) >= 7.0, "selo");
        }
    }

    #[test]
    fn as_duas_paletas_tem_contraste_de_leitura() {
        for p in [CLARA, ESCURA] {
            for fundo in [p.paper, p.card, p.bright] {
                assert!(contraste(p.ink, fundo) >= 7.0, "texto principal sobre {fundo:?}");
                assert!(contraste(p.muted, fundo) >= 4.5, "texto secundário sobre {fundo:?}");
            }
            assert!(contraste(p.line, p.paper) >= 1.1, "a linha se distingue do fundo");
        }
    }

    #[test]
    fn barra_lateral_escura_no_escuro_e_texto_claro_le_nela() {
        let papel = Color32::from_rgb(248, 244, 237);
        assert_eq!(sidebar(false), Color32::from_rgb(4, 44, 62), "o claro mantém o azul-marinho");
        assert!(contraste(papel, sidebar(true)) >= 7.0);
        assert!(contraste(Color32::from_rgb(148, 188, 196), sidebar(true)) >= 4.5, "texto secundário da barra");
        assert!(contraste(sidebar(true), ESCURA.paper) < 1.3, "no escuro a barra é neutra, como o --sidebar do t3code");
    }

    // Bug original: pílulas com texto DEEP sobre menta/coral translúcidos ficavam ilegíveis no fundo escuro.
    #[test]
    fn pilulas_translucidas_leem_no_escuro() {
        let deep = Color32::from_rgb(7, 28, 45);
        let mint = Color32::from_rgb(98, 242, 221);
        let coral = Color32::from_rgb(214, 92, 70);
        let pale = Color32::from_rgb(195, 225, 224);
        let amber = Color32::from_rgb(214, 160, 40);
        definir_escuro(true);
        for fill in [mint.gamma_multiply(0.55), coral.gamma_multiply(0.28)] {
            assert!(contraste(deep, sobre(fill, ESCURA.card)) < 4.5, "o caso do bug: DEEP sobre {fill:?} no escuro");
        }
        for fill in [mint.gamma_multiply(0.55), coral.gamma_multiply(0.28), pale.gamma_multiply(0.6), amber.gamma_multiply(0.3), coral.gamma_multiply(0.22)] {
            let (f, t) = selo(fill, deep, ESCURA.card);
            assert!(contraste(t, sobre(f, ESCURA.card)) >= 4.5, "pílula {fill:?}");
            assert!(f.a() > 0, "o selo continua com cor");
        }
        definir_escuro(false);
        let fill = mint.gamma_multiply(0.55);
        assert_eq!(selo(fill, deep, CLARA.card), (fill, deep), "no claro o selo continua igual");
        // Bug original: o botão principal pintava a tinta do tema sobre menta; no escuro, quase branco sobre menta.
        definir_escuro(true);
        assert!(contraste(ESCURA.ink, mint) < 2.0, "o caso do bug");
        assert!(contraste(texto_legivel(c_ink(), mint), mint) >= 7.0, "botão principal no escuro");
        definir_escuro(false);
        assert_eq!(texto_legivel(c_ink(), mint), CLARA.ink, "no claro o botão continua com a tinta azul-marinho");
    }

    // Bug original: a linha escolhida da paleta de comandos (menta a 45 %) deixava a tinta clara abaixo de 4,5:1 no escuro.
    #[test]
    fn linha_ativa_da_paleta_le_no_escuro() {
        let mint = Color32::from_rgb(98, 242, 221);
        assert!(contraste(ESCURA.ink, sobre(mint.gamma_multiply(0.45), ESCURA.card)) < 4.5, "o caso do bug");
        assert!(contraste(ESCURA.ink, sobre(mint.gamma_multiply(0.22), ESCURA.card)) >= 7.0);
        assert!(contraste(CLARA.ink, sobre(mint.gamma_multiply(0.45), CLARA.card)) >= 7.0, "no claro continua");
    }
}
