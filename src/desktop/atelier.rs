//! O ateliê (v0.1.6): o quadro comum das telas depois da abertura.
//!
//! A abertura (`entrada/`) arruma uma página torta "com cara de IA" até sobrar uma entrada editorial: marca parada no
//! topo, título em serifa com palavras em itálico, subtítulo curto, botão em pílula, a oficina na base e o papel com
//! grão. O enfeite sai, o conteúdo fica. Este módulo é essa página já assentada, e o casco (`desktop.rs`) o usa em todas
//! as telas que mostra:
//!
//! - **papel** ([`folha`]): o fundo do tema com o grão da abertura (`assets/entrada/textura.png`), mais leve que lá, numa
//!   folha só para a janela inteira; os painéis do casco ficam [`sobre_o_papel`], sem fundo próprio, e emendam sem costura;
//! - **título** ([`cabecalho`], [`pintar_titulo`]): Rizoma Serifa de peso normal no degrau `HEROI` da escala, com uma ou
//!   duas palavras em itálico na cor de gravura;
//! - **pílula** ([`pilula`]): a ação principal (`primary`), cheia no destaque do tema, sem degradê, brilho nem estrela;
//! - **faixa de gravura** ([`faixa`]): a oficina da abertura (`assets/entrada/oficina.png`) recortada na altura da raiz que
//!   se espalha pela mesa, entre a página e o rodapé;
//! - **respiração** ([`respiro`]): o recorte da faixa sobe e desce 1,5 px num ciclo de 6 s, só onde o app já anima em
//!   repouso (o Início sem conversa); no resto, e sem animação, fica parado.
//!
//! **A história** (`../HISTORIA.md`). O app continua a história da abertura: o usuário cultiva o rizoma, e cada tela é
//! um capítulo da mesma obra, impressa na mesma folha. O que muda é o capítulo ([`Capitulo`], os textos moram só aqui):
//!
//! - o **título** de cada página leva o nome do capítulo em itálico, depois do nome de sempre ("Uso, *o portal*"): a
//!   função continua na frente, com a mesma palavra da aba;
//! - a **legenda** ([`legenda`]) é o fólio da folha, no rodapé de toda tela: algarismo romano na cor de gravura, nome do
//!   capítulo e, se houver folga, a epígrafe de uma linha. Troca devagar quando o capítulo muda (virar a página, a
//!   mesma folha);
//! - a **raiz** cresce com o uso: a faixa da oficina abre do miolo da mesa (o mestre apontando a raiz) para as pontas
//!   conforme as conversas se acumulam ([`alcance`]), sem nunca competir com a página;
//! - o **livro** ([`Livro`]) escolhe o capítulo do quadro: o da página, o da janela aberta por cima (Uso, Automações,
//!   Git, projeto, a busca), a escada logo depois que a conversa aberta termina um turno e as nuvens no ócio.
//!
//! Os cursores da abertura (claude, codex, grok, opencode, hermes) não ficam aqui: eles só mediram e assentaram.
//!
//! **Cores.** Nenhuma cor mora aqui: tudo sai dos papéis do tema ([`crate::tema::papeis`]). A cor de gravura é o
//! `destaque_texto` (o verde-texto da Sett no claro, a menta no escuro), o destaque que já lê como texto sobre o papel com
//! 4,5:1 provado em `tema.rs`; a pílula é o `destaque` com o `sobre_destaque`. Nada de roxo-rosa, de degradê de "IA" nem do
//! azul royal do vídeo de referência.
//!
//! **Imagens.** As duas PNGs são as da abertura, embutidas pelo `build.rs` (`entrada_imagens.rs`). Abrem uma vez por
//! processo, numa thread, e viram máscara de tinta (o branco some, o preto vira tinta), a mesma conta de
//! `entrada/imagens.rs`. Sem o arquivo na compilação, o grão some e a faixa vira um fio de raiz com nós, na mesma cor.

use super::*;
use eframe::egui::{
    ColorImage, Id, LayerId, Painter, Pos2, Shape, TextureHandle, TextureId, TextureOptions, WidgetInfo, WidgetType,
    epaint::{Mesh, TextShape, Vertex},
    text::{LayoutJob, TextFormat},
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

#[cfg(test)]
#[path = "../../tests/regression/atelier-titulo-sem-serifa.rs"]
mod atelier_titulo_sem_serifa;
#[cfg(test)]
#[path = "../../tests/regression/atelier-pilula-com-degrade-roxo.rs"]
mod atelier_pilula_com_degrade_roxo;
#[cfg(test)]
#[path = "../../tests/regression/atelier-sem-gravura-na-base.rs"]
mod atelier_sem_gravura_na_base;
#[cfg(test)]
#[path = "../../tests/regression/atelier-paleta-do-tema-alterada.rs"]
mod atelier_paleta_do_tema_alterada;
#[cfg(test)]
#[path = "../../tests/regression/atelier-oficina-maior-que-a-textura-maxima.rs"]
mod atelier_oficina_maior_que_a_textura_maxima;
#[cfg(test)]
#[path = "../../tests/regression/atelier-telas-soltas-sem-capitulo.rs"]
mod atelier_telas_soltas_sem_capitulo;
#[cfg(test)]
#[path = "../../tests/regression/atelier-raiz-nao-cresce-com-o-uso.rs"]
mod atelier_raiz_nao_cresce_com_o_uso;
#[cfg(test)]
#[path = "../../tests/regression/atelier-grao-marmoriza-o-escuro.rs"]
mod atelier_grao_marmoriza_o_escuro;

/// Os encaixes que o `build.rs` gerou para a abertura; o quadro usa só a textura e a oficina.
#[allow(dead_code)]
mod gerado {
    include!(concat!(env!("OUT_DIR"), "/entrada_imagens.rs"));
}

/// Famílias da Rizoma Serifa, registradas por `entrada::instalar_fontes` (os mesmos nomes da pintura da abertura).
pub(in crate::desktop) const SERIFA: &str = "rizoma-serifa";
pub(in crate::desktop) const SERIFA_ITALICA: &str = "rizoma-serifa-italica";
/// O título da folha: o degrau `HEROI` da escala (28 px), em serifa de peso normal. A hierarquia vem da família e do
/// tamanho, não do negrito.
pub(in crate::desktop) const TITULO: f32 = tipo::HEROI;
/// Lado do ladrilho do grão, em px (o da abertura em escala 1).
const LADO_DO_GRAO: f32 = 512.0;
/// Amplitude da respiração, em px (a ordem pede 1–2 px).
pub(in crate::desktop) const RESPIRO: f32 = 1.5;
/// Um ciclo da respiração, em segundos.
const CICLO_DO_RESPIRO: f32 = 6.0;
/// O centro do recorte da faixa na altura da oficina (0 = topo): a raiz que o mestre aponta, espalhada pela mesa.
const ALTURA_DA_RAIZ: f32 = 0.62;
/// O perfil da faixa de cima para baixo, (fração da altura, opacidade): a gravura nasce do papel e assenta no rodapé.
const PERFIL: [(f32, f32); 4] = [(0.0, 0.0), (0.45, 1.0), (0.78, 1.0), (1.0, 0.4)];

/// As cores do quadro num tema, todas lidas de `tema::papeis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::desktop) struct Cores {
    pub papel: Color32,
    pub tinta: Color32,
    pub suave: Color32,
    /// A cor de gravura: o itálico do título, a faixa e o fio do substituto.
    pub gravura: Color32,
    pub pilula: Color32,
    pub sobre_pilula: Color32,
    pub foco: Color32,
    /// Quanto da cor de gravura a faixa usa: no escuro a menta acende no quase preto, então entra mais fraca.
    pub forca_da_faixa: f32,
    /// Tinta no grão do papel. A abertura usa 7 % sobre a tela vazia; nas telas de trabalho o grão fica mais leve, e no
    /// escuro mais ainda (tinta clara no quase preto marmoriza a folha inteira).
    pub grao: f32,
}

