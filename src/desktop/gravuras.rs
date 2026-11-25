//! Placas de gravura da interface: as mesmas gravuras da abertura, encaixadas nos cabeçalhos de página, nos estados
//! vazios, no grão dos cartões e na base das telas largas. Cada placa é um PNG preto e branco embutido pelo `build.rs`
//! (`assets/interface/` para as novas; as que já têm papel na abertura usam os bytes de `assets/entrada/`).
//!
//! O duotone fica no código, como em `entrada/imagens.rs`: o branco some, o preto vira a tinta do tema (`c_ink`, que
//! acompanha a paleta clara e a escura). Imagem colorida desenha como veio. A logo não é placa e nunca passa por aqui.
//! Placa ausente (ou PNG que não abre) vira um substituto neutro nas cores do tema; enquanto a placa abre em segundo
//! plano, o lugar fica vazio e o resto da tela não espera.
//!
//! v0.1.6, a história dentro do app (`../HISTORIA.md`): cada tela é um capítulo da mesma obra, e a placa de cada tela
//! é a gravura do capítulo dela (`Placa::capitulo`). As nuvens não têm capítulo: são a ociosidade, a base das telas
//! largas e os estados vazios sem gravura própria. Os textos de capítulo ficam no worker de direção; aqui só a placa.
//!
//! | Placa | Arquivo | Tamanho (proporção) | Papel | Capítulo | Onde |
//! |---|---|---|---|---|---|
//! | `Olhos` | `interface/olhos.png` | 1254×1254 (1:1) | busca | III. O olhar | busca da Memória sem resultado |
//! | `Rede` | `interface/rede.png` | 1254×1254 (1:1) | busca de bots / conectividade | IV. A rede | cabeçalho de Bots e automações (mapa), conversa entre bots vazia |
//! | `Maos` | `interface/maos.png` | 1536×1024 (3:2) | orquestração | V. As mãos | cabeçalho de Bots e automações (rotinas), workflows vazios, bot sem rotina |
//! | `Mao` | `entrada/mao.png` | 1400×700 (2:1) | automação | V. As mãos | automações do Rizoma vazias |
//! | `Portal` | `interface/portal.png` | 1199×1312 (~11:12) | conta | VI. O portal | cabeçalho de Uso |
//! | `Moldura` | `entrada/moldura.png` | 1200×900 (4:3) | memória | VII. O arquivo | cabeçalho da Memória |
//! | `Oficina` | `interface/oficina-gravura.png` (senão `entrada/oficina.png`) | 1983×793 (5:2) | oficina / projetos | VIII. A oficina | faixa de cabeçalho do projeto |
//! | `Escada` | `interface/escada.png` | 1024×1536 (2:3) | fechamento de jornada | IX. A escada | diff limpo, nada para commit |
//! | `Nuvens` | `interface/nuvens-gravura.png` (senão `entrada/nuvens.png`) | 2172×724 (3:1) | ociosidade e estados vazios | — | base das telas largas, nenhuma issue aberta |
//! | `Busto` | `entrada/busto.png` | 900×1200 (3:4) | segurança | — (fora da tabela) | cabeçalho de Configurações |
//! | `Textura` | `entrada/textura.png` | 1024×1024 (1:1) | grão dos cartões | — (a folha) | todo `card` |

