//! Encaixes de imagem da abertura. Cada encaixe é um PNG em `assets/entrada/`, embutido no executável pelo `build.rs`
//! quando existe; quando falta (ou não abre), a abertura desenha um substituto neutro nas cores do tema, sem texto.
//!
//! As imagens novas vêm do Gemini em gravura preta e branca (`referencia/PROMPTS-IMAGENS.md`). A abertura é toda P&B
//! (v0.1.5), sem duotone colorido: uma imagem em tons de cinza vira uma máscara (o branco some, o preto vira tinta) e é
//! pintada com a tinta do tema (`pintura::Cores::gravura`, um cinza), então a mesma gravura sai preta sobre o papel no
//! claro e clara sobre o quase preto no escuro. Imagem colorida não entra com cor: ao decodificar ela vira tons de cinza
//! (a luminância de cada pixel) e é desenhada assim. A logo nunca vira máscara, mas também chega em cinza.
//!
//! Os tempos da tabela são os do vídeo; na abertura, multiplique por `linha::RITMO` (1,4).
//!
//! | Encaixe | Arquivo | Tamanho (proporção) | Papel na coreografia | Prompt |
//! |---|---|---|---|---|
//! | `Logo` | `logo.png` (cópia de `assets/logos/rizoma.png`; o app lê a logo de `crate::marca`) | 256×256 (1:1), quadrado preto opaco | marca no topo, parada o tempo todo, com "RIZOMA" ao lado | não é prompt: o maior quadro de `assets/logos/rizoma.ico` |
//! | `Oficina` | `oficina.png` | 2172×724 (3:1), fundo transparente; a de hoje tem tinta desde a borda de cima (`composicao::CABECAS`) | começa pequena e torta à esquerda; 2,55–3,0 s endireita e cresce até a largura toda, presa à base | gravura P&B (prompt abaixo) |
//! | `Nuvens` | `nuvens.png` | 2172×724 (3:1), fundo transparente ou branco; massa à esquerda | 3,65–4,3 s nasce atrás da 2ª linha do título | gravura P&B (prompt abaixo) |
//! | `Moldura` | `moldura.png` | 1200×900 (4:3) | quadro emoldurado da colagem, no alto à direita; 0,8–1,1 s sai por baixo | Prompt 3 (memória) |
//! | `Busto` | `busto.png` | 900×1200 (3:4), fundo branco ou transparente | busto em cima da oficina; 1,45–1,72 s sai por baixo | Prompt 7 (segurança) |
//! | `Mao` | `mao.png` | 1400×700 (2:1), fundo branco ou transparente, a mão apontando para a direita | sai da oficina para a direita; 2,0–2,32 s é arrastada para fora | Prompt 4 (automação) |
//! | `Textura` | `textura.png` | 1024×1024 (1:1), ladrilhável | grão do papel do fundo, a 7 % | Prompt 10 (textura) |
//!
//! Prompts novos sugeridos para as duas da base em gravura:
//! - oficina: `antique copper engraving of five scholars around a long wooden table examining a long branching rhizome
//!   root among open books, hourglass, armillary sphere, compass and mortar, crosshatching, black and white, high
//!   contrast, isolated on white, wide panoramic 3:1 composition, no color`;
//! - nuvens: `antique engraving of a bank of cumulus clouds with a long thin wisp trailing to the right, fine
//!   crosshatching and stippling, black and white, isolated on white, wide 3:1, no color`.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::mpsc;