pub(in crate::desktop) fn cores_do_tema(escuro: bool) -> Cores {
    let p = crate::tema::papeis(escuro);
    Cores {
        papel: p.fundo,
        tinta: p.texto,
        suave: p.texto_2,
        gravura: p.destaque_texto,
        pilula: p.destaque,
        sobre_pilula: p.sobre_destaque,
        foco: p.foco,
        forca_da_faixa: if escuro { 0.34 } else { 0.5 },
        // v0.1.7: quase liso como o fundo do T3 (a interface "amadora" vinha em parte do papel marmorizado).
        grao: if escuro { 0.006 } else { 0.02 },
    }
}

/// As cores do quadro no tema de agora.
pub(in crate::desktop) fn cores() -> Cores {
    cores_do_tema(crate::tema::escuro())
}

// ── a história ─────────────────────────────────────────────────────────────────────────────────────────────────────

/// Um capítulo da história do app, na ordem da tabela de `../HISTORIA.md` (ordem do Bernardo, 21/11/2026). Cada
/// variante diz a tela e o movimento-chave que o capítulo pede aos outros trabalhos (gravura, movimento).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::desktop) enum Capitulo {
    /// I. O Início sem conversa: a página assenta, a pílula respira.
    Semente,
    /// II. A conversa aberta no Início: o texto entra como tinta que seca.
    Conversa,
    /// III. A busca (a paleta de comandos): a lupa que foca.
    Olhar,
    /// IV. Bots, modelos e ferramentas (o grafo): os nós se ligam, a raiz se ramifica.
    Rede,
    /// V. Rotinas, automações e esteiras: fios que se multiplicam.
    Maos,
    /// VI. Contas e uso: a esfera que acende.
    Portal,
    /// VII. Memória: o folheio de página.
    Arquivo,
    /// VIII. Configurações, projeto, prévia do site, commits e PR: as peças se juntam na mesa.
    Oficina,
    /// IX. A conversa aberta acabou de terminar um turno: sobe até o sol.
    Escada,
    /// Sem número: o ócio (nenhum gesto há um tempo e nada rodando). Passa devagar.
    Nuvens,
}

use Capitulo::*;

impl Capitulo {
    #[cfg(test)]
    pub(in crate::desktop) const TODOS: [Capitulo; 10] = [Semente, Conversa, Olhar, Rede, Maos, Portal, Arquivo, Oficina, Escada, Nuvens];

    /// O algarismo romano do capítulo. As nuvens não têm: passam entre os capítulos.
    pub(in crate::desktop) fn numero(self) -> &'static str {
        match self {
            Semente => "I",
            Conversa => "II",
            Olhar => "III",
            Rede => "IV",
            Maos => "V",
            Portal => "VI",
            Arquivo => "VII",
            Oficina => "VIII",
            Escada => "IX",
            Nuvens => "",
        }
    }

    /// O nome, como na tabela.
    pub(in crate::desktop) fn nome(self) -> &'static str {
        match self {
            Semente => "A semente",
            Conversa => "A conversa",
            Olhar => "O olhar",
            Rede => "A rede",
            Maos => "As mãos",
            Portal => "O portal",
            Arquivo => "O arquivo",
            Oficina => "A oficina",
            Escada => "A escada",
            Nuvens => "Nuvens",
        }
    }

    /// O nome dentro de uma frase, em minúscula ("Uso, *o portal*").
    pub(in crate::desktop) fn no_titulo(self) -> String {
        let nome = self.nome();
        let mut letras = nome.chars();
        letras.next().map(|primeira| primeira.to_lowercase().chain(letras).collect()).unwrap_or_default()
    }

    /// A epígrafe: uma linha, na voz da abertura (calma, curta, sem prometer nada que o app não faça).
    pub(in crate::desktop) fn epigrafe(self) -> &'static str {
        match self {
            Semente => "Toda raiz começa num pedido.",
            Conversa => "A resposta entra como tinta e seca na página.",
            Olhar => "Procurar é olhar de novo, mais de perto.",
            Rede => "Cada bot é um nó; cada ligação, raiz nova.",
            Maos => "Mãos que repetem o trabalho na hora marcada.",
            Portal => "Cada conta é uma porta; o uso diz quanto já passou.",
            Arquivo => "O que foi guardado espera ser lido de novo.",
            Oficina => "Na mesa, cada ferramenta no seu lugar.",
            Escada => "Tarefa feita: um degrau acima.",
            Nuvens => "Nada por agora. As nuvens passam devagar.",
        }
    }

    /// A placa de gravura do capítulo, pelo nome do arquivo sem extensão (`assets/interface/` ou `assets/entrada/`).
    /// O encaixe das placas é do trabalho de gravuras; aqui fica só qual placa é de qual capítulo.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::desktop) fn gravura(self) -> &'static str {
        match self {
            Semente => "busto",
            Conversa | Olhar => "olhos",
            Rede => "rede",
            Maos => "maos",
            Portal => "portal",
            Arquivo => "moldura",
            Oficina => "oficina-gravura",
            Escada => "escada",
            Nuvens => "nuvens-gravura",
        }
    }
}