use super::entrada::imagens::{e_monocromatica, esfumar_bordas, para_mascara};
use crate::motion::mix;
use super::espaco;
use crate::tema::{c_ink, c_paper};
use eframe::egui::{
    self, Color32, ColorImage, Pos2, Rect, RichText, Shape, TextureFilter, TextureHandle, TextureId, TextureOptions,
    TextureWrapMode, Ui, Vec2, epaint::RectShape, layers::ShapeIdx, pos2, vec2,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

mod entrada {
    include!(concat!(env!("OUT_DIR"), "/entrada_imagens.rs"));
}
mod interface {
    include!(concat!(env!("OUT_DIR"), "/interface_imagens.rs"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::desktop) enum Placa {
    Rede,
    Olhos,
    Maos,
    Portal,
    Escada,
    Moldura,
    Mao,
    Busto,
    Textura,
    Oficina,
    Nuvens,
}

/// De que pasta de `assets/` a placa vem.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Pasta {
    Interface,
    Entrada,
}

/// O contrato de cada placa (a tabela do começo do módulo); os testes conferem a ficha contra o `build.rs` e o PNG.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Ficha {
    pub pasta: Pasta,
    pub arquivo: &'static str,
    pub largura: u32,
    pub altura: u32,
    pub papel: &'static str,
    pub prompt: &'static str,
}

impl Placa {
    pub const TODAS: [Placa; 11] = [
        Placa::Rede,
        Placa::Olhos,
        Placa::Maos,
        Placa::Portal,
        Placa::Escada,
        Placa::Moldura,
        Placa::Mao,
        Placa::Busto,
        Placa::Textura,
        Placa::Oficina,
        Placa::Nuvens,
    ];

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn ficha(self) -> Ficha {
        let nova = |arquivo, largura, altura, papel, prompt| Ficha { pasta: Pasta::Interface, arquivo, largura, altura, papel, prompt };
        let reuso = |arquivo, largura, altura, papel, prompt| Ficha { pasta: Pasta::Entrada, arquivo, largura, altura, papel, prompt };
        match self {
            Placa::Rede => nova("rede.png", 1254, 1254, "busca de bots / conectividade", "cabeça em rede (wireframe engraved head)"),
            Placa::Olhos => nova("olhos.png", 1254, 1254, "busca", "Prompt 6 (olho na lupa)"),
            Placa::Maos => nova("maos.png", 1536, 1024, "orquestração", "Prompt 5 (mãos que se multiplicam)"),
            Placa::Portal => nova("portal.png", 1199, 1312, "conta", "Prompt 8 (figura com esfera), P&B"),
            Placa::Escada => nova("escada.png", 1024, 1536, "fechamento de jornada", "Prompt 9 (figura subindo ao sol)"),
            Placa::Moldura => reuso("moldura.png", 1200, 900, "memória", "Prompt 3 (memória)"),
            Placa::Mao => reuso("mao.png", 1400, 700, "automação", "Prompt 4 (automação)"),
            Placa::Busto => reuso("busto.png", 900, 1200, "segurança", "Prompt 7 (segurança)"),
            Placa::Textura => reuso("textura.png", 1024, 1024, "grão dos cartões", "Prompt 10 (textura)"),
            Placa::Oficina => nova("oficina-gravura.png", 1983, 793, "oficina / projetos", "oficina em gravura (reserva: entrada/oficina.png)"),
            Placa::Nuvens => nova("nuvens-gravura.png", 2172, 724, "ociosidade e estados vazios", "nuvens em gravura (reserva: entrada/nuvens.png)"),
        }
    }

    /// O capítulo da história (`../HISTORIA.md`) que a placa ilustra, em algarismo arábico (a tela mostra romano). As
    /// nuvens (ociosidade), o busto (segurança, fora da tabela) e a textura (a própria folha) não têm capítulo.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn capitulo(self) -> Option<u8> {
        match self {
            Placa::Olhos => Some(3),
            Placa::Rede => Some(4),
            Placa::Maos | Placa::Mao => Some(5),
            Placa::Portal => Some(6),
            Placa::Moldura => Some(7),
            Placa::Oficina => Some(8),
            Placa::Escada => Some(9),
            Placa::Nuvens | Placa::Busto | Placa::Textura => None,
        }
    }

    /// Largura sobre altura esperada.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn proporcao(self) -> f32 {
        let f = self.ficha();
        f.largura as f32 / f.altura as f32
    }

    /// Os bytes embutidos pelo `build.rs`. Oficina e nuvens preferem a gravura da interface e caem na da abertura.
    pub fn embutido(self) -> Option<&'static [u8]> {
        match self {
            Placa::Rede => interface::REDE,
            Placa::Olhos => interface::OLHOS,
            Placa::Maos => interface::MAOS,
            Placa::Portal => interface::PORTAL,
            Placa::Escada => interface::ESCADA,
            Placa::Moldura => entrada::MOLDURA,
            Placa::Mao => entrada::MAO,
            Placa::Busto => entrada::BUSTO,
            Placa::Textura => entrada::TEXTURA,
            Placa::Oficina => interface::OFICINA_GRAVURA.or(entrada::OFICINA),
            Placa::Nuvens => interface::NUVENS_GRAVURA.or(entrada::NUVENS),
        }
    }

    /// Lado máximo da textura: as placas aparecem pequenas; a base e o grão precisam de mais.
    fn lado_maximo(self) -> u32 {
        match self {
            Placa::Oficina | Placa::Nuvens => 2048,
            Placa::Textura => 1024,
            _ => 768,
        }
    }

    fn opcoes(self) -> TextureOptions {
        // Com mipmap: a gravura fina reduzida a 64 px não cintila.
        let wrap_mode = if self == Placa::Textura { TextureWrapMode::Repeat } else { TextureWrapMode::ClampToEdge };
        TextureOptions { magnification: TextureFilter::Linear, minification: TextureFilter::Linear, wrap_mode, mipmap_mode: Some(TextureFilter::Linear) }
    }

    fn indice(self) -> usize {
        Placa::TODAS.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// Como a placa é pintada: como veio (colorida) ou como máscara na tinta do tema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Tratamento {
    Original,
    Duotone,
}

