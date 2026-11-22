//! Desenha a cena da abertura (`linha::Cena`) com o pintor do egui. Peças tortas são malhas giradas: o retângulo do
//! epaint não gira, então formas e imagens são montadas em volta da origem, tesseladas, giradas e levadas ao lugar; o
//! texto gira pelo próprio `TextShape`.
//!
//! Preto e branco (v0.1.5): as cores saem dos papéis do tema (`crate::tema`), nunca fixas no claro, mas cada uma vira
//! o cinza de mesma luminância (`cinza`), então nada na abertura tem matiz (R = G = B) e os contrastes provados no tema
//! continuam valendo. A palavra RIZOMA, o itálico do título, a pílula de clichê, as gravuras, os cursores com rótulo,
//! as seleções e as medidas saem todos nesses cinzas.

use super::composicao::{
    Composicao, ENTRELINHA_SEM_SERIFA, ENTRELINHA_SERIFA, FONTE_PEQUENA, FONTE_SUBTITULO, FONTE_TITULO_INICIAL,
    FONTE_TITULO_PEQUENO, LADO_MARCA, LARGURA_SUBTITULO, Medidas,
};
use super::imagens::{Encaixe, Imagens, Pronta, Tratamento, Visual};
use super::linha::{Caixa, Cena, CursorNaTela, Eixo, Medida, Peca, Selecao};
use super::textos;
use crate::desktop::movimento::GaleriaEscalavel;
use crate::motion::mix;
use crate::tema::{c_bright, c_card, c_ink, c_line, c_muted, c_paper, luminancia};
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
    emath::Rot2,
    epaint::{Mesh, RectShape, TessellationOptions, Tessellator, TextShape},
    pos2,
    text::{LayoutJob, TextFormat},
    vec2,
};
use std::sync::Arc;

/// Famílias registradas por `entrada::instalar_fontes`.
pub const SERIFA: &str = "rizoma-serifa";
pub const SERIFA_ITALICA: &str = "rizoma-serifa-italica";
const SEM_SERIFA: &str = "dm";
const SEM_SERIFA_NEGRITO: &str = "dm-bold";