/// O capítulo de uma página do casco. No Início, a conversa aberta é o capítulo II; sem ela, a semente.
pub(in crate::desktop) fn capitulo_da_pagina(page: Page, conversa_aberta: bool) -> Capitulo {
    match page {
        Page::Home if conversa_aberta => Conversa,
        Page::Home => Semente,
        Page::Graph => Rede,
        Page::Auto => Maos,
        Page::Apps => Portal,
        Page::Memory => Arquivo,
        Page::Settings => Oficina,
    }
}

/// O capítulo de uma janela aberta por cima da página, se ela tiver um (anexo e captura ficam no capítulo de baixo).
pub(in crate::desktop) fn capitulo_da_janela(janela: agentico::Overlay) -> Option<Capitulo> {
    use agentico::Overlay;
    match janela {
        Overlay::Uso => Some(Portal),
        Overlay::Automacao => Some(Maos),
        Overlay::Git | Overlay::Projeto | Overlay::Previa => Some(Oficina),
        Overlay::Anexo | Overlay::Captura => None,
    }
}

/// Quanto tempo a escada fica na folha depois que a conversa aberta termina um turno, em segundos.
pub(in crate::desktop) const ESCADA: f64 = 8.0;
/// Sem gesto por tanto tempo, e nada rodando, a folha passa às nuvens (segundos). O casco já acorda a cada 5 s.
pub(in crate::desktop) const OCIO: f64 = 90.0;
/// Virar a página: a legenda nova entra em 0,35 s.
const VIRADA: f32 = 0.35;

/// O que o casco sabe neste quadro para escolher o capítulo.
#[derive(Clone, Copy, Debug)]
pub(in crate::desktop) struct Momento {
    pub agora: f64,
    /// O capítulo da página ([`capitulo_da_pagina`]).
    pub pagina: Capitulo,
    /// O capítulo da janela ou da busca aberta por cima, se houver.
    pub por_cima: Option<Capitulo>,
    /// A conversa aberta (o id dela), para a escada não subir quando só se troca de conversa.
    pub conversa: Option<Id>,
    /// A conversa aberta tem um turno rodando.
    pub trabalhando: bool,
    /// Algum turno rodando, em qualquer conversa (aí não há ócio).
    pub rodando: bool,
    /// Houve tecla, clique, rolagem ou ponteiro neste quadro.
    pub gesto: bool,
}

/// A memória do livro entre um quadro e outro.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::desktop) struct Livro {
    /// O capítulo da página (o título usa este: a janela por cima e as nuvens não renomeiam a página).
    pub pagina: Option<Capitulo>,
    /// O capítulo da folha agora (a legenda usa este).
    pub capitulo: Option<Capitulo>,
    /// Quando a folha mudou de capítulo pela última vez.
    pub virou_em: f64,
    conversa: Option<Id>,
    trabalhava: bool,
    escada_ate: f64,
    ultimo_gesto: Option<f64>,
}

impl Livro {
    /// Passa um quadro e devolve o capítulo da folha.
    pub(in crate::desktop) fn virar(&mut self, m: Momento) -> Capitulo {
        if m.gesto || self.ultimo_gesto.is_none() {
            self.ultimo_gesto = Some(m.agora);
        }
        // A escada: a mesma conversa aberta estava trabalhando e parou.
        if m.pagina == Conversa && self.trabalhava && !m.trabalhando && self.conversa == m.conversa {
            self.escada_ate = m.agora + ESCADA;
        }
        if self.conversa != m.conversa {
            self.escada_ate = 0.0;
        }
        self.trabalhava = m.trabalhando;
        self.conversa = m.conversa;
        let ocioso = !m.rodando && m.agora - self.ultimo_gesto.unwrap_or(m.agora) >= OCIO;
        let capitulo = if ocioso {
            Nuvens
        } else if let Some(por_cima) = m.por_cima {
            por_cima
        } else if m.pagina == Conversa && m.agora < self.escada_ate {
            Escada
        } else {
            m.pagina
        };
        if self.capitulo != Some(capitulo) {
            // A primeira folha já chega assentada (a abertura fez a entrada); as seguintes viram.
            self.virou_em = if self.capitulo.is_none() { f64::NEG_INFINITY } else { m.agora };
            self.capitulo = Some(capitulo);
        }
        self.pagina = Some(m.pagina);
        capitulo
    }

    /// Segundos até a escada descer, se ela estiver na folha.
    fn escada_restante(&self, agora: f64) -> Option<f64> {
        (self.capitulo == Some(Escada) && agora < self.escada_ate).then(|| self.escada_ate - agora)
    }
}

fn id_do_livro() -> Id {
    Id::new("atelier-livro")
}

/// Vira o livro neste quadro. O casco chama uma vez, depois do cabeçalho (onde a página pode mudar) e antes do resto.
pub(in crate::desktop) fn virar_pagina(ctx: &egui::Context, m: Momento) -> Capitulo {
    let mut livro = livro(ctx);
    let capitulo = livro.virar(m);
    if let Some(falta) = livro.escada_restante(m.agora) {
        ctx.request_repaint_after_secs(falta as f32 + 0.05);
    }
    ctx.data_mut(|d| d.insert_temp(id_do_livro(), livro));
    capitulo
}

/// O livro como o casco deixou neste quadro (vazio fora do casco, nos testes de um componente só).
pub(in crate::desktop) fn livro(ctx: &egui::Context) -> Livro {
    ctx.data(|d| d.get_temp::<Livro>(id_do_livro())).unwrap_or_default()
}

// ── papel ──────────────────────────────────────────────────────────────────────────────────────────────────────────

