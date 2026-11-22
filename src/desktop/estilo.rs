//! Biblioteca de padrões da interface do Rizoma (v0.1.5): o único lugar dos números de layout.
//!
//! Cada tela pede um **papel** ("título de seção", "texto secundário", "linha de lista", "controle"), não um número
//! solto. Mudar a escala é mudar uma linha aqui; os testes no fim do arquivo seguram a hierarquia.
//!
//! **De onde vem.** Estrutura e medidas seguem o T3 Code (`apps/web/src/index.css` e `components/ui/*`; MIT,
//! Copyright (c) 2026 T3 Tools Inc.): espaçamento em degraus de 4 px, corpo de 14 px, metadados de 12 px, títulos de
//! 16 e 20 px, controles de 24/28/32 px, raios de 4/6/8/12/16 px, coluna da conversa de 46rem e páginas "readable"
//! (896 px) e "expanded" (1152 px). A ideia de manter uma biblioteca de referências e padrões coerentes, em vez de
//! decidir número por número em cada tela, veio do post de tobiadonadon_ no X (19/11/2026) que o Bernardo indicou.
//!
//! **Identidade da Sett/Rizoma.** DM Sans no texto, só nos pesos 400 e 700 (a hierarquia sai de tamanho, peso e cor,
//! nunca de um terceiro peso); Space Grotesk só na marca; a menta é a única cor cheia de destaque (botão principal,
//! enviar, foco e o ponto da marca); no tema claro a barra lateral é azul-marinho. As cores não moram aqui: os papéis
//! continuam em `tema.rs` (`c_ink`, `c_muted`, `c_card`, `c_line`, `c_paper`, `c_bright`, `c_sidebar`); aqui fica só a
//! intensidade de cada estado sobre eles.
//!
//! **Regras**
//! 1. Espaço: só os degraus de [`espaco`]. Entre controles de uma linha, `S`; dentro de cartões, `M`/`L`; entre blocos,
//!    `L`; entre seções, `XL`.
//! 2. Texto: só os tamanhos de [`tipo`]. Hierarquia: página (20, negrito) > seção (16, negrito) > conversa (15,
//!    negrito) > item (14, negrito) > corpo (14) > controle (13) > secundário (12,5, cinza) > meta (11,5, cinza) >
//!    selo (11). Dois níveis vizinhos nunca dividem tamanho e peso. `bold()` e `display()` encaixam pedidos antigos no
//!    degrau mais próximo ([`degrau`]).
//! 3. Controles: altura de [`altura`] (`CONTROLE`, 28 px, é o `size="sm"` do T3), raio [`raio::CONTROLE`] e rótulo em
//!    [`tipo::CONTROLE`]. Botão só com ícone é um quadrado da mesma altura, com ícone de [`icone::PADRAO`]. Botão com
//!    fundo ou borda (`primary`, `secondary`, `small_btn`, `chip`) leva o rótulo em negrito; o controle fantasma
//!    (cabeçalho da conversa, seletores do compositor, ações de mensagem) fica em peso normal: é a ação quieta.
//! 4. Estados, a mesma receita em todo lugar ([`estado`]): hover, selecionado e pressionado são uma camada da tinta
//!    sobre o fundo ([`camada`]); desabilitado é opacidade; foco é o anel menta; a transição dura
//!    [`estado::TRANSICAO`]. Ações secundárias de uma linha de lista só aparecem no hover (fixar e arquivar na barra
//!    lateral, como no T3); as ações de uma resposta ficam sempre à vista.
//! 5. Larguras: conversa em [`largura::CONVERSA`]; páginas numa coluna centralizada de até [`largura::PAGINA`]
//!    (Configurações em [`largura::LEITURA`]) com margem mínima [`espaco::XL`] ([`coluna`]).
//! 6. Vazio, carregando e erro: frase curta em [`tipo::SECUNDARIO`] cinza, o que fazer em seguida num botão pequeno, e
//!    nunca a mensagem crua do sistema (erro técnico vai para a dica do mouse).
//!
//! **Títulos.** `masthead` (página, 20) e `section_title`/`display` (seção, 16) são os únicos títulos grandes; `bold`
//! abaixo de 19 px nunca passa do corpo (14), então todo título de cartão, de bloco e de item fica abaixo da seção.
//!
//! **Migração (v0.1.5).** Usam só estes papéis: os componentes comuns (`componentes.rs`, `t3/botoes.rs`,
//! `agentico/componentes.rs`), a base do egui (`Desktop::new`), a barra de cima, o Início (barra lateral, cabeçalho da
//! conversa, linha do tempo, compositor, conversa nova) e o esqueleto das páginas (cabeçalho, coluna, títulos de seção,
//! cartões, chips, selos). As telas internas ainda com `.size(12.5)` e afins (agenda, esteiras, mapa, diff, terminal,
//! anexos) já passam pelos componentes acima e trocam o número pelo papel quando forem tocadas; o teste
//! `degrau_encaixa_pedidos_antigos_na_escala` mostra para onde cada pedido antigo vai.