pub(in crate::desktop) struct Decodificada {
    pub imagem: ColorImage,
    pub tratamento: Tratamento,
}

/// Decodifica o PNG. `None` (sem arquivo, não é PNG, imagem vazia) = substituto. P&B vira máscara branca (o duotone);
/// colorida fica como veio, com a cor.
pub(in crate::desktop) fn decodificar(placa: Placa, bytes: Option<&[u8]>) -> Option<Decodificada> {
    let mut rgba = image::load_from_memory(bytes?).ok()?.into_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return None;
    }
    let maior = rgba.width().max(rgba.height());
    if maior > placa.lado_maximo() {
        let k = placa.lado_maximo() as f32 / maior as f32;
        let (w, h) = (((rgba.width() as f32 * k) as u32).max(1), ((rgba.height() as f32 * k) as u32).max(1));
        rgba = image::imageops::resize(&rgba, w, h, image::imageops::FilterType::Triangle);
    }
    let tamanho = [rgba.width() as usize, rgba.height() as usize];
    let mut pixels = rgba.into_raw();
    let tratamento = if e_monocromatica(&pixels) {
        para_mascara(&mut pixels);
        // v0.2.0: a figura que encosta na borda do arquivo se desfaz no papel (não parece recortada). O grão é ladrilho.
        if placa != Placa::Textura {
            esfumar_bordas(&mut pixels, tamanho[0], tamanho[1]);
        }
        Tratamento::Duotone
    } else {
        Tratamento::Original
    };
    Some(Decodificada { imagem: ColorImage::from_rgba_unmultiplied(tamanho, &pixels), tratamento })
}

/// A tinta da placa no tema de agora: duotone na cor de gravura (a tinta do tema), colorida sem filtro.
pub(in crate::desktop) fn tinta(tratamento: Tratamento, alfa: f32) -> Color32 {
    match tratamento {
        Tratamento::Duotone => c_ink().gamma_multiply(alfa),
        Tratamento::Original => Color32::WHITE.gamma_multiply(alfa),
    }
}

