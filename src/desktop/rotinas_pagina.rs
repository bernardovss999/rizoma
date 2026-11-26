//! v0.2.2: a aba Bots e automações no desenho do vídeo promocional (quadros q_053–063). À esquerda a lista das
//! rotinas (segmentado Ativas/Pausadas/Todas); à direita a rotina escolhida em cartões:
//!
//! - o cartão da rotina: título, "cargo test · Claude Code · rizoma" embaixo, o interruptor "Ativa" à direita, o
//!   segmentado Gatilho (Manual / Ao abrir o app / Horário / Cron) e, no Cron, o campo mono com a frase humana
//!   ("Dias úteis às 9h · próxima: amanhã, 09:00"); embaixo, o resultado e as ações (Rodar agora, Editar, …);
//! - as instruções;
//! - "Execuções · novembro": o calendário do mês com um ponto branco por execução, hoje com contorno e "15 de 18
//!   concluídas"; clicar num dia filtra a lista das execuções logo abaixo (cada uma leva à thread em que rodou).
//!
//! As rotinas são do motor próprio do Rizoma (`crate::rotinas`). As ações reaproveitam o caminho da agenda
//! (`agenda_view`): o editor em janela, ligar e pausar, rodar agora e apagar com confirmação. O gatilho e o cron
//! mudam direto no cartão (`Motor::salvar`).
//!
//! Até a v0.2.1 a rotina era o `WorkflowRunsView` do T3: lista de propriedades e execuções coloridas (verde, vermelho,
//! azul). Agora o estado se diz pela forma (ponto, anel, giro), como no vídeo.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/workflows/
//! WorkflowRunsView.tsx, WorkflowRunFeed.tsx, ui/empty.tsx).

use super::agenda_view::Acao;
use super::pagina::botao_do_cabecalho;
use super::visual::{self, Segmentos};
use super::*;
use crate::rotinas::{self, Destino, EstadoExecucao, Execucao, Gatilho, Rotina};
use crate::tema::c_visual;
use std::collections::BTreeMap;

/// Largura da lista (`md:w-72`, um pouco mais por causa da fonte de 14 px).
const LISTA: f32 = 304.0;
/// Largura da coluna de rótulos do cartão da rotina ("Gatilho"), 130 px de vídeo.
const ROTULO: f32 = 88.0;

/// Qual parte da lista aparece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::desktop) enum Filtro {
    Ativas,
    Pausadas,
    Todas,
}

const FILTROS: [(Filtro, &str); 3] = [(Filtro::Ativas, "Ativas"), (Filtro::Pausadas, "Pausadas"), (Filtro::Todas, "Todas")];

/// As opções do segmentado Gatilho. O vídeo mostra Manual / Ao abrir o app / Cron; "Horário" junta o que o app faz a
/// mais (todo dia, a cada intervalo, uma vez) e abre o editor.
const GATILHOS: [&str; 4] = ["Manual", "Ao abrir o app", "Horário", "Cron"];
/// O cron que entra quando se escolhe Cron sem ter um horário para converter.
const CRON_PADRAO: &str = "0 9 * * 1-5";

/// As rotinas que o filtro mostra, na ordem da lista: as que rodam primeiro, depois a próxima a vencer, depois o nome.
pub(in crate::desktop) fn filtrar(rotinas: &[Rotina], filtro: Filtro, rodando: &[String], proxima: &dyn Fn(&str) -> Option<i64>) -> Vec<Rotina> {
    let mut lista: Vec<Rotina> = rotinas
        .iter()
        .filter(|r| match filtro {
            Filtro::Ativas => r.ativa,
            Filtro::Pausadas => !r.ativa,
            Filtro::Todas => true,
        })
        .cloned()
        .collect();
    lista.sort_by(|a, b| {
        let ra = rodando.contains(&a.id);
        let rb = rodando.contains(&b.id);
        rb.cmp(&ra)
            .then_with(|| match (proxima(&a.id), proxima(&b.id)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()))
    });
    lista
}

/// O filtro que abre: Ativas quando há alguma; senão Todas (para a lista nunca abrir vazia com rotina pausada).
pub(in crate::desktop) fn filtro_inicial(rotinas: &[Rotina]) -> Filtro {
    if rotinas.iter().any(|r| r.ativa) { Filtro::Ativas } else { Filtro::Todas }
}

/// Qual opção do segmentado Gatilho vale para um gatilho.
pub(in crate::desktop) fn tipo_do_gatilho(g: &Gatilho) -> usize {
    match g {
        Gatilho::Manual => 0,
        Gatilho::AoAbrirApp => 1,
        Gatilho::Intervalo { .. } | Gatilho::Diario { .. } | Gatilho::Unica { .. } => 2,
        Gatilho::Cron { .. } => 3,
    }
}

/// O gatilho novo quando se escolhe a opção `tipo` partindo de `atual`. Um horário diário vira o cron equivalente (e
/// volta); sem nada para converter, Horário é "dias úteis às 9h" e Cron é `0 9 * * 1-5`.
pub(in crate::desktop) fn gatilho_para(tipo: usize, atual: &Gatilho) -> Gatilho {
    match tipo {
        0 => Gatilho::Manual,
        1 => Gatilho::AoAbrirApp,
        2 => match atual {
            Gatilho::Intervalo { .. } | Gatilho::Diario { .. } | Gatilho::Unica { .. } => atual.clone(),
            Gatilho::Cron { expressao } => diario_do_cron(expressao).unwrap_or(Gatilho::Diario { hora: 9, minuto: 0, dias: std::array::from_fn(|d| (1..=5).contains(&d)) }),
            _ => Gatilho::Diario { hora: 9, minuto: 0, dias: std::array::from_fn(|d| (1..=5).contains(&d)) },
        },
        _ => match atual {
            Gatilho::Cron { .. } => atual.clone(),
            Gatilho::Diario { hora, minuto, dias } => Gatilho::Cron { expressao: cron_do_diario(*hora, *minuto, dias) },
            _ => Gatilho::Cron { expressao: CRON_PADRAO.into() },
        },
    }
}

/// `0 9 * * 1-5` a partir de "dias úteis às 09:00".
fn cron_do_diario(hora: u8, minuto: u8, dias: &[bool; 7]) -> String {
    let marcados: Vec<usize> = (0..7).filter(|d| dias[*d]).collect();
    let campo = match marcados.as_slice() {
        m if m.len() == 7 || m.is_empty() => "*".to_owned(),
        [1, 2, 3, 4, 5] => "1-5".to_owned(),
        m => m.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(","),
    };
    format!("{minuto} {hora} * * {campo}")
}

/// O horário diário de um cron simples (`m h * * dias`), para voltar de Cron para Horário sem perder a hora.
fn diario_do_cron(expressao: &str) -> Option<Gatilho> {
    let (minuto, hora, dias) = campos_simples(expressao)?;
    Some(Gatilho::Diario { hora, minuto, dias })
}