mod gerado {
    include!(concat!(env!("OUT_DIR"), "/entrada_imagens.rs"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Encaixe {
    Logo,
    Oficina,
    Nuvens,
    Moldura,
    Busto,
    Mao,
    Textura,
}

/// O que se espera de cada encaixe (a tabela do começo do módulo). É o contrato com quem gera as imagens: o app usa o
/// tamanho real da textura, e os testes conferem a ficha contra o `build.rs`.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ficha {
    pub arquivo: &'static str,
    pub largura: u32,
    pub altura: u32,
    pub papel: &'static str,
    pub prompt: &'static str,
}

impl Encaixe {
    pub const TODOS: [Encaixe; 7] =
        [Encaixe::Logo, Encaixe::Oficina, Encaixe::Nuvens, Encaixe::Moldura, Encaixe::Busto, Encaixe::Mao, Encaixe::Textura];

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn ficha(self) -> Ficha {
        let ficha = |arquivo, largura, altura, papel, prompt| Ficha { arquivo, largura, altura, papel, prompt };
        match self {
            Encaixe::Logo => ficha("logo.png", 256, 256, "marca no topo", "logo nova do Rizoma"),
            Encaixe::Oficina => ficha("oficina.png", 2172, 724, "base da composição", "prompt novo (oficina em gravura)"),
            Encaixe::Nuvens => ficha("nuvens.png", 2172, 724, "nuvem do acabamento", "prompt novo (nuvens em gravura)"),
            Encaixe::Moldura => ficha("moldura.png", 1200, 900, "quadro da colagem", "Prompt 3 (memória)"),
            Encaixe::Busto => ficha("busto.png", 900, 1200, "busto da colagem", "Prompt 7 (segurança)"),
            Encaixe::Mao => ficha("mao.png", 1400, 700, "mão da colagem", "Prompt 4 (automação)"),
            Encaixe::Textura => ficha("textura.png", 1024, 1024, "grão do papel", "Prompt 10 (textura)"),
        }
    }

    /// Largura sobre altura esperada.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn proporcao(self) -> f32 {
        let f = self.ficha();
        f.largura as f32 / f.altura as f32
    }

    /// Os bytes embutidos pelo `build.rs`, se o arquivo existia na compilação; a logo vem sempre de `crate::marca`.
    pub fn embutido(self) -> Option<&'static [u8]> {
        match self {
            Encaixe::Logo => Some(crate::marca::PNG),
            Encaixe::Oficina => gerado::OFICINA,
            Encaixe::Nuvens => gerado::NUVENS,
            Encaixe::Moldura => gerado::MOLDURA,
            Encaixe::Busto => gerado::BUSTO,
            Encaixe::Mao => gerado::MAO,
            Encaixe::Textura => gerado::TEXTURA,
        }
    }

    /// A logo é a marca: desenhada como veio, nunca recolorida.
    fn aceita_duotone(self) -> bool {
        self != Encaixe::Logo
    }

    fn opcoes(self) -> TextureOptions {
        // v0.1.7: com mipmap: a gravura grande reduzida à janela não serrilha (pedido "está pixelado").
        let base = if self == Encaixe::Textura { TextureOptions::LINEAR_REPEAT } else { TextureOptions::LINEAR };
        TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..base }
    }
}

/// Como a imagem é pintada: como veio (já em cinza) ou como máscara de tinta na cor de gravura do tema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tratamento {
    Original,
    Duotone,
}

/// A imagem pronta para virar textura (feita fora da janela).
pub struct Decodificada {
    pub imagem: ColorImage,
    pub tratamento: Tratamento,
}

/// Lado máximo de uma textura da abertura; imagem maior é reduzida ao decodificar.
const LADO_MAXIMO: u32 = 4096;

/// Decodifica o PNG do encaixe. `None` (arquivo ausente, formato que não é PNG, imagem vazia) = substituto. O que sai é
/// sempre sem matiz: máscara branca (gravura) ou tons de cinza (o resto, inclusive a logo).
#[cfg(test)]
pub fn decodificar(encaixe: Encaixe, bytes: Option<&[u8]>) -> Option<Decodificada> {
    decodificar_ate(encaixe, bytes, LADO_MAXIMO)
}

