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

mod cartoes;
mod regras;
pub(in crate::desktop) use self::regras::*;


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