/// `m h * * dias` com minuto e hora fixos: (minuto, hora, dias de domingo a sábado).
fn campos_simples(expressao: &str) -> Option<(u8, u8, [bool; 7])> {
    let campos: Vec<&str> = expressao.split_whitespace().collect();
    let [m, h, "*", "*", dias] = campos.as_slice() else { return None };
    let minuto: u8 = m.parse().ok().filter(|m| *m < 60)?;
    let hora: u8 = h.parse().ok().filter(|h| *h < 24)?;
    let mut marcados = [false; 7];
    if *dias == "*" {
        marcados = [true; 7];
    } else {
        for parte in dias.split(',') {
            match parte.split_once('-') {
                Some((a, b)) => {
                    let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
                    if a > b || b > 7 {
                        return None;
                    }
                    for d in a..=b {
                        marcados[d % 7] = true;
                    }
                }
                None => marcados[parte.parse::<usize>().ok().filter(|d| *d <= 7)? % 7] = true,
            }
        }
    }
    Some((minuto, hora, marcados))
}

/// "9h", "9h30".
fn hora_curta(hora: u8, minuto: u8) -> String {
    if minuto == 0 { format!("{hora}h") } else { format!("{hora}h{minuto:02}") }
}

/// A frase humana de um cron, como no vídeo ("Dias úteis às 9h"). `None` quando a expressão não é das simples (a tela
/// mostra a forma canônica) ou é inválida.
pub(in crate::desktop) fn frase_do_cron(expressao: &str) -> Option<String> {
    rotinas::cron::Cron::parse(expressao).ok()?;
    if let Some((minuto, hora, dias)) = campos_simples(expressao) {
        let as_ = format!("às {}", hora_curta(hora, minuto));
        const NOMES: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
        let marcados: Vec<usize> = (0..7).filter(|d| dias[*d]).collect();
        return Some(match marcados.as_slice() {
            m if m.len() == 7 => format!("Todo dia {as_}"),
            [1, 2, 3, 4, 5] => format!("Dias úteis {as_}"),
            [0, 6] => format!("Fins de semana {as_}"),
            [d] => format!("{} {as_}", if *d == 0 || *d == 6 { format!("Todo {}", NOMES[*d]) } else { format!("Toda {}", NOMES[*d]) }),
            m => {
                let nomes: Vec<&str> = m.iter().map(|d| NOMES[*d]).collect();
                let (ultimo, antes) = nomes.split_last()?;
                let lista = format!("{} e {ultimo}", antes.join(", "));
                let mut c = lista.chars();
                let primeira: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
                format!("{primeira}{} {as_}", c.as_str())
            }
        });
    }
    let campos: Vec<&str> = expressao.split_whitespace().collect();
    match campos.as_slice() {
        [m, "*", "*", "*", "*"] if m.starts_with("*/") => Some(format!("A cada {} min", &m[2..])),
        ["*", "*", "*", "*", "*"] => Some("A cada minuto".into()),
        [m, h, "*", "*", "*"] if h.starts_with("*/") && m.parse::<u8>().is_ok() => Some(format!("A cada {} h", &h[2..])),
        [m, "*", "*", "*", "*"] if m.parse::<u8>().is_ok() => Some(format!("Toda hora, no minuto {m}")),
        _ => None,
    }
}

/// "amanhã, 09:00" a partir do "amanhã 09:00" da agenda (a vírgula do vídeo antes da hora).
pub(in crate::desktop) fn com_virgula(quando: &str) -> String {
    match quando.rsplit_once(' ') {
        Some((dia, hora)) if hora.len() == 5 && hora.as_bytes()[2] == b':' => format!("{dia}, {hora}"),
        _ => quando.to_owned(),
    }
}

/// O começo da instrução numa linha só, para o subtítulo do cartão ("cargo test"): a primeira frase, cortada numa
/// palavra inteira se passar de 40 letras.
pub(in crate::desktop) fn resumo_da_instrucao(texto: &str) -> String {
    let linha = texto.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let frase = linha.split_once(". ").map_or(linha, |(a, _)| a).trim_end_matches('.');
    if frase.chars().count() <= 40 {
        return frase.to_owned();
    }
    let mut curto = String::new();
    for palavra in frase.split_whitespace() {
        if curto.chars().count() + palavra.chars().count() + 1 > 40 {
            break;
        }
        if !curto.is_empty() {
            curto.push(' ');
        }
        curto.push_str(palavra);
    }
    curto.trim_end_matches([',', ';', ':']).to_owned() + "…"
}

/// O mês do calendário: quantas casas vazias antes do dia 1 (domingo = 0) e quantos dias.
pub(in crate::desktop) fn grade_do_mes(ano: i64, mes: u32) -> (usize, u32) {
    let primeiro = rotinas::calendario::days_from_civil(ano, mes, 1);
    let (a2, m2) = if mes == 12 { (ano + 1, 1) } else { (ano, mes + 1) };
    let dias = (rotinas::calendario::days_from_civil(a2, m2, 1) - primeiro) as u32;
    // 1º de janeiro de 1970 foi uma quinta-feira.
    ((primeiro + 4).rem_euclid(7) as usize, dias)
}

/// As execuções de um mês por dia local, na ordem em que começaram.
pub(in crate::desktop) fn execucoes_do_mes<'a>(execucoes: &'a [Execucao], ano: i64, mes: u32, fuso: &dyn Fn(i64) -> i64) -> BTreeMap<u32, Vec<&'a Execucao>> {
    let mut dias: BTreeMap<u32, Vec<&Execucao>> = BTreeMap::new();
    for e in execucoes {
        let (a, m, d, ..) = rotinas::calendario::civil(e.inicio_ms + fuso(e.inicio_ms) * 1000);
        if a == ano && m == mes {
            dias.entry(d).or_default().push(e);
        }
    }
    for lista in dias.values_mut() {
        lista.sort_by_key(|e| e.inicio_ms);
    }
    dias
}

/// "janeiro" … "dezembro".
fn nome_do_mes(mes: u32) -> &'static str {
    ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"][(mes.clamp(1, 12) - 1) as usize]
}

/// "há 3 min", "há 2 h", "ontem", ou a data.
fn quando_foi(ms: i64, agora: i64) -> String {
    let s = ((agora - ms) / 1000).max(0);
    match s {
        0..=59 => "agora".into(),
        60..=3599 => format!("há {} min", s / 60),
        3600..=86_399 => format!("há {} h", s / 3600),
        86_400..=172_799 => "ontem".into(),
        _ => format!("há {} dias", s / 86_400),
    }
}

/// "2 min 10 s", "1 h 5 min".
fn duracao(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min {} s", s / 60, s % 60)
    } else {
        format!("{} h {} min", s / 3600, s % 3600 / 60)
    }
}