/// Como `decodificar`, mas com o lado máximo que a GPU aceita (`max_texture_side` do contexto). Defeito da v0.1.5: o limite
/// era fixo em 4096 e a oficina e as nuvens (2172 px) estouravam numa GPU de 2048; o app caía ao abrir a textura.
pub fn decodificar_ate(encaixe: Encaixe, bytes: Option<&[u8]>, lado_maximo: u32) -> Option<Decodificada> {
    #[cfg(test)]
    DECODIFICACOES.with(|n| n.set(n.get() + 1));
    let lado_maximo = lado_maximo.clamp(1, LADO_MAXIMO);
    let mut rgba = image::load_from_memory(bytes?).ok()?.into_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return None;
    }
    if rgba.width().max(rgba.height()) > lado_maximo {
        let k = lado_maximo as f32 / rgba.width().max(rgba.height()) as f32;
        let (w, h) = (((rgba.width() as f32 * k) as u32).max(1), ((rgba.height() as f32 * k) as u32).max(1));
        rgba = image::imageops::resize(&rgba, w, h, image::imageops::FilterType::Triangle);
    }
    let tamanho = [rgba.width() as usize, rgba.height() as usize];
    let mut pixels = rgba.into_raw();
    let tratamento = if encaixe.aceita_duotone() && e_monocromatica(&pixels) {
        para_mascara(&mut pixels);
        // v0.2.0: as duas gravuras da composição final (a oficina na base e a nuvem) se desfazem nas bordas em vez de
        // terminar recortadas. As peças da colagem (quadro, busto, mão) são recortes de propósito e ficam como estão.
        if matches!(encaixe, Encaixe::Oficina | Encaixe::Nuvens) {
            esfumar_bordas(&mut pixels, tamanho[0], tamanho[1]);
        }
        Tratamento::Duotone
    } else {
        para_cinza(&mut pixels);
        Tratamento::Original
    };
    Some(Decodificada { imagem: ColorImage::from_rgba_unmultiplied(tamanho, &pixels), tratamento })
}