/// Decodificação compartilhada pelo processo: cada PNG abre uma vez, mesmo com várias janelas (e nos testes).
fn decodificada(placa: Placa) -> Option<Arc<Decodificada>> {
    static CACHE: [OnceLock<Option<Arc<Decodificada>>>; 11] = [const { OnceLock::new() }; 11];
    CACHE[placa.indice()].get_or_init(|| decodificar(placa, placa.embutido()).map(Arc::new)).clone()
}

#[derive(Clone)]
enum Vaga {
    Abrindo,
    Pronta(TextureHandle, Tratamento),
    Falta,
}

type Cofre = Arc<Mutex<HashMap<Placa, Vaga>>>;

/// O que desenhar no lugar da placa neste quadro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::desktop) enum Visual {
    /// Ainda abrindo em segundo plano: o lugar fica vazio.
    Abrindo,
    Imagem { textura: TextureId, tamanho: Vec2, tratamento: Tratamento },
    Substituto,
}

/// A placa na placa de vídeo desta janela; na primeira vez, começa a abrir numa thread.
pub(in crate::desktop) fn visual(ctx: &egui::Context, placa: Placa) -> Visual {
    let cofre: Cofre = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cofre>(egui::Id::new("rizoma-gravuras")).clone());
    let mut vagas = cofre.lock().unwrap_or_else(|e| e.into_inner());
    match vagas.get(&placa) {
        Some(Vaga::Pronta(t, tratamento)) => return Visual::Imagem { textura: t.id(), tamanho: t.size_vec2(), tratamento: *tratamento },
        Some(Vaga::Falta) => return Visual::Substituto,
        Some(Vaga::Abrindo) => return Visual::Abrindo,
        None => {}
    }
    if placa.embutido().is_none() {
        vagas.insert(placa, Vaga::Falta);
        return Visual::Substituto;
    }
    vagas.insert(placa, Vaga::Abrindo);
    drop(vagas);
    let (cofre, ctx) = (cofre.clone(), ctx.clone());
    std::thread::spawn(move || {
        let vaga = match decodificada(placa) {
            Some(d) => Vaga::Pronta(ctx.load_texture(format!("gravura-{placa:?}"), d.imagem.clone(), placa.opcoes()), d.tratamento),
            None => Vaga::Falta,
        };
        cofre.lock().unwrap_or_else(|e| e.into_inner()).insert(placa, vaga);
        ctx.request_repaint();
    });
    Visual::Abrindo
}

/// O tamanho que cabe em `caixa` sem deformar.
fn conter(caixa: Vec2, imagem: Vec2) -> Vec2 {
    if imagem.x <= 0.0 || imagem.y <= 0.0 {
        return caixa;
    }
    let k = (caixa.x / imagem.x).min(caixa.y / imagem.y);
    imagem * k
}

/// Para que lado da caixa a placa encosta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Lado {
    Centro,
    Direita,
    Base,
}

/// Onde a placa fica dentro da caixa, com a proporção da imagem (ou da ficha, para o substituto).
pub(in crate::desktop) fn encaixar(caixa: Rect, imagem: Vec2, lado: Lado) -> Rect {
    let t = conter(caixa.size(), imagem);
    let centro = match lado {
        Lado::Centro => caixa.center(),
        Lado::Direita => pos2(caixa.right() - t.x / 2.0, caixa.center().y),
        Lado::Base => pos2(caixa.center().x, caixa.bottom() - t.y / 2.0),
    };
    Rect::from_center_size(centro, t)
}

/// Pinta a placa em `caixa` (sem ocupar espaço no layout). `alfa`: força da tinta.
pub(in crate::desktop) fn pintar(ui: &Ui, placa: Placa, caixa: Rect, lado: Lado, alfa: f32) {
    let painter = ui.painter();
    match visual(ui.ctx(), placa) {
        Visual::Abrindo => {}
        Visual::Imagem { textura, tamanho, tratamento } => {
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            painter.image(textura, encaixar(caixa, tamanho, lado), uv, tinta(tratamento, alfa));
        }
        Visual::Substituto => {
            let f = placa.ficha();
            let r = encaixar(caixa, vec2(f.largura as f32, f.altura as f32), lado);
            painter.extend(substituto(r, alfa));
        }
    }
}