/// O sinal de um estado de execução, pela forma (o vídeo é só preto e branco): concluída = ponto branco, rodando ou na
/// fila = giro, falhou/perdida = anel com ✕, cancelada = anel vazio.
fn sinal_do_estado(pintor: &egui::Painter, centro: egui::Pos2, raio: f32, e: EstadoExecucao) {
    let v = c_visual();
    match e {
        EstadoExecucao::Concluida => {
            pintor.circle_filled(centro, raio, v.texto);
        }
        EstadoExecucao::Rodando | EstadoExecucao::NaFila => visual::giro(pintor, centro, raio + 0.5, v.texto),
        EstadoExecucao::Falhou | EstadoExecucao::Perdida => {
            pintor.circle_stroke(centro, raio, Stroke::new(1.3_f32, v.texto_2));
            let d = raio * 0.45;
            let s = Stroke::new(1.2_f32, v.texto_2);
            pintor.line_segment([centro + vec2(-d, -d), centro + vec2(d, d)], s);
            pintor.line_segment([centro + vec2(-d, d), centro + vec2(d, -d)], s);
        }
        EstadoExecucao::Cancelada => {
            pintor.circle_stroke(centro, raio, Stroke::new(1.3_f32, v.texto_3));
        }
    }
}

/// Botão redondo fantasma de 28 px com um chevron para a esquerda ou para a direita (o mês do calendário).
// TODO v022: trocar pelo primitivo (pedido em ops/fundacao/PEDIDOS.md: `Icon::ChevronLeft` ou botão de seta).
fn botao_de_seta(ui: &mut Ui, esquerda: bool, dica: &str) -> egui::Response {
    let v = c_visual();
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    ui.painter().circle_filled(rect.center(), 14.0, v.elevado.gamma_multiply(hover));
    let c = rect.center();
    let d = if esquerda { 1.5 } else { -1.5 };
    let s = Stroke::new(1.8_f32, mix(v.texto_2, v.texto, hover));
    ui.painter().line_segment([pos2(c.x + d, c.y - 4.5), pos2(c.x - d - (if esquerda { 3.0 } else { -3.0 }), c.y)], s);
    ui.painter().line_segment([pos2(c.x - d - (if esquerda { 3.0 } else { -3.0 }), c.y), pos2(c.x + d, c.y + 4.5)], s);
    labeled(resposta.on_hover_text(dica), dica)
}

fn chave_escolhida() -> egui::Id {
    egui::Id::new("rotina-escolhida")
}
fn chave_filtro() -> egui::Id {
    egui::Id::new("rotinas-filtro")
}

impl Desktop {
    fn rotinas_e_execucoes(&mut self) -> (Vec<Rotina>, Vec<Execucao>) {
        match self.motor_de_rotinas() {
            Some(m) => (m.rotinas().to_vec(), m.execucoes(None, 400)),
            None => (Vec::new(), Vec::new()),
        }
    }

    fn proxima_de(&mut self, id: &str, agora: i64) -> Option<i64> {
        self.motor_de_rotinas().and_then(|m| m.proxima(id, agora))
    }

    /// Uma ação sobre a rotina pelo caminho da agenda (editor, ligar, rodar, apagar, modelos).
    fn agir(&mut self, ctx: &egui::Context, acao: Acao) {
        self.acao_da_agenda(ctx, acao);
    }

    /// Troca o gatilho da rotina direto pelo motor (o segmentado e o campo do cron do cartão).
    fn trocar_gatilho(&mut self, r: &Rotina, gatilho: Gatilho) {
        if r.gatilho == gatilho {
            return;
        }
        let mut nova = r.clone();
        nova.gatilho = gatilho;
        let resultado = match self.motor_de_rotinas() {
            Some(m) => m.salvar(nova),
            None => Err("A pasta de dados não está pronta.".into()),
        };
        if let Err(e) = resultado {
            self.agenda.note = format!("Não consegui mudar o gatilho: {e}");
        }
        self.agenda.cache = None;
    }