use eframe::egui::{Color32, Margin};

// A escala fica inteira aqui, documentada, mesmo com degraus que nenhuma tela usa ainda.
/// Espaçamento, em px.
#[allow(dead_code)]
pub(in crate::desktop) mod espaco {
    /// Ajuste ótico (entre linhas coladas, dentro de controles).
    pub const XXS: f32 = 2.0;
    /// Entre ícone e texto; entre controles encostados.
    pub const XS: f32 = 4.0;
    /// Entre as linhas de uma lista.
    pub const LINHA: f32 = 6.0;
    /// Entre controles de uma linha; folga interna de controle.
    pub const S: f32 = 8.0;
    /// Folga de cartão compacto; recuo de linha.
    pub const M: f32 = 12.0;
    /// Folga de cartão; entre blocos.
    pub const L: f32 = 16.0;
    /// Margem lateral das páginas; entre seções.
    pub const XL: f32 = 24.0;
    /// Entre grupos grandes.
    pub const XXL: f32 = 32.0;
}

/// Tamanhos de texto, em px, por papel.
pub(in crate::desktop) mod tipo {
    /// Selos, teclas de atalho e contadores.
    pub const SELO: f32 = 11.0;
    /// Hora, metadados, rótulos de grupo, rodapé de estado.
    pub const META: f32 = 11.5;
    /// Descrições e frases de apoio (cinza).
    pub const SECUNDARIO: f32 = 12.5;
    /// Rótulos de botões, pílulas, seletores e abas; texto de apoio dentro de cartões.
    pub const CONTROLE: f32 = 13.0;
    /// Texto de interface, itens de menu e de lista; em negrito, o título de um item ou cartão.
    pub const CORPO: f32 = 14.0;
    /// Texto da conversa (resposta, pedido, compositor); em negrito, o título da conversa.
    pub const LEITURA: f32 = 15.0;
    /// Título de seção (negrito).
    pub const TITULO_SECAO: f32 = 16.0;
    /// Título de página (negrito).
    pub const TITULO_PAGINA: f32 = 20.0;
    /// A chamada da conversa nova (peso normal).
    pub const HEROI: f32 = 28.0;
    /// Código, caminhos e números alinhados.
    pub const MONO: f32 = 12.5;
    /// Todos os degraus, do menor para o maior.
    pub const ESCALA: [f32; 9] = [SELO, META, SECUNDARIO, CONTROLE, CORPO, LEITURA, TITULO_SECAO, TITULO_PAGINA, HEROI];
}

/// Raios de canto, em px.
pub(in crate::desktop) mod raio {
    /// Selos, teclas e itens de menu.
    pub const SELO: u8 = 4;
    /// Linhas de lista, botões pequenos e dicas.
    pub const LINHA: u8 = 6;
    /// Botões, campos, pílulas e menus (`--control-radius` do T3).
    pub const CONTROLE: u8 = 8;
    /// Cartões de página, grupos de configuração e janelas.
    pub const CARTAO: u8 = 12;
    /// Pedido do usuário e compositor.
    pub const BOLHA: u8 = 16;
}

/// Alturas, em px.
#[allow(dead_code)]
pub(in crate::desktop) mod altura {
    /// Teclas de atalho e selos com borda.
    pub const MICRO: f32 = 20.0;
    /// Ações de uma mensagem, chips de contexto, linhas de passo.
    pub const PEQUENO: f32 = 24.0;
    /// Botões, pílulas, seletores, abas e itens de menu.
    pub const CONTROLE: f32 = 28.0;
    /// Busca e itens de navegação da barra lateral; linha de projeto.
    pub const PADRAO: f32 = 32.0;
    /// Item de menu ou de lista com uma descrição embaixo.
    pub const LINHA_DUPLA: f32 = 44.0;
    /// A barra de cima, com as abas e a marca (desenhada em `cabecalho_rodape.rs`, junto da marca do Rizoma).
    pub const BARRA: f32 = 46.0;
}

