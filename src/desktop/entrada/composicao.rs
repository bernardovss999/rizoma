//! Onde cada peça da abertura fica na composição final, para uma janela de qualquer tamanho. Não desenha nem usa o
//! `egui::Context`: os tamanhos de texto chegam medidos (`Medidas`, feitas pela pintura com as fontes do app) e os
//! testes usam medidas estimadas.
//!
//! As distâncias vêm do vídeo de referência (1440×900, `referencia/decupagem.md`) e escalam por `s`, que vale 1 nesse
//! tamanho. A oficina fica presa à base com a largura da janela; quando a janela é larga demais para ela, desce um pouco
//! (até 22 % da altura sai pela base) para as cabeças nunca encostarem no subtítulo. Sem a chamada do vídeo (pílula
//! "Entrar" e link, tirados na v0.1.5), o subtítulo é o último texto e é ele que a oficina respeita.

use super::linha::Peca;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// O tamanho do vídeo de referência: `s` = 1 aqui.
pub const BASE: Vec2 = vec2(1440.0, 900.0);
/// Título final: ~125 px a 1440 de largura; no começo, sem serifa, 48 px; depois de endireitado, 60 px.
pub const FONTE_TITULO: f32 = 125.0;
pub const FONTE_TITULO_INICIAL: f32 = 48.0;
pub const FONTE_TITULO_PEQUENO: f32 = 60.0;
/// Distância entre os centros das duas linhas do título, em fração da fonte.
pub const ENTRELINHA_SERIFA: f32 = 0.93;
pub const ENTRELINHA_SEM_SERIFA: f32 = 1.12;
pub const FONTE_SUBTITULO: f32 = 20.0;
pub const LARGURA_SUBTITULO: f32 = 540.0;
/// Os textos pequenos: a pílula de clichê e o nome ao lado da marca.
pub const FONTE_PEQUENA: f32 = 15.0;
pub const ALTURA_PILULA_IA: f32 = 48.0;
pub const LADO_MARCA: f32 = 34.0;
/// Fração da altura da oficina em que começam as cabeças (o subtítulo fica acima delas). Era 15 %, o combinado para a
/// arte; a gravura entregue em `assets/entrada/oficina.png` tem tinta (os chapéus) desde a borda de cima, e com 15 % o
/// subtítulo descia sobre as cabeças no quadro final. Agora o subtítulo respeita a borda da imagem (há teste que mede).
pub const CABECAS: f32 = 0.0;
/// Vão mínimo entre o pé do subtítulo e as cabeças, em px de desenho.
const VAO_SUBTITULO_CABECAS: f32 = 24.0;
/// Nuvem final: 900×300 na escala, com a massa no lado esquerdo da imagem.
pub const NUVENS: Vec2 = vec2(900.0, 300.0);

/// Tamanhos de texto medidos com as fontes do app, em px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medidas {
    /// Linha mais larga e altura de uma linha do título com a fonte de 100 px (serifado e sem serifa).
    pub titulo_serifa: Vec2,
    pub titulo_sem_serifa: Vec2,
    /// Largura da segunda linha do título serifado a 100 px (a nuvem se apoia no começo dela).
    pub titulo_linha2: f32,
    /// Subtítulo inteiro a 20 px, quebrado em `LARGURA_SUBTITULO`.
    pub subtitulo: Vec2,
    /// Textos a 15 px: a pílula de clichê e o nome ao lado da marca.
    pub pilula_ia: Vec2,
    pub marca: Vec2,
}

impl Medidas {
    /// Estimativa sem fontes, para os testes: ~0,46 em por caractere.
    #[cfg(test)]
    pub fn estimadas() -> Self {
        let texto = |chars: usize, fonte: f32| vec2(chars as f32 * 0.46 * fonte, 1.2 * fonte);
        Self {
            titulo_serifa: texto(16, 100.0) * vec2(0.92, 1.0),
            titulo_sem_serifa: texto(16, 100.0) * vec2(1.05, 1.0),
            titulo_linha2: texto(15, 100.0).x * 0.92,
            subtitulo: vec2(LARGURA_SUBTITULO * 0.96, 2.0 * 1.3 * FONTE_SUBTITULO),
            pilula_ia: texto(14, FONTE_PEQUENA),
            marca: texto(6, FONTE_PEQUENA) * vec2(1.5, 1.0),
        }
    }
}

/// A composição final numa janela.
#[derive(Clone, Debug, PartialEq)]
pub struct Composicao {
    pub tela: Rect,
    /// Escala do desenho: 1 em 1440×900.
    pub s: f32,
    /// Fonte final do título (encolhe se a linha mais larga passar de 86 % da janela).
    pub fonte_titulo: f32,
    /// Centros: marca (logo e nome), bloco do título e subtítulo.
    pub marca: Pos2,
    pub titulo: Pos2,
    pub subtitulo: Pos2,
    pub oficina: Rect,
    pub nuvens: Rect,
    pub tamanho_marca: Vec2,
    pub medidas: Medidas,
}