#[cfg(test)]
thread_local! {
    /// Testes: quantos PNGs esta thread decodificou (o quadro da abertura não pode decodificar nenhum).
    pub static DECODIFICACOES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Tons de cinza? Olha até ~20 mil pixels visíveis; até 2 % com cor (ruído de compressão) ainda conta como P&B.
pub fn e_monocromatica(rgba: &[u8]) -> bool {
    let total = rgba.len() / 4;
    let passo = (total / 20_000).max(1);
    let (mut vistos, mut coloridos) = (0usize, 0usize);
    for i in (0..total).step_by(passo) {
        let p = &rgba[i * 4..i * 4 + 4];
        if p[3] < 32 {
            continue;
        }
        vistos += 1;
        let (max, min) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        if max - min > 24 {
            coloridos += 1;
        }
    }
    vistos > 0 && coloridos * 50 <= vistos
}

/// O duotone: branco com alfa = quanto de tinta o pixel tem (escuro e opaco = tinta cheia; branco = nada).
pub fn para_mascara(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let luz = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
        let tinta = (1.0 - luz) * (p[3] as f32 / 255.0);
        p[0] = 255;
        p[1] = 255;
        p[2] = 255;
        p[3] = (tinta * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// Quanto da borda (fração do lado menor) a gravura leva para se desfazer no papel.
pub const ESFUMADO: f32 = 0.2;

/// v0.2.0 (pedido do Bernardo: "as imagens meio cortadas"): várias gravuras têm a figura encostada no limite do arquivo
/// (a menina do portal, a cabeça da rede, a armadura, o braço, a mesa da oficina, a escada). Como o branco vira
/// transparente, a tinta terminava numa linha reta e a figura parecia recortada. Aqui, em cada lado onde há tinta na
/// borda, o alfa da máscara cai suave até zero; lado sem tinta fica como está. Só para máscara (alfa = tinta).
pub fn esfumar_bordas(rgba: &mut [u8], largura: usize, altura: usize) {
    if largura < 8 || altura < 8 || rgba.len() != largura * altura * 4 {
        return;
    }
    let tinta_na_faixa = |px: &[u8], xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        let (mut soma, mut n) = (0u64, 0u64);
        for y in ys.clone() {
            for x in xs.clone() {
                soma += px[(y * largura + x) * 4 + 3] as u64;
                n += 1;
            }
        }
        soma as f32 / (n.max(1) as f32 * 255.0)
    };
    let fx = (largura / 50).max(1);
    let fy = (altura / 50).max(1);
    const LIMIAR: f32 = 0.02;
    let esquerda = tinta_na_faixa(rgba, 0..fx, 0..altura) > LIMIAR;
    let direita = tinta_na_faixa(rgba, largura - fx..largura, 0..altura) > LIMIAR;
    let topo = tinta_na_faixa(rgba, 0..largura, 0..fy) > LIMIAR;
    let base = tinta_na_faixa(rgba, 0..largura, altura - fy..altura) > LIMIAR;
    if !(esquerda || direita || topo || base) {
        return;
    }
    let faixa = (largura.min(altura) as f32 * ESFUMADO).max(1.0);
    let suave = |d: f32| {
        let t = (d / faixa).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for y in 0..altura {
        let mut ky = 1.0;
        if topo {
            ky *= suave(y as f32 + 0.5);
        }
        if base {
            ky *= suave((altura - y) as f32 - 0.5);
        }
        for x in 0..largura {
            let mut k = ky;
            if esquerda {
                k *= suave(x as f32 + 0.5);
            }
            if direita {
                k *= suave((largura - x) as f32 - 0.5);
            }
            if k < 1.0 {
                let a = &mut rgba[(y * largura + x) * 4 + 3];
                *a = (*a as f32 * k).round() as u8;
            }
        }
    }
}

/// Tira a cor: cada pixel vira o cinza da própria luminância, com o mesmo alfa.
pub fn para_cinza(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let luz = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).round().clamp(0.0, 255.0) as u8;
        p[0] = luz;
        p[1] = luz;
        p[2] = luz;
    }
}

/// Uma imagem já na placa de vídeo.
pub struct Pronta {
    pub textura: TextureHandle,
    pub tratamento: Tratamento,
}

/// O que a pintura desenha num encaixe.
pub enum Visual<'a> {
    Imagem(&'a Pronta),
    Substituto,
}

type Chegada = (Encaixe, Option<Pronta>);

/// As imagens da abertura: decodificadas em segundo plano (a janela não espera o PNG abrir).
pub struct Imagens {
    prontas: HashMap<Encaixe, Pronta>,
    rx: Option<mpsc::Receiver<Chegada>>,
    faltam: usize,
}

impl Imagens {
    /// Sem imagem nenhuma: tudo em substituto (testes e prévia sem imagens).
    #[cfg(test)]
    pub fn vazias() -> Self {
        Self { prontas: HashMap::new(), rx: None, faltam: 0 }
    }

    fn carregar_uma(ctx: &egui::Context, encaixe: Encaixe, bytes: Option<&[u8]>) -> Option<Pronta> {
        let d = decodificar_ate(encaixe, bytes, ctx.input(|i| i.max_texture_side) as u32)?;
        let textura = ctx.load_texture(format!("entrada-{encaixe:?}"), d.imagem, encaixe.opcoes());
        Some(Pronta { textura, tratamento: d.tratamento })
    }

    /// Testes: `n` imagens que ainda não chegaram.
    #[cfg(test)]
    pub fn esperando(n: usize) -> Self {
        let (_tx, rx) = mpsc::channel::<Chegada>();
        Self { prontas: HashMap::new(), rx: Some(rx), faltam: n }
    }

    /// Começa a abrir as imagens embutidas, uma thread por encaixe presente.
    pub fn carregar(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel::<Chegada>();
        let mut faltam = 0;
        for encaixe in Encaixe::TODOS {
            let Some(bytes) = encaixe.embutido() else { continue };
            faltam += 1;
            let (tx, ctx) = (tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let pronta = Self::carregar_uma(&ctx, encaixe, Some(bytes));
                let _ = tx.send((encaixe, pronta));
                ctx.request_repaint();
            });
        }
        Self { prontas: HashMap::new(), rx: (faltam > 0).then_some(rx), faltam }
    }

    /// Abre tudo agora, na mesma thread (a prévia de capturas, cujo quadro tem de sair completo, e os testes).
    #[cfg(any(test, feature = "preview"))]
    pub fn carregar_agora(ctx: &egui::Context) -> Self {
        let prontas = Encaixe::TODOS
            .into_iter()
            .filter_map(|e| Self::carregar_uma(ctx, e, e.embutido()).map(|p| (e, p)))
            .collect();
        Self { prontas, rx: None, faltam: 0 }
    }

    /// Recolhe o que já ficou pronto.
    pub fn receber(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok((encaixe, pronta)) = rx.try_recv() {
            self.faltam = self.faltam.saturating_sub(1);
            if let Some(pronta) = pronta {
                self.prontas.insert(encaixe, pronta);
            }
        }
        if self.faltam == 0 {
            self.rx = None;
        }
    }

    pub fn todas_chegaram(&self) -> bool {
        self.faltam == 0
    }

    /// Testes: as texturas já na placa.
    #[cfg(test)]
    pub fn ids(&self) -> Vec<egui::TextureId> {
        self.prontas.values().map(|p| p.textura.id()).collect()
    }

    pub fn visual(&self, encaixe: Encaixe) -> Visual<'_> {
        self.prontas.get(&encaixe).map_or(Visual::Substituto, Visual::Imagem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(largura: u32, altura: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(largura, altura, |x, y| image::Rgba(pixel(x, y)));
        let mut bytes = std::io::Cursor::new(Vec::new());
        img.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn encaixe_sem_arquivo_ou_com_arquivo_ruim_usa_o_substituto() {
        for encaixe in Encaixe::TODOS {
            assert!(decodificar(encaixe, None).is_none(), "{encaixe:?} sem arquivo");
            assert!(decodificar(encaixe, Some(b"isto nao e png")).is_none(), "{encaixe:?} com lixo");
        }
        // A logo chegou como JPG: o app só abre PNG, então um JPG no lugar vira substituto, sem pânico.
        assert!(decodificar(Encaixe::Logo, Some(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F'])).is_none());
        let vazias = Imagens::vazias();
        assert!(vazias.todas_chegaram());
        assert!(Encaixe::TODOS.iter().all(|e| matches!(vazias.visual(*e), Visual::Substituto)));
    }

    #[test]
    fn gravura_em_preto_e_branco_vira_mascara_de_tinta() {
        // Metade preta, metade branca, como uma gravura.
        let bytes = png(8, 2, |x, _| if x < 4 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        let d = decodificar(Encaixe::Busto, Some(&bytes)).expect("abre");
        assert_eq!(d.tratamento, Tratamento::Duotone);
        assert_eq!(d.imagem.size, [8, 2]);
        assert_eq!(d.imagem.pixels[0].a(), 255, "o preto vira tinta cheia");
        assert_eq!(d.imagem.pixels[7].a(), 0, "o branco some e deixa ver o papel");
    }

    // v0.1.5: a abertura ficou toda P&B, então imagem colorida deixou de ser desenhada "como veio" e passou a sair em
    // tons de cinza; a logo continua sem virar máscara.
    #[test]
    fn imagem_colorida_vira_cinza_e_a_logo_nao_vira_mascara() {
        let colorida = png(4, 4, |x, y| [200, 80 + 20 * x as u8, 40 + 10 * y as u8, 255]);
        let d = decodificar(Encaixe::Oficina, Some(&colorida)).unwrap();
        assert_eq!(d.tratamento, Tratamento::Original, "imagem colorida não vira máscara");
        assert!(d.imagem.pixels.iter().all(|p| p.r() == p.g() && p.g() == p.b()), "mas sai sem cor nenhuma");
        assert!(d.imagem.pixels.iter().any(|p| p.r() != d.imagem.pixels[0].r()), "e guarda os tons (não vira um cinza chapado)");
        let preto_e_branco = png(4, 4, |x, _| if x % 2 == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        let logo = decodificar(Encaixe::Logo, Some(&preto_e_branco)).unwrap();
        assert_eq!(logo.tratamento, Tratamento::Original, "a logo nunca vira máscara");
        assert_eq!((logo.imagem.pixels[0].r(), logo.imagem.pixels[1].r()), (0, 255), "a logo P&B fica como veio");
        let logo_colorida = png(2, 1, |_, _| [20, 120, 100, 255]);
        let p = decodificar(Encaixe::Logo, Some(&logo_colorida)).unwrap().imagem.pixels[0];
        assert!(p.r() == p.g() && p.g() == p.b(), "uma logo com cor também chega em cinza: {p:?}");
    }

    #[test]
    fn imagens_embutidas_saem_sem_cor() {
        // As PNGs de `assets/entrada/` presentes na compilação, como a abertura as recebe.
        for encaixe in Encaixe::TODOS {
            let Some(d) = decodificar(encaixe, encaixe.embutido()) else { continue };
            let colorido = d.imagem.pixels.iter().find(|p| p.a() > 0 && (p.r().max(p.g()).max(p.b()) - p.r().min(p.g()).min(p.b())) > 2);
            assert!(colorido.is_none(), "{encaixe:?} tem pixel com cor: {colorido:?}");
        }
    }

    // Bug (v0.1.5): no quadro final o subtítulo descia sobre as cabeças da oficina, porque a composição supunha as
    // cabeças a 15 % da altura da imagem e a gravura entregue tem tinta desde a borda de cima.
    #[test]
    fn subtitulo_nao_desce_sobre_as_cabecas_da_oficina() {
        use super::super::composicao::CABECAS;
        let Some(d) = decodificar(Encaixe::Oficina, Encaixe::Oficina.embutido()) else { return };
        let [w, h] = d.imagem.size;
        // A primeira linha com tinta de verdade (mais de 0,5 % dos pixels com pelo menos meia tinta).
        let primeira = (0..h).find(|&y| (0..w).filter(|&x| d.imagem.pixels[y * w + x].a() >= 128).count() * 200 > w).unwrap_or(h);
        let topo_da_tinta = primeira as f32 / h as f32;
        assert!(CABECAS <= topo_da_tinta + 1e-3, "a tinta da oficina começa a {:.1} % da altura, acima de CABECAS ({CABECAS})", 100.0 * topo_da_tinta);
    }

    #[test]
    fn deteccao_de_preto_e_branco_tolera_ruido_e_ignora_o_transparente() {
        let mut cinza = vec![0u8; 4 * 1000];
        for (i, p) in cinza.chunks_exact_mut(4).enumerate() {
            let v = (i % 256) as u8;
            p.copy_from_slice(&[v, v.saturating_add(6), v, 255]);
        }
        assert!(e_monocromatica(&cinza), "cinza com ruído leve");
        cinza[0..4].copy_from_slice(&[255, 0, 0, 255]);
        assert!(e_monocromatica(&cinza), "um pixel colorido não muda nada");
        let transparente_colorido: Vec<u8> = [[255, 0, 0, 0], [0, 0, 0, 255]].concat();
        assert!(e_monocromatica(&transparente_colorido), "cor em pixel invisível não conta");
        assert!(!e_monocromatica(&[0, 0, 0, 0]), "imagem toda transparente não é gravura");
    }

    #[test]
    fn fichas_dos_encaixes_sao_unicas_e_batem_com_o_build_rs() {
        let build = include_str!("../../../build.rs");
        let mut nomes = Vec::new();
        for encaixe in Encaixe::TODOS {
            let f = encaixe.ficha();
            // v0.1.6: a logo saiu do build.rs e é carregada só por `crate::marca` (um ponto único para a marca).
            if encaixe == Encaixe::Logo {
                assert!(!build.contains(&format!("\"{}\"", f.arquivo)), "a logo voltou ao build.rs");
                assert_eq!(encaixe.embutido(), Some(crate::marca::PNG));
            } else {
                assert!(build.contains(&format!("\"{}\"", f.arquivo)), "{} falta no build.rs", f.arquivo);
            }
            assert!(f.largura > 0 && f.altura > 0 && !f.papel.is_empty() && !f.prompt.is_empty());
            nomes.push(f.arquivo);
        }
        nomes.sort();
        nomes.dedup();
        assert_eq!(nomes.len(), Encaixe::TODOS.len());
        assert_eq!(Encaixe::Oficina.ficha().largura, 2172, "o tamanho combinado com o Sett");
        assert!((Encaixe::Nuvens.proporcao() - 3.0).abs() < 0.01);
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/abertura-textura-passa-do-limite-da-gpu.rs"]
mod abertura_textura_passa_do_limite_da_gpu;
