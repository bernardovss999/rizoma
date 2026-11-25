//! Testes das placas de gravura e a conferência comum dos encaixes (`conferir`), usada pelos testes de regressão
//! `tests/regression/gravura-*.rs`, um por encaixe.

use super::*;
use std::path::Path;

fn png(largura: u32, altura: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(largura, altura, |x, y| image::Rgba(pixel(x, y)));
    let mut bytes = std::io::Cursor::new(Vec::new());
    img.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// O caminho do PNG da ficha em `assets/`.
fn caminho(f: &Ficha) -> std::path::PathBuf {
    let pasta = match f.pasta {
        Pasta::Interface => "interface",
        Pasta::Entrada => "entrada",
    };
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(pasta).join(f.arquivo)
}

/// Espera a placa abrir em segundo plano (no máximo 60 s, o PNG grande decodifica devagar sem otimização).
pub(super) fn esperar(ctx: &egui::Context, placa: Placa) -> Visual {
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let v = visual(ctx, placa);
        if v != Visual::Abrindo || std::time::Instant::now() > fim {
            return v;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// A conferência de um encaixe: arquivo esperado (na pasta certa, no `build.rs`, embutido), proporção (da ficha e do
/// PNG de verdade), papel, tratamento (gravura P&B vira duotone) e o lugar da tela que usa a placa.
pub(super) fn conferir(placa: Placa, pasta: Pasta, arquivo: &str, proporcao: f32, papel: &str, tela: &str, uso: &str) {
    let f = placa.ficha();
    assert_eq!((f.pasta, f.arquivo), (pasta, arquivo), "{placa:?}: arquivo esperado");
    assert_eq!(f.papel, papel, "{placa:?}: papel");
    assert!((placa.proporcao() - proporcao).abs() < 0.02, "{placa:?}: proporção da ficha {} ≠ {proporcao}", placa.proporcao());
    assert!(include_str!("../../../build.rs").contains(&format!("\"{arquivo}\"")), "{arquivo} falta no build.rs");
    let c = caminho(&f);
    let (w, h) = image::image_dimensions(&c).unwrap_or_else(|e| panic!("{placa:?}: {} não abre: {e}", c.display()));
    assert_eq!((w, h), (f.largura, f.altura), "{placa:?}: o PNG entregue tem outro tamanho");
    assert!(placa.embutido().is_some(), "{placa:?}: o build.rs não embutiu {arquivo}");
    let d = decodificada(placa).expect("a placa embutida abre");
    assert_eq!(d.tratamento, Tratamento::Duotone, "{placa:?}: a gravura P&B vira máscara na tinta do tema");
    let [dw, dh] = d.imagem.size;
    assert!((dw as f32 / dh as f32 - proporcao).abs() < 0.02, "{placa:?}: a textura perdeu a proporção ({dw}×{dh})");
    assert!(dw.max(dh) as u32 <= placa.lado_maximo());
    assert!(tela.contains(uso), "{placa:?}: a tela não encaixa a placa ({uso})");
}

#[test]
fn fichas_sao_unicas_e_a_logo_nunca_e_placa() {
    let mut nomes: Vec<_> = Placa::TODAS.iter().map(|p| (p.ficha().pasta == Pasta::Interface, p.ficha().arquivo)).collect();
    nomes.sort();
    nomes.dedup();
    assert_eq!(nomes.len(), Placa::TODAS.len());
    assert!(Placa::TODAS.iter().all(|p| !p.ficha().arquivo.contains("logo")), "a logo não passa por duotone");
    assert!(Placa::TODAS.iter().enumerate().all(|(i, p)| p.indice() == i));
    assert!(Placa::TODAS.iter().all(|p| !p.ficha().papel.is_empty() && !p.ficha().prompt.is_empty()));
}

#[test]
fn gravura_p_e_b_vira_mascara_e_colorida_desenha_como_veio() {
    let pb = png(8, 2, |x, _| if x < 4 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
    let d = decodificar(Placa::Rede, Some(&pb)).unwrap();
    assert_eq!(d.tratamento, Tratamento::Duotone);
    assert_eq!((d.imagem.pixels[0].a(), d.imagem.pixels[7].a()), (255, 0), "o preto vira tinta, o branco some");
    // Na interface a imagem colorida fica com a cor (na abertura ela vira cinza).
    let colorida = png(4, 4, |x, y| [200, 80 + 20 * x as u8, 40 + 10 * y as u8, 255]);
    let d = decodificar(Placa::Portal, Some(&colorida)).unwrap();
    assert_eq!(d.tratamento, Tratamento::Original);
    assert_eq!(d.imagem.pixels[0], Color32::from_rgb(200, 80, 40), "sem filtro nenhum");
    assert_eq!(tinta(Tratamento::Original, 1.0), Color32::WHITE, "colorida sem tinta por cima");
    assert_eq!(tinta(Tratamento::Duotone, 1.0), c_ink(), "o preto vira a tinta do tema");
}

#[test]
fn duotone_acompanha_o_tema_claro_e_escuro() {
    let antes = crate::tema::escuro();
    crate::tema::definir_escuro(false);
    let claro = tinta(Tratamento::Duotone, 1.0);
    crate::tema::definir_escuro(true);
    let escuro = tinta(Tratamento::Duotone, 1.0);
    crate::tema::definir_escuro(antes);
    assert_ne!(claro, escuro);
    assert!(crate::tema::luminancia(claro) < crate::tema::luminancia(escuro), "tinta escura no claro, clara no escuro");
}

#[test]
fn placa_sem_arquivo_ou_com_arquivo_ruim_vira_substituto() {
    for placa in Placa::TODAS {
        assert!(decodificar(placa, None).is_none());
        assert!(decodificar(placa, Some(b"isto nao e png")).is_none());
    }
    let caixa = Rect::from_min_size(pos2(10.0, 10.0), vec2(80.0, 60.0));
    let formas = substituto(caixa, 1.0);
    assert!(!formas.is_empty());
    assert!(formas.iter().all(|s| caixa.expand(0.5).contains_rect(s.visual_bounding_rect())), "o substituto fica na caixa");
}

#[test]
fn encaixe_nao_deforma_e_fica_na_caixa() {
    let caixa = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 50.0));
    for lado in [Lado::Centro, Lado::Direita, Lado::Base] {
        let r = encaixar(caixa, vec2(1536.0, 1024.0), lado);
        assert!((r.aspect_ratio() - 1.5).abs() < 1e-3);
        assert!(caixa.expand(0.01).contains_rect(r));
    }
    assert!((encaixar(caixa, vec2(10.0, 10.0), Lado::Direita).right() - 200.0).abs() < 1e-3);
}

#[test]
fn cabecalho_e_base_so_em_tela_que_cabe() {
    // v0.2.0: mudou de propósito. A placa saiu da caixa ao lado do título e virou o fundo da página (`base_larga`).
    assert_eq!(lado_do_cabecalho(420.0), None, "coluna estreita não leva placa");
    assert_eq!(lado_do_cabecalho(1152.0), None, "nem a larga: a gravura está no fundo");
    assert!(caixa_das_nuvens(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))).is_none());
    let area = Rect::from_min_size(pos2(256.0, 40.0), vec2(1400.0, 860.0));
    let nuvens = caixa_das_nuvens(area).unwrap();
    assert!((nuvens.bottom() - area.bottom()).abs() < 0.5, "as nuvens assentam no pé");
    assert!(area.expand(0.5).contains_rect(nuvens));
    assert!((nuvens.aspect_ratio() - Placa::Nuvens.proporcao()).abs() < 0.01);
}