pub fn compor(tela: Rect, m: Medidas) -> Composicao {
    let (w, h) = (tela.width().max(1.0), tela.height().max(1.0));
    let s = (w / BASE.x).min(h / BASE.y).max(0.25);
    let cx = tela.center().x;
    let mut fonte_titulo = FONTE_TITULO * s;
    let largura_max = 0.86 * w;
    if m.titulo_serifa.x * fonte_titulo / 100.0 > largura_max {
        fonte_titulo = largura_max * 100.0 / m.titulo_serifa.x.max(1.0);
    }
    let tamanho_marca = vec2(LADO_MARCA * s + 10.0 * s + m.marca.x * s, LADO_MARCA * s);

    // A oficina: largura da janela, presa à base; numa janela muito larga, no máximo 56 % da altura.
    let altura_oficina = (w / 3.0).min(0.56 * h);
    let topo_natural = tela.bottom() - altura_oficina;
    let base_subtitulo = tela.top() + 392.0 * s + m.subtitulo.y * s / 2.0;
    // Positivo: sobra espaço entre o subtítulo e as cabeças; negativo: eles se tocariam.
    let folga = topo_natural + CABECAS * altura_oficina - (base_subtitulo + VAO_SUBTITULO_CABECAS * s);
    // v0.2.0 ("imagens meio cortadas"): a oficina fica sempre inteira na janela, presa à base. Antes, sem espaço, ela
    // descia até 22 % para fora da base e a mesa aparecia cortada; agora ela encolhe (centrada, com as bordas
    // esfumadas) até as cabeças passarem do subtítulo, no mínimo a 60 % do tamanho.
    let (desce_texto, altura_oficina) = if folga >= 0.0 {
        // Janela alta: o texto desce um pouco para não deixar um vazio entre ele e a oficina.
        (folga * 0.35, altura_oficina)
    } else {
        let limite = base_subtitulo + VAO_SUBTITULO_CABECAS * s;
        let cabe = (tela.bottom() - limite) / (1.0 - CABECAS).max(0.05);
        (0.0, cabe.clamp(0.6 * altura_oficina, altura_oficina))
    };
    let largura_oficina = 3.0 * altura_oficina;
    let oficina = Rect::from_min_size(pos2(cx - largura_oficina / 2.0, tela.bottom() - altura_oficina), vec2(largura_oficina, altura_oficina));
    let y = |valor: f32| tela.top() + valor * s + desce_texto;
    let titulo = pos2(cx, y(217.0));

    // A nuvem: a massa passa ~90 px do começo da 2ª linha do título, na altura dela (a cauda fica acima do subtítulo).
    let tamanho_nuvens = NUVENS * s;
    let linha2_esquerda = cx - m.titulo_linha2 * fonte_titulo / 100.0 / 2.0;
    let linha2_centro = titulo.y + ENTRELINHA_SERIFA * fonte_titulo / 2.0;
    // v0.2.0: a nuvem não passa da borda esquerda (ficava cortada pela janela); encosta a 12 px da margem no máximo.
    let nuvens = Rect::from_min_size(
        pos2(
            (linha2_esquerda + 90.0 * s - 0.56 * tamanho_nuvens.x).max(tela.left() + 12.0 * s),
            linha2_centro - 5.0 * s - tamanho_nuvens.y / 2.0,
        ),
        tamanho_nuvens,
    );
    Composicao {
        tela,
        s,
        fonte_titulo,
        marca: pos2(cx, tela.top() + 40.0 * s),
        titulo,
        subtitulo: pos2(cx, y(392.0)),
        oficina,
        nuvens,
        tamanho_marca,
        medidas: m,
    }
}

impl Composicao {
    /// O bloco do título (2 linhas) numa fonte: `serifa` 0 = sem serifa, 1 = serifado, no meio da troca mistura.
    pub fn tamanho_titulo(&self, fonte: f32, serifa: f32) -> Vec2 {
        let bloco = |linha: Vec2, entrelinha: f32| vec2(linha.x * fonte / 100.0, entrelinha * fonte + linha.y * fonte / 100.0);
        let com = bloco(self.medidas.titulo_serifa, ENTRELINHA_SERIFA);
        let sem = bloco(self.medidas.titulo_sem_serifa, ENTRELINHA_SEM_SERIFA);
        sem + (com - sem) * serifa.clamp(0.0, 1.0)
    }

    /// Tamanho da peça com escala 1 (o da composição final; o título é o serifado).
    pub fn tamanho_final(&self, peca: Peca) -> Vec2 {
        let s = self.s;
        match peca {
            Peca::Nuvens => self.nuvens.size(),
            Peca::PilulaIa => vec2(self.medidas.pilula_ia.x * s + 70.0 * s, ALTURA_PILULA_IA * s),
            Peca::Titulo => self.tamanho_titulo(self.fonte_titulo, 1.0),
            Peca::Subtitulo => self.medidas.subtitulo * s,
            Peca::Moldura => vec2(350.0, 262.0) * s,
            Peca::Busto => vec2(180.0, 240.0) * s,
            Peca::Mao => vec2(380.0, 190.0) * s,
            Peca::Oficina => self.oficina.size(),
        }
    }