/// A folha da janela: o papel do tema e o grão, pintados no fundo de tudo (a camada dos painéis, antes deles). Os
/// painéis do casco ficam [`sobre_o_papel`] e deixam a folha aparecer.
pub(in crate::desktop) fn folha(ctx: &egui::Context) {
    let painter = ctx.layer_painter(LayerId::background());
    let tela = ctx.screen_rect();
    painter.rect_filled(tela, 0.0, cores().papel);
    grao(&painter, tela);
}

/// O grão da abertura sobre `rect`, ancorado na janela (dois painéis vizinhos emendam o desenho).
pub(in crate::desktop) fn grao(painter: &Painter, rect: Rect) {
    let Some(grao) = na_placa(painter.ctx(), Imagem::Grao) else { return };
    let uv = Rect::from_min_max((rect.min.to_vec2() / LADO_DO_GRAO).to_pos2(), (rect.max.to_vec2() / LADO_DO_GRAO).to_pos2());
    let c = cores();
    painter.image(grao.textura.id(), rect, uv, c.tinta.gamma_multiply(c.grao));
}

/// O quadro de um painel sobre a folha: sem fundo próprio, deixa ver o papel e o grão que o casco pintou.
pub(in crate::desktop) fn sobre_o_papel() -> Frame {
    Frame::new().fill(Color32::TRANSPARENT)
}

// ── título ─────────────────────────────────────────────────────────────────────────────────────────────────────────

/// O texto de um título: os pedaços `(texto, itálico)`; o romano na tinta, o itálico na cor de gravura.
pub(in crate::desktop) fn job_titulo(partes: &[(&str, bool)], tamanho: f32, c: &Cores) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (texto, italico) in partes {
        let (familia, cor) = if *italico { (SERIFA_ITALICA, c.gravura) } else { (SERIFA, c.tinta) };
        job.append(texto, 0.0, TextFormat { font_id: FontId::new(tamanho, FontFamily::Name(familia.into())), color: cor, ..Default::default() });
    }
    job
}

/// O título de uma página: o nome de sempre em romano, o capítulo em itálico na cor de gravura ("Uso, *o portal*") e o
/// complemento em cinza, no corpo do texto, na mesma linha. Sem capítulo (fora do casco), só o nome e o complemento.
pub(in crate::desktop) fn job_cabecalho(frase: &str, capitulo: Option<Capitulo>, complemento: &str, c: &Cores) -> LayoutJob {
    let no_titulo = capitulo.map(Capitulo::no_titulo).unwrap_or_default();
    let mut partes = vec![(frase, false)];
    if !no_titulo.is_empty() {
        partes.extend([(", ", false), (no_titulo.as_str(), true)]);
    }
    let mut job = job_titulo(&partes, TITULO, c);
    if !complemento.is_empty() {
        let corpo = TextFormat { font_id: font(tipo::CORPO, "dm"), color: c.suave, ..Default::default() };
        job.append(&format!("   {complemento}"), 0.0, corpo);
    }
    job
}

/// O título da página no cabeçalho (`masthead`), com o capítulo da página que o casco abriu neste quadro. Quebra na
/// largura da coluna e é um rótulo de verdade (leitores de tela e os testes de clique leem a frase inteira).
pub(in crate::desktop) fn cabecalho(ui: &mut Ui, frase: &str, complemento: &str) -> egui::Response {
    let capitulo = livro(ui.ctx()).pagina;
    let mut job = job_cabecalho(frase, capitulo, complemento, &cores());
    job.wrap.max_width = ui.available_width();
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.add(egui::Label::new(galley))
}

// ── legenda ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// O tamanho da legenda: o degrau secundário da escala, que na serifa lê como o rodapé de estado ao lado.
pub(in crate::desktop) const LEGENDA: f32 = tipo::SECUNDARIO;

/// A legenda de um capítulo: o algarismo na cor de gravura, o nome em cinza e, com `epigrafe`, a epígrafe em itálico.
pub(in crate::desktop) fn job_legenda(capitulo: Capitulo, epigrafe: bool, c: &Cores, alfa: f32) -> LayoutJob {
    let formato = |familia: &str, cor: Color32| TextFormat { font_id: font(LEGENDA, familia), color: cor.gamma_multiply(alfa), ..Default::default() };
    let mut job = LayoutJob::default();
    if !capitulo.numero().is_empty() {
        job.append(capitulo.numero(), 0.0, formato(SERIFA, c.gravura));
        job.append(" · ", 0.0, formato(SERIFA, c.suave));
    }
    job.append(capitulo.nome(), 0.0, formato(SERIFA, c.suave));
    if epigrafe {
        job.append("  —  ", 0.0, formato(SERIFA, c.suave));
        job.append(capitulo.epigrafe(), 0.0, formato(SERIFA_ITALICA, c.suave));
    }
    job
}

/// O fólio da folha, no rodapé: a legenda do capítulo de agora. Leva a epígrafe quando ainda sobram `folga` px para o
/// resto do rodapé; senão fica só o capítulo, com a epígrafe na dica do mouse; sem lugar nem para isso, sai. Quando o
/// capítulo muda, a legenda nova entra devagar (a página vira; a folha é a mesma).
pub(in crate::desktop) fn legenda(ui: &mut Ui, folga: f32) {
    let livro = livro(ui.ctx());
    let Some(capitulo) = livro.capitulo else { return };
    let m = motion::get(ui.ctx());
    let alfa = if m.on { ease_out_cubic(progress(m.now, livro.virou_em, VIRADA)) } else { 1.0 };
    if alfa < 1.0 {
        ui.ctx().request_repaint();
    }
    let c = cores();
    // O rótulo ocupa a largura do texto mais o espaço entre itens da linha.
    let entre = ui.spacing().item_spacing.x;
    for com_epigrafe in [true, false] {
        let galley = ui.fonts(|f| f.layout_job(job_legenda(capitulo, com_epigrafe, &c, alfa)));
        if galley.size().x + entre + folga <= ui.available_width() {
            let resposta = ui.add(egui::Label::new(galley).selectable(false));
            if !com_epigrafe {
                resposta.on_hover_text(capitulo.epigrafe());
            }
            return;
        }
    }
}

