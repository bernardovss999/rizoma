//! v0.2.1: a aba Bots e automações no desenho da página Workflows do T3 Code (`WorkflowRunsView`): à esquerda a lista
//! das rotinas com um segmentado (Ativas, Pausadas, Todas); à direita a rotina escolhida, com as ações, o que ela faz
//! e o histórico de execuções, cada uma levando à thread em que rodou.
//!
//! As rotinas são do motor próprio do Rizoma (`crate::rotinas`, escrito em Rust a partir do estudo do desenho das
//! rotinas do OpenBot, sem código dele). As ações reaproveitam o caminho da agenda (`agenda_view`): o editor em janela,
//! ligar e pausar, rodar agora e apagar com confirmação.
//!
//! Até a v0.2.0 a aba era uma pilha: faixa de números, "Tarefas agendadas" com uma mão gigante no vazio, issues, as
//! rotinas dos bots do OpenBot e um recolhido de esteiras e workflows.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/workflows/
//! WorkflowRunsView.tsx, WorkflowRunFeed.tsx, ui/empty.tsx).

use super::agenda_view::Acao;
use super::pagina::{apoio, botao_do_cabecalho, botao_texto, secao, segmentado};
use super::*;
use crate::rotinas::{self, Destino, EstadoExecucao, Execucao, Rotina};

/// Largura da lista (`md:w-72`, um pouco mais por causa da fonte de 14 px).
const LISTA: f32 = 304.0;

/// Qual parte da lista aparece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::desktop) enum Filtro {
    Ativas,
    Pausadas,
    Todas,
}

const FILTROS: [(Filtro, &str); 3] = [(Filtro::Ativas, "Ativas"), (Filtro::Pausadas, "Pausadas"), (Filtro::Todas, "Todas")];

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