/// Substituto neutro, na tinta do tema e sem texto: uma placa clara com um vulto (cabeça e ombros) e o chão.
pub(in crate::desktop) fn substituto(r: Rect, alfa: f32) -> Vec<Shape> {
    let tom = |k: f32| mix(c_paper(), c_ink(), k).gamma_multiply(alfa);
    let (w, h) = (r.width(), r.height());
    let lado = w.min(h);
    vec![
        Shape::Rect(RectShape::filled(r, lado * 0.06, tom(0.06))),
        Shape::circle_filled(pos2(r.center().x, r.top() + h * 0.36), lado * 0.13, tom(0.16)),
        Shape::Rect(RectShape::filled(Rect::from_center_size(pos2(r.center().x, r.top() + h * 0.66), vec2(lado * 0.42, h * 0.22)), lado * 0.08, tom(0.13))),
        Shape::Rect(RectShape::filled(Rect::from_min_max(pos2(r.left(), r.bottom() - h * 0.1), r.max), 0.0, tom(0.1))),
    ]
}

/// A altura da placa num estado vazio de `largura`: cresce com a janela entre um mínimo que ainda mostra a gravura
/// (128 px) e 200 px. v0.1.7: era 72 px fixos ("as gravuras estão minúsculas").
pub(in crate::desktop) fn altura_do_vazio(largura: f32) -> f32 {
    (largura * 0.26).clamp(ALTURA_MIN_DO_VAZIO, 200.0)
}

/// O mínimo decente de uma placa de estado vazio.
pub(in crate::desktop) const ALTURA_MIN_DO_VAZIO: f32 = 128.0;

/// A caixa da placa de um estado vazio: a altura de [`altura_do_vazio`] e a largura da proporção da imagem, sem passar
/// da largura disponível (aí a altura encolhe junto, sem cortar).
pub(in crate::desktop) fn caixa_do_vazio(placa: Placa, largura: f32) -> Vec2 {
    let alto = altura_do_vazio(largura);
    let largo = (alto * placa.proporcao()).min(largura.max(1.0));
    vec2(largo, largo / placa.proporcao())
}

/// Estado vazio com placa (o `Empty` do T3 com a gravura no lugar do ícone): a placa inteira em cima, grande e
/// centrada, e a frase embaixo.
pub(in crate::desktop) fn vazio(ui: &mut Ui, placa: Placa, texto: RichText) -> egui::Response {
    let largura = ui.available_width();
    ui.vertical_centered(|ui| {
        ui.add_space(super::espaco::S);
        let (caixa, _) = ui.allocate_exact_size(caixa_do_vazio(placa, largura), egui::Sense::hover());
        pintar(ui, placa, caixa, Lado::Centro, 0.85);
        ui.add_space(super::espaco::M);
        let r = ui.add(egui::Label::new(texto).wrap());
        ui.add_space(super::espaco::S);
        r
    })
    .inner
}

/// Estado vazio centrado (painéis estreitos): a placa em cima, a frase embaixo.
pub(in crate::desktop) fn vazio_centrado(ui: &mut Ui, placa: Placa, texto: RichText) {
    let largura = ui.available_width().min(360.0);
    ui.vertical_centered(|ui| {
        let (caixa, _) = ui.allocate_exact_size(caixa_do_vazio(placa, largura), egui::Sense::hover());
        pintar(ui, placa, caixa, Lado::Centro, 0.85);
        ui.add_space(super::espaco::S);
        ui.add(egui::Label::new(texto).wrap());
    });
}

/// A altura que o cabeçalho reserva para a placa de largura `lado`: a da proporção da imagem, sem passar de 1,1 lado.
pub(in crate::desktop) fn altura_da_placa_no_cabecalho(placa: Placa, lado: f32) -> f32 {
    (lado / placa.proporcao()).min(lado * 1.1)
}

