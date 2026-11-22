//! Tema claro, escuro ou do sistema (as `Appearance` do T3 Code: `theme` = `light` | `dark` | `system`).
//!
//! O Rizoma desenha com poucas cores nomeadas. As que mudam de um tema para o outro (texto, cartão, linha, fundo da
//! página) são lidas daqui por `c_ink()`, `c_muted()`, `c_card()`, `c_line()`, `c_paper()` e `c_bright()`. Desde a
//! v0.1.6 o destaque, o foco, a seleção e as cores de estado também vêm daqui (`c_destaque()`, `c_foco()`,
//! `c_sucesso()`, `c_perigo()`, `c_aviso()`, `c_selecao()`…), no lugar da menta, do verde-água, do coral e do âmbar
//! soltos nas telas; só o azul da barra lateral e o `DEEP` dos selos continuam constantes.
//! O padrão é o escuro (pedido do Bernardo para a v0.1.3); `padroes.rs` migra uma vez quem tinha o claro gravado pelo
//! padrão antigo.
//!
//! v0.1.5: as cores vêm do site da Sett (`--ink`, `--paper`, `--cyan`, `--verde-texto`, `--texto-2-*`) e a estrutura
//! de papéis e as cores de estado vêm do t3code; `papeis()` reúne os papéis com contraste WCAG provado nos testes.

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

// As cores da Sett, como estão no `:root` de https://www.sett.company/styles.css (publicado em 21/11/2026, igual à
// cópia `repos/sett-digi-/styles.css`, linhas 21 a 37).
/// `--ink: #1a2c35` (styles.css:21), o azul profundo.
pub const SETT_INK: Color32 = Color32::from_rgb(0x1a, 0x2c, 0x35);
/// `--paper: #fbfaf7` (styles.css:22).
pub const SETT_PAPER: Color32 = Color32::from_rgb(0xfb, 0xfa, 0xf7);
/// `--cyan: #72f5eb` (styles.css:23), a menta da marca.
pub const SETT_CYAN: Color32 = Color32::from_rgb(0x72, 0xf5, 0xeb);
/// `--verde: #219880` (styles.css:25).
#[allow(dead_code)]
pub const SETT_VERDE: Color32 = Color32::from_rgb(0x21, 0x98, 0x80);
/// `--verde-texto: #177b69` (styles.css:26), o verde que lê como texto no claro.
pub const SETT_VERDE_TEXTO: Color32 = Color32::from_rgb(0x17, 0x7b, 0x69);
/// `--menta-claro: #c4fbf6` (styles.css:30).
pub const SETT_MENTA_CLARO: Color32 = Color32::from_rgb(0xc4, 0xfb, 0xf6);
/// `--texto-2-claro: #4a5d66` (styles.css:34).
pub const SETT_TEXTO_2_CLARO: Color32 = Color32::from_rgb(0x4a, 0x5d, 0x66);
/// `--texto-2-escuro: #b5c4c9` (styles.css:35).
pub const SETT_TEXTO_2_ESCURO: Color32 = Color32::from_rgb(0xb5, 0xc4, 0xc9);

// Cores de estado do t3code (`apps/web/src/index.css`): o site da Sett não tem sucesso, perigo nem aviso.
/// emerald-700 / emerald-400 (`--success-foreground`, index.css:1164 e 1217; `--diff-addition-foreground`, :2332).
const SUCESSO_CLARO: Color32 = Color32::from_rgb(4, 120, 87);
const SUCESSO_ESCURO: Color32 = Color32::from_rgb(52, 211, 153);
/// red-700 / red-400 (`--error-foreground`, index.css:1149 e 1210; `--diff-deletion-foreground`, :2333).
const PERIGO_CLARO: Color32 = Color32::from_rgb(185, 28, 28);
const PERIGO_ESCURO: Color32 = Color32::from_rgb(248, 113, 113);
/// amber-700 / amber-400 (`--warning-foreground`, index.css:1166 e 1218).
const AVISO_CLARO: Color32 = Color32::from_rgb(180, 83, 9);
const AVISO_ESCURO: Color32 = Color32::from_rgb(251, 191, 36);

/// Claro da Sett na estrutura do t3code: fundo `--paper` do site (o `--background` zinc-25 do t3code), cartão
/// branco (`--card`), tinta `--ink`, texto secundário `--texto-2-claro` e linha `--linha-clara` (o ink a 12 % sobre o
/// papel, styles.css:37), discreta como o `--border` zinc-200 do t3code.
pub const CLARA: Paleta = Paleta {
    paper: SETT_PAPER,
    card: Color32::WHITE,
    bright: Color32::WHITE,
    line: Color32::from_rgb(223, 225, 223),
    ink: SETT_INK,
    muted: SETT_TEXTO_2_CLARO,
};