/// O cinza opaco de mesma luminância relativa (WCAG) que `cor`: tira o matiz sem mudar o contraste com nada.
pub fn cinza(cor: Color32) -> Color32 {
    let l = luminancia(cor);
    let v = if l <= 0.003_130_8 { 12.92 * l } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
    Color32::from_gray((v * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// As cores da abertura no tema de agora: só cinzas (R = G = B).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cores {
    pub fundo: Color32,
    /// Títulos (inclusive o itálico de destaque), a palavra RIZOMA, cursores, seleções e medidas.
    pub tinta: Color32,
    pub suave: Color32,
    /// Tinta das gravuras P&B (a máscara do duotone): a própria tinta, preta no claro e clara no escuro.
    pub gravura: Color32,
    pub cartao: Color32,
    pub linha: Color32,
    pub vinheta: Color32,
    /// Filtro das imagens que não viram máscara (a logo, já em cinza) e opacidade da nuvem.
    pub original: Color32,
    pub nuvens_alfa: f32,
}

pub fn cores() -> Cores {
    let escuro = crate::tema::escuro();
    let tinta = cinza(c_ink());
    Cores {
        fundo: cinza(c_paper()),
        tinta,
        suave: cinza(c_muted()),
        gravura: tinta,
        cartao: cinza(if escuro { c_bright() } else { c_card() }),
        linha: cinza(c_line()),
        // Escurece as bordas sem esquentar o papel (antes puxava para o âmbar).
        vinheta: Color32::BLACK.gamma_multiply(if escuro { 0.5 } else { 0.13 }),
        original: if escuro { Color32::from_gray(226) } else { Color32::WHITE },
        nuvens_alfa: if escuro { 0.55 } else { 1.0 },
    }
}

fn fonte(familia: &str, tamanho: f32) -> FontId {
    FontId::new(tamanho.max(1.0), FontFamily::Name(familia.into()))
}

fn formato(familia: &str, tamanho: f32, cor: Color32) -> TextFormat {
    TextFormat { font_id: fonte(familia, tamanho), color: cor, ..Default::default() }
}

/// 1ª linha do título: as palavras de destaque em itálico (só no serifado), na mesma tinta.
fn job_titulo_1(tamanho: f32, serifa: bool, tinta: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (texto, destaque) in textos::TITULO_1 {
        let familia = match (serifa, destaque) {
            (true, true) => SERIFA_ITALICA,
            (true, false) => SERIFA,
            (false, _) => SEM_SERIFA_NEGRITO,
        };
        job.append(texto, 0.0, formato(familia, tamanho, tinta));
    }
    job
}

fn job_titulo_2(tamanho: f32, serifa: bool, tinta: Color32) -> LayoutJob {
    LayoutJob::single_section(textos::TITULO_2.into(), formato(if serifa { SERIFA } else { SEM_SERIFA_NEGRITO }, tamanho, tinta))
}

fn job_centralizado(texto: &str, formato: TextFormat, largura: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(texto.into(), formato);
    job.wrap.max_width = largura;
    job.halign = Align::Center;
    job
}

fn job_marca(tamanho: f32, cor: Color32) -> LayoutJob {
    let mut f = formato(SERIFA, tamanho, cor);
    f.extra_letter_spacing = tamanho * 0.2;
    LayoutJob::single_section(textos::MARCA.into(), f)
}

/// Mede os textos com as fontes do app (uma vez por abertura).
pub fn medir(ctx: &egui::Context) -> Medidas {
    ctx.fonts(|f| {
        let medir = |job: LayoutJob| f.layout_job(job).size();
        let tinta = Color32::WHITE;
        let serif = (medir(job_titulo_1(100.0, true, tinta)), medir(job_titulo_2(100.0, true, tinta)));
        let sem = (medir(job_titulo_1(100.0, false, tinta)), medir(job_titulo_2(100.0, false, tinta)));
        Medidas {
            titulo_serifa: vec2(serif.0.x.max(serif.1.x), serif.0.y),
            titulo_sem_serifa: vec2(sem.0.x.max(sem.1.x), sem.0.y),
            titulo_linha2: serif.1.x,
            subtitulo: medir(job_centralizado(textos::SUBTITULO, formato(SEM_SERIFA, FONTE_SUBTITULO, tinta), LARGURA_SUBTITULO)),
            pilula_ia: medir(LayoutJob::single_section(textos::PILULA_IA.into(), formato(SEM_SERIFA_NEGRITO, FONTE_PEQUENA, tinta))),
            marca: medir(job_marca(FONTE_PEQUENA, tinta)),
        }
    })
}

/// v0.1.6: o título e o subtítulo, que crescem durante a abertura, diagramados em poucos tamanhos fixos e escalados
/// (`movimento::GaleriaEscalavel`). Antes o tamanho da fonte mudava a cada quadro (arredondado): o texto andava aos
/// degraus de 1 px e cada tamanho novo rasterizava glifos no atlas de fonte, que crescia no meio da coreografia.
#[derive(Default)]
pub struct Textos {
    /// (lugar, galeria): 1 e 2 são as linhas do título sem serifa, 3 e 4 com serifa, 5 o subtítulo.
    galerias: Vec<(u8, GaleriaEscalavel)>,
}

impl Textos {
    /// A galeria de `job` escalada `k` vezes. O egui guarda a diagramação: enquanto o texto, o tamanho e a cor não
    /// mudam, a base é a mesma e a cópia escalada é refeita no lugar.
    fn escalada(&mut self, p: &Pincel, lugar: u8, job: LayoutJob, k: f32) -> Arc<Galley> {
        let base = p.layout(job);
        let i = match self.galerias.iter().position(|(l, _)| *l == lugar) {
            Some(i) => {
                if !self.galerias[i].1.de(&base) {
                    self.galerias[i].1 = GaleriaEscalavel::nova(base);
                }
                i
            }
            None => {
                self.galerias.push((lugar, GaleriaEscalavel::nova(base)));
                self.galerias.len() - 1
            }
        };
        self.galerias[i].1.em(k)
    }
}

/// Os tamanhos em que o título é diagramado: o da colagem (sem serifa), o pequeno depois de endireitar e o final.
fn ancoras_do_titulo(c: &Composicao) -> [f32; 3] {
    [FONTE_TITULO_INICIAL * c.s, FONTE_TITULO_PEQUENO * c.s, c.fonte_titulo].map(|t| t.max(6.0))
}

/// O tamanho de diagramação para um tamanho pedido (a menor âncora que não é menor que ele: a textura nunca é
/// ampliada) e a escala que leva até o pedido. Parado numa âncora, a escala é 1 e o texto sai nítido como sempre.
fn tamanho_de_desenho(exato: f32, ancoras: &[f32]) -> (f32, f32) {
    let acima = ancoras.iter().copied().filter(|a| *a >= exato - 1e-3).fold(f32::INFINITY, f32::min);
    let tamanho = if acima.is_finite() { acima } else { ancoras.iter().copied().fold(1.0, f32::max) };
    let k = exato / tamanho;
    (tamanho, if (k - 1.0).abs() < 1e-4 { 1.0 } else { k })
}

/// Diagrama uma vez todo texto da abertura nos tamanhos em que ele vai aparecer: os glifos entram no atlas de fonte no
/// primeiro quadro (atrás do papel, enquanto as imagens abrem) e nenhum entra no meio da coreografia.
pub fn aquecer(painter: &Painter, c: &Composicao, cores: &Cores, galerias: &mut Textos) {
    let p = Pincel::novo(painter);
    let [inicial, pequeno, final_] = ancoras_do_titulo(c);
    for (tamanho, serifa) in [(inicial, false), (pequeno, false), (pequeno, true), (final_, true)] {
        let lugar = if serifa { 3 } else { 1 };
        galerias.escalada(&p, lugar, job_titulo_1(tamanho, serifa, cores.tinta), 1.0);
        galerias.escalada(&p, lugar + 1, job_titulo_2(tamanho, serifa, cores.tinta), 1.0);
    }
    galerias.escalada(&p, 5, job_subtitulo(c, cores), 1.0);
    p.layout(LayoutJob::single_section(textos::PILULA_IA.into(), formato(SEM_SERIFA_NEGRITO, FONTE_PEQUENA * c.s, cores.fundo)));
    p.layout(job_marca(FONTE_PEQUENA * c.s, cores.tinta));
    let mono = |texto: &str, tamanho: f32| LayoutJob::single_section(texto.into(), TextFormat { font_id: FontId::monospace(tamanho), color: cores.fundo, ..Default::default() });
    // Os rótulos dos cursores (`cursor`) e os números das medidas (`medida`), nos tamanhos deles.
    p.layout(mono("claude codex grok opencode hermes", 10.0 * (c.s * 1.15).clamp(0.85, 1.4)));
    p.layout(mono("0123456789-", 9.5 * c.s.clamp(0.8, 1.3)));
}

/// O subtítulo no tamanho final (as outras escalas saem dele).
fn job_subtitulo(c: &Composicao, cores: &Cores) -> LayoutJob {
    job_centralizado(textos::SUBTITULO, formato(SEM_SERIFA, FONTE_SUBTITULO * c.s, cores.suave), LARGURA_SUBTITULO * c.s)
}

/// O pincel: o pintor da camada da abertura e um tesselador para as formas giradas.
struct Pincel<'a> {
    painter: &'a Painter,
    tess: Tessellator,
}

impl<'a> Pincel<'a> {
    fn novo(painter: &'a Painter) -> Self {
        let ctx = painter.ctx();
        let tess = Tessellator::new(ctx.pixels_per_point(), TessellationOptions::default(), ctx.fonts(|f| f.font_image_size()), Vec::new());
        Self { painter, tess }
    }

    fn malha(&mut self, formas: Vec<Shape>) -> Mesh {
        let mut mesh = Mesh::default();
        for forma in formas {
            self.tess.tessellate_shape(forma, &mut mesh);
        }
        mesh
    }

    fn por(&self, mut mesh: Mesh, centro: Pos2, angulo: f32) {
        if mesh.is_empty() {
            return;
        }
        mesh.rotate(Rot2::from_angle(angulo), Pos2::ZERO);
        mesh.translate(centro.to_vec2());
        self.painter.add(Shape::mesh(mesh));
    }

    /// Formas montadas em volta da origem, giradas e levadas ao centro.
    fn formas(&mut self, centro: Pos2, angulo: f32, formas: Vec<Shape>) {
        let mesh = self.malha(formas);
        self.por(mesh, centro, angulo);
    }

    /// Imagem que esmaece da fração `de` da largura até a borda direita (fica com `ate` da opacidade): a cauda da
    /// nuvem não passa por baixo do subtítulo.
    fn quad_esmaecido(&self, textura: egui::TextureId, caixa: Caixa, cor: Color32, de: f32, ate: f32) {
        let r = Rect::from_center_size(Pos2::ZERO, caixa.tamanho);
        let mut mesh = Mesh::with_texture(textura);
        let x = |u: f32| r.left() + u * r.width();
        for (u, alfa) in [(0.0, 1.0), (de, 1.0), (1.0, ate)] {
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x(u), r.top()), uv: pos2(u, 0.0), color: cor.gamma_multiply(alfa) });
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x(u), r.bottom()), uv: pos2(u, 1.0), color: cor.gamma_multiply(alfa) });
        }
        for i in 0..2u32 {
            let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
            mesh.add_triangle(a, b, d);
            mesh.add_triangle(a, d, c);
        }
        self.por(mesh, caixa.centro, caixa.angulo);
    }

    fn quad(&self, textura: egui::TextureId, caixa: Caixa, uv: Rect, cor: Color32) {
        let mut mesh = Mesh::with_texture(textura);
        mesh.add_rect_with_uv(Rect::from_center_size(Pos2::ZERO, caixa.tamanho), uv, cor);
        self.por(mesh, caixa.centro, caixa.angulo);
    }

    /// Texto centrado em `centro`, girado em volta dele.
    fn texto(&self, galley: Arc<Galley>, centro: Pos2, angulo: f32, alfa: f32) {
        if alfa <= 0.001 {
            return;
        }
        let pos = centro - galley.rect.center().to_vec2();
        let forma = TextShape::new(pos, galley, Color32::PLACEHOLDER).with_angle_and_anchor(angulo, Align2::CENTER_CENTER).with_opacity_factor(alfa);
        self.painter.add(forma);
    }

    fn layout(&self, job: LayoutJob) -> Arc<Galley> {
        self.painter.layout_job(job)
    }
}