/// Força do grão sobre o cartão: só se percebe de perto, como o papel da abertura (lá a 7 % sobre o fundo inteiro).
/// v0.1.7: 2 % (era 5 %): o cartão fica quase liso, como os do T3.
pub(in crate::desktop) const GRAO_ALFA: f32 = 0.02;
/// Lado do ladrilho do grão, em pontos (o mesmo da abertura).
const GRAO_LADO: f32 = 512.0;

/// Pinta o grão da textura no cartão já desenhado, no lugar reservado por `slot` (entre o fundo e o conteúdo). O
/// ladrilho é preso à tela, então cartões vizinhos continuam o mesmo papel.
pub(in crate::desktop) fn grao(ui: &Ui, slot: ShapeIdx, rect: Rect, raio: u8) {
    let Visual::Imagem { textura, tratamento, .. } = visual(ui.ctx(), Placa::Textura) else { return };
    let uv = Rect::from_min_max((rect.min.to_vec2() / GRAO_LADO).to_pos2(), (rect.max.to_vec2() / GRAO_LADO).to_pos2());
    let forma = RectShape::filled(rect, raio, tinta(tratamento, GRAO_ALFA)).with_texture(textura, uv);
    ui.painter().set(slot, Shape::Rect(forma));
}

/// A partir de que largura de tela as nuvens aparecem na base.
pub(in crate::desktop) const TELA_LARGA: f32 = 1100.0;

/// A caixa das nuvens na base de uma tela de `area`: assentadas no pé, à direita. `None` em tela estreita.
///
/// Até a primeira passada da v0.1.6 a oficina também ficava na base de toda página larga; com a história
/// (`../HISTORIA.md`) a oficina é a gravura do capítulo VIII (projetos) e a base fica só com as nuvens, a ociosidade
/// que passa por todas as telas.
pub(in crate::desktop) fn caixa_das_nuvens(area: Rect) -> Option<Rect> {
    if area.width() < TELA_LARGA {
        return None;
    }
    let w = (area.width() * 0.6).min(1200.0);
    let h = w / Placa::Nuvens.proporcao();
    Some(Rect::from_min_size(pos2(area.right() - w, area.bottom() - h), vec2(w, h)))
}

/// Força da gravura de fundo da página: presente, mas abaixo do texto (o texto mais claro do tema ainda lê por cima).
pub(in crate::desktop) const FUNDO_ALFA: f32 = 0.10;

/// A caixa da gravura de fundo de uma página: grande, assentada no canto de baixo à direita da área visível, na proporção
/// da placa, até 52 % da largura e 80 % da altura. Com as bordas esfumadas, ela se desfaz no papel em vez de parecer um
/// quadro recortado.
pub(in crate::desktop) fn caixa_do_fundo(area: Rect, placa: Placa) -> Rect {
    let largura_max = area.width() * if placa == Placa::Nuvens { 0.7 } else { 0.52 };
    let tamanho = conter(vec2(largura_max, area.height() * 0.8), vec2(placa.proporcao(), 1.0));
    Rect::from_min_size(pos2(area.right() - tamanho.x, area.bottom() - tamanho.y), tamanho)
}

/// v0.2.0 (pedido do Bernardo: as gravuras "de fundo do Rizoma", sem parecer cortadas): a gravura do capítulo da página
/// vai para o fundo da área visível, grande e clara, e fica parada enquanto a página rola. Sem placa, ficam as nuvens
/// da base, como antes, só em tela larga. Chamada antes do conteúdo: os cartões, opacos, ficam por cima.
pub(in crate::desktop) fn base_larga(ui: &Ui, placa: Option<Placa>) {
    match placa {
        Some(placa) => {
            let area = ui.clip_rect();
            if area.width() >= 480.0 && area.height() >= 240.0 {
                pintar(ui, placa, caixa_do_fundo(area, placa), Lado::Centro, FUNDO_ALFA);
            }
        }
        None => {
            let Some(nuvens) = caixa_das_nuvens(ui.clip_rect()) else { return };
            pintar(ui, Placa::Nuvens, nuvens, Lado::Base, 0.06);
        }
    }
}