/// Larguras, em px.
pub(in crate::desktop) mod largura {
    /// Coluna da conversa: os 46rem do T3, um pouco mais por causa da fonte de 15 px e dos seletores com nome.
    pub const CONVERSA: f32 = 840.0;
    /// Páginas de dados (tabelas, duas colunas): o "expanded" do T3.
    pub const PAGINA: f32 = 1152.0;
    /// Páginas de leitura e formulários (Configurações): o "readable" do T3.
    pub const LEITURA: f32 = 896.0;
    /// Barra lateral do Início: padrão, mínimo e máximo.
    pub const BARRA_LATERAL: f32 = 256.0;
    pub const BARRA_LATERAL_MIN: f32 = 224.0;
    pub const BARRA_LATERAL_MAX: f32 = 380.0;
}

/// Estados, como intensidade da tinta sobre o fundo (e opacidade no desabilitado).
#[allow(dead_code)]
pub(in crate::desktop) mod estado {
    pub const HOVER: f32 = 0.06;
    pub const SELECIONADO: f32 = 0.10;
    pub const PRESSIONADO: f32 = 0.14;
    /// Opacidade de um controle desabilitado (64 % no T3).
    pub const DESABILITADO: f32 = 0.64;
    /// Duração das transições de hover e seleção, em segundos.
    pub const TRANSICAO: f32 = 0.12;
}

/// Ícones (Lucide), em px.
pub(in crate::desktop) mod icone {
    pub const PADRAO: f32 = 16.0;
    pub const PEQUENO: f32 = 14.0;
    pub const MINI: f32 = 12.0;
}

/// Margem do egui (inteira) a partir de dois degraus de [`espaco`].
pub(in crate::desktop) fn margem(x: f32, y: f32) -> Margin {
    Margin::symmetric(x.round() as i8, y.round() as i8)
}

/// O degrau de [`tipo::ESCALA`] mais perto de `pedido`. No empate, abaixo do título de seção vence o maior (leitura);
/// dali para cima, o menor (contenção dos títulos). Assim `bold(…, 13.5)` vira 14, `bold(…, 17.0)` vira 16 e nenhuma
/// tela inventa um tamanho fora da escala.
pub(in crate::desktop) fn degrau(pedido: f32) -> f32 {
    let mut melhor = tipo::ESCALA[0];
    for passo in tipo::ESCALA {
        let (d, dm) = ((passo - pedido).abs(), (melhor - pedido).abs());
        let empate = (d - dm).abs() < 0.001;
        if d < dm - 0.001 || (empate && (if pedido < tipo::TITULO_SECAO { passo > melhor } else { passo < melhor })) {
            melhor = passo;
        }
    }
    melhor
}

/// A camada de um estado sobre qualquer fundo: a tinta do tema com a intensidade do estado, vezes `t` (0 a 1, para a
/// transição). `camada(estado::HOVER, hover)` é o fundo de hover de botões fantasma, linhas e itens de menu.
pub(in crate::desktop) fn camada(intensidade: f32, t: f32) -> Color32 {
    crate::tema::c_ink().gamma_multiply((intensidade * t).clamp(0.0, 1.0))
}

/// A rolagem do T3 no egui (`scrollbar-width: thin`): a barra flutua fina sobre o conteúdo e engrossa no hover, sem
/// ocupar uma coluna fixa ao lado. Chamada uma vez ao abrir a janela.
pub(in crate::desktop) fn casca_do_t3(ctx: &eframe::egui::Context) {
    ctx.all_styles_mut(|s| {
        s.spacing.scroll = barra_de_rolagem();
    });
}

/// A barra de rolagem fina e flutuante.
pub(in crate::desktop) fn barra_de_rolagem() -> eframe::egui::style::ScrollStyle {
    eframe::egui::style::ScrollStyle { bar_width: 8.0, floating_width: 3.0, floating_allocated_width: 0.0, handle_min_length: 24.0, ..eframe::egui::style::ScrollStyle::floating() }
}

