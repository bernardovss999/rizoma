//! A abertura do Rizoma Desktop: a sequência que leva do app abrindo até o Início, no ritmo do vídeo de referência
//! (`referencia/video-entrada.mp4`, decupado em `referencia/decupagem.md`), tocado 1,4× mais devagar: 10,5 s.
//!
//! Uma colagem torta "com cara de IA" (pílula em degradê, título sem serifa, quadro, busto, a oficina inclinada e uma
//! mão) é arrumada ao vivo por cursores com o nome dos agentes do Rizoma (claude, codex, grok, opencode, hermes): cada um
//! seleciona uma peça, mede a distância até a vizinha e a arrasta; o enfeite sai da tela, o título vira serifa com
//! "raiz só" em itálico, a oficina endireita e ocupa a base, a nuvem nasce no acabamento. Composição parada de 6,86 a
//! 9,8 s; nos últimos 0,7 s a abertura se desfaz e o Início abre sozinho. Não há botão nem link (a pílula "Entrar" e o
//! "Não mostrar de novo" do vídeo saíram na v0.1.5): a abertura não espera clique.
//!
//! Preto e branco (v0.1.5): fundo, textos, a palavra RIZOMA, a logo, as gravuras (tinta preta no claro, clara no
//! escuro), a pílula de clichê, os cursores com rótulo, as seleções e as medidas são todos cinza (R = G = B), tirados
//! dos papéis do tema pela luminância (`pintura::cinza`). Imagem colorida chega em cinza (`imagens::decodificar`).
//!
//! - `linha.rs`: a linha do tempo (pura): peças, trechos, cursores, seleções, medidas, e o `RITMO` sobre o vídeo.
//! - `composicao.rs`: onde cada peça fica em qualquer tamanho de janela (pura).
//! - `imagens.rs`: os encaixes de imagem (nome, tamanho, papel, prompt), o substituto e a máscara das gravuras. A
//!   tabela completa está no topo de `imagens.rs`.
//! - `pintura.rs`: o desenho, com os cinzas do tema.
//!
//! Regras (v0.1.9, pedido do Bernardo: "não tem como ter acesso sem antes ver a abertura"): a abertura sempre toca ao
//! iniciar o app e não há como pular nem desligar: nenhum clique, tecla, atalho, chave de Configurações, variável de
//! ambiente, "reduzir movimento" ou estado salvo a encurta. Nada chega ao Início enquanto ela está na tela, e o Início
//! nem é desenhado por baixo (era o engasgo: o app inteiro pintado a cada quadro atrás da camada); só os dados
//! carregam. As imagens abrem em threads e sobem à placa antes do relógio andar, então nenhum quadro da coreografia
//! decodifica PNG; a linha do tempo anda pelo relógio (`input.time`), não por quadro. Na prévia de capturas (`--features preview`),
//! `RIZOMA_PREVIEW_ENTRADA=<segundos>` congela a abertura nesse instante (de 0 a 10,5; e
//! `RIZOMA_PREVIEW_ENTRADA_SEM_IMAGENS=1` usa só os substitutos); sem essa variável, as capturas de sempre saem sem
//! abertura.

mod composicao;
pub(super) mod imagens;
mod linha;
pub(super) mod tempos;
pub(super) mod pintura;

use super::*;
use self::imagens::Imagens;
use self::linha::{Curva, DURACAO, INICIO_DA_SAIDA, curva, fracao};
use eframe::egui::{Id, Order, WidgetInfo, WidgetType};

/// Os textos da abertura: do Rizoma, não os do vídeo.
pub(super) mod textos {
    pub const MARCA: &str = "RIZOMA";
    pub const PILULA_IA: &str = "Acelere com IA";
    /// 1ª linha do título; `true` = palavras de destaque (itálico).
    pub const TITULO_1: [(&str, bool); 3] = [("Uma ", false), ("raiz só", true), (" para", false)];
    pub const TITULO_2: &str = "os seus agentes";
    pub const SUBTITULO: &str = "Seus agentes de código, a memória do Obsidian e as automações dos bots, numa janela só.";
    /// Rótulo de acessibilidade da camada inteira (não é botão: a abertura não se pula).
    pub const ROTULO: &str = "Abertura do Rizoma";
}