/// O título pintado a partir de um ponto (a chamada do Início, que entra com a página); `alfa` de 0 a 1.
pub(in crate::desktop) fn pintar_titulo(painter: &Painter, ancora: Pos2, alinhamento: Align2, partes: &[(&str, bool)], tamanho: f32, alfa: f32) -> Rect {
    let galley = painter.layout_job(job_titulo(partes, tamanho, &cores()));
    let rect = alinhamento.anchor_size(ancora, galley.size());
    painter.add(TextShape::new(rect.min, galley, Color32::PLACEHOLDER).with_opacity_factor(alfa));
    rect
}

// ── pílula ─────────────────────────────────────────────────────────────────────────────────────────────────────────

/// A ação principal da folha: uma pílula cheia no destaque do tema, com o texto que lê sobre ele. Sem degradê, brilho ou
/// estrela (a pílula de clichê da abertura saiu de cena); o hover e o clique só escurecem o mesmo destaque, e o foco é o
/// anel do tema. Mesma altura dos outros controles (`altura::CONTROLE`).
pub(in crate::desktop) fn pilula(ui: &mut Ui, rotulo: impl Into<String>) -> egui::Response {
    let rotulo = rotulo.into();
    let c = cores();
    let galley = ui.painter().layout_no_wrap(rotulo.clone(), font(tipo::CONTROLE, "dm-bold"), c.sobre_pilula);
    let tamanho = vec2(galley.size().x + 2.0 * espaco::L, altura::CONTROLE);
    let (rect, resposta) = ui.allocate_exact_size(tamanho, Sense::click());
    let ativa = ui.is_enabled();
    resposta.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ativa, &rotulo));
    if ui.is_rect_visible(rect) {
        let hover = motion::toggle(ui.ctx(), resposta.id.with("pilula-hover"), resposta.hovered(), estado::TRANSICAO);
        let camada = if resposta.is_pointer_button_down_on() { estado::PRESSIONADO } else { estado::SELECIONADO * hover };
        let raio = raio_da_pilula(rect.height());
        ui.painter().rect_filled(rect, raio, mix(c.pilula, c.sobre_pilula, camada));
        if resposta.has_focus() {
            ui.painter().rect_stroke(rect.expand(2.0), raio.saturating_add(2), Stroke::new(2.0_f32, c.foco), StrokeKind::Outside);
        }
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, c.sobre_pilula);
    }
    resposta
}

/// Meia altura: as pontas são semicírculos.
pub(in crate::desktop) fn raio_da_pilula(altura: f32) -> u8 {
    (altura / 2.0).round().clamp(0.0, 255.0) as u8
}

// ── faixa de gravura ───────────────────────────────────────────────────────────────────────────────────────────────

/// A altura da faixa da base. v0.1.7: zero — a tira recortada da oficina saiu de todas as telas (pedido do Bernardo:
/// "as gravuras estão minúsculas e cortadas"); a oficina aparece inteira no Início vazio ([`oficina_inteira`]).
pub(in crate::desktop) fn altura_da_faixa(_janela: f32) -> f32 {
    0.0
}

/// Largura máxima da oficina inteira (a coluna da conversa).
pub(in crate::desktop) const OFICINA_MAX: f32 = 840.0;
/// Abaixo desta largura de coluna a oficina não aparece (ficaria pequena demais para ler a gravura).
pub(in crate::desktop) const OFICINA_MIN: f32 = 280.0;

/// A caixa da oficina inteira numa coluna de `largura`: a largura toda (até [`OFICINA_MAX`]) e a altura da proporção da
/// imagem, sem corte. `None` em coluna estreita.
pub(in crate::desktop) fn caixa_da_oficina(largura: f32, imagem: Vec2) -> Option<Vec2> {
    if !largura.is_finite() || largura < OFICINA_MIN || imagem.x <= 0.0 || imagem.y <= 0.0 {
        return None;
    }
    let w = largura.min(OFICINA_MAX);
    Some(vec2(w, w * imagem.y / imagem.x))
}

/// Abaixo desta altura visível a oficina não encolhe mais para caber: fica no tamanho natural, mais abaixo na rolagem.
pub(in crate::desktop) const OFICINA_ALTURA_MIN: f32 = 150.0;

/// A caixa da oficina que cabe em `visivel` px de altura até o pé da janela: a natural, se couber; senão, encolhida
/// inteira (proporção da imagem) até a altura visível, para não aparecer cortada pela borda de baixo.
pub(in crate::desktop) fn caixa_da_oficina_visivel(largura: f32, imagem: Vec2, visivel: f32) -> Option<Vec2> {
    let natural = caixa_da_oficina(largura, imagem)?;
    if natural.y <= visivel || visivel < OFICINA_ALTURA_MIN {
        return Some(natural);
    }
    Some(vec2(visivel * imagem.x / imagem.y, visivel))
}

/// A oficina inteira, sem corte e na proporção dela, ocupando a largura da coluna no estado vazio do Início, na cor de
/// gravura do tema. Encolhe para caber no que resta da janela; ocupa o espaço no layout.
pub(in crate::desktop) fn oficina_inteira(ui: &mut Ui) {
    let Some(oficina) = na_placa(ui.ctx(), Imagem::Oficina) else { return };
    let [w, h] = oficina.textura.size();
    let visivel = ui.clip_rect().bottom() - ui.cursor().top() - espaco::L;
    let Some(tamanho) = caixa_da_oficina_visivel(ui.available_width(), vec2(w as f32, h as f32), visivel) else { return };
    let c = cores();
    let m = motion::get(ui.ctx());
    let chegada = if m.on { ease_out_cubic(progress(m.now, oficina.chegou, 0.6)) } else { 1.0 };
    if chegada < 1.0 {
        ui.ctx().request_repaint();
    }
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(tamanho, Sense::hover());
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(oficina.textura.id(), rect, uv, c.gravura.gamma_multiply(c.forca_da_faixa * chegada));
    });
}

/// O deslocamento da respiração agora, em px: ±[`RESPIRO`] num ciclo de 6 s, só quando o app já anima em repouso
/// (`Motion::ambient`: animações ligadas, janela em foco e o Início sem conversa). Parado em todo o resto.
pub(in crate::desktop) fn respiro(m: &Motion) -> f32 {
    if !(m.on && m.ambient) {
        return 0.0;
    }
    RESPIRO * (m.phase * std::f32::consts::TAU / CICLO_DO_RESPIRO).sin()
}