/// v0.2.1: a gravura da página não fica mais atrás do texto. Ela mora no espaço livre que sobra embaixo do conteúdo,
/// assentada no canto de baixo à direita da área visível, e se desfaz para cima e para a esquerda (nunca encosta num
/// título, num cartão ou numa tabela). Quando o conteúdo ocupa a tela inteira, ela só aparece ao rolar até o fim.
/// `fim` é onde o conteúdo termina (coordenada de tela); sobra menos de [`VAZIO_MIN`] px, nada é pintado.
pub(in crate::desktop) fn no_vazio(ui: &Ui, placa: Placa, fim: f32) {
    let area = ui.clip_rect();
    let caixa = caixa_no_vazio(area, fim, placa.proporcao());
    let Some((caixa, topo_livre)) = caixa else { return };
    match visual(ui.ctx(), placa) {
        Visual::Abrindo => {}
        Visual::Substituto => {}
        Visual::Imagem { textura, tratamento, .. } => {
            let base = tinta(tratamento, VAZIO_ALFA);
            ui.painter().add(egui::Shape::mesh(malha_esfumada(textura, caixa, topo_livre, base)));
        }
    }
}

/// Espaço livre mínimo (px) embaixo do conteúdo para a gravura aparecer.
pub(in crate::desktop) const VAZIO_MIN: f32 = 140.0;
/// Força da gravura no espaço livre: mais presente que o fundo antigo, porque não disputa com texto.
pub(in crate::desktop) const VAZIO_ALFA: f32 = 0.16;
/// Quanto (px) a gravura leva para surgir, a partir do fim do conteúdo.
const VAZIO_ESFUMAR: f32 = 96.0;

/// A caixa da gravura no espaço livre e a linha de onde ela pode começar (fim do conteúdo + respiro). Puro, para os
/// testes: `None` quando o espaço livre é pequeno ou a área é estreita.
pub(in crate::desktop) fn caixa_no_vazio(area: Rect, fim: f32, proporcao: f32) -> Option<(Rect, f32)> {
    let topo_livre = fim.max(area.top()) + espaco::L;
    let livre = area.bottom() - topo_livre;
    if livre < VAZIO_MIN || area.width() < 560.0 {
        return None;
    }
    let alto = (area.height() * 0.62).min(livre + VAZIO_ESFUMAR).max(VAZIO_MIN);
    let largo = (alto * proporcao).min(area.width() * 0.46);
    let alto = largo / proporcao;
    let caixa = Rect::from_min_size(pos2(area.right() - largo - espaco::XL, area.bottom() - alto), vec2(largo, alto));
    Some((caixa, topo_livre))
}

/// A malha da placa com alfa por vértice: zero acima de `topo_livre`, sobe em `VAZIO_ESFUMAR` px e também nasce do
/// nada na borda esquerda (um terço da largura).
fn malha_esfumada(textura: TextureId, caixa: Rect, topo_livre: f32, base: Color32) -> egui::Mesh {
    let mut malha = egui::Mesh::with_texture(textura);
    const LINHAS: usize = 16;
    const COLUNAS: usize = 6;
    let alfa_em = |x: f32, y: f32| -> f32 {
        let v = ((y - topo_livre) / VAZIO_ESFUMAR).clamp(0.0, 1.0);
        let h = ((x - caixa.left()) / (caixa.width() / 3.0)).clamp(0.0, 1.0);
        let suave = |t: f32| t * t * (3.0 - 2.0 * t);
        suave(v) * suave(h)
    };
    for linha in 0..=LINHAS {
        let fy = linha as f32 / LINHAS as f32;
        let y = caixa.top() + caixa.height() * fy;
        for coluna in 0..=COLUNAS {
            let fx = coluna as f32 / COLUNAS as f32;
            let x = caixa.left() + caixa.width() * fx;
            malha.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(fx, fy), color: base.gamma_multiply(alfa_em(x, y)) });
        }
    }
    let largura = (COLUNAS + 1) as u32;
    for linha in 0..LINHAS as u32 {
        for coluna in 0..COLUNAS as u32 {
            let a = linha * largura + coluna;
            malha.add_triangle(a, a + 1, a + largura);
            malha.add_triangle(a + 1, a + largura + 1, a + largura);
        }
    }
    malha
}