    /// A barra da aba: migalha, as seções e "Nova rotina".
    pub(in crate::desktop) fn automacoes_cabecalho(&mut self, ui: &mut Ui) {
        let secao_atual = if self.page == Page::Graph { "Agentes" } else { "Rotinas" };
        super::pagina::migalha(ui, &[super::pagina::Migalha::Texto("Bots e automações"), super::pagina::Migalha::Texto(secao_atual)]);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.page == Page::Auto && visual::botao_principal_em(ui, Some(Icon::Plus), "Nova rotina", visual::medida::SEGMENTADO_COMPACTO).clicked() {
                let ctx = ui.ctx().clone();
                self.agir(&ctx, Acao::New);
            }
            ui.add_space(espaco::S);
            let atual = if self.page == Page::Graph { 1 } else { 0 };
            if let Some(novo) = visual::segmentado_compacto(ui, "secoes-automacoes", &["Rotinas", "Agentes"], atual) {
                self.page = if novo == 1 { Page::Graph } else { Page::Auto };
            }
        });
    }

    /// A aba inteira, sem a rolagem da página: a lista e o detalhe rolam cada um por si.
    pub(in crate::desktop) fn rotinas_pagina(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let agora = crate::threads::now_ms() as i64;
        let (rotinas, execucoes) = self.rotinas_e_execucoes();
        if rotinas.is_empty() {
            self.rotinas_vazio(ui);
            return;
        }
        let rodando: Vec<String> = execucoes.iter().filter(|e| e.estado.aberta()).map(|e| e.rotina_id.clone()).collect();
        let filtro = ctx.data(|d| d.get_temp::<usize>(chave_filtro())).and_then(|i| FILTROS.get(i)).map(|(f, _)| *f).unwrap_or_else(|| filtro_inicial(&rotinas));
        let proximas: std::collections::HashMap<String, Option<i64>> = rotinas.iter().map(|r| (r.id.clone(), self.proxima_de(&r.id, agora))).collect();
        let lista = filtrar(&rotinas, filtro, &rodando, &|id| proximas.get(id).copied().flatten());
        let mut escolhida: Option<String> = ctx.data(|d| d.get_temp(chave_escolhida()));
        // Só nas capturas (`--features preview`): a rotina escolhida pelo id (`RIZOMA_PREVIEW_ROTINA`).
        #[cfg(feature = "preview")]
        if escolhida.is_none() {
            escolhida = std::env::var("RIZOMA_PREVIEW_ROTINA").ok();
        }
        if escolhida.as_ref().is_none_or(|id| !rotinas.iter().any(|r| &r.id == id)) {
            escolhida = lista.first().or(rotinas.first()).map(|r| r.id.clone());
        }
        let v = c_visual();

        let area = ui.available_rect_before_wrap();
        let esquerda = Rect::from_min_max(area.min, pos2(area.left() + LISTA, area.bottom()));
        let direita = Rect::from_min_max(pos2(esquerda.right() + 1.0, area.top()), area.max);
        ui.painter().line_segment([pos2(esquerda.right() + 0.5, area.top()), pos2(esquerda.right() + 0.5, area.bottom())], Stroke::new(1.0_f32, v.divisor));

        // --- A lista.
        let mut lista_ui = ui.new_child(egui::UiBuilder::new().max_rect(esquerda.shrink2(vec2(espaco::M, espaco::M))).layout(Layout::top_down(Align::Min)));
        {
            let ui = &mut lista_ui;
            let rotulos: Vec<&str> = FILTROS.iter().map(|(_, r)| *r).collect();
            let atual = FILTROS.iter().position(|(f, _)| *f == filtro).unwrap_or(0);
            let largura = ui.available_width();
            if let Some(novo) = visual::segmentado_em(ui, "rotinas-filtro", &rotulos, atual, Segmentos { largura: Some(largura), ..Segmentos::COMPACTO }) {
                ui.ctx().data_mut(|d| d.insert_temp(chave_filtro(), novo));
            }
            ui.add_space(espaco::M);
            egui::ScrollArea::vertical().id_salt("rotinas-lista").auto_shrink([false, false]).show(ui, |ui| {
                if lista.is_empty() {
                    ui.add_space(espaco::L);
                    ui.label(
                        RichText::new(match filtro {
                            Filtro::Ativas => "Nenhuma rotina ativa.",
                            Filtro::Pausadas => "Nenhuma rotina pausada.",
                            Filtro::Todas => "Nenhuma rotina.",
                        })
                        .font(font(13.0, "dm"))
                        .color(v.texto_2),
                    );
                }
                for r in &lista {
                    let ultima = execucoes.iter().find(|e| e.rotina_id == r.id);
                    let on = escolhida.as_deref() == Some(r.id.as_str());
                    if self.linha_de_rotina(ui, r, on, rodando.contains(&r.id), ultima, proximas.get(&r.id).copied().flatten(), agora).clicked() {
                        escolhida = Some(r.id.clone());
                    }
                }
            });
        }
        if let Some(id) = &escolhida {
            ctx.data_mut(|d| d.insert_temp(chave_escolhida(), id.clone()));
        }

        // --- A rotina escolhida.
        let mut detalhe = ui.new_child(egui::UiBuilder::new().max_rect(direita).layout(Layout::top_down(Align::Min)));
        if let Some(r) = escolhida.and_then(|id| rotinas.iter().find(|r| r.id == id).cloned()) {
            let minhas: Vec<Execucao> = execucoes.iter().filter(|e| e.rotina_id == r.id).cloned().collect();
            let proxima = proximas.get(&r.id).copied().flatten();
            egui::ScrollArea::vertical().id_salt("rotina-detalhe").auto_shrink([false, false]).show(&mut detalhe, |ui| {
                em_coluna(ui, largura::LEITURA, |ui| {
                    ui.add_space(espaco::XL);
                    self.detalhe_da_rotina(ui, &r, &minhas, proxima, rodando.contains(&r.id), agora);
                    ui.add_space(espaco::XXL);
                });
            });
        }
        ui.allocate_rect(area, Sense::hover());
    }

    /// Uma linha da lista: o estado pela forma, o nome e, embaixo, quando roda e a próxima. A escolhida fica numa
    /// pílula elevada.
    #[allow(clippy::too_many_arguments)]
    fn linha_de_rotina(&self, ui: &mut Ui, r: &Rotina, on: bool, rodando: bool, ultima: Option<&Execucao>, proxima: Option<i64>, agora: i64) -> egui::Response {
        let v = c_visual();
        let largura = ui.available_width();
        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 52.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
        let ligado = motion::toggle(ui.ctx(), resposta.id.with("on"), on, estado::TRANSICAO);
        let pintor = ui.painter();
        let caixa = linha.shrink2(vec2(0.0, 2.0));
        if ligado > 0.0 {
            pintor.rect_filled(caixa, 12, v.elevado.gamma_multiply(ligado));
            pintor.rect_stroke(caixa, 12, Stroke::new(1.0_f32, v.elevado_contorno.gamma_multiply(ligado)), StrokeKind::Inside);
        } else if hover > 0.0 {
            pintor.rect_filled(caixa, 12, v.elevado.gamma_multiply(hover * 0.6));
        }
        let ponto = pos2(linha.left() + 16.0, linha.top() + 18.0);
        let falhou = ultima.is_some_and(|e| matches!(e.estado, EstadoExecucao::Falhou | EstadoExecucao::Perdida));
        if rodando {
            visual::giro(pintor, ponto, 4.5, v.texto);
        } else if !r.ativa {
            pintor.circle_stroke(ponto, 3.5, Stroke::new(1.2_f32, v.texto_3));
        } else if falhou {
            sinal_do_estado(pintor, ponto, 4.0, EstadoExecucao::Falhou);
        } else {
            pintor.circle_filled(ponto, 3.5, v.texto);
        }
        let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 8.0, linha.bottom())));
        let nome = if r.nome.trim().is_empty() { "Sem nome" } else { r.nome.as_str() };
        clip.text(pos2(linha.left() + 30.0, linha.top() + 18.0), Align2::LEFT_CENTER, nome, font(14.0, "medio"), if r.ativa { v.texto } else { v.texto_2 });
        let mut sub = rotinas::descrever_gatilho(&r.gatilho);
        if let Gatilho::Cron { expressao } = &r.gatilho
            && let Some(frase) = frase_do_cron(expressao)
        {
            sub = frase;
        }
        if rodando {
            sub = "Rodando agora".into();
        } else if let Some(p) = proxima.filter(|_| r.ativa) {
            sub = format!("{sub} · {}", crate::agenda::when_label(p, agora, crate::automacoes::fuso::offset_at(agora)));
        } else if !r.ativa {
            sub = format!("Pausada · {sub}");
        }
        clip.text(pos2(linha.left() + 30.0, linha.top() + 36.0), Align2::LEFT_CENTER, sub, font(12.5, "dm"), v.texto_2);
        labeled(resposta, nome)
    }

    /// O detalhe: o cartão da rotina (título, interruptor, gatilho e ações), as instruções e as execuções.
    fn detalhe_da_rotina(&mut self, ui: &mut Ui, r: &Rotina, execucoes: &[Execucao], proxima: Option<i64>, rodando: bool, agora: i64) {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.cartao_da_rotina(ui, r, proxima, rodando, agora);
        ui.add_space(espaco::L);
        let v = c_visual();
        visual::cartao(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            visual::titulo_de_cartao(ui, None, "Instruções", None);
            ui.add_space(espaco::M);
            let texto = if r.instrucoes.trim().is_empty() { "Sem instruções." } else { r.instrucoes.as_str() };
            ui.add(egui::Label::new(RichText::new(texto).font(font(14.0, "dm")).color(if r.instrucoes.trim().is_empty() { v.texto_2 } else { v.texto })).selectable(true).wrap());
        });
        ui.add_space(espaco::L);
        self.cartao_de_execucoes(ui, r, execucoes, agora);
    }

    /// O cartão da rotina do vídeo (q_053–059).
    fn cartao_da_rotina(&mut self, ui: &mut Ui, r: &Rotina, proxima: Option<i64>, rodando: bool, agora: i64) {
        let ctx = ui.ctx().clone();
        let v = c_visual();
        let cli = rotinas::rotulo_do_cli(&r.agente.cli);
        let projeto = match (&r.projeto, r.opcoes.projeto_nome.as_str()) {
            (_, nome) if !nome.is_empty() => nome.to_owned(),
            (Some(p), _) if !p.is_empty() => p.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(p).to_owned(),
            _ => "sem projeto".to_owned(),
        };
        let mut agente = if cli.is_empty() { "agente do projeto".to_owned() } else { cli.clone() };
        if let Some(m) = r.agente.modelo.as_ref().filter(|m| !m.is_empty()) {
            agente.push_str(&format!(" ({})", crate::ecosystem::pretty(m)));
        }
        let mut partes: Vec<String> = Vec::new();
        let instrucao = resumo_da_instrucao(&r.instrucoes);
        if !instrucao.is_empty() {
            partes.push(instrucao);
        }
        partes.push(agente);
        partes.push(projeto);
        let subtitulo = partes.join(" · ");
        let nome = if r.nome.trim().is_empty() { "Sem nome" } else { r.nome.as_str() };

        visual::cartao_com(ui, vec2(30.0, 26.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Título, subtítulo e o interruptor.
            let largura = ui.available_width();
            let (topo, _) = ui.allocate_exact_size(vec2(largura, 56.0), Sense::hover());
            let direita = 140.0;
            let clip = ui.painter().with_clip_rect(Rect::from_min_max(topo.min, pos2(topo.right() - direita, topo.bottom())));
            clip.text(pos2(topo.left(), topo.top() + 14.0), Align2::LEFT_CENTER, nome, font(23.0, "dm-bold"), v.texto);
            let pasta = r.projeto.clone().unwrap_or_default();
            let sub = clip.text(pos2(topo.left(), topo.top() + 44.0), Align2::LEFT_CENTER, &subtitulo, font(14.0, "dm"), v.texto_2);
            if !pasta.is_empty() {
                ui.interact(sub, ui.id().with(("rotina-sub", &r.id)), Sense::hover()).on_hover_text(pasta);
            }
            let lugar = Rect::from_min_max(pos2(topo.right() - direita, topo.top()), pos2(topo.right(), topo.top() + 30.0));
            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::right_to_left(Align::Center)));
            let mut ativa = r.ativa;
            let mudou = filho
                .scope(|ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space((direita - 50.0 - 12.0 - ui.painter().layout_no_wrap(if ativa { "Ativa".into() } else { "Pausada".into() }, font(14.0, "medio"), v.texto).size().x).max(0.0));
                        visual::interruptor_com_estado(ui, &mut ativa, "Rotina ativa", "Ativa", "Pausada").changed()
                    })
                    .inner
                })
                .inner;
            if mudou {
                self.agir(&ctx, Acao::Toggle(r.id.clone(), ativa));
            }

            // Gatilho.
            ui.add_space(26.0);
            let (faixa, _) = ui.allocate_exact_size(vec2(largura, visual::medida::SEGMENTADO), Sense::hover());
            ui.painter().text(pos2(faixa.left(), faixa.center().y), Align2::LEFT_CENTER, "Gatilho", font(14.0, "dm"), v.texto_2);
            let seg = (largura - ROTULO).min(500.0);
            let lugar = Rect::from_min_size(pos2(faixa.left() + ROTULO, faixa.top()), vec2(seg, faixa.height()));
            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
            let atual = tipo_do_gatilho(&r.gatilho);
            if let Some(novo) = visual::segmentado_em(&mut filho, ("rotina-gatilho", &r.id), &GATILHOS, atual, Segmentos { largura: Some(seg), ..Segmentos::NORMAL }) {
                self.trocar_gatilho(r, gatilho_para(novo, &r.gatilho));
            }

            // A linha do gatilho: o campo do cron com a frase, ou o horário com a próxima.
            ui.add_space(18.0);
            let (faixa, _) = ui.allocate_exact_size(vec2(largura, visual::medida::CAMPO), Sense::hover());
            let proxima_txt = proxima.filter(|_| r.ativa).map(|p| com_virgula(&crate::agenda::when_label(p, agora, crate::automacoes::fuso::offset_at(agora))));
            let x = faixa.left() + ROTULO;
            match &r.gatilho {
                Gatilho::Cron { expressao } => {
                    let id = egui::Id::new(("rotina-cron", &r.id));
                    let mut texto: String = ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| expressao.clone());
                    let lugar = Rect::from_min_size(pos2(x, faixa.top()), vec2(174.0_f32.min(largura - ROTULO), faixa.height()));
                    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
                    let campo = visual::campo(&mut filho, &mut texto, CRON_PADRAO, lugar.width(), true);
                    let campo = labeled(campo, "Expressão cron");
                    let valido = rotinas::cron::Cron::parse(texto.trim()).is_ok();
                    if campo.has_focus() || campo.changed() {
                        ctx.data_mut(|d| d.insert_temp(id, texto.clone()));
                    }
                    if campo.lost_focus() {
                        ctx.data_mut(|d| d.remove::<String>(id));
                        if valido && texto.trim() != expressao.trim() {
                            self.trocar_gatilho(r, Gatilho::Cron { expressao: texto.trim().to_owned() });
                        }
                    }
                    let frase = if !valido {
                        "Expressão inválida · minuto hora dia mês dia-da-semana".to_owned()
                    } else {
                        let mut f = frase_do_cron(texto.trim()).unwrap_or_else(|| "Cron".into());
                        if let Some(p) = &proxima_txt
                            && texto.trim() == expressao.trim()
                        {
                            f.push_str(&format!(" · próxima: {p}"));
                        }
                        f
                    };
                    let clip = ui.painter().with_clip_rect(Rect::from_min_max(faixa.min, faixa.max));
                    clip.text(pos2(lugar.right() + 14.0, faixa.center().y), Align2::LEFT_CENTER, frase, font(14.0, "dm"), v.texto_2);
                }
                outro => {
                    let mut frase = match outro {
                        Gatilho::Manual => "Só quando você rodar".to_owned(),
                        Gatilho::AoAbrirApp => "Roda quando o Rizoma abre".to_owned(),
                        g => rotinas::descrever_gatilho(g),
                    };
                    if let Some(p) = &proxima_txt {
                        frase.push_str(&format!(" · próxima: {p}"));
                    }
                    if !r.ativa {
                        frase.push_str(" · pausada");
                    }
                    let fim = ui.painter().text(pos2(x, faixa.center().y), Align2::LEFT_CENTER, frase, font(14.0, "dm"), v.texto_2);
                    if tipo_do_gatilho(outro) == 2 {
                        let lugar = Rect::from_min_max(pos2(fim.right() + 12.0, faixa.top()), pos2(faixa.right(), faixa.bottom()));
                        let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
                        if visual::chip(&mut filho, Some(Icon::Pencil), "Mudar horário").clicked() {
                            self.agir(&ctx, Acao::Edit(r.id.clone()));
                        }
                    }
                }
            }

            // O resultado e as ações.
            ui.add_space(22.0);
            visual::divisor(ui);
            ui.add_space(16.0);
            let resultado = match &r.destino {
                Destino::ThreadNova => "Uma thread nova a cada execução".to_owned(),
                Destino::Thread(id) => match self.threads.iter().find(|t| &t.id == id) {
                    Some(t) => format!("Na thread “{}”", t.title),
                    None => "Numa thread fixa".to_owned(),
                },
                Destino::Memoria => "Uma nota na memória do projeto".to_owned(),
            };
            ui.horizontal(|ui| {
                ui.set_min_height(visual::medida::BOTAO);
                if r.agente.cli.is_empty() {
                    ui.label(RichText::new(&resultado).font(font(13.0, "dm")).color(v.texto_2));
                } else {
                    visual::logo_provedor(ui, crate::ecosystem::harness_logo(&cli), 20.0);
                    ui.label(RichText::new(&resultado).font(font(13.0, "dm")).color(v.texto_2));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::S;
                    let mais = botao_do_cabecalho(ui, Icon::More, "Mais ações", false);
                    egui::Popup::menu(&mais).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                        ui.set_min_width(160.0);
                        if ui.button("Duplicar").clicked() {
                            self.agir(&ctx, Acao::Duplicate(r.id.clone()));
                            ui.close();
                        }
                        if ui.button(RichText::new("Apagar…").color(c_perigo())).clicked() {
                            self.agir(&ctx, Acao::AskDelete(r.id.clone(), r.nome.clone()));
                            ui.close();
                        }
                    });
                    if visual::botao_secundario(ui, Some(Icon::Pencil), "Editar").clicked() {
                        self.agir(&ctx, Acao::Edit(r.id.clone()));
                    }
                    let rodar = ui.add_enabled_ui(!rodando, |ui| visual::botao_principal(ui, Some(Icon::Play), if rodando { "Rodando" } else { "Rodar agora" })).inner;
                    if rodar.clicked() {
                        self.agir(&ctx, Acao::RunNow(r.id.clone()));
                    }
                });
            });
        });
    }

    /// "Execuções · novembro" (q_061–063): o calendário do mês e, embaixo, a lista do dia escolhido (ou do mês).
    fn cartao_de_execucoes(&mut self, ui: &mut Ui, r: &Rotina, execucoes: &[Execucao], agora: i64) {
        let ctx = ui.ctx().clone();
        let v = c_visual();
        let fuso = |ms: i64| crate::automacoes::fuso::offset_at(ms);
        let (hoje_a, hoje_m, hoje_d, ..) = rotinas::calendario::civil(agora + fuso(agora) * 1000);
        let chave_mes = egui::Id::new(("rotina-mes", &r.id));
        let chave_dia = egui::Id::new(("rotina-dia", &r.id));
        let (ano, mes): (i64, u32) = ctx.data(|d| d.get_temp(chave_mes)).unwrap_or((hoje_a, hoje_m));
        let mut dia_escolhido: Option<u32> = ctx.data(|d| d.get_temp(chave_dia)).flatten();
        let por_dia = execucoes_do_mes(execucoes, ano, mes, &fuso);
        let do_mes: Vec<&Execucao> = por_dia.values().flatten().copied().collect();
        let concluidas = do_mes.iter().filter(|e| e.estado == EstadoExecucao::Concluida).count();
        let mut novo_mes = None;
        let mut abrir = None;

        visual::cartao_com(ui, vec2(30.0, 24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let largura = ui.available_width();
            // Título, navegação do mês e a contagem.
            let (topo, _) = ui.allocate_exact_size(vec2(largura, 36.0), Sense::hover());
            icon(ui.painter(), Rect::from_center_size(pos2(topo.left() + 10.0, topo.center().y), Vec2::splat(20.0)), Icon::Calendar, v.texto);
            let titulo = format!("Execuções · {}", nome_do_mes(mes));
            let t = ui.painter().text(pos2(topo.left() + 32.0, topo.center().y), Align2::LEFT_CENTER, &titulo, font(20.0, "dm-bold"), v.texto);
            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(t.right() + 10.0, topo.top()), pos2(t.right() + 80.0, topo.bottom()))).layout(Layout::left_to_right(Align::Center)));
            filho.spacing_mut().item_spacing.x = 2.0;
            if botao_de_seta(&mut filho, true, "Mês anterior").clicked() {
                novo_mes = Some(if mes == 1 { (ano - 1, 12) } else { (ano, mes - 1) });
            }
            if (ano, mes) != (hoje_a, hoje_m) && botao_de_seta(&mut filho, false, "Próximo mês").clicked() {
                novo_mes = Some(if mes == 12 { (ano + 1, 1) } else { (ano, mes + 1) });
            }
            let mut job = egui::text::LayoutJob::default();
            job.append(&concluidas.to_string(), 0.0, egui::TextFormat { font_id: font(14.5, "dm-bold"), color: v.texto, ..Default::default() });
            job.append(&format!(" de {} concluídas", do_mes.len()), 0.0, egui::TextFormat { font_id: font(14.5, "dm"), color: v.texto_2, ..Default::default() });
            let g = ui.painter().layout_job(job);
            let pos = pos2(topo.right() - g.size().x, topo.center().y - g.size().y / 2.0);
            ui.painter().galley(pos, g, v.texto);
            let rotulo_contagem = format!("{concluidas} de {} concluídas", do_mes.len());
            ui.interact(Rect::from_min_size(pos, vec2(10.0, 10.0)), ui.id().with("contagem"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_contagem));

            // O calendário.
            ui.add_space(12.0);
            let coluna = largura / 7.0;
            let (sem, _) = ui.allocate_exact_size(vec2(largura, 24.0), Sense::hover());
            for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() {
                ui.painter().text(pos2(sem.left() + coluna * i as f32 + 10.0, sem.center().y), Align2::LEFT_CENTER, *d, font(12.0, "dm"), v.texto_2);
            }
            let (vazias, dias) = grade_do_mes(ano, mes);
            let semanas = (vazias + dias as usize).div_ceil(7);
            let alto = 58.0;
            let (grade, _) = ui.allocate_exact_size(vec2(largura, alto * semanas as f32), Sense::hover());
            let passado_do_mes = (ano, mes) < (hoje_a, hoje_m);
            for d in 1..=dias {
                let casa = vazias + d as usize - 1;
                let (sx, sy) = (casa % 7, casa / 7);
                let cel = Rect::from_min_size(pos2(grade.left() + coluna * sx as f32, grade.top() + alto * sy as f32), vec2(coluna, alto));
                ui.painter().line_segment([cel.left_top(), cel.right_top()], Stroke::new(1.0_f32, v.grade));
                let hoje = (ano, mes, d) == (hoje_a, hoje_m, hoje_d);
                let futuro = !passado_do_mes && (ano, mes) == (hoje_a, hoje_m) && d > hoje_d;
                let resposta = ui.interact(cel, ui.id().with(("dia", d)), Sense::click());
                let escolhido = dia_escolhido == Some(d);
                let execs = por_dia.get(&d);
                if escolhido {
                    ui.painter().rect_filled(cel.shrink(4.0), 8, v.elevado);
                } else if resposta.hovered() && execs.is_some() {
                    ui.painter().rect_filled(cel.shrink(4.0), 8, v.elevado.gamma_multiply(0.6));
                }
                if hoje {
                    ui.painter().rect_stroke(cel.shrink(4.0), 8, Stroke::new(1.5_f32, v.texto), StrokeKind::Inside);
                }
                let cor_numero = if hoje {
                    v.texto
                } else if futuro {
                    mix(v.texto_3, v.cartao, 0.55)
                } else {
                    v.texto_3
                };
                ui.painter().text(pos2(cel.left() + 10.0, cel.top() + 16.0), Align2::LEFT_CENTER, d.to_string(), font(13.0, if hoje { "medio" } else { "dm" }), cor_numero);
                if let Some(execs) = execs {
                    // Um ponto por execução (até três; mais que isso vira "+N").
                    let n = execs.len().min(3);
                    let passo = 15.0;
                    let x0 = cel.center().x - passo * (n as f32 - 1.0) / 2.0;
                    for (k, e) in execs.iter().take(3).enumerate() {
                        sinal_do_estado(ui.painter(), pos2(x0 + passo * k as f32, cel.bottom() - 16.0), 5.0, e.estado);
                    }
                    if execs.len() > 3 {
                        ui.painter().text(pos2(x0 + passo * 3.0 - 2.0, cel.bottom() - 16.0), Align2::LEFT_CENTER, format!("+{}", execs.len() - 3), font(10.5, "dm"), v.texto_2);
                    }
                    let resumo = format!("{d} de {}: {} execuç{}", nome_do_mes(mes), execs.len(), if execs.len() == 1 { "ão" } else { "ões" });
                    let resposta = labeled(resposta, &resumo).on_hover_text(&resumo);
                    if resposta.clicked() {
                        dia_escolhido = if escolhido { None } else { Some(d) };
                    }
                }
            }

            // A lista: do dia escolhido, ou as últimas do mês.
            ui.add_space(14.0);
            let lista: Vec<&Execucao> = match dia_escolhido {
                Some(d) => por_dia.get(&d).cloned().unwrap_or_default().into_iter().rev().collect(),
                None if do_mes.is_empty() => execucoes.iter().take(5).collect(),
                None => do_mes.iter().rev().take(8).copied().collect(),
            };
            let (cab, _) = ui.allocate_exact_size(vec2(largura, 28.0), Sense::hover());
            let cabeca = match dia_escolhido {
                Some(d) => format!("Dia {d}"),
                None if do_mes.is_empty() && !execucoes.is_empty() => "Últimas execuções".to_owned(),
                None => "Mais recentes".to_owned(),
            };
            ui.painter().text(pos2(cab.left(), cab.center().y), Align2::LEFT_CENTER, cabeca, font(13.0, "medio"), v.texto_2);
            if execucoes.is_empty() {
                ui.add_space(espaco::XS);
                ui.label(RichText::new("Ainda não rodou.").font(font(14.0, "dm")).color(v.texto_2));
                return;
            }
            for e in lista {
                visual::divisor(ui);
                if self.linha_de_execucao(ui, e, agora) {
                    abrir = e.thread_id.clone();
                }
            }
        });
        if let Some(m) = novo_mes {
            ctx.data_mut(|d| {
                d.insert_temp(chave_mes, m);
                d.insert_temp::<Option<u32>>(chave_dia, None);
            });
        } else {
            ctx.data_mut(|d| d.insert_temp(chave_dia, dia_escolhido));
        }
        if let Some(t) = abrir {
            self.agir(&ctx, Acao::Open(t));
        }
    }

    /// Uma execução: o sinal do estado, o estado e quando, a duração e o começo da resposta. Devolve se foi clicada
    /// (abre a thread).
    fn linha_de_execucao(&self, ui: &mut Ui, e: &Execucao, agora: i64) -> bool {
        let v = c_visual();
        let largura = ui.available_width();
        let alto = if e.resumo.trim().is_empty() && e.erro.is_none() { 44.0 } else { 58.0 };
        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, alto), if e.thread_id.is_some() { Sense::click() } else { Sense::hover() });
        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered() && e.thread_id.is_some(), estado::TRANSICAO);
        let pintor = ui.painter();
        if hover > 0.0 {
            pintor.rect_filled(linha.shrink2(vec2(-6.0, 3.0)), 8, v.elevado.gamma_multiply(hover * 0.6));
        }
        let y1 = linha.top() + 21.0;
        sinal_do_estado(pintor, pos2(linha.left() + 6.0, y1), 4.0, e.estado);
        let estado_txt = pintor.text(pos2(linha.left() + 20.0, y1), Align2::LEFT_CENTER, e.estado.rotulo(), font(14.0, "medio"), v.texto);
        let meta = format!("{} · {}", quando_foi(e.inicio_ms, agora), e.origem.label());
        pintor.text(pos2(estado_txt.right() + espaco::S, y1), Align2::LEFT_CENTER, meta, font(12.5, "dm"), v.texto_2);
        let direita = match e.fim_ms {
            Some(fim) => duracao(fim - e.inicio_ms),
            None if e.estado.aberta() => duracao(agora - e.inicio_ms),
            None => String::new(),
        };
        let mut x_direita = linha.right();
        if e.thread_id.is_some() {
            icon(pintor, Rect::from_center_size(pos2(x_direita - 6.0, y1), Vec2::splat(icone::MINI)), Icon::ChevronRight, v.texto_3);
            x_direita -= 20.0;
        }
        pintor.text(pos2(x_direita, y1), Align2::RIGHT_CENTER, direita, font(12.5, "dm"), v.texto_2);
        let resumo = e.erro.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| e.resumo.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_owned());
        if !resumo.is_empty() {
            let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 40.0, linha.bottom())));
            clip.text(pos2(linha.left() + 20.0, linha.top() + 41.0), Align2::LEFT_CENTER, resumo, font(13.0, "dm"), v.texto_2);
        }
        e.thread_id.is_some() && labeled(resposta, "Abrir a thread da execução").clicked()
    }

    /// Sem nenhuma rotina: o `Empty` do T3 (ícone, título, uma frase, a ação) e os modelos para começar, em cartão.
    fn rotinas_vazio(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let v = c_visual();
        let area = ui.available_rect_before_wrap();
        egui::ScrollArea::vertical().id_salt("rotinas-vazio").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_min_height(area.height());
            em_coluna(ui, 600.0, |ui| {
                ui.add_space((area.height() * 0.14).max(espaco::XXL));
                ui.vertical_centered(|ui| {
                    let (caixa, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    ui.painter().circle_filled(caixa.center(), 20.0, v.elevado);
                    ui.painter().circle_stroke(caixa.center(), 20.0, Stroke::new(1.0_f32, v.elevado_contorno));
                    icon(ui.painter(), Rect::from_center_size(caixa.center(), Vec2::splat(18.0)), Icon::Calendar, v.texto);
                    ui.add_space(espaco::M);
                    ui.label(RichText::new("Nenhuma rotina ainda").font(font(20.0, "dm-bold")).color(v.texto));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Uma rotina põe um agente para trabalhar sozinho num projeto, na hora marcada.").font(font(14.0, "dm")).color(v.texto_2));
                    ui.add_space(espaco::L);
                    if visual::botao_principal(ui, Some(Icon::Plus), "Nova rotina").clicked() {
                        self.agir(&ctx, Acao::New);
                    }
                });
                ui.add_space(espaco::XXL);
                visual::cartao(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    visual::titulo_de_cartao(ui, None, "Começar com um modelo", None);
                    ui.add_space(espaco::S);
                    for (i, modelo) in crate::agenda::MODELOS.iter().enumerate() {
                        if i > 0 {
                            visual::divisor(ui);
                        }
                        let largura = ui.available_width();
                        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 54.0), Sense::click());
                        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
                        let pintor = ui.painter();
                        if hover > 0.0 {
                            pintor.rect_filled(linha.shrink2(vec2(-8.0, 3.0)), 10, v.elevado.gamma_multiply(hover * 0.6));
                        }
                        pintor.text(pos2(linha.left(), linha.top() + 18.0), Align2::LEFT_CENTER, modelo.name, font(15.0, "medio"), v.texto);
                        let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 70.0, linha.bottom())));
                        clip.text(pos2(linha.left(), linha.top() + 37.0), Align2::LEFT_CENTER, modelo.prompt, font(12.5, "dm"), v.texto_2);
                        pintor.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, "Usar", font(13.0, "medio"), mix(v.texto_2, v.texto, hover));
                        if labeled(resposta, modelo.name).clicked() {
                            self.agir(&ctx, Acao::Template(i));
                        }
                    }
                });
            });
            ui.add_space(espaco::XXL);
        });
    }
}