    /// Centro na composição final. As peças que saem de cena não têm lugar: ficam onde estavam.
    pub fn centro_final(&self, peca: Peca) -> Pos2 {
        match peca {
            Peca::Nuvens => self.nuvens.center(),
            Peca::Titulo => self.titulo,
            Peca::Subtitulo => self.subtitulo,
            Peca::Oficina => self.oficina.center(),
            Peca::PilulaIa | Peca::Moldura | Peca::Busto | Peca::Mao => self.fracao(0.5, 0.5),
        }
    }

    /// Um ponto da janela por fração da largura e da altura.
    pub fn fracao(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.tela.left() + x * self.tela.width(), self.tela.top() + y * self.tela.height())
    }

    /// Onde começam as cabeças da oficina na composição final.
    #[cfg(test)]
    pub fn cabecas(&self) -> f32 {
        self.oficina.top() + CABECAS * self.oficina.height()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn janela(w: f32, h: f32) -> Composicao {
        compor(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), Medidas::estimadas())
    }

    #[test]
    fn composicao_do_video_em_1440_por_900() {
        let c = janela(1440.0, 900.0);
        assert!((c.s - 1.0).abs() < 1e-4);
        assert!((c.fonte_titulo - FONTE_TITULO).abs() < 0.5, "título de ~125 px: {}", c.fonte_titulo);
        // v0.2.0: a oficina encolhe um pouco para caber inteira (antes descia para fora da base e a mesa ficava cortada).
        assert!(c.oficina.width() <= 1440.0 + 0.5 && c.oficina.width() >= 0.6 * 1440.0, "oficina larga e inteira: {}", c.oficina.width());
        assert!(c.oficina.bottom() >= 900.0 - 0.5, "presa à base");
        assert!((c.marca.y - 40.0).abs() < 1.0 && (c.marca.x - 720.0).abs() < 0.5, "marca no topo, ao centro");
        assert!(c.titulo.y < c.subtitulo.y && c.subtitulo.y < c.cabecas(), "título, subtítulo e oficina nessa ordem");
        // v0.2.0: a nuvem continua à esquerda, mas inteira dentro da janela (antes passava da borda e aparecia cortada).
        assert!(c.nuvens.left() >= 0.0 && c.nuvens.left() < 0.08 * 1440.0 && c.nuvens.center().y > c.titulo.y, "nuvem à esquerda, atrás da 2ª linha, inteira");
    }

    #[test]
    fn composicao_cabe_da_janela_minima_as_grandes() {
        for (w, h) in [(860.0, 620.0), (1280.0, 850.0), (1440.0, 900.0), (1920.0, 1080.0), (2560.0, 1080.0), (1000.0, 1000.0)] {
            let c = janela(w, h);
            let titulo = c.tamanho_final(Peca::Titulo);
            assert!(titulo.x <= 0.86 * w + 0.5, "título passa da janela em {w}×{h}: {}", titulo.x);
            assert!(c.titulo.y - titulo.y / 2.0 > c.marca.y, "título abaixo da marca em {w}×{h}");
            let subtitulo = c.tamanho_final(Peca::Subtitulo);
            assert!(subtitulo.x < w, "subtítulo cabe em {w}×{h}");
            assert!(c.titulo.y + titulo.y / 2.0 < c.subtitulo.y - subtitulo.y / 2.0, "título acima do subtítulo em {w}×{h}");
            let base_subtitulo = c.subtitulo.y + subtitulo.y / 2.0;
            assert!(base_subtitulo < c.cabecas(), "subtítulo encosta nas cabeças em {w}×{h}: {base_subtitulo} ≥ {}", c.cabecas());
            assert!(c.oficina.top() < h && c.oficina.bottom() >= h - 0.5, "oficina na base em {w}×{h}");
            // v0.2.0: inteira, nunca cortada pela base nem pelos lados (antes podia sumir 22 % pela base).
            assert!((c.oficina.bottom() - h).abs() < 0.5, "a oficina não passa da base em {w}×{h}");
            assert!(c.oficina.width() <= w + 0.5, "a oficina não passa dos lados em {w}×{h}");
            assert!(c.nuvens.left() >= -0.5, "a nuvem não passa da borda em {w}×{h}");
        }
    }

    #[test]
    fn titulo_encolhe_quando_a_janela_e_estreita() {
        let larga = Medidas { titulo_serifa: vec2(1400.0, 120.0), ..Medidas::estimadas() };
        let c = compor(Rect::from_min_size(Pos2::ZERO, vec2(860.0, 900.0)), larga);
        assert!(c.tamanho_final(Peca::Titulo).x <= 0.86 * 860.0 + 0.5);
        assert!(c.fonte_titulo < FONTE_TITULO * c.s);
    }
}