/// A Rizoma Serifa (subconjunto renomeado da Linux Libertine G, OFL 1.1: `assets/Rizoma-Serifa-OFL.txt`), regular e
/// itálica, para o título da abertura.
pub(super) fn instalar_fontes(fonts: &mut FontDefinitions) {
    // v0.1.7: o Inter médio (500), o "font-medium" dos botões e rótulos do T3, na família `medio`. As famílias `dm` e
    // `dm-bold` (nomes antigos) agora carregam o Inter 400 e 600 (`desktop.rs`), a fonte que o T3 embute.
    fonts.font_data.insert("medio".into(), FontData::from_static(include_bytes!("../../assets/inter-500.ttf")).into());
    let mut medio = vec!["medio".to_owned()];
    medio.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("medio".into()), medio);
    for (nome, bytes) in [
        (pintura::SERIFA, include_bytes!("../../assets/rizoma-serifa-400.ttf").as_slice()),
        (pintura::SERIFA_ITALICA, include_bytes!("../../assets/rizoma-serifa-400-italica.ttf").as_slice()),
    ] {
        fonts.font_data.insert(nome.into(), FontData::from_static(bytes).into());
        let mut familia = vec![nome.to_owned()];
        familia.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
        fonts.families.insert(FontFamily::Name(nome.into()), familia);
    }
}

/// Windows › Acessibilidade › Efeitos visuais › "Efeitos de animação" (`SPI_GETCLIENTAREAANIMATION`), lido uma vez ao
/// abrir pela `user32.dll` que o processo já usa (com a `libloading` do projeto, sem crate nova).
pub(super) fn sistema_pede_menos_movimento() -> bool {
    #[cfg(windows)]
    {
        type Spi = unsafe extern "system" fn(u32, u32, *mut std::ffi::c_void, u32) -> i32;
        const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
        // SAFETY: user32.dll é do sistema; a assinatura é a de SystemParametersInfoW e o ponteiro é de um BOOL vivo.
        unsafe {
            if let Ok(lib) = libloading::Library::new("user32.dll")
                && let Ok(spi) = lib.get::<Spi>(b"SystemParametersInfoW\0")
            {
                let mut ligado: i32 = 1;
                if spi(SPI_GETCLIENTAREAANIMATION, 0, (&mut ligado as *mut i32).cast(), 0) != 0 {
                    return ligado == 0;
                }
            }
        }
    }
    false
}

/// Quanto o relógio espera as imagens abrirem antes de começar sem elas (v0.1.9: 0,4 → 1,5 s; com 0,4 s a oficina e as
/// nuvens chegavam no meio da coreografia e a subida da textura engasgava o quadro).
pub(super) const ESPERA_DAS_IMAGENS: f64 = 1.5;

/// O estado da abertura enquanto ela está na tela.
pub(super) struct Entrada {
    criada: f64,
    /// Quando o relógio da linha do tempo começou (as imagens chegaram ou o prazo acabou).
    inicio: Option<f64>,
    /// Prévia de capturas: o instante fixo.
    congelada: Option<f32>,
    imagens: Imagens,
    medidas: Option<composicao::Medidas>,
    /// v0.1.6: os textos diagramados nos poucos tamanhos fixos da abertura (título e subtítulo crescem por escala, sem
    /// tamanho de fonte novo por quadro) e se eles já foram aquecidos no atlas de fonte.
    textos: pintura::Textos,
    aquecida: bool,
    /// v0.1.6: a cena do quadro, reaproveitada (sem alocar listas novas a cada quadro).
    cena: linha::Cena,
}

impl Entrada {
    pub(super) fn nova(agora: f64, imagens: Imagens) -> Self {
        Self {
            criada: agora,
            inicio: None,
            congelada: None,
            imagens,
            medidas: None,
            textos: pintura::Textos::default(),
            aquecida: false,
            cena: linha::Cena::vazia(),
        }
    }

    fn acertar_relogio(&mut self, agora: f64) {
        if self.inicio.is_none() && (self.imagens.todas_chegaram() || agora - self.criada >= ESPERA_DAS_IMAGENS) {
            self.inicio = Some(agora);
        }
    }