#[cfg(test)]
#[path = "../../tests/regression/bots-e-automacoes-pilha-confusa.rs"]
mod bots_e_automacoes_pilha_confusa;

#[cfg(test)]
mod testes_v022 {
    use super::*;

    #[test]
    fn frase_humana_do_cron_como_no_video() {
        assert_eq!(frase_do_cron("0 9 * * 1-5").as_deref(), Some("Dias úteis às 9h"));
        assert_eq!(frase_do_cron("30 8 * * *").as_deref(), Some("Todo dia às 8h30"));
        assert_eq!(frase_do_cron("0 10 * * 0,6").as_deref(), Some("Fins de semana às 10h"));
        assert_eq!(frase_do_cron("0 7 * * 1").as_deref(), Some("Toda segunda às 7h"));
        assert_eq!(frase_do_cron("*/15 * * * *").as_deref(), Some("A cada 15 min"));
        assert_eq!(frase_do_cron("0 9 *"), None, "inválido não vira frase");
    }

    #[test]
    fn subtitulo_pega_a_primeira_frase_e_corta_em_palavra_inteira() {
        assert_eq!(resumo_da_instrucao("Rode a suíte de testes do projeto. Se algo falhar, explique."), "Rode a suíte de testes do projeto");
        assert_eq!(resumo_da_instrucao("cargo test"), "cargo test");
        assert_eq!(resumo_da_instrucao("Revise as mudanças do último dia neste projeto (git log e diff)"), "Revise as mudanças do último dia neste…");
        assert_eq!(resumo_da_instrucao("  
"), "");
    }

    #[test]
    fn proxima_ganha_a_virgula_do_video() {
        assert_eq!(com_virgula("amanhã 09:00"), "amanhã, 09:00");
        assert_eq!(com_virgula("qua 26/11 09:00"), "qua 26/11, 09:00");
        assert_eq!(com_virgula("sem hora"), "sem hora");
    }

    #[test]
    fn gatilho_vai_e_volta_entre_horario_e_cron_sem_perder_a_hora() {
        let uteis = Gatilho::Diario { hora: 9, minuto: 0, dias: std::array::from_fn(|d| (1..=5).contains(&d)) };
        let cron = gatilho_para(3, &uteis);
        assert_eq!(cron, Gatilho::Cron { expressao: "0 9 * * 1-5".into() });
        assert_eq!(gatilho_para(2, &cron), uteis);
        assert_eq!(gatilho_para(0, &cron), Gatilho::Manual);
        assert_eq!(gatilho_para(1, &cron), Gatilho::AoAbrirApp);
        assert_eq!(tipo_do_gatilho(&Gatilho::Intervalo { minutos: 120 }), 2);
        assert_eq!(gatilho_para(3, &Gatilho::Manual), Gatilho::Cron { expressao: CRON_PADRAO.into() });
    }

    #[test]
    fn calendario_de_novembro_de_2026_comeca_no_domingo() {
        assert_eq!(grade_do_mes(2026, 11), (0, 30));
        assert_eq!(grade_do_mes(2026, 2), (0, 28));
        assert_eq!(grade_do_mes(2024, 2).1, 29);
        assert_eq!(grade_do_mes(2026, 12), (2, 31), "1º de dezembro de 2026 é uma terça");
    }

    #[test]
    fn execucoes_entram_no_dia_local() {
        let dia = |d: u32, h: i64| (rotinas::calendario::days_from_civil(2026, 11, d) * 86_400 + h * 3600) * 1000;
        let ex = |id: &str, ms: i64| Execucao { id: id.into(), inicio_ms: ms, ..Default::default() };
        let lista = vec![ex("a", dia(25, 1)), ex("b", dia(24, 12)), ex("c", dia(2, 9))];
        // Em UTC−3, 01:00 UTC do dia 25 ainda é dia 24.
        let mapa = execucoes_do_mes(&lista, 2026, 11, &|_| -3 * 3600);
        assert_eq!(mapa.get(&24).map(|v| v.len()), Some(2));
        assert_eq!(mapa.get(&2).map(|v| v.len()), Some(1));
        assert!(!mapa.contains_key(&25));
    }
}