/// Pinta `desenho` numa janela de teste e devolve as formas.
fn formas(ctx: &egui::Context, largura: f32, desenho: impl FnMut(&mut Ui)) -> Vec<egui::epaint::ClippedShape> {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(largura, 800.0))), ..Default::default() };
    let mut desenho = desenho;
    ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| desenho(ui));
    })
    .shapes
}

fn imagens_de(shapes: &[egui::epaint::ClippedShape], textura: TextureId) -> Vec<Rect> {
    fn achar(s: &Shape, t: TextureId, out: &mut Vec<Rect>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| achar(s, t, out)),
            Shape::Mesh(m) if m.texture_id == t => out.push(s.visual_bounding_rect()),
            Shape::Rect(r) if r.brush.as_ref().is_some_and(|b| b.fill_texture_id == t) => out.push(r.rect),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|c| achar(&c.shape, textura, &mut out));
    out
}

// v0.2.1: mudou de propósito (o Bernardo: "melhore a disposição dessas imagens no fundo", "muito AI slop"). A v0.2.0
// pintava a placa grande por trás do texto; agora o cabeçalho só guarda a placa e ela vai para o espaço livre do fim
// da página (`no_vazio`), sem encostar em título, cartão ou tabela.
#[test]
fn cabecalho_guarda_a_placa_e_nao_pinta_nada_por_tras_do_texto() {
    let ctx = egui::Context::default();
    crate::desktop::install_fonts(&ctx);
    let Visual::Imagem { textura, .. } = esperar(&ctx, Placa::Moldura) else { panic!("a moldura está em assets/entrada") };
    let shapes = formas(&ctx, 1300.0, |ui| super::super::masthead_placa(ui, "Memória", "Obsidian + AI Memory", "Procure uma nota.", Placa::Moldura));
    assert!(imagens_de(&shapes, textura).is_empty(), "o cabeçalho não pinta a placa");
    assert!(!shapes.iter().any(|c| matches!(&c.shape, Shape::Text(_))), "o título foi para a barra da página");
    let guardada: Option<Option<Placa>> = ctx.data(|d| d.get_temp(egui::Id::new("pagina-placa")));
    assert_eq!(guardada, Some(Some(Placa::Moldura)));
}