/// Escuro do t3code (`--background` #000, `--card` um passo acima, index.css:1193 e 1196) tingido com o `--ink` da
/// Sett: fundo = ink a 30 % sobre o preto, cartão = ink a 45 %, superfície elevada = ink a 85 %. A tinta é o `--paper`
/// com 20 % de `--texto-2-escuro` (não o branco cheio, para a menta a 45 % continuar sendo o caso do bug da paleta de
/// comandos) e o texto secundário é o `--texto-2-escuro`. A linha é o `--line` do site (papel a 17 %) sobre o fundo.
pub const ESCURA: Paleta = Paleta {
    paper: Color32::from_rgb(8, 13, 16),
    card: Color32::from_rgb(12, 20, 24),
    bright: Color32::from_rgb(22, 37, 45),
    line: Color32::from_rgb(49, 53, 55),
    ink: Color32::from_rgb(237, 239, 238),
    muted: SETT_TEXTO_2_ESCURO,
};

/// Os papéis de cor do t3code, com a identidade da Sett. `fundo`, `superficie`, `elevada`, `divisor`, `texto` e
/// `texto_2` são os mesmos da `Paleta`; destaque, foco, sucesso, perigo, aviso e seleção são lidos pelas telas pelos
/// `c_*` abaixo (v0.1.6). `borda` ainda não tem leitor.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Papeis {
    /// `--background`.
    pub fundo: Color32,
    /// `--card`.
    pub superficie: Color32,
    /// `--popover` / `--surface-raised`.
    pub elevada: Color32,
    /// Contorno de controles (campos, botões secundários), com 3:1 contra o fundo (WCAG 1.4.11).
    pub borda: Color32,
    /// Separador decorativo (`--border` do t3code). Exceção documentada: não informa estado, então fica sutil.
    pub divisor: Color32,
    /// `--foreground`.
    pub texto: Color32,
    /// `--muted-foreground`.
    pub texto_2: Color32,
    /// `--primary`: o fundo do botão principal, a menta da Sett nos dois temas.
    pub destaque: Color32,
    /// `--primary-foreground`: o texto sobre `destaque`.
    pub sobre_destaque: Color32,
    /// O destaque usado como texto, ícone ou link sobre o fundo.
    pub destaque_texto: Color32,
    /// `--ring`.
    pub foco: Color32,
    /// `--success-foreground` / `--diff-addition-foreground`.
    pub sucesso: Color32,
    /// `--error-foreground` / `--diff-deletion-foreground`.
    pub perigo: Color32,
    /// `--warning-foreground`.
    pub aviso: Color32,
    /// Fundo do item escolhido e do texto selecionado; o texto continua `texto`.
    pub selecao: Color32,
}

pub fn papeis(escuro: bool) -> Papeis {
    if escuro {
        let p = ESCURA;
        Papeis {
            fundo: p.paper,
            superficie: p.card,
            elevada: p.bright,
            // O `--line` do site com mais corpo: papel a 38 % sobre o fundo.
            borda: Color32::from_rgb(100, 103, 104),
            divisor: p.line,
            texto: p.ink,
            texto_2: p.muted,
            destaque: SETT_CYAN,
            sobre_destaque: SETT_INK,
            destaque_texto: SETT_CYAN,
            // `:focus-visible { outline: 3px solid var(--cyan) }` (styles.css:116).
            foco: SETT_CYAN,
            sucesso: SUCESSO_ESCURO,
            perigo: PERIGO_ESCURO,
            aviso: AVISO_ESCURO,
            // A menta a 22 % sobre o cartão, a mesma dose que já lia na linha ativa da paleta de comandos.
            selecao: Color32::from_rgb(34, 70, 71),
        }
    } else {
        let p = CLARA;
        Papeis {
            fundo: p.paper,
            superficie: p.card,
            elevada: p.bright,
            // A `--linha-clara` (ink a 12 %) com mais corpo: ink a 55 % sobre o papel.
            borda: Color32::from_rgb(127, 137, 140),
            divisor: p.line,
            texto: p.ink,
            texto_2: p.muted,
            destaque: SETT_CYAN,
            sobre_destaque: SETT_INK,
            // `[data-campo="paper"] { --campo-realce: var(--verde-texto) }` (styles.css:123).
            destaque_texto: SETT_VERDE_TEXTO,
            // O `--ring` do t3code é o `--primary` (index.css:1155); no papel, o primário que lê é o verde-texto.
            foco: SETT_VERDE_TEXTO,
            sucesso: SUCESSO_CLARO,
            perigo: PERIGO_CLARO,
            aviso: AVISO_CLARO,
            selecao: SETT_MENTA_CLARO,
        }
    }
}