/// A cor de um estado de execução (a mesma receita do selo da agenda).
fn cor_do_estado(e: EstadoExecucao) -> Color32 {
    match e {
        EstadoExecucao::Concluida => crate::tema::c_add_fg(),
        EstadoExecucao::Falhou | EstadoExecucao::Perdida => crate::tema::c_del_fg(),
        EstadoExecucao::Rodando | EstadoExecucao::NaFila => crate::tema::c_link(),
        EstadoExecucao::Cancelada => c_muted(),
    }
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

    /// A barra da aba: migalha, as seções e "Nova rotina".
    pub(in crate::desktop) fn automacoes_cabecalho(&mut self, ui: &mut Ui) {
        let secao_atual = if self.page == Page::Graph { "Agentes" } else { "Rotinas" };
        super::pagina::migalha(ui, &[super::pagina::Migalha::Texto("Bots e automações"), super::pagina::Migalha::Texto(secao_atual)]);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.page == Page::Auto && botao_texto(ui, Some(Icon::Plus), "Nova rotina", true).clicked() {
                let ctx = ui.ctx().clone();
                self.agir(&ctx, Acao::New);
            }
            ui.add_space(espaco::S);
            let atual = if self.page == Page::Graph { 1 } else { 0 };
            if let Some(novo) = segmentado(ui, "secoes-automacoes", &["Rotinas", "Agentes"], atual) {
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
        if escolhida.as_ref().is_none_or(|id| !rotinas.iter().any(|r| &r.id == id)) {
            escolhida = lista.first().or(rotinas.first()).map(|r| r.id.clone());
        }

        let area = ui.available_rect_before_wrap();
        let esquerda = Rect::from_min_max(area.min, pos2(area.left() + LISTA, area.bottom()));
        let direita = Rect::from_min_max(pos2(esquerda.right() + 1.0, area.top()), area.max);
        ui.painter().line_segment([pos2(esquerda.right() + 0.5, area.top()), pos2(esquerda.right() + 0.5, area.bottom())], Stroke::new(1.0_f32, c_line()));

        // --- A lista.
        let mut lista_ui = ui.new_child(egui::UiBuilder::new().max_rect(esquerda.shrink2(vec2(espaco::S, espaco::S))).layout(Layout::top_down(Align::Min)));
        {
            let ui = &mut lista_ui;
            let rotulos: Vec<&str> = FILTROS.iter().map(|(_, r)| *r).collect();
            let atual = FILTROS.iter().position(|(f, _)| *f == filtro).unwrap_or(0);
            if let Some(novo) = segmentado(ui, "rotinas-filtro", &rotulos, atual) {
                ui.ctx().data_mut(|d| d.insert_temp(chave_filtro(), novo));
            }
            ui.add_space(espaco::S);
            egui::ScrollArea::vertical().id_salt("rotinas-lista").auto_shrink([false, false]).show(ui, |ui| {
                if lista.is_empty() {
                    ui.add_space(espaco::L);
                    apoio(ui, match filtro {
                        Filtro::Ativas => "Nenhuma rotina ativa.",
                        Filtro::Pausadas => "Nenhuma rotina pausada.",
                        Filtro::Todas => "Nenhuma rotina.",
                    });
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
                super::pagina::gravura_do_fim(ui);
            });
        }
        ui.allocate_rect(area, Sense::hover());
    }

    /// Uma linha da lista: ponto do estado, nome e, embaixo, quando roda e a próxima.
    #[allow(clippy::too_many_arguments)]
    fn linha_de_rotina(&self, ui: &mut Ui, r: &Rotina, on: bool, rodando: bool, ultima: Option<&Execucao>, proxima: Option<i64>, agora: i64) -> egui::Response {
        let largura = ui.available_width();
        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 48.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
        let pintor = ui.painter();
        pintor.rect_filled(linha, raio::LINHA, if on { camada(estado::SELECIONADO, 1.0) } else { camada(estado::HOVER, hover) });
        let ponto = pos2(linha.left() + 14.0, linha.top() + 16.0);
        let falhou = ultima.is_some_and(|e| matches!(e.estado, EstadoExecucao::Falhou | EstadoExecucao::Perdida));
        if rodando {
            let t = ui.input(|i| i.time) as f32;
            pintor.circle_filled(ponto, 3.5 + 1.0 * (t * 4.0).sin().abs(), crate::tema::c_link());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        } else if !r.ativa {
            pintor.circle_stroke(ponto, 3.5, Stroke::new(1.2_f32, c_muted()));
        } else if falhou {
            pintor.circle_filled(ponto, 3.5, c_perigo());
        } else {
            pintor.circle_filled(ponto, 3.5, c_sucesso());
        }
        let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 8.0, linha.bottom())));
        let nome = if r.nome.trim().is_empty() { "Sem nome" } else { r.nome.as_str() };
        clip.text(pos2(linha.left() + 28.0, linha.top() + 16.0), Align2::LEFT_CENTER, nome, font(tipo::CORPO, if on { "dm-bold" } else { "dm" }), if r.ativa { c_ink() } else { c_muted() });
        let mut sub = rotinas::descrever_gatilho(&r.gatilho);
        if rodando {
            sub = "Rodando agora".into();
        } else if let Some(p) = proxima.filter(|_| r.ativa) {
            sub = format!("{sub} · {}", crate::agenda::when_label(p, agora, crate::automacoes::fuso::offset_at(agora)));
        } else if !r.ativa {
            sub = format!("Pausada · {sub}");
        }
        clip.text(pos2(linha.left() + 28.0, linha.top() + 34.0), Align2::LEFT_CENTER, sub, font(tipo::META, "dm"), c_muted());
        labeled(resposta, nome)
    }

    /// O detalhe: título e ações, o que a rotina é, as instruções e as execuções.
    fn detalhe_da_rotina(&mut self, ui: &mut Ui, r: &Rotina, execucoes: &[Execucao], proxima: Option<i64>, rodando: bool, agora: i64) {
        let ctx = ui.ctx().clone();
        // Título e ações.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            let nome = if r.nome.trim().is_empty() { "Sem nome" } else { r.nome.as_str() };
            ui.add(egui::Label::new(RichText::new(nome).font(font(tipo::TITULO_SECAO + 2.0, "dm-bold")).color(c_ink())).truncate());
            let (rotulo, cor) = if rodando { ("Rodando", crate::tema::c_link()) } else if r.ativa { ("Ativa", c_sucesso()) } else { ("Pausada", c_muted()) };
            tag(ui, rotulo, cor.gamma_multiply(0.14), cor);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                if botao_texto(ui, Some(Icon::Pencil), "Editar", false).clicked() {
                    self.agir(&ctx, Acao::Edit(r.id.clone()));
                }
                if botao_texto(ui, None, if r.ativa { "Pausar" } else { "Ativar" }, false).clicked() {
                    self.agir(&ctx, Acao::Toggle(r.id.clone(), !r.ativa));
                }
                let rodar = ui.add_enabled_ui(!rodando, |ui| botao_texto(ui, Some(Icon::Play), "Rodar agora", true)).inner;
                if rodar.clicked() {
                    self.agir(&ctx, Acao::RunNow(r.id.clone()));
                }
            });
        });
        ui.add_space(espaco::L);

        // O que a rotina é: rótulo cinza à esquerda, valor à direita (a lista de propriedades do T3).
        let cli = rotinas::rotulo_do_cli(&r.agente.cli);
        let mut agente = if cli.is_empty() { "O agente do projeto".to_owned() } else { cli.clone() };
        if let Some(m) = r.agente.modelo.as_ref().filter(|m| !m.is_empty()) {
            agente.push_str(&format!(" · {}", crate::ecosystem::pretty(m)));
        }
        if let Some(e) = r.agente.esforco.as_ref().filter(|e| !e.is_empty()) {
            agente.push_str(&format!(" · esforço {e}"));
        }
        let projeto = match (&r.projeto, r.opcoes.projeto_nome.as_str()) {
            (_, nome) if !nome.is_empty() => nome.to_owned(),
            (Some(p), _) if !p.is_empty() => p.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(p).to_owned(),
            _ => "Sem projeto".to_owned(),
        };
        let resultado = match &r.destino {
            Destino::ThreadNova => "Uma thread nova a cada execução".to_owned(),
            Destino::Thread(id) => match self.threads.iter().find(|t| &t.id == id) {
                Some(t) => format!("Na thread “{}”", t.title),
                None => "Numa thread fixa".to_owned(),
            },
            Destino::Memoria => "Uma nota na memória do projeto".to_owned(),
        };
        let proxima_txt = match (r.ativa, proxima) {
            (false, _) => "Pausada".to_owned(),
            (true, Some(p)) => crate::agenda::when_label(p, agora, crate::automacoes::fuso::offset_at(agora)),
            (true, None) => "Só quando você rodar".to_owned(),
        };
        let propriedades = [
            ("Agente", agente, Some(crate::ecosystem::harness_logo(&cli))),
            ("Projeto", projeto, None),
            ("Quando", rotinas::descrever_gatilho(&r.gatilho), None),
            ("Próxima", proxima_txt, None),
            ("Resultado", resultado, None),
        ];
        for (rotulo, valor, logo) in propriedades {
            let largura = ui.available_width();
            let (linha, _) = ui.allocate_exact_size(vec2(largura, 30.0), Sense::hover());
            let pintor = ui.painter();
            pintor.text(pos2(linha.left(), linha.center().y), Align2::LEFT_CENTER, rotulo, font(tipo::SECUNDARIO, "dm"), c_muted());
            let mut x = linha.left() + 128.0;
            if let Some(logo) = logo.filter(|_| !cli.is_empty()) {
                icones::logo(pintor, &self.logos, logo, Rect::from_center_size(pos2(x + 8.0, linha.center().y), Vec2::splat(icone::PEQUENO)), 1.0);
                x += 24.0;
            }
            let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, linha.max));
            let feito = clip.text(pos2(x, linha.center().y), Align2::LEFT_CENTER, valor, font(tipo::CONTROLE, "dm"), c_ink());
            // A pasta do projeto, em cinza na mesma linha (antes, uma linha solta embaixo do Resultado).
            if rotulo == "Projeto"
                && let Some(pasta) = r.projeto.as_ref().filter(|p| !p.is_empty())
            {
                clip.text(pos2(feito.right() + espaco::S, linha.center().y), Align2::LEFT_CENTER, pasta, font(tipo::META, "dm"), c_muted());
            }
        }

        // Instruções.
        ui.add_space(espaco::XL);
        secao(ui, "Instruções");
        ui.add_space(espaco::S);
        Frame::new().fill(mix(c_paper(), c_ink(), 0.04)).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let texto = if r.instrucoes.trim().is_empty() { "Sem instruções." } else { r.instrucoes.as_str() };
            ui.add(egui::Label::new(RichText::new(texto).size(tipo::CONTROLE).color(c_ink())).selectable(true).wrap());
        });

        // Execuções (`WorkflowRunFeed`, em lista): estado, quando, quanto durou e o começo da resposta.
        ui.add_space(espaco::XL);
        ui.horizontal(|ui| {
            secao(ui, "Execuções");
            if !execucoes.is_empty() {
                ui.label(RichText::new(execucoes.len().to_string()).size(tipo::META).color(c_muted()));
            }
        });
        ui.add_space(espaco::XS);
        if execucoes.is_empty() {
            apoio(ui, "Ainda não rodou.");
            return;
        }
        let mut abrir = None;
        for e in execucoes.iter().take(30) {
            let largura = ui.available_width();
            let alto = if e.resumo.trim().is_empty() && e.erro.is_none() { 36.0 } else { 54.0 };
            let (linha, resposta) = ui.allocate_exact_size(vec2(largura, alto), if e.thread_id.is_some() { Sense::click() } else { Sense::hover() });
            let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered() && e.thread_id.is_some(), estado::TRANSICAO);
            let pintor = ui.painter();
            pintor.rect_filled(linha, raio::LINHA, camada(estado::HOVER, hover));
            pintor.line_segment([pos2(linha.left(), linha.bottom()), pos2(linha.right(), linha.bottom())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.5)));
            let cor = cor_do_estado(e.estado);
            let y1 = linha.top() + 18.0;
            pintor.circle_filled(pos2(linha.left() + 8.0, y1), 3.0, cor);
            let estado_txt = pintor.text(pos2(linha.left() + 20.0, y1), Align2::LEFT_CENTER, e.estado.rotulo(), font(tipo::CONTROLE, "dm-bold"), cor);
            let meta = format!("{} · {}", quando_foi(e.inicio_ms, agora), e.origem.label());
            pintor.text(pos2(estado_txt.right() + espaco::S, y1), Align2::LEFT_CENTER, meta, font(tipo::META, "dm"), c_muted());
            let direita = match e.fim_ms {
                Some(fim) => duracao(fim - e.inicio_ms),
                None if e.estado.aberta() => duracao(agora - e.inicio_ms),
                None => String::new(),
            };
            let mut x_direita = linha.right() - 8.0;
            if e.thread_id.is_some() {
                icon(pintor, Rect::from_center_size(pos2(x_direita - 6.0, y1), Vec2::splat(icone::MINI)), Icon::ChevronRight, c_muted());
                x_direita -= 20.0;
            }
            pintor.text(pos2(x_direita, y1), Align2::RIGHT_CENTER, direita, font(tipo::META, "dm"), c_muted());
            let resumo = e.erro.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| e.resumo.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_owned());
            if !resumo.is_empty() {
                let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 40.0, linha.bottom())));
                clip.text(pos2(linha.left() + 20.0, linha.top() + 38.0), Align2::LEFT_CENTER, resumo, font(tipo::SECUNDARIO, "dm"), if e.erro.is_some() { c_perigo() } else { c_muted() });
            }
            if let Some(t) = &e.thread_id
                && labeled(resposta, "Abrir a thread da execução").clicked()
            {
                abrir = Some(t.clone());
            }
        }
        if let Some(t) = abrir {
            self.agir(&ctx, Acao::Open(t));
        }
    }

    /// Sem nenhuma rotina: o `Empty` do T3 (ícone, título, uma frase, a ação) e os modelos para começar.
    fn rotinas_vazio(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let area = ui.available_rect_before_wrap();
        egui::ScrollArea::vertical().id_salt("rotinas-vazio").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_min_height(area.height());
            em_coluna(ui, 560.0, |ui| {
                ui.add_space((area.height() * 0.16).max(espaco::XXL));
                ui.vertical_centered(|ui| {
                    let (caixa, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    ui.painter().rect_filled(caixa, raio::CONTROLE, mix(c_paper(), c_ink(), 0.08));
                    icon(ui.painter(), Rect::from_center_size(caixa.center(), Vec2::splat(icone::PADRAO + 2.0)), Icon::Calendar, c_ink());
                    ui.add_space(espaco::M);
                    ui.label(bold("Nenhuma rotina ainda", tipo::CORPO, c_ink()));
                    ui.add_space(espaco::XXS);
                    apoio(ui, "Uma rotina põe um agente para trabalhar sozinho num projeto, na hora marcada.");
                    ui.add_space(espaco::L);
                    if botao_texto(ui, Some(Icon::Plus), "Nova rotina", true).clicked() {
                        self.agir(&ctx, Acao::New);
                    }
                });
                ui.add_space(espaco::XXL);
                secao(ui, "Começar com um modelo");
                ui.add_space(espaco::XS);
                for (i, modelo) in crate::agenda::MODELOS.iter().enumerate() {
                    let largura = ui.available_width();
                    let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 44.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
                    let pintor = ui.painter();
                    pintor.rect_filled(linha, raio::LINHA, camada(estado::HOVER, hover));
                    pintor.text(pos2(linha.left() + 10.0, linha.top() + 14.0), Align2::LEFT_CENTER, modelo.name, font(tipo::CORPO, "dm"), c_ink());
                    let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 80.0, linha.bottom())));
                    clip.text(pos2(linha.left() + 10.0, linha.top() + 31.0), Align2::LEFT_CENTER, modelo.prompt, font(tipo::META, "dm"), c_muted());
                    pintor.text(pos2(linha.right() - 10.0, linha.center().y), Align2::RIGHT_CENTER, "Usar", font(tipo::CONTROLE, "dm-bold"), mix(c_muted(), c_ink(), hover));
                    if labeled(resposta, modelo.name).clicked() {
                        self.agir(&ctx, Acao::Template(i));
                    }
                }
            });
            ui.add_space(espaco::XXL);
            super::pagina::gravura_do_fim(ui);
        });
    }
}

#[cfg(test)]
#[path = "../../tests/regression/bots-e-automacoes-pilha-confusa.rs"]
mod bots_e_automacoes_pilha_confusa;