    /// O instante da linha do tempo (0 enquanto espera as imagens).
    fn tempo(&self, agora: f64) -> f32 {
        if let Some(t) = self.congelada {
            return t;
        }
        self.inicio.map_or(0.0, |inicio| (agora - inicio).max(0.0) as f32)
    }

    /// Opacidade da camada: 1 até 9,8 s, some até 10,5 s. Não há pulo.
    fn opacidade(&self, agora: f64) -> f32 {
        1.0 - curva(Curva::EntraSai, fracao(self.tempo(agora), INICIO_DA_SAIDA, DURACAO))
    }

    /// Acabou sozinha (10,5 s de linha do tempo): o quadro seguinte já é do Início. É o único fim.
    fn terminou(&self, agora: f64) -> bool {
        self.congelada.is_none() && self.tempo(agora) >= DURACAO
    }

    /// A prévia de capturas congela a abertura e precisa do app desenhado; no uso real a camada cobre tudo.
    pub(super) fn cobre_o_app(&self) -> bool {
        self.congelada.is_none()
    }

    /// Desenha a camada por cima de tudo. A camada segura cliques (nada passa ao Início), mas não pula.
    fn mostrar(&mut self, ctx: &egui::Context, agora: f64) {
        let tela = ctx.screen_rect();
        let opacidade = self.opacidade(agora);
        let relogio = self.inicio.is_some() || self.congelada.is_some();
        let medidas = *self.medidas.get_or_insert_with(|| pintura::medir(ctx));
        let comp = composicao::compor(tela, medidas);
        linha::cena_em(self.tempo(agora), &comp, &mut self.cena);
        let cores = pintura::cores();
        egui::Area::new(Id::new("rizoma-entrada")).order(Order::Foreground).fixed_pos(tela.min).constrain(false).show(ctx, |ui| {
            // A camada inteira segura o ponteiro (nada passa ao Início). Não há botão nem link, e clicar não pula.
            let fundo = ui.allocate_rect(tela, Sense::click());
            fundo.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, textos::ROTULO));
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(opacidade);
            if !self.aquecida {
                // v0.1.6: no primeiro quadro (atrás do papel, enquanto as imagens abrem), todo texto da abertura entra no
                // atlas de fonte de uma vez; no meio da coreografia, nenhum glifo novo (o atlas crescendo era engasgo).
                pintura::aquecer(&painter, &comp, &cores, &mut self.textos);
                self.aquecida = true;
            }
            if !relogio {
                // Esperando as imagens (no máximo 0,4 s): só o papel, para nada aparecer pela metade.
                painter.rect_filled(tela, 0.0, cores.fundo);
            } else {
                pintura::desenhar(&painter, &comp, &self.cena, &self.imagens, &cores, &mut self.textos);
            }
        });
    }
}

/// O fundo do Início: só o papel do tema, liso. v0.1.9: o grão (`textura.png`, a mesma da abertura) saiu da tela
/// inicial, que é a do T3 e não mostra nada da abertura.
pub(super) fn papel_do_inicio(ctx: &egui::Context) {
    ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.screen_rect(), 0.0, atelier::cores().papel);
}

impl Desktop {
    /// Ao abrir a janela, no início comum do app (`launch` não chama com página pedida, nota passada ou Agendador).
    pub(super) fn abrir_entrada(&mut self, ctx: &egui::Context) {
        #[cfg(feature = "preview")]
        if std::env::var_os("RIZOMA_PREVIEW").is_some() {
            let instante = std::env::var("RIZOMA_PREVIEW_ENTRADA").ok().and_then(|v| v.replace(',', ".").parse::<f32>().ok());
            if let Some(t) = instante {
                let imagens = if std::env::var_os("RIZOMA_PREVIEW_ENTRADA_SEM_IMAGENS").is_some() { Imagens::vazias() } else { Imagens::carregar_agora(ctx) };
                let mut entrada = Entrada::nova(0.0, imagens);
                entrada.inicio = Some(0.0);
                entrada.congelada = Some(t.clamp(0.0, DURACAO));
                self.entrada = Some(entrada);
            }
            return;
        }
        // v0.1.9: sempre. Nenhuma preferência, variável de ambiente ou estado salvo desliga a abertura.
        self.entrada = Some(Entrada::nova(ctx.input(|i| i.time), Imagens::carregar(ctx)));
    }