fn retangulo(tamanho: Vec2) -> Rect {
    Rect::from_center_size(Pos2::ZERO, tamanho)
}

/// O tamanho que cabe em `caixa` mantendo a proporção da imagem.
fn conter(caixa: Vec2, imagem: Vec2) -> Vec2 {
    if imagem.x <= 0.0 || imagem.y <= 0.0 {
        return caixa;
    }
    let k = (caixa.x / imagem.x).min(caixa.y / imagem.y);
    imagem * k
}

/// O recorte da imagem (uv) que cobre `caixa` sem deformar.
fn cobrir(caixa: Vec2, imagem: Vec2) -> Rect {
    if imagem.x <= 0.0 || imagem.y <= 0.0 || caixa.x <= 0.0 || caixa.y <= 0.0 {
        return Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    }
    let (rc, ri) = (caixa.x / caixa.y, imagem.x / imagem.y);
    if ri > rc {
        let w = rc / ri;
        Rect::from_min_max(pos2((1.0 - w) / 2.0, 0.0), pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = ri / rc;
        Rect::from_min_max(pos2(0.0, (1.0 - h) / 2.0), pos2(1.0, (1.0 + h) / 2.0))
    }
}

fn cor_da_imagem(pronta: &Pronta, cores: &Cores, alfa: f32) -> Color32 {
    match pronta.tratamento {
        Tratamento::Duotone => cores.gravura.gamma_multiply(alfa),
        Tratamento::Original => cores.original.gamma_multiply(alfa),
    }
}

/// A imagem do encaixe dentro da caixa (ou o substituto). `base`: a imagem assenta no pé da caixa.
fn imagem_ou_substituto(p: &mut Pincel, imagens: &Imagens, encaixe: Encaixe, caixa: Caixa, alfa: f32, cores: &Cores, base: bool) {
    match imagens.visual(encaixe) {
        Visual::Imagem(pronta) => {
            let tamanho = conter(caixa.tamanho, pronta.textura.size_vec2());
            let desce = if base { (caixa.tamanho.y - tamanho.y) / 2.0 } else { 0.0 };
            let centro = caixa.centro + Rot2::from_angle(caixa.angulo) * vec2(0.0, desce);
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            let caixa = Caixa { centro, tamanho, angulo: caixa.angulo };
            if encaixe == Encaixe::Nuvens {
                p.quad_esmaecido(pronta.textura.id(), caixa, cor_da_imagem(pronta, cores, alfa), 0.5, 0.15);
            } else {
                p.quad(pronta.textura.id(), caixa, uv, cor_da_imagem(pronta, cores, alfa));
            }
        }
        Visual::Substituto => {
            let formas = substituto(encaixe, caixa.tamanho, cores, alfa);
            p.formas(caixa.centro, caixa.angulo, formas);
        }
    }
}

/// Substitutos neutros: formas na cor do tema, sem texto, com a silhueta do que a imagem vai mostrar.
pub fn substituto(encaixe: Encaixe, t: Vec2, cores: &Cores, alfa: f32) -> Vec<Shape> {
    let tom = |k: f32| mix(cores.fundo, cores.tinta, k).gamma_multiply(alfa);
    let ret = |centro: Pos2, tamanho: Vec2, raio: f32, k: f32| Shape::Rect(RectShape::filled(Rect::from_center_size(centro, tamanho), raio, tom(k)));
    let circ = |centro: Pos2, raio: f32, k: f32| Shape::circle_filled(centro, raio, tom(k));
    let (w, h) = (t.x, t.y);
    match encaixe {
        Encaixe::Oficina => {
            // Mesa comprida e cinco figuras debruçadas sobre ela.
            let mut formas = Vec::new();
            for i in 0..5 {
                let x = -w / 2.0 + w * (0.12 + 0.19 * i as f32);
                let corpo = pos2(x, h * 0.5 - h * 0.2 - h * 0.2);
                formas.push(ret(corpo, vec2(0.13 * w, 0.46 * h), 0.05 * w, 0.13 + 0.03 * (i % 2) as f32));
                formas.push(circ(pos2(x, corpo.y - 0.3 * h), 0.09 * h, 0.17));
            }
            formas.push(ret(pos2(0.0, h * 0.5 - h * 0.1), vec2(w, 0.2 * h), 0.02 * h, 0.24));
            formas
        }
        Encaixe::Nuvens => [(-0.30, 0.05, 0.32), (-0.13, -0.08, 0.40), (0.04, 0.08, 0.30), (-0.40, 0.20, 0.22), (0.21, 0.22, 0.16), (0.35, 0.28, 0.10)]
            .into_iter()
            .map(|(x, y, r)| circ(pos2(x * w, y * h), r * h, if crate::tema::escuro() { 0.12 } else { 0.07 }))
            .collect(),
        Encaixe::Moldura => {
            // Uma janela em arco diante de um horizonte; o arco nunca passa do topo, em qualquer proporção.
            let vao = (0.36 * w).min(0.5 * h);
            vec![
                ret(Pos2::ZERO, t, 0.0, 0.08),
                ret(pos2(0.0, 0.12 * h), vec2(vao, 0.62 * h), 0.0, 0.15),
                circ(pos2(0.0, -0.19 * h), vao / 2.0, 0.15),
                ret(pos2(0.0, 0.32 * h), vec2(w, 0.02 * h), 0.0, 0.3),
            ]
        }
        Encaixe::Busto => vec![
            ret(pos2(0.0, 0.32 * h), vec2(0.55 * w, 0.36 * h), 0.03 * w, 0.18),
            ret(pos2(0.0, 0.02 * h), vec2(0.8 * w, 0.28 * h), 0.12 * w, 0.14),
            circ(pos2(0.0, -0.25 * h), (0.2 * w).min(0.22 * h), 0.16),
        ],
        Encaixe::Mao => {
            // Braço na diagonal, mão e um pincel.
            let braco: Vec<Pos2> = [(-0.5, -0.18), (-0.45, -0.32), (0.2, 0.02), (0.15, 0.16)].iter().map(|&(x, y)| pos2(x * w, y * h)).collect();
            vec![
                Shape::convex_polygon(braco, tom(0.15), Stroke::NONE),
                circ(pos2(0.2 * w, 0.1 * h), 0.12 * h, 0.18),
                Shape::line_segment([pos2(0.22 * w, 0.1 * h), pos2(0.48 * w, 0.42 * h)], Stroke::new(3.0_f32, tom(0.35))),
            ]
        }
        Encaixe::Logo => vec![Shape::Rect(RectShape::new(retangulo(t), 0.22 * w, Color32::from_gray(10).gamma_multiply(alfa), Stroke::new(1.0_f32, Color32::from_gray(150).gamma_multiply(alfa)), StrokeKind::Inside))],
        Encaixe::Textura => Vec::new(),
    }
}

/// O fim do degradê da pílula de clichê: a tinta 30 % puxada para o papel (o texto no papel ainda lê a 4,5:1).
fn meio_tom(cores: &Cores) -> Color32 {
    mix(cores.tinta, cores.fundo, 0.3)
}

/// A pílula de clichê "de IA", em cinza: degradê da tinta para o meio-tom, brilho e uma estrela, com o texto no papel.
fn pilula_ia(p: &mut Pincel, caixa: Caixa, escala: f32, alfa: f32, s: f32, cores: &Cores) {
    let (de, ate) = (cores.tinta, meio_tom(cores));
    let r = retangulo(caixa.tamanho);
    let raio = caixa.tamanho.y / 2.0;
    let brilho = Shape::Rect(RectShape::filled(r.translate(vec2(0.0, 5.0 * s)).expand(3.0 * s), raio, cores.tinta.gamma_multiply(0.3 * alfa)).with_blur_width(20.0 * s));
    p.formas(caixa.centro, caixa.angulo, vec![brilho]);
    let mut mesh = p.malha(vec![Shape::Rect(RectShape::filled(r, raio, Color32::WHITE))]);
    for v in &mut mesh.vertices {
        let k = ((v.pos.x - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0);
        v.color = mix(de, ate, k).gamma_multiply(v.color.a() as f32 / 255.0 * alfa);
    }
    p.por(mesh, caixa.centro, caixa.angulo);
    let estrela_x = r.right() - 28.0 * s * escala;
    let (grande, pequena) = (9.0 * s * escala, 3.2 * s * escala);
    let losango = |a: Vec2, b: Vec2| Shape::convex_polygon(vec![pos2(estrela_x, 0.0) - a, pos2(estrela_x, 0.0) + b, pos2(estrela_x, 0.0) + a, pos2(estrela_x, 0.0) - b], cores.fundo.gamma_multiply(alfa), Stroke::NONE);
    p.formas(caixa.centro, caixa.angulo, vec![losango(vec2(0.0, grande), vec2(pequena, 0.0)), losango(vec2(grande, 0.0), vec2(0.0, pequena))]);
    let galley = p.layout(LayoutJob::single_section(textos::PILULA_IA.into(), formato(SEM_SERIFA_NEGRITO, FONTE_PEQUENA * s * escala, cores.fundo)));
    let centro = caixa.ponto(-14.0 * s * escala / caixa.tamanho.x.max(1.0), 0.0);
    p.texto(galley, centro, caixa.angulo, alfa);
}

fn titulo(p: &mut Pincel, c: &Composicao, cena: &Cena, cores: &Cores, galerias: &mut Textos) {
    let pose = cena.pose(Peca::Titulo);
    let caixa = cena.caixa(Peca::Titulo);
    // O tamanho exato da pose, contínuo; o texto é diagramado numa âncora e escalado até ele.
    let exato = (c.fonte_titulo * pose.escala).max(6.0);
    let (tamanho, k) = tamanho_de_desenho(exato, &ancoras_do_titulo(c));
    for (serifa, alfa) in [(false, 1.0 - cena.serifa), (true, cena.serifa)] {
        if alfa <= 0.001 {
            continue;
        }
        let entrelinha = if serifa { ENTRELINHA_SERIFA } else { ENTRELINHA_SEM_SERIFA } * exato;
        let giro = Rot2::from_angle(caixa.angulo);
        let lugar = if serifa { 3 } else { 1 };
        let l1 = galerias.escalada(p, lugar, job_titulo_1(tamanho, serifa, cores.tinta), k);
        let l2 = galerias.escalada(p, lugar + 1, job_titulo_2(tamanho, serifa, cores.tinta), k);
        p.texto(l1, caixa.centro + giro * vec2(0.0, -entrelinha / 2.0), caixa.angulo, alfa * pose.alfa);
        p.texto(l2, caixa.centro + giro * vec2(0.0, entrelinha / 2.0), caixa.angulo, alfa * pose.alfa);
    }
}

fn subtitulo(p: &mut Pincel, c: &Composicao, cena: &Cena, cores: &Cores, galerias: &mut Textos) {
    let pose = cena.pose(Peca::Subtitulo);
    let caixa = cena.caixa(Peca::Subtitulo);
    // Diagramado no tamanho final e escalado pela pose: as mesmas quebras de linha em qualquer escala.
    let galley = galerias.escalada(p, 5, job_subtitulo(c, cores), pose.escala);
    p.texto(galley, caixa.centro, caixa.angulo, pose.alfa);
}

fn moldura(p: &mut Pincel, imagens: &Imagens, caixa: Caixa, alfa: f32, cores: &Cores, s: f32) {
    let r = retangulo(caixa.tamanho);
    let dentro = r.shrink(14.0 * s);
    let sombra = Shape::Rect(RectShape::filled(r.translate(vec2(5.0, 12.0) * s), 2.0 * s, Color32::BLACK.gamma_multiply(0.22 * alfa)).with_blur_width(26.0 * s));
    let quadro = Shape::Rect(RectShape::new(r, 3.0 * s, cores.cartao.gamma_multiply(alfa), Stroke::new(1.0_f32, cores.linha.gamma_multiply(alfa)), StrokeKind::Inside));
    p.formas(caixa.centro, caixa.angulo, vec![sombra, quadro]);
    let interna = Caixa { tamanho: dentro.size(), ..caixa };
    match imagens.visual(Encaixe::Moldura) {
        Visual::Imagem(pronta) => p.quad(pronta.textura.id(), interna, cobrir(dentro.size(), pronta.textura.size_vec2()), cor_da_imagem(pronta, cores, alfa)),
        Visual::Substituto => {
            let formas = substituto(Encaixe::Moldura, dentro.size(), cores, alfa);
            p.formas(caixa.centro, caixa.angulo, formas);
        }
    }
    let filete = Shape::Rect(RectShape::stroke(dentro, 0.0, Stroke::new(1.0_f32, cores.tinta.gamma_multiply(0.3 * alfa)), StrokeKind::Outside));
    p.formas(caixa.centro, caixa.angulo, vec![filete]);
}

fn textura(p: &Pincel, c: &Composicao, imagens: &Imagens, cores: &Cores) {
    let Visual::Imagem(pronta) = imagens.visual(Encaixe::Textura) else { return };
    let lado = 512.0 * c.s;
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(c.tela.width() / lado, c.tela.height() / lado));
    let cor = match pronta.tratamento {
        Tratamento::Duotone => cores.gravura.gamma_multiply(0.07),
        Tratamento::Original => Color32::WHITE.gamma_multiply(0.08),
    };
    p.painter.image(pronta.textura.id(), c.tela, uv, cor);
}

/// Vinheta das bordas: um anel do centro (transparente) até além das bordas (cor da vinheta).
fn vinheta(p: &Pincel, tela: Rect, forca: f32, cor: Color32) {
    if forca <= 0.001 {
        return;
    }
    let n = 48u32;
    let centro = tela.center();
    let (rx, ry) = (0.62 * tela.width() / 2.0, 0.56 * tela.height() / 2.0);
    let mut mesh = Mesh::default();
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let dir = vec2(a.cos(), a.sin());
        let ate_a_borda = (tela.width() / 2.0 / dir.x.abs().max(1e-4)).min(tela.height() / 2.0 / dir.y.abs().max(1e-4));
        mesh.colored_vertex(centro + vec2(dir.x * rx, dir.y * ry), Color32::TRANSPARENT);
        mesh.colored_vertex(centro + dir * ate_a_borda * 1.45, cor.gamma_multiply(forca));
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(2 * i, 2 * i + 1, 2 * j + 1);
        mesh.add_triangle(2 * i, 2 * j + 1, 2 * j);
    }
    p.painter.add(Shape::mesh(mesh));
}