/// O recorte vertical da oficina (v do topo, altura em v) para uma faixa de `faixa` px: a largura da imagem vai de ponta
/// a ponta sem deformar, a altura é a fatia que cabe, centrada na raiz e deslocada pela respiração.
pub(in crate::desktop) fn recorte(faixa: Vec2, imagem: Vec2, respiro: f32) -> (f32, f32) {
    if faixa.x <= 0.0 || imagem.x <= 0.0 || imagem.y <= 0.0 {
        return (0.0, 1.0);
    }
    let escala = faixa.x / imagem.x;
    let altura = (faixa.y / escala / imagem.y).clamp(0.0, 1.0);
    let deslize = respiro.clamp(-RESPIRO, RESPIRO) / escala / imagem.y;
    let topo = (ALTURA_DA_RAIZ - altura / 2.0 + deslize).clamp(0.0, 1.0 - altura);
    (topo, altura)
}

/// Quanto da faixa a raiz já tomou, do miolo às pontas (fração da meia largura), depois de `conversas` conversas: 40 %
/// na primeira abertura (o mestre apontando a raiz no meio da mesa, o livro aberto), crescendo devagar até as pontas
/// por volta da [`PLENO`]ª conversa (os quatro estudiosos à mesa). Nunca recua com o uso.
pub(in crate::desktop) fn alcance(conversas: usize) -> f32 {
    let k = ((1.0 + conversas as f32).ln() / (1.0 + PLENO as f32).ln()).min(1.0);
    ALCANCE_INICIAL + (1.0 - ALCANCE_INICIAL) * k
}

/// O alcance da raiz sem nenhuma conversa.
pub(in crate::desktop) const ALCANCE_INICIAL: f32 = 0.4;
/// Com tantas conversas a raiz chega às pontas da faixa.
pub(in crate::desktop) const PLENO: usize = 60;
/// O esfumado na ponta da raiz, em fração da meia largura.
const ESFUMADO: f32 = 0.2;
/// Colunas da malha da faixa (o esfumado precisa de passo fino; 33 × 4 vértices por quadro).
const COLUNAS: usize = 32;
/// Quanto a raiz leva para crescer até o alcance novo, em segundos.
const CRESCER: f32 = 1.2;

/// A opacidade da faixa na coluna `u` (0 a 1 na largura) com a raiz em `alcance`: cheia no miolo, esfumando até zero
/// na ponta da raiz; com alcance 1, cheia de ponta a ponta.
pub(in crate::desktop) fn opacidade_da_coluna(u: f32, alcance: f32) -> f32 {
    let d = ((u - 0.5).abs() * 2.0).min(1.0);
    let t = ((alcance * (1.0 + ESFUMADO) - d) / ESFUMADO).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A faixa de gravura na base da folha, no painel que o casco abre entre a página e o rodapé. `conversas` é o uso que
/// faz a raiz crescer.
pub(in crate::desktop) fn faixa(ui: &mut Ui, respiro: f32, conversas: usize) {
    let rect = ui.max_rect();
    let ctx = ui.ctx().clone();
    let c = cores();
    let m = motion::get(&ctx);
    let alvo = alcance(conversas);
    // A raiz cresce devagar quando nasce uma conversa; sem animação, já no lugar.
    let alcance = if m.on { ctx.animate_value_with_time(Id::new("atelier-alcance"), alvo, CRESCER) } else { alvo };
    match na_placa(&ctx, Imagem::Oficina) {
        Some(oficina) => {
            // A gravura entra devagar quando a imagem acaba de abrir (sem animação, já inteira).
            let chegada = if m.on { ease_out_cubic(progress(m.now, oficina.chegou, 0.6)) } else { 1.0 };
            if chegada < 1.0 {
                ctx.request_repaint();
            }
            let [largura, altura] = oficina.textura.size();
            let (topo, fatia) = recorte(rect.size(), vec2(largura as f32, altura as f32), respiro);
            let cor = c.gravura.gamma_multiply(c.forca_da_faixa * chegada);
            ui.painter().add(Shape::mesh(malha_da_faixa(oficina.textura.id(), rect, topo, fatia, cor, alcance)));
        }
        None if Imagem::Oficina.embutida().is_none() => substituto(ui.painter(), rect, &c, alcance),
        // Abrindo: o papel fica liso por um instante.
        None => {}
    }
}

/// A oficina esticada na largura da faixa: de cima para baixo o perfil de [`PERFIL`], de lado o alcance da raiz.
pub(in crate::desktop) fn malha_da_faixa(textura: TextureId, rect: Rect, topo: f32, fatia: f32, cor: Color32, alcance: f32) -> Mesh {
    let mut mesh = Mesh::with_texture(textura);
    let colunas = COLUNAS as u32 + 1;
    for (k, opacidade) in PERFIL {
        let y = egui::lerp(rect.top()..=rect.bottom(), k);
        let v = topo + fatia * k;
        for j in 0..colunas {
            let u = j as f32 / COLUNAS as f32;
            let x = egui::lerp(rect.left()..=rect.right(), u);
            mesh.vertices.push(Vertex { pos: pos2(x, y), uv: pos2(u, v), color: cor.gamma_multiply(opacidade * opacidade_da_coluna(u, alcance)) });
        }
    }
    for i in 0..(PERFIL.len() as u32 - 1) {
        for j in 0..(colunas - 1) {
            let (a, b) = (i * colunas + j, i * colunas + j + 1);
            let (c, d) = (a + colunas, b + colunas);
            mesh.add_triangle(a, b, d);
            mesh.add_triangle(a, d, c);
        }
    }
    mesh
}

/// Sem a oficina na compilação: um fio de raiz com nós espaçados, do miolo até onde a raiz chegou, na cor de gravura.
fn substituto(painter: &Painter, rect: Rect, c: &Cores, alcance: f32) {
    let cor = c.gravura.gamma_multiply(c.forca_da_faixa);
    let y = egui::lerp(rect.top()..=rect.bottom(), ALTURA_DA_RAIZ);
    let meia = rect.width() / 2.0 * alcance.min(1.0);
    painter.line_segment([pos2(rect.center().x - meia, y), pos2(rect.center().x + meia, y)], Stroke::new(1.0_f32, cor));
    let passo = 48.0;
    let mut dx = 0.0;
    while dx <= meia {
        for x in [rect.center().x - dx, rect.center().x + dx] {
            painter.circle_filled(pos2(x, y), 2.0, cor);
        }
        dx += passo;
    }
}

// ── imagens ────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::desktop) enum Imagem {
    /// `textura.png`, ladrilhável: o grão do papel.
    Grao,
    /// `oficina.png`: a gravura da base.
    Oficina,
}