pub fn c_papeis() -> Papeis {
    papeis(escuro())
}

// v0.1.6: os papéis que as telas leem no lugar da menta, do verde-água, do coral e do âmbar soltos de `desktop.rs`.
/// Fundo do botão principal, da chave ligada, do enviar e dos selos positivos: a menta da Sett.
pub fn c_destaque() -> Color32 {
    c_papeis().destaque
}
/// O hover do destaque: a menta a meio caminho da `--menta-claro` (styles.css:30), igual nos dois temas.
pub fn c_destaque_hover() -> Color32 {
    let (a, b) = (SETT_CYAN, SETT_MENTA_CLARO);
    let meio = |x: u8, y: u8| ((x as u16 + y as u16) / 2) as u8;
    Color32::from_rgb(meio(a.r(), b.r()), meio(a.g(), b.g()), meio(a.b(), b.b()))
}
/// Texto e ícone sobre o destaque.
pub fn c_sobre_destaque() -> Color32 {
    c_papeis().sobre_destaque
}
/// O destaque como texto, ícone, traço ou barra sobre o fundo (menta no escuro, verde-texto no claro).
pub fn c_destaque_texto() -> Color32 {
    c_papeis().destaque_texto
}
/// O anel de foco do teclado.
pub fn c_foco() -> Color32 {
    c_papeis().foco
}
pub fn c_sucesso() -> Color32 {
    c_papeis().sucesso
}
pub fn c_perigo() -> Color32 {
    c_papeis().perigo
}
pub fn c_aviso() -> Color32 {
    c_papeis().aviso
}
/// Fundo do item escolhido (linha da paleta, resultado, seleção de texto).
pub fn c_selecao() -> Color32 {
    c_papeis().selecao
}