/// Etiqueta de cursor: caixa na tinta e o nome no papel (o par de maior contraste do tema).
fn etiqueta(p: &Pincel, texto: &str, canto: Pos2, cores: &Cores, alfa: f32, k: f32) -> Rect {
    let galley = p.layout(LayoutJob::single_section(texto.into(), TextFormat { font_id: FontId::monospace(10.0 * k), color: cores.fundo, ..Default::default() }));
    let caixa = Rect::from_min_size(canto, galley.size() + vec2(10.0, 5.0) * k);
    p.painter.rect_filled(caixa, 3.0 * k, cores.tinta.gamma_multiply(alfa));
    p.painter.add(TextShape::new(caixa.min + vec2(5.0, 2.5) * k, galley, Color32::PLACEHOLDER).with_opacity_factor(alfa));
    caixa
}

fn selecao(p: &Pincel, sel: &Selecao, cores: &Cores, s: f32) {
    let cantos = sel.caixa.cantos();
    let traco = Stroke::new(1.2_f32.max(s), cores.tinta.gamma_multiply(sel.alfa));
    if sel.tracejada {
        let caminho = [cantos[0], cantos[1], cantos[2], cantos[3], cantos[0]];
        p.painter.extend(Shape::dashed_line(&caminho, Stroke::new(1.0_f32, traco.color), 5.0 * s, 4.0 * s));
        return;
    }
    p.painter.add(Shape::closed_line(cantos.to_vec(), traco));
    for canto in cantos {
        p.painter.rect(Rect::from_center_size(canto, Vec2::splat(6.5 * s.max(0.8))), 0.0, cores.fundo.gamma_multiply(sel.alfa), Stroke::new(1.0_f32, traco.color), StrokeKind::Middle);
    }
}