/// Altura da faixa de gravura no topo de um painel (`faixa`).
/// v0.1.7: 120 px (eram 64, e a oficina ficava minúscula).
pub(in crate::desktop) const FAIXA_ALTURA: f32 = 120.0;

/// Faixa de cabeçalho com a placa encostada à direita, na largura do painel (o projeto, capítulo VIII). Ocupa
/// `FAIXA_ALTURA` no layout; em painel estreito (menos de 320 pt) não aparece.
pub(in crate::desktop) fn faixa(ui: &mut Ui, placa: Placa) {
    let largura = ui.available_width();
    if !largura.is_finite() || largura < 320.0 {
        return;
    }
    let (caixa, _) = ui.allocate_exact_size(vec2(largura, FAIXA_ALTURA), egui::Sense::hover());
    pintar(ui, placa, caixa, Lado::Direita, 0.75);
}

/// Largura reservada para a placa do cabeçalho numa coluna de `coluna` pontos (`None`: coluna estreita, sem placa).
/// v0.2.0: sempre `None`. A placa saiu da caixa ao lado do título (onde ficava recortada num retângulo) e virou o fundo
/// da página (`base_larga`); o título volta a ocupar a coluna inteira.
pub(in crate::desktop) fn lado_do_cabecalho(_coluna: f32) -> Option<f32> {
    None
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../../tests/regression/gravura-estado-vazio-minuscula.rs"]
mod gravura_estado_vazio_minuscula;
#[cfg(test)]
#[path = "../../tests/regression/gravura-rede-busca-de-bots.rs"]
mod gravura_rede;
#[cfg(test)]
#[path = "../../tests/regression/gravura-olhos-busca.rs"]
mod gravura_olhos;
#[cfg(test)]
#[path = "../../tests/regression/gravura-maos-orquestracao.rs"]
mod gravura_maos;
#[cfg(test)]
#[path = "../../tests/regression/gravura-portal-conta.rs"]
mod gravura_portal;
#[cfg(test)]
#[path = "../../tests/regression/gravura-escada-fim-de-jornada.rs"]
mod gravura_escada;
#[cfg(test)]
#[path = "../../tests/regression/gravura-moldura-memoria.rs"]
mod gravura_moldura;
#[cfg(test)]
#[path = "../../tests/regression/gravura-mao-automacao.rs"]
mod gravura_mao;
#[cfg(test)]
#[path = "../../tests/regression/gravura-busto-seguranca.rs"]
mod gravura_busto;
#[cfg(test)]
#[path = "../../tests/regression/gravura-textura-grao-dos-cartoes.rs"]
mod gravura_textura;
#[cfg(test)]
#[path = "../../tests/regression/gravura-oficina-nuvens-base-larga.rs"]
mod gravura_base;
#[cfg(test)]
#[path = "../../tests/regression/gravura-maos-bot-sem-rotina.rs"]
mod gravura_maos_sem_rotina;
#[cfg(test)]
#[path = "../../tests/regression/gravura-nuvens-issues-vazias.rs"]
mod gravura_nuvens_vazio;
#[cfg(test)]
#[path = "../../tests/regression/gravura-capitulos-da-historia.rs"]
mod gravura_capitulos;
#[cfg(test)]
#[path = "../../tests/regression/gravura-cortada-na-borda.rs"]
mod gravura_cortada_na_borda;