    /// A cada quadro, antes dos painéis: segura o teclado, desenha a camada por cima de tudo e, no fim, entrega o Início
    /// sozinha, sem esperar clique.
    pub(super) fn quadro_entrada(&mut self, ctx: &egui::Context, agora: f64) {
        let Some(entrada) = self.entrada.as_mut() else { return };
        static QUADROS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = QUADROS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n < 6 {
            tempos::marcar(&format!("começo do quadro {n} da abertura"));
        }
        if n == 6 {
            tempos::gravar(self.local.as_ref().map(|l| l.data_path("")).as_deref());
        }
        entrada.imagens.receber();
        entrada.acertar_relogio(agora);
        if entrada.terminou(agora) {
            // Acabou: este quadro já é do Início (nem a camada transparente segura um clique).
            self.terminar_entrada(agora);
            return;
        }
        // Nenhuma tecla, atalho ou texto chega ao Início enquanto a abertura está na tela (e nenhuma a pula).
        ctx.input_mut(|i| {
            i.events.retain(|evento| {
                !matches!(evento, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Copy | egui::Event::Cut)
            });
            i.keys_down.clear();
        });
        entrada.mostrar(ctx, agora);
        if n < 6 {
            tempos::marcar(&format!("fim do quadro {n} (relógio: {})", entrada.inicio.is_some()));
        }
        // Repinta só enquanto ela está na tela: o fim chega sozinho mesmo sem mexer o mouse.
        ctx.request_repaint();
    }

    fn terminar_entrada(&mut self, agora: f64) {
        self.entrada = None;
        self.page = Page::Home;
        // O Início entra com a mesma animação de página de sempre.
        self.page_at = agora;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;
    use eframe::egui::epaint::{ClippedShape, ColorMode, PathStroke};
    use egui_kittest::kittest::Queryable;

    /// Os textos que a abertura tinha e não tem mais (v0.1.5).
    const ENTRAR: &str = "Entrar";
    const NAO_MOSTRAR: &str = "Não mostrar de novo";

    #[test]
    fn preferencia_antiga_sem_o_campo_mantem_a_abertura_ligada() {
        assert!(crate::padroes::Padroes::default().abertura);
        let antigo: crate::padroes::Padroes = serde_json::from_str(r#"{"theme":"dark","mode":"plan"}"#).unwrap();
        assert!(antigo.abertura);
        let desligada: crate::padroes::Padroes = serde_json::from_str(r#"{"abertura":false}"#).unwrap();
        assert!(!desligada.normalized().abertura, "o desligar sobrevive a fechar e abrir");
    }

    // v0.1.9: o prazo subiu de 0,4 para 1,5 s (as imagens chegavam no meio da coreografia e engasgavam o quadro).
    #[test]
    fn relogio_espera_as_imagens_no_maximo_1_5_s() {
        let mut e = Entrada::nova(10.0, Imagens::esperando(2));
        e.acertar_relogio(10.2);
        assert_eq!(e.tempo(10.2), 0.0, "ainda esperando as imagens");
        e.acertar_relogio(11.45);
        assert_eq!(e.tempo(11.45), 0.0, "aos 1,45 s ainda espera");
        e.acertar_relogio(11.55);
        assert!((e.tempo(12.55) - 1.0).abs() < 1e-4, "o prazo acabou e o relógio andou");
        let mut pronta = Entrada::nova(5.0, Imagens::vazias());
        pronta.acertar_relogio(5.0);
        assert!((pronta.tempo(5.5) - 0.5).abs() < 1e-4, "sem imagem para esperar, começa na hora");
    }

    // v0.1.9: o pulo (clique ou tecla, 0,3 s) saiu de propósito: a abertura só termina sozinha.
    #[test]
    fn so_o_tempo_termina_a_abertura() {
        let mut e = Entrada::nova(0.0, Imagens::vazias());
        e.acertar_relogio(0.0);
        assert_eq!(e.opacidade(1.0), 1.0);
        assert!(!e.terminou(1.31) && !e.terminou(10.0));
        assert!(e.terminou(10.5));
    }

    // v0.1.5: a abertura ficou mais lenta (7,5 s → 10,5 s, o vídeo 1,4× mais devagar), então os instantes deste teste
    // mudaram de propósito; o comportamento (parada, some aos poucos, termina sozinha) é o mesmo.
    #[test]
    fn sem_pulo_termina_sozinha_aos_10_5_s() {
        assert!((DURACAO - 10.5).abs() < 1e-4 && (INICIO_DA_SAIDA - 9.8).abs() < 1e-4);
        let mut e = Entrada::nova(0.0, Imagens::vazias());
        e.acertar_relogio(0.0);
        assert_eq!(e.opacidade(7.5), 1.0, "aos 7,5 s (o fim antigo) ainda está inteira");
        assert!(!e.terminou(7.5));
        assert_eq!(e.opacidade(9.7), 1.0, "a composição final fica inteira até 9,8 s");
        assert!(e.opacidade(10.15) > 0.0 && e.opacidade(10.15) < 1.0, "e some aos poucos até 10,5 s");
        assert!(!e.terminou(10.4) && e.terminou(10.5));
        let mut congelada = Entrada::nova(0.0, Imagens::vazias());
        congelada.congelada = Some(DURACAO);
        assert!(!congelada.terminou(100.0), "a prévia congelada não termina sozinha");
    }

    fn app_com_abertura(animacoes: bool) -> egui_kittest::Harness<'static, Desktop> {
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = animacoes;
            app.entrada = Some(Entrada::nova(0.0, Imagens::vazias()));
            app
        });
        h.run_steps(2);
        h
    }