#[test]
fn gravura_do_fim_so_no_espaco_livre_e_abaixo_do_conteudo() {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0));
    // Conteúdo até 300: a gravura começa depois dele (mais o respiro) e assenta no canto de baixo à direita.
    let (caixa, topo) = super::caixa_no_vazio(area, 300.0, 1.5).expect("sobra espaço");
    assert!(topo >= 300.0, "começa depois do conteúdo");
    assert!((caixa.bottom() - area.bottom()).abs() < 0.5 && caixa.right() <= area.right());
    assert!(caixa.width() <= area.width() * 0.46 + 0.5, "não ocupa a página toda");
    assert!(((caixa.width() / caixa.height()) - 1.5).abs() < 0.01, "sem deformar");
    // Conteúdo até quase o fim, ou área estreita: nada.
    assert!(super::caixa_no_vazio(area, 760.0, 1.5).is_none());
    assert!(super::caixa_no_vazio(Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 800.0)), 100.0, 1.5).is_none());
}

#[test]
fn estado_vazio_mostra_placa_e_frase() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = esperar(&ctx, Placa::Mao) else { panic!("a mão está em assets/entrada") };
    let shapes = formas(&ctx, 900.0, |ui| {
        vazio(ui, Placa::Mao, RichText::new("Nenhuma automação ainda."));
    });
    let placas = imagens_de(&shapes, textura);
    assert_eq!(placas.len(), 1);
    assert!((placas[0].aspect_ratio() - Placa::Mao.proporcao()).abs() < 0.02, "a placa não deforma");
    assert!(shapes.iter().any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text().contains("Nenhuma automação"))));
}

pub(super) fn imagens_pintadas(ctx: &egui::Context, largura: f32, textura: TextureId, desenho: impl FnMut(&mut Ui)) -> Vec<Rect> {
    imagens_de(&formas(ctx, largura, desenho), textura)
}