fn medida(p: &Pincel, m: &Medida, cores: &Cores, s: f32) {
    let cor = cores.tinta.gamma_multiply(m.alfa);
    let traco = Stroke::new(1.0_f32, cor);
    p.painter.line_segment([m.de, m.ate], traco);
    let marca = match m.eixo {
        Eixo::Vertical => vec2(5.0 * s, 0.0),
        Eixo::Horizontal => vec2(0.0, 5.0 * s),
    };
    for ponta in [m.de, m.ate] {
        p.painter.line_segment([ponta - marca, ponta + marca], traco);
    }
    if let Some(alvo) = m.alvo {
        let cantos = alvo.crescida(4.0 * s).cantos();
        p.painter.extend(Shape::dashed_line(&[cantos[0], cantos[1], cantos[2], cantos[3], cantos[0]], Stroke::new(1.0_f32, cor.gamma_multiply(0.8)), 5.0 * s, 4.0 * s));
    }
    let meio = m.de + (m.ate - m.de) / 2.0;
    let k = s.clamp(0.8, 1.3);
    let galley = p.layout(LayoutJob::single_section(m.valor.to_string(), TextFormat { font_id: FontId::monospace(9.5 * k), color: cores.fundo, ..Default::default() }));
    let caixa = Rect::from_center_size(meio, galley.size() + vec2(8.0, 4.0) * k);
    p.painter.rect_filled(caixa, 2.5 * k, cor);
    p.painter.add(TextShape::new(caixa.min + vec2(4.0, 2.0) * k, galley, Color32::PLACEHOLDER).with_opacity_factor(m.alfa));
}