    // v0.1.9: antes um clique levava ao Início; agora a camada cobre a janela e o clique não pula.
    #[test]
    fn abertura_cobre_a_janela_e_um_clique_nao_pula() {
        let mut h = app_com_abertura(true);
        assert!(h.state_mut().entrada.is_some(), "a abertura está na tela");
        h.get_by_label(textos::ROTULO).click();
        h.run_steps(3);
        assert!(h.state_mut().entrada.is_some(), "o clique não pulou");
    }

    // v0.1.9: antes uma tecla pulava; agora nenhuma tecla pula nem chega ao Início.
    #[test]
    fn tecla_nao_pula_a_abertura_e_nao_chega_ao_inicio() {
        let mut h = app_com_abertura(true);
        for tecla in [egui::Key::Escape, egui::Key::Enter, egui::Key::Space] {
            h.key_press(tecla);
            h.run_steps(2);
        }
        assert!(h.state_mut().entrada.is_some());
    }

    /// Quando o relógio da abertura começou (no harness, sem imagens para esperar, é o primeiro quadro).
    fn inicio_do_relogio(h: &mut egui_kittest::Harness<'static, Desktop>) -> f64 {
        h.state_mut().entrada.as_ref().and_then(|e| e.inicio).expect("abertura com o relógio andando")
    }

    /// Anda o app, sem clique nem tecla, até a linha do tempo passar de `t` segundos. Conta pelo relógio do egui, não
    /// pelos passos: um quadro do app às vezes tem duas passadas, e cada passada anda o relógio do kittest (0,25 s).
    fn andar_ate(h: &mut egui_kittest::Harness<'static, Desktop>, inicio: f64, t: f64) {
        for _ in 0..200 {
            if h.ctx.input(|i| i.time) - inicio >= t {
                return;
            }
            h.step();
        }
        panic!("o relógio não chegou a {t} s");
    }