/// Uma imagem aberta uma vez por processo: pedida (a thread já saiu) e pronta (a máscara, ou `None` se não abriu).
struct Celula {
    pedida: AtomicBool,
    pronta: OnceLock<Option<Arc<ColorImage>>>,
}

static GRAO_ABERTO: Celula = Celula { pedida: AtomicBool::new(false), pronta: OnceLock::new() };
static OFICINA_ABERTA: Celula = Celula { pedida: AtomicBool::new(false), pronta: OnceLock::new() };

impl Imagem {
    #[cfg(test)]
    pub(in crate::desktop) const TODAS: [Imagem; 2] = [Imagem::Grao, Imagem::Oficina];

    /// Os bytes embutidos pelo `build.rs`, se o arquivo existia na compilação.
    fn embutida(self) -> Option<&'static [u8]> {
        match self {
            Imagem::Grao => gerado::TEXTURA,
            Imagem::Oficina => gerado::OFICINA,
        }
    }

    fn opcoes(self) -> TextureOptions {
        match self {
            // v0.1.7: com mipmap, a gravura reduzida não serrilha.
            Imagem::Grao => TextureOptions { mipmap_mode: Some(eframe::egui::TextureFilter::Linear), ..TextureOptions::LINEAR_REPEAT },
            Imagem::Oficina => TextureOptions { mipmap_mode: Some(eframe::egui::TextureFilter::Linear), ..TextureOptions::LINEAR },
        }
    }

    fn celula(self) -> &'static Celula {
        match self {
            Imagem::Grao => &GRAO_ABERTO,
            Imagem::Oficina => &OFICINA_ABERTA,
        }
    }

    fn id(self) -> Id {
        Id::new(("atelier-imagem", self))
    }
}

/// O maior lado de uma textura do quadro. É o mínimo que o egui garante (`max_texture_side` sem placa de vídeo, como nos
/// testes): a oficina tem 2172 px e, do tamanho original, derrubava a janela com "maximum texture side is 2048".
const LADO_MAXIMO: u32 = 2048;

/// A máscara de tinta de uma PNG (a conta de `entrada::imagens::para_mascara`): branco, com alfa = quanto de tinta o
/// pixel tem. Pintada com uma cor do tema, sai nessa cor sobre qualquer papel. Imagem maior que [`LADO_MAXIMO`] é
/// reduzida sem deformar.
fn mascara(bytes: &[u8]) -> Option<ColorImage> {
    let mut rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return None;
    }
    let lado = rgba.width().max(rgba.height());
    if lado > LADO_MAXIMO {
        let k = LADO_MAXIMO as f32 / lado as f32;
        let (w, h) = (((rgba.width() as f32 * k).round() as u32).clamp(1, LADO_MAXIMO), ((rgba.height() as f32 * k).round() as u32).clamp(1, LADO_MAXIMO));
        rgba = image::imageops::resize(&rgba, w, h, image::imageops::FilterType::Triangle);
    }
    let tamanho = [rgba.width() as usize, rgba.height() as usize];
    let mut pixels = rgba.into_raw();
    for p in pixels.chunks_exact_mut(4) {
        let luz = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
        let tinta = (1.0 - luz) * (p[3] as f32 / 255.0);
        p[..3].fill(255);
        p[3] = (tinta * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    Some(ColorImage::from_rgba_unmultiplied(tamanho, &pixels))
}

/// A máscara, se já abriu. Na primeira chamada do processo começa a abrir numa thread (a janela nunca espera o PNG) e
/// repinta a janela que pediu quando termina.
fn decodificada(ctx: &egui::Context, imagem: Imagem) -> Option<Arc<ColorImage>> {
    let celula = imagem.celula();
    if let Some(pronta) = celula.pronta.get() {
        return pronta.clone();
    }
    let bytes = imagem.embutida()?;
    if !celula.pedida.swap(true, Ordering::AcqRel) {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = celula.pronta.set(mascara(bytes).map(Arc::new));
            ctx.request_repaint();
        });
    }
    None
}

/// A imagem já na placa de vídeo desta janela, e quando chegou.
#[derive(Clone)]
struct NaPlaca {
    textura: TextureHandle,
    chegou: f64,
}

fn na_placa(ctx: &egui::Context, imagem: Imagem) -> Option<NaPlaca> {
    if let Some(pronta) = ctx.data(|d| d.get_temp::<NaPlaca>(imagem.id())) {
        return Some(pronta);
    }
    let mascara = decodificada(ctx, imagem)?;
    // Placa menor que o mínimo do egui: fica sem a imagem (papel liso, faixa vazia) em vez de cair.
    let maximo = ctx.input(|i| i.max_texture_side);
    if mascara.size.iter().any(|lado| *lado > maximo) {
        return None;
    }
    let pronta = NaPlaca { textura: ctx.load_texture(format!("atelier-{imagem:?}"), mascara, imagem.opcoes()), chegou: ctx.input(|i| i.time) };
    ctx.data_mut(|d| d.insert_temp(imagem.id(), pronta.clone()));
    Some(pronta)
}

// ── apoio dos testes ───────────────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
pub(in crate::desktop) mod testes {
    use super::*;
    use eframe::egui::epaint::ClippedShape;

    /// As folhas que o casco mostra.
    pub const PAGINAS: [Page; 6] = [Page::Home, Page::Graph, Page::Memory, Page::Auto, Page::Apps, Page::Settings];

    /// Abre as imagens do quadro agora, na mesma thread, e as leva à placa desta janela.
    pub fn carregar_agora(ctx: &egui::Context) {
        for imagem in Imagem::TODAS {
            let celula = imagem.celula();
            celula.pedida.store(true, Ordering::Release);
            let _ = celula.pronta.get_or_init(|| imagem.embutida().and_then(mascara).map(Arc::new));
            let _ = na_placa(ctx, imagem);
        }
    }

    /// A textura de uma imagem do quadro nesta janela.
    pub fn id_da_textura(ctx: &egui::Context, imagem: Imagem) -> Option<TextureId> {
        ctx.data(|d| d.get_temp::<NaPlaca>(imagem.id())).map(|p| p.textura.id())
    }