/// Cursor com rótulo, neutro: seta na tinta com contorno no papel e o nome do agente na etiqueta.
fn cursor(p: &Pincel, k: &CursorNaTela, cores: &Cores, s: f32) {
    let e = (s * 1.15).clamp(0.85, 1.4);
    let seta: Vec<Pos2> = [(0.0, 0.0), (0.0, 16.0), (4.5, 12.2), (11.6, 11.6)].iter().map(|&(x, y)| k.ponta + vec2(x, y) * e).collect();
    p.painter.add(Shape::convex_polygon(seta, cores.tinta.gamma_multiply(k.alfa), Stroke::new(1.3_f32, cores.fundo.gamma_multiply(k.alfa))));
    etiqueta(p, k.nome, k.ponta + vec2(10.0, 15.0) * e, cores, k.alfa, e);
}

fn marca(p: &Pincel, c: &Composicao, imagens: &Imagens, cores: &Cores) {
    let lado = LADO_MARCA * c.s;
    let esquerda = c.marca.x - c.tamanho_marca.x / 2.0;
    let quadrado = Rect::from_min_size(pos2(esquerda, c.marca.y - lado / 2.0), Vec2::splat(lado));
    match imagens.visual(Encaixe::Logo) {
        // A logo chega em cinza (`imagens::decodificar`); o filtro branco a desenha como veio.
        Visual::Imagem(pronta) => {
            p.painter.image(pronta.textura.id(), quadrado, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        Visual::Substituto => {
            for forma in substituto(Encaixe::Logo, quadrado.size(), cores, 1.0) {
                let mut forma = forma;
                forma.translate(quadrado.center().to_vec2());
                p.painter.add(forma);
            }
        }
    }
    let galley = p.layout(job_marca(FONTE_PEQUENA * c.s, cores.tinta));
    p.texto(galley.clone(), pos2(quadrado.right() + 10.0 * c.s + galley.size().x / 2.0, c.marca.y), 0.0, 1.0);
}

/// Desenha a cena inteira.
pub fn desenhar(painter: &Painter, c: &Composicao, cena: &Cena, imagens: &Imagens, cores: &Cores, galerias: &mut Textos) {
    let mut p = Pincel::novo(painter);
    let s = c.s;
    painter.rect_filled(c.tela, 0.0, cores.fundo);
    textura(&p, c, imagens, cores);
    for peca in Peca::TODAS {
        let pose = cena.pose(peca);
        let caixa = cena.caixa(peca);
        if pose.alfa <= 0.001 || !caixa.envoltorio().intersects(c.tela) {
            continue;
        }
        match peca {
            Peca::Nuvens => imagem_ou_substituto(&mut p, imagens, Encaixe::Nuvens, caixa, pose.alfa * cores.nuvens_alfa, cores, false),
            Peca::PilulaIa => pilula_ia(&mut p, caixa, pose.escala, pose.alfa, s, cores),
            Peca::Titulo => titulo(&mut p, c, cena, cores, galerias),
            Peca::Subtitulo => subtitulo(&mut p, c, cena, cores, galerias),
            Peca::Moldura => moldura(&mut p, imagens, caixa, pose.alfa, cores, s),
            Peca::Busto => {
                // v0.1.6: o busto da colagem acompanha o ponteiro com o olhar, uns poucos px numa mola sem balanço
                // (`movimento::olhar`); a coreografia é a mesma.
                let olhar = crate::desktop::movimento::olhar(painter.ctx(), egui::Id::new("entrada-busto-olhar"), caixa.centro, 4.0 * s);
                imagem_ou_substituto(&mut p, imagens, Encaixe::Busto, Caixa { centro: caixa.centro + olhar, ..caixa }, pose.alfa, cores, false)
            }
            Peca::Oficina => imagem_ou_substituto(&mut p, imagens, Encaixe::Oficina, caixa, pose.alfa, cores, true),
            Peca::Mao => imagem_ou_substituto(&mut p, imagens, Encaixe::Mao, caixa, pose.alfa, cores, false),
        }
    }
    vinheta(&p, c.tela, cena.vinheta, cores.vinheta);
    for sel in &cena.selecoes {
        selecao(&p, sel, cores, s);
    }
    for m in &cena.medidas {
        medida(&p, m, cores, s);
    }
    for clique in &cena.cliques {
        p.painter.circle_stroke(clique.centro, clique.raio, Stroke::new(1.5_f32, cores.tinta.gamma_multiply(clique.alfa)));
    }
    for k in &cena.cursores {
        cursor(&p, k, cores, s);
    }
    marca(&p, c, imagens, cores);
}

#[cfg(test)]
#[path = "../../../tests/regression/abertura-titulo-cresce-aos-saltos.rs"]
mod abertura_titulo_cresce_aos_saltos;

#[cfg(test)]
#[path = "../../../tests/regression/abertura-tempo-por-quadro.rs"]
mod abertura_tempo_por_quadro;

/// Testes: R = G = B, com 2 níveis de folga para o arredondamento.
#[cfg(test)]
pub fn sem_matiz(c: Color32) -> bool {
    let (max, min) = (c.r().max(c.g()).max(c.b()), c.r().min(c.g()).min(c.b()));
    max - min <= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutos_nao_tem_texto_e_ocupam_a_caixa() {
        let cores = Cores {
            fundo: Color32::WHITE,
            tinta: Color32::BLACK,
            suave: Color32::GRAY,
            gravura: Color32::BLACK,
            cartao: Color32::WHITE,
            linha: Color32::GRAY,
            vinheta: Color32::BLACK,
            original: Color32::WHITE,
            nuvens_alfa: 1.0,
        };
        for encaixe in Encaixe::TODOS {
            let formas = substituto(encaixe, vec2(300.0, 100.0), &cores, 1.0);
            assert!(formas.iter().all(|f| !matches!(f, Shape::Text(_))), "{encaixe:?} sem texto de placeholder");
            if encaixe != Encaixe::Textura {
                assert!(!formas.is_empty(), "{encaixe:?} desenha alguma coisa");
                let caixa = formas.iter().map(Shape::visual_bounding_rect).reduce(|a, b| a.union(b)).unwrap();
                let limite = Rect::from_center_size(Pos2::ZERO, vec2(300.0, 100.0)).expand(2.0);
                assert!(limite.contains_rect(caixa), "{encaixe:?} fica dentro da caixa: {caixa:?}");
            }
        }
    }

    #[test]
    fn ajustes_de_imagem_mantem_a_proporcao() {
        let v = conter(vec2(300.0, 100.0), vec2(2172.0, 724.0));
        assert!((v.x / v.y - 3.0).abs() < 0.01 && v.x <= 300.0 + 0.01);
        let uv = cobrir(vec2(100.0, 100.0), vec2(400.0, 200.0));
        assert!((uv.width() - 0.5).abs() < 1e-4 && (uv.height() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn cinza_tira_o_matiz_e_guarda_a_luminancia() {
        // O azul-petróleo que era o destaque da abertura, a tinta e o papel da Sett.
        for cor in [crate::tema::SETT_VERDE_TEXTO, crate::tema::SETT_INK, crate::tema::SETT_PAPER, crate::tema::SETT_CYAN, Color32::from_rgb(200, 64, 50)] {
            let g = cinza(cor);
            assert!(g.r() == g.g() && g.g() == g.b() && g.a() == 255, "{cor:?} → {g:?}");
            assert!((luminancia(g) - luminancia(cor)).abs() < 0.006, "{cor:?}: {} ≠ {}", luminancia(g), luminancia(cor));
        }
        assert_eq!(cinza(Color32::BLACK), Color32::BLACK);
        assert_eq!(cinza(Color32::WHITE), Color32::WHITE);
    }

    // v0.1.5: a abertura ficou preto e branco; o acento azul-petróleo (e a pílula "Entrar" que o usava) saiu, então o
    // contraste do acento deu lugar à prova de que toda cor é cinza.
    #[test]
    fn cores_da_abertura_sao_cinza_e_leem_nos_dois_temas() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        for escuro in [false, true] {
            crate::tema::definir_escuro(escuro);
            let c = cores();
            for (nome, cor) in [("fundo", c.fundo), ("tinta", c.tinta), ("suave", c.suave), ("gravura", c.gravura), ("cartao", c.cartao), ("linha", c.linha), ("vinheta", c.vinheta), ("original", c.original)] {
                assert!(sem_matiz(cor), "{nome} tem matiz no {escuro}: {cor:?}");
            }
            assert!(crate::tema::contraste(c.tinta, c.fundo) >= 7.0, "título e RIZOMA no {escuro}");
            assert!(crate::tema::contraste(c.suave, c.fundo) >= 4.5, "subtítulo no {escuro}");
            assert!(crate::tema::contraste(c.fundo, c.tinta) >= 4.5, "rótulo dos cursores no {escuro}");
            assert!(crate::tema::contraste(c.fundo, meio_tom(&c)) >= 4.5, "texto da pílula de clichê no {escuro}");
            assert_eq!(c.gravura, c.tinta, "gravura em tinta pura, sem duotone colorido");
        }
        crate::tema::definir_escuro(false);
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/abertura-cor-diferente-do-app.rs"]
mod abertura_cor_diferente_do_app;