    // v0.1.5: o teste esperava a pílula "Entrar" respondendo aos ~5 s e o fim aos 7,5 s; a pílula saiu e a abertura
    // ficou mais lenta, então ele confere que ninguém precisa clicar e que o Início abre sozinho depois de 10,5 s.
    #[test]
    fn abertura_termina_sozinha_no_inicio() {
        let mut h = app_com_abertura(true);
        let inicio = inicio_do_relogio(&mut h);
        andar_ate(&mut h, inicio, 7.6);
        assert!(h.state_mut().entrada.is_some(), "depois de 7,5 s (o fim antigo) ainda está na tela");
        andar_ate(&mut h, inicio, 9.9);
        assert!(h.state_mut().entrada.is_some(), "aos ~10 s ainda está saindo");
        andar_ate(&mut h, inicio, 10.6);
        assert!(h.state_mut().entrada.is_none(), "passados 10,5 s, sem nenhum clique, chegou ao Início");
        assert!(h.state_mut().page == Page::Home);
        h.run_steps(1);
        assert!(h.query_by_label(textos::ROTULO).is_none(), "nem a camada transparente ficou");
    }

    // v0.1.9: antes, sem animação ia direto ao Início; agora a abertura toca do mesmo jeito.
    #[test]
    fn sem_animacao_a_abertura_toca_do_mesmo_jeito() {
        let mut h = app_com_abertura(false);
        h.run_steps(1);
        assert!(h.state_mut().entrada.is_some(), "RIZOMA_SEM_ANIMACAO não desliga a abertura");
    }

    // v0.1.5: substitui o teste do "Não mostrar de novo" (o link saiu). A preferência continua existindo e só muda
    // em Configurações › Aparência; a abertura não a desliga sozinha.
    #[test]
    fn abertura_nao_tem_botao_nem_link_e_nao_mexe_na_preferencia() {
        let mut h = app_com_abertura(true);
        let inicio = inicio_do_relogio(&mut h);
        // De segundo em segundo, até 9,5 s (a pílula ficava no lugar a partir de 2,48 s do vídeo, 3,47 s agora).
        for t in 1..=9 {
            andar_ate(&mut h, inicio, t as f64 + 0.1);
            assert!(h.state_mut().entrada.is_some(), "aos {t} s ainda na tela");
            assert!(h.query_by_label(ENTRAR).is_none(), "a pílula Entrar não existe mais ({t} s)");
            assert!(h.query_by_label(NAO_MOSTRAR).is_none(), "o link Não mostrar de novo não existe mais ({t} s)");
        }
        andar_ate(&mut h, inicio, 10.6);
        assert!(h.state_mut().entrada.is_none(), "terminou sozinha");
        assert!(h.state_mut().padroes().abertura, "a preferência continua ligada");
    }

    // ── preto e branco ────────────────────────────────────────────────────────────────────────────────────────────

    fn traco(s: &PathStroke, cores: &mut Vec<Color32>) {
        match &s.color {
            ColorMode::Solid(c) => cores.push(*c),
            ColorMode::UV(_) => panic!("degradê por callback na abertura"),
        }
    }

    /// Toda cor que a forma pinta (preenchimento, traço, vértice e texto) e os textos escritos.
    fn juntar(forma: &egui::Shape, cores: &mut Vec<Color32>, escritos: &mut Vec<String>) {
        use egui::Shape;
        match forma {
            Shape::Noop | Shape::Callback(_) => {}
            Shape::Vec(v) => v.iter().for_each(|f| juntar(f, cores, escritos)),
            Shape::Circle(c) => cores.extend([c.fill, c.stroke.color]),
            Shape::Ellipse(e) => cores.extend([e.fill, e.stroke.color]),
            Shape::LineSegment { stroke, .. } => cores.push(stroke.color),
            Shape::Path(p) => {
                cores.push(p.fill);
                traco(&p.stroke, cores);
            }
            Shape::Rect(r) => cores.extend([r.fill, r.stroke.color]),
            Shape::Text(t) => {
                escritos.push(t.galley.job.text.clone());
                for secao in &t.galley.job.sections {
                    let f = &secao.format;
                    let cor = if f.color == Color32::PLACEHOLDER { t.fallback_color } else { f.color };
                    cores.extend([t.override_text_color.unwrap_or(cor), f.background, f.underline.color, f.strikethrough.color]);
                }
                cores.push(t.underline.color);
            }
            Shape::Mesh(m) => cores.extend(m.vertices.iter().map(|v| v.color)),
            Shape::QuadraticBezier(b) => {
                cores.push(b.fill);
                traco(&b.stroke, cores);
            }
            Shape::CubicBezier(b) => {
                cores.push(b.fill);
                traco(&b.stroke, cores);
            }
        }
    }