    /// O app inteiro numa página, sem animação, com as imagens do quadro já abertas.
    pub fn folha_do_app(page: Page, tamanho: Vec2) -> egui_kittest::Harness<'static, Desktop> {
        folha_do_app_com(page, tamanho, |_| {})
    }

    /// `folha_do_app` com um ajuste no estado do app antes do primeiro quadro (conversas, janela aberta).
    pub fn folha_do_app_com(page: Page, tamanho: Vec2, ajuste: impl FnOnce(&mut Desktop) + 'static) -> egui_kittest::Harness<'static, Desktop> {
        let mut h = egui_kittest::Harness::builder().with_size(tamanho).build_eframe(move |cc| {
            carregar_agora(&cc.egui_ctx);
            let mut app = Desktop::new(cc, Err("teste do ateliê sem pasta local".into()), None);
            app.motion_on = false;
            app.page = page;
            ajuste(&mut app);
            app
        });
        h.run_steps(6);
        h
    }

    /// Uma conversa guardada mínima (as que fazem a raiz crescer).
    pub fn conversa(id: &str) -> crate::threads::Thread {
        serde_json::from_value(serde_json::json!({ "id": id, "title": id, "target": { "kind": "cli", "label": "Claude Code" } })).expect("conversa mínima")
    }

    /// Todas as formas de um quadro, com os `Shape::Vec` abertos.
    pub fn formas(clipadas: &[ClippedShape]) -> Vec<Shape> {
        fn abrir(forma: &Shape, saida: &mut Vec<Shape>) {
            match forma {
                Shape::Vec(v) => v.iter().for_each(|f| abrir(f, saida)),
                outra => saida.push(outra.clone()),
            }
        }
        let mut saida = Vec::new();
        for c in clipadas {
            abrir(&c.shape, &mut saida);
        }
        saida
    }

    /// Um trecho de texto pintado.
    #[derive(Debug, Clone)]
    pub struct Trecho {
        pub texto: String,
        pub familia: String,
        pub tamanho: f32,
        pub cor: Color32,
    }

    pub fn trechos(formas: &[Shape]) -> Vec<Trecho> {
        let mut saida = Vec::new();
        for forma in formas {
            let Shape::Text(t) = forma else { continue };
            let job = &t.galley.job;
            for secao in &job.sections {
                let f = &secao.format;
                let cor = if f.color == Color32::PLACEHOLDER { t.fallback_color } else { f.color };
                saida.push(Trecho {
                    texto: job.text[secao.byte_range.clone()].to_owned(),
                    familia: f.font_id.family.to_string(),
                    tamanho: f.font_id.size,
                    cor: t.override_text_color.unwrap_or(cor),
                });
            }
        }
        saida
    }

    /// Toda cor que a forma pinta (preenchimento, traço, vértices e texto).
    pub fn cores_da_forma(forma: &Shape) -> Vec<Color32> {
        match forma {
            Shape::Rect(r) => vec![r.fill, r.stroke.color],
            Shape::Circle(c) => vec![c.fill, c.stroke.color],
            Shape::LineSegment { stroke, .. } => vec![stroke.color],
            Shape::Mesh(m) => m.vertices.iter().map(|v| v.color).collect(),
            Shape::Text(_) => trechos(std::slice::from_ref(forma)).into_iter().map(|t| t.cor).collect(),
            Shape::Path(p) => vec![p.fill],
            _ => Vec::new(),
        }
    }

    /// `cor` é `base` com alguma opacidade (pré-multiplicada, como no egui), com 2 níveis de folga por canal.
    pub fn e_da_cor(cor: Color32, base: Color32) -> bool {
        let k = cor.a() as f32 / 255.0;
        let esperada = base.gamma_multiply(k);
        [(cor.r(), esperada.r()), (cor.g(), esperada.g()), (cor.b(), esperada.b())].iter().all(|(a, b)| a.abs_diff(*b) <= 2)
    }

    /// Matiz (graus), saturação e valor da cor vista (sem a pré-multiplicação).
    pub fn hsv(cor: Color32) -> (f32, f32, f32) {
        let a = (cor.a() as f32 / 255.0).max(1e-3);
        let [r, g, b] = [cor.r(), cor.g(), cor.b()].map(|v| (v as f32 / 255.0 / a).min(1.0));
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        let matiz = if d <= 1e-6 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        (matiz, if max <= 0.0 { 0.0 } else { d / max }, max)
    }

    /// O roxo-rosa da pílula de clichê "de IA" (violeta a magenta), com cor de verdade (não um cinza nem um traço apagado).
    pub fn roxo_ou_rosa(cor: Color32) -> bool {
        let (h, s, v) = hsv(cor);
        cor.a() > 8 && s >= 0.25 && v >= 0.25 && (250.0..=345.0).contains(&h)
    }

    /// O azul royal do vídeo de referência: azul vivo e saturado.
    pub fn azul_royal(cor: Color32) -> bool {
        let (h, s, v) = hsv(cor);
        cor.a() > 8 && s >= 0.5 && v >= 0.45 && (212.0..=245.0).contains(&h)
    }

    #[test]
    fn detectores_de_cor_reconhecem_o_cliche_e_poupam_a_paleta() {
        // Violeta e rosa de degradê "de IA", e o azul royal.
        for roxo in [Color32::from_rgb(139, 92, 246), Color32::from_rgb(236, 72, 153), Color32::from_rgb(168, 85, 247)] {
            assert!(roxo_ou_rosa(roxo), "{roxo:?}");
        }
        assert!(azul_royal(Color32::from_rgb(65, 105, 225)));
        for escuro in [false, true] {
            let c = cores_do_tema(escuro);
            for cor in [c.papel, c.tinta, c.suave, c.gravura, c.pilula, c.sobre_pilula, c.foco] {
                assert!(!roxo_ou_rosa(cor) && !azul_royal(cor), "{cor:?} da paleta foi confundida");
            }
        }
        assert!(e_da_cor(Color32::from_rgb(10, 200, 30).gamma_multiply(0.3), Color32::from_rgb(10, 200, 30)));
        assert!(!e_da_cor(Color32::from_rgb(200, 10, 30), Color32::from_rgb(10, 200, 30)));
    }
}