/// Coluna centralizada de até `max` px dentro de `disponivel`, com margem lateral mínima de [`espaco::XL`].
/// Devolve (recuo à esquerda, largura da coluna).
pub(in crate::desktop) fn coluna(disponivel: f32, max: f32) -> (f32, f32) {
    let largura = (disponivel - 2.0 * espaco::XL).min(max).max(0.0);
    (((disponivel - largura) / 2.0).max(0.0), largura)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hierarquia_dos_textos_e_estrita() {
        use tipo::*;
        let ordem = [SELO, META, SECUNDARIO, CONTROLE, CORPO, LEITURA, TITULO_SECAO, TITULO_PAGINA, HEROI];
        assert_eq!(ordem, ESCALA, "a escala está em ordem de papel");
        assert!(ordem.windows(2).all(|w| w[0] < w[1]), "cada papel é maior que o anterior: {ordem:?}");
        assert!(TITULO_PAGINA - TITULO_SECAO >= 4.0, "o título da página se distingue do de seção pelo tamanho");
        assert!(CORPO >= 14.0 && META >= 11.0, "corpo e metadados legíveis");
    }

    #[test]
    fn degrau_encaixa_pedidos_antigos_na_escala() {
        for pedido in [10.0, 11.5, 12.0, 12.5, 13.0, 13.5, 14.0, 14.5, 15.0, 15.5, 16.0, 17.0, 18.0, 19.0, 20.0, 26.0, 40.0] {
            assert!(tipo::ESCALA.contains(&degrau(pedido)), "{pedido} virou {}", degrau(pedido));
        }
        assert_eq!(degrau(12.0), 12.5, "empate pequeno vai para o maior (leitura)");
        assert_eq!(degrau(13.5), 14.0);
        assert_eq!(degrau(15.5), 16.0);
        assert_eq!(degrau(17.0), 16.0);
        assert_eq!(degrau(18.0), 16.0, "empate grande vai para o menor (contenção)");
        assert_eq!(degrau(19.0), 20.0);
        for passo in tipo::ESCALA {
            assert_eq!(degrau(passo), passo, "um degrau da escala fica como está");
        }
    }

    #[test]
    fn espacos_e_alturas_seguem_os_degraus() {
        use espaco::*;
        for v in [XS, S, M, L, XL, XXL] {
            assert_eq!(v % 4.0, 0.0, "{v} fora dos degraus de 4");
        }
        assert!(altura::PEQUENO >= 24.0, "o menor alvo de clique tem 24 px");
        assert!(altura::MICRO < altura::PEQUENO && altura::PEQUENO < altura::CONTROLE && altura::CONTROLE < altura::PADRAO);
        assert!(raio::SELO < raio::LINHA && raio::LINHA < raio::CONTROLE && raio::CONTROLE < raio::CARTAO && raio::CARTAO < raio::BOLHA);
        assert!(largura::BARRA_LATERAL_MIN <= largura::BARRA_LATERAL && largura::BARRA_LATERAL <= largura::BARRA_LATERAL_MAX);
        assert!(largura::LEITURA < largura::PAGINA);
    }

    // Recurso v0.1.7: barras de rolagem finas e flutuantes como as do T3 (antes, a barra cheia do egui).
    #[test]
    fn rolagem_fina_e_flutuante_como_a_do_t3() {
        let r = barra_de_rolagem();
        assert!(r.floating, "flutua sobre o conteúdo");
        assert!(r.floating_width <= 4.0 && r.bar_width <= 8.0, "fina: {} / {}", r.floating_width, r.bar_width);
        assert_eq!(r.floating_allocated_width, 0.0, "não ocupa coluna ao lado do conteúdo");
        let ctx = eframe::egui::Context::default();
        casca_do_t3(&ctx);
        assert!(ctx.style().spacing.scroll.floating);
    }

    #[test]
    fn coluna_centraliza_e_respeita_a_margem() {
        assert_eq!(coluna(1600.0, largura::PAGINA), (224.0, 1152.0));
        assert_eq!(coluna(800.0, largura::PAGINA), (24.0, 752.0), "janela estreita: só a margem mínima");
        let (recuo, largura) = coluna(1000.0, largura::LEITURA);
        assert_eq!(recuo * 2.0 + largura, 1000.0);
        assert_eq!(coluna(10.0, 500.0).1, 0.0, "nunca negativa");
    }
}