    fn quadro(ctx: &egui::Context, entrada: &mut Entrada, agora: f64) -> Vec<ClippedShape> {
        let tela = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 850.0));
        ctx.run(egui::RawInput { screen_rect: Some(tela), ..Default::default() }, |ctx| {
            entrada.mostrar(ctx, agora);
        })
        .shapes
    }

    #[test]
    fn abertura_inteira_em_preto_e_branco_nos_dois_temas() {
        // v0.1.5: tudo P&B, inclusive RIZOMA, a logo, as gravuras e os cursores (antes o destaque era azul-petróleo,
        // a pílula de clichê roxa e rosa e cada cursor de uma cor). Toda cor pintada tem de ter R = G = B (±2).
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        for escuro in [false, true] {
            crate::tema::definir_escuro(escuro);
            // Com os substitutos e com as PNGs embutidas de verdade (gravuras, logo e textura).
            for imagens in [Imagens::vazias(), Imagens::carregar_agora(&ctx)] {
                let mut entrada = Entrada::nova(0.0, imagens);
                let (mut cores, mut escritos, mut quadros) = (Vec::new(), Vec::new(), 0);
                let mut t = 0.0_f32;
                while t <= DURACAO {
                    entrada.congelada = Some(t);
                    for forma in quadro(&ctx, &mut entrada, 0.0) {
                        juntar(&forma.shape, &mut cores, &mut escritos);
                    }
                    quadros += 1;
                    t += 0.05;
                }
                // Esperando as imagens (só o papel) e no meio da saída (a camada some).
                let mut esperando = Entrada::nova(0.0, Imagens::esperando(1));
                for forma in quadro(&ctx, &mut esperando, 0.1) {
                    juntar(&forma.shape, &mut cores, &mut escritos);
                }
                entrada.congelada = Some(10.2);
                for forma in quadro(&ctx, &mut entrada, 0.15) {
                    juntar(&forma.shape, &mut cores, &mut escritos);
                }
                assert!(quadros > 200 && cores.len() > 1000, "desenhou a abertura inteira ({escuro})");
                let colorida = cores.iter().find(|c| !pintura::sem_matiz(**c));
                assert!(colorida.is_none(), "cor com matiz na abertura (escuro: {escuro}): {colorida:?}");
                assert!(escritos.iter().any(|t| t == textos::MARCA), "a palavra RIZOMA foi desenhada (e conferida)");
                assert!(escritos.iter().any(|t| t.contains("raiz só")), "o itálico do título também");
                assert!(escritos.iter().any(|t| t == "claude"), "e o rótulo dos cursores");
                assert!(!escritos.iter().any(|t| t.contains(ENTRAR) || t.contains(NAO_MOSTRAR)), "sem botão nem link: {escritos:?}");
            }
        }
        crate::tema::definir_escuro(false);
    }

    #[test]
    fn abertura_desenha_nos_dois_temas_com_substitutos() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        for escuro in [false, true] {
            crate::tema::definir_escuro(escuro);
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            let mut entrada = Entrada::nova(0.0, Imagens::vazias());
            let mut formas = 0;
            // Os instantes do vídeo (0 a 7,2 s), no relógio da abertura.
            for t in [0.0, 0.6, 1.6, 2.7, 3.8, 5.0, 7.2] {
                entrada.congelada = Some(t * linha::RITMO);
                formas += quadro(&ctx, &mut entrada, 0.0).len();
            }
            assert!(formas > 7, "desenhou a cena em cada instante ({escuro})");
        }
        crate::tema::definir_escuro(false);
    }
}

#[cfg(test)]
#[path = "../../tests/regression/abertura-sempre-toca-e-nao-se-pula.rs"]
mod abertura_sempre_toca_e_nao_se_pula;

#[cfg(test)]
#[path = "../../tests/regression/abertura-fluida-sem-decodificar-no-quadro.rs"]
mod abertura_fluida_sem_decodificar_no_quadro;

#[cfg(test)]
#[path = "../../tests/regression/inicio-sem-elementos-da-abertura.rs"]
mod inicio_sem_elementos_da_abertura;