/// A barra lateral, o terminal e os quadros de fundo azul-marinho fixo (mapa das esteiras, grafo do ecossistema) são
/// escuros nos dois temas: o que se pinta neles lê os papéis do escuro (menta, emerald-400, red-400, amber-400).
pub fn papeis_lateral() -> Papeis {
    papeis(true)
}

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
/// (`var(--card)`, index.css:1221), isto é, o cartão escuro tingido de ink, para não virar um bloco azul ao lado do fundo.
pub fn sidebar(escuro: bool) -> Color32 {
    if escuro { ESCURA.card } else { Color32::from_rgb(4, 44, 62) }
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
        // Diff com as cores do t3code (`--diff-*-foreground`) e link na menta da Sett.
        Apoio { bubble: rgb(34, 38, 42), add_fg: SUCESSO_ESCURO, del_fg: PERIGO_ESCURO, add_bg: rgb(14, 54, 42), del_bg: rgb(70, 30, 26), link: SETT_CYAN, obsidian: rgb(58, 46, 92) }
    } else {
        // Link no `--verde-texto` da Sett, que lê como texto pequeno no papel.
        Apoio { bubble: rgb(237, 236, 231), add_fg: SUCESSO_CLARO, del_fg: PERIGO_CLARO, add_bg: rgb(214, 245, 229), del_bg: rgb(252, 225, 219), link: SETT_VERDE_TEXTO, obsidian: rgb(226, 214, 245) }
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
        // v0.1.5: a paleta clara mudou de propósito para as cores do site da Sett (antes: tinta 7,28,45, papel
        // 250,249,246 e cartão 255,255,253, os neutros do t3code da v0.1.2). Continua fixada, agora nos valores novos.
        assert_eq!(CLARA.ink, Color32::from_rgb(0x1a, 0x2c, 0x35), "--ink do site");
        assert_eq!(CLARA.paper, Color32::from_rgb(0xfb, 0xfa, 0xf7), "--paper do site");
        assert_eq!(CLARA.card, Color32::WHITE, "--card branco do t3code");
    }

    // As cores da marca são as do `:root` de https://www.sett.company/styles.css (linhas 21 a 35).
    #[test]
    fn cores_da_sett_batem_com_o_site() {
        assert_eq!(SETT_INK, Color32::from_rgb(26, 44, 53));
        assert_eq!(SETT_PAPER, Color32::from_rgb(251, 250, 247));
        assert_eq!(SETT_CYAN, Color32::from_rgb(114, 245, 235));
        assert_eq!(SETT_VERDE, Color32::from_rgb(33, 152, 128));
        assert_eq!(SETT_VERDE_TEXTO, Color32::from_rgb(23, 123, 105));
        assert_eq!(SETT_MENTA_CLARO, Color32::from_rgb(196, 251, 246));
        assert_eq!(SETT_TEXTO_2_CLARO, Color32::from_rgb(74, 93, 102));
        assert_eq!(SETT_TEXTO_2_ESCURO, Color32::from_rgb(181, 196, 201));
        // A linha clara é a `--linha-clara` (ink a 12 %) composta sobre o papel.
        assert_eq!(sobre(SETT_INK.gamma_multiply(0.12), SETT_PAPER), CLARA.line);
        // A linha escura é o `--line` (papel a 17 %) composto sobre o fundo escuro.
        let linha = sobre(SETT_PAPER.gamma_multiply(0.17), ESCURA.paper);
        let perto = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(perto(linha.r(), ESCURA.line.r()) && perto(linha.g(), ESCURA.line.g()) && perto(linha.b(), ESCURA.line.b()), "{linha:?}");
        // O destaque dos dois temas é a menta do site, e o texto sobre ele é o ink.
        for escuro in [false, true] {
            assert_eq!((papeis(escuro).destaque, papeis(escuro).sobre_destaque), (SETT_CYAN, SETT_INK));
        }
    }

    // Contraste WCAG 2 de cada papel, nos dois temas. Texto: 4,5:1; bordas e foco: 3:1 (1.4.11).
    #[test]
    fn papeis_tem_contraste_wcag_nos_dois_temas() {
        for escuro in [false, true] {
            let p = papeis(escuro);
            let t = if escuro { "escuro" } else { "claro" };
            for (nome, fundo) in [("fundo", p.fundo), ("superfície", p.superficie), ("elevada", p.elevada)] {
                assert!(contraste(p.texto, fundo) >= 4.5, "{t}: texto sobre {nome} = {:.2}", contraste(p.texto, fundo));
                assert!(contraste(p.texto_2, fundo) >= 4.5, "{t}: texto secundário sobre {nome} = {:.2}", contraste(p.texto_2, fundo));
            }
            for (nome, fundo) in [("fundo", p.fundo), ("superfície", p.superficie)] {
                assert!(contraste(p.borda, fundo) >= 3.0, "{t}: borda contra {nome} = {:.2}", contraste(p.borda, fundo));
                assert!(contraste(p.foco, fundo) >= 3.0, "{t}: foco contra {nome} = {:.2}", contraste(p.foco, fundo));
                for (papel, cor) in [("destaque como texto", p.destaque_texto), ("sucesso", p.sucesso), ("perigo", p.perigo), ("aviso", p.aviso)] {
                    assert!(contraste(cor, fundo) >= 4.5, "{t}: {papel} sobre {nome} = {:.2}", contraste(cor, fundo));
                }
            }
            assert!(contraste(p.sobre_destaque, p.destaque) >= 4.5, "{t}: texto sobre o destaque = {:.2}", contraste(p.sobre_destaque, p.destaque));
            assert!(contraste(p.texto, p.selecao) >= 4.5, "{t}: texto sobre a seleção = {:.2}", contraste(p.texto, p.selecao));
            // Exceção documentada: o divisor é decorativo (como o `--border` do t3code, ~1,2:1); quem precisa de 3:1 é a borda.
            assert!(contraste(p.divisor, p.fundo) >= 1.1 && contraste(p.divisor, p.fundo) < 3.0, "{t}: o divisor fica sutil");
        }
    }

    #[test]
    fn contraste_reprova_abaixo_do_limite() {
        // Garante que a conta não aprova tudo: os extremos e um par conhecido.
        assert!((contraste(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contraste(SETT_INK, SETT_INK) - 1.0).abs() < 0.001);
        // A menta do site como texto no papel não lê (por isso o claro usa o verde-texto para texto e foco).
        assert!(contraste(SETT_CYAN, SETT_PAPER) < 3.0);
        // O `--verde-texto` dá 4,9:1 no papel, como o comentário do site diz (styles.css:26).
        assert!((contraste(SETT_VERDE_TEXTO, SETT_PAPER) - 4.94).abs() < 0.02);
    }

    #[test]
    fn papeis_e_paleta_contam_a_mesma_historia() {
        for (escuro, pal) in [(false, CLARA), (true, ESCURA)] {
            definir_escuro(escuro);
            let p = c_papeis();
            assert_eq!(p, papeis(escuro));
            assert_eq!((p.fundo, p.superficie, p.elevada, p.divisor, p.texto, p.texto_2), (pal.paper, pal.card, pal.bright, pal.line, pal.ink, pal.muted));
            let a = apoio(escuro);
            assert_eq!((a.add_fg, a.del_fg, a.link), (p.sucesso, p.perigo, p.destaque_texto), "diff e link seguem os papéis");
        }
        definir_escuro(false);
        assert_eq!(normalizar(PADRAO), "dark", "o padrão continua o escuro");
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
