//! v0.2.1: a página Uso no desenho do `UsagePage` do T3 Code, com a cara do Rizoma.
//!
//! - Barra: `Uso / Todas as máquinas ˅ / N provedores ˅`, o período (7, 30, 90 dias) e a métrica (Custo, Tokens,
//!   Limites) em segmentados, e o botão de reler.
//! - Custo e Tokens: o número grande, os provedores com a fatia de cada um, o gráfico por dia empilhado por provedor,
//!   os totais, a divisão por tipo de token e a tabela por modelo. Tudo do histórico local (`ledger.rs`: as
//!   transcrições do Claude Code e do Codex), sem credencial.
//! - Limites: um cartão por janela (5 horas, semana…), com o que resta em número grande, a barra do que resta, a marca
//!   do ritmo uniforme e quando volta, como no `UsageLimitsPooled` do T3.
//!
//! Até a v0.2.0 a aba era uma pilha de textos ("O que o Rizoma fez", conta, modelo, esforço, cartões de assinatura,
//! bots do OpenBot, runtimes e ferramentas instaladas), cada bloco com uma frase explicando de onde veio o dado.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/usage/UsagePage.tsx,
//! UsageLimits.tsx, UsageLimitsPooled.tsx, UsageProviderChart.tsx, UsageShareBar.tsx, usageProviders.ts).

use super::pagina::{Migalha, apoio, botao_do_cabecalho, botao_texto, migalha, secao, segmentado};
use super::*;
use crate::ledger::{Prices, Row, Tokens};
use crate::t3::limits::{self as lim, Window as Janela};
use std::collections::{BTreeMap, HashSet};

/// O que a página mostra.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::desktop) enum Metrica {
    Custo,
    Tokens,
    Limites,
}

const METRICAS: [(Metrica, &str); 3] = [(Metrica::Custo, "Custo"), (Metrica::Tokens, "Tokens"), (Metrica::Limites, "Limites")];
/// Os períodos da página, como índices de `extras::PERIODS` (sem o de 24 h: o histórico é por dia).
const PERIODOS: [(usize, &str); 3] = [(1, "7 dias"), (2, "30 dias"), (3, "90 dias")];

/// Como cada provedor aparece (`PROVIDER_PRESENTATION` do T3).
pub(in crate::desktop) struct Provedor {
    pub nome: &'static str,
    pub cor: Color32,
    pub logo: crate::ecosystem::Logo,
}

pub(in crate::desktop) fn provedor(id: &str) -> Provedor {
    use crate::ecosystem::Logo;
    match id {
        "claude" => Provedor { nome: "Claude Code", cor: Color32::from_rgb(0xd9, 0x77, 0x57), logo: Logo::Claude },
        "codex" => Provedor { nome: "Codex", cor: mix(c_paper(), c_ink(), 0.78), logo: Logo::OpenAi },
        "grok" => Provedor { nome: "Grok", cor: mix(c_paper(), c_ink(), 0.72), logo: Logo::GrokBot },
        "opencode" => Provedor { nome: "OpenCode", cor: Color32::from_rgb(0x5b, 0x9b, 0xbd), logo: Logo::OpenCode },
        "antigravity" => Provedor { nome: "Antigravity", cor: Color32::from_rgb(0x8c, 0x7b, 0xd1), logo: Logo::Antigravity },
        _ => Provedor { nome: "Outro", cor: Color32::from_rgb(0x8b, 0x8b, 0x8b), logo: Logo::Initial('?') },
    }
}

/// A ordem fixa dos provedores (a do T3), para as cores e as legendas não trocarem de lugar.
const ORDEM: [&str; 5] = ["codex", "claude", "grok", "opencode", "antigravity"];

fn posicao(id: &str) -> usize {
    ORDEM.iter().position(|p| *p == id).unwrap_or(ORDEM.len())
}

/// O uso de um provedor no período.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::desktop) struct UsoProvedor {
    pub id: String,
    pub tokens: Tokens,
    pub custo: f64,
}

/// Um modelo na tabela do detalhamento.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::desktop) struct UsoModelo {
    pub modelo: String,
    pub provedor: String,
    pub tokens: Tokens,
    /// `None`: o modelo não tem preço na tabela.
    pub custo: Option<f64>,
}

/// O período inteiro, já somado: é o que a página desenha.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::desktop) struct Resumo {
    pub total: Tokens,
    pub custo: f64,
    /// Tokens de modelos sem preço (ficam fora do custo).
    pub sem_preco: u64,
    pub economia_do_cache: f64,
    /// Na ordem fixa dos provedores; só os que tiveram uso.
    pub provedores: Vec<UsoProvedor>,
    /// Todos os dias do período, do mais antigo ao de hoje, mesmo os vazios: (dia, [(provedor, tokens, custo)]).
    pub dias: Vec<(String, Vec<(String, u64, f64)>)>,
    /// Do maior para o menor em tokens.
    pub modelos: Vec<UsoModelo>,
}

/// Soma as linhas do histórico de `dias` dias até `hoje` (inclusive), numa máquina (`host` vazio = todas), sem os
/// provedores `ocultos`. Puro: a página e os testes chamam igual.
pub(in crate::desktop) fn resumir(rows: &[Row], hoje: &str, dias: i64, host: &str, ocultos: &HashSet<String>, precos: &Prices) -> Resumo {
    let dias = dias.max(1);
    let desde = crate::ledger::day_minus(hoje, dias - 1);
    let mut por_dia: BTreeMap<String, BTreeMap<String, (u64, f64)>> = BTreeMap::new();
    let mut provedores: BTreeMap<String, UsoProvedor> = BTreeMap::new();
    let mut modelos: BTreeMap<(String, String), Tokens> = BTreeMap::new();
    let mut r = Resumo::default();
    for row in rows {
        if row.day.as_str() < desde.as_str() || row.day.as_str() > hoje || (!host.is_empty() && row.host != host) || ocultos.contains(&row.provider) {
            continue;
        }
        let custo = precos.cost(&row.model, &row.tokens);
        let valor = custo.unwrap_or(0.0);
        if custo.is_none() {
            r.sem_preco += row.tokens.total();
        }
        r.economia_do_cache += precos.cache_savings(&row.model, &row.tokens).unwrap_or(0.0);
        r.total.add(&row.tokens);
        r.custo += valor;
        let p = provedores.entry(row.provider.clone()).or_insert_with(|| UsoProvedor { id: row.provider.clone(), ..Default::default() });
        p.tokens.add(&row.tokens);
        p.custo += valor;
        let d = por_dia.entry(row.day.clone()).or_default().entry(row.provider.clone()).or_default();
        d.0 += row.tokens.total();
        d.1 += valor;
        modelos.entry((row.model.clone(), row.provider.clone())).or_default().add(&row.tokens);
    }
    let mut lista: Vec<UsoProvedor> = provedores.into_values().filter(|p| p.tokens.total() > 0 || p.custo > 0.0).collect();
    lista.sort_by_key(|p| (posicao(&p.id), p.id.clone()));
    r.provedores = lista;
    r.dias = (0..dias)
        .rev()
        .map(|k| {
            let dia = crate::ledger::day_minus(hoje, k);
            let mut valores: Vec<(String, u64, f64)> = por_dia.remove(&dia).unwrap_or_default().into_iter().map(|(p, (t, c))| (p, t, c)).collect();
            valores.sort_by_key(|(p, _, _)| posicao(p));
            (dia, valores)
        })
        .collect();
    let mut ms: Vec<UsoModelo> = modelos.into_iter().map(|((modelo, provedor), tokens)| UsoModelo { custo: precos.cost(&modelo, &tokens), modelo, provedor, tokens }).collect();
    ms.sort_by(|a, b| b.tokens.total().cmp(&a.tokens.total()).then(a.modelo.cmp(&b.modelo)));
    r.modelos = ms;
    r
}

/// `25/11` a partir de `2026-11-25`.
pub(in crate::desktop) fn dia_curto(dia: &str) -> String {
    let partes: Vec<&str> = dia.split('-').collect();
    match partes.as_slice() {
        [_, m, d] => format!("{d}/{m}"),
        _ => dia.to_owned(),
    }
}

/// `12%` (fração de 0 a 1).
fn pct(fracao: f64) -> String {
    format!("{:.0}%", (fracao * 100.0).clamp(0.0, 100.0))
}

/// O "dd/mm/aaaa hh:mm" local que o leitor do Codex grava, em segundos Unix (para o "volta em").
pub(in crate::desktop) fn instante_local(texto: &str) -> Option<i64> {
    let (data, hora) = texto.trim().split_once(' ')?;
    let mut d = data.split('/');
    let (dia, mes, ano) = (d.next()?, d.next()?, d.next()?);
    let offset = crate::ledger::local_offset_secs();
    let sinal = if offset < 0 { '-' } else { '+' };
    let o = offset.abs();
    let rfc = format!("{ano}-{mes:0>2}-{dia:0>2}T{hora}:00{sinal}{:02}:{:02}", o / 3600, o % 3600 / 60);
    crate::ledger::parse_rfc3339(&rfc).map(|ms| ms / 1000)
}

/// Uma janela de limite pronta para desenhar.
struct Cartao {
    rotulo: String,
    janela: Janela,
}

fn chave_metrica() -> egui::Id {
    egui::Id::new("uso-metrica")
}
fn chave_ocultos() -> egui::Id {
    egui::Id::new("uso-provedores-ocultos")
}

impl Desktop {
    fn uso_metrica(&self, ctx: &egui::Context) -> Metrica {
        let i: usize = ctx.data_mut(|d| *d.get_persisted_mut_or_insert_with(chave_metrica(), || 2usize));
        METRICAS.get(i).map(|(m, _)| *m).unwrap_or(Metrica::Limites)
    }

    fn uso_ocultos(&self, ctx: &egui::Context) -> HashSet<String> {
        ctx.data_mut(|d| d.get_persisted::<Vec<String>>(chave_ocultos())).unwrap_or_default().into_iter().collect()
    }

    /// Os provedores que a página conhece agora (com histórico ou com limite lido).
    fn uso_provedores_conhecidos(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.ex.linhas().iter().map(|r| r.provider.clone()).collect();
        ids.push("claude".into());
        if self.fontes.as_ref().is_some_and(|f| f.subs.codex.is_some()) || self.codex_live.is_some() {
            ids.push("codex".into());
        }
        ids.sort_by_key(|p| (posicao(p), p.clone()));
        ids.dedup();
        ids
    }

    fn uso_reler(&mut self, ctx: &egui::Context) {
        self.fontes_wanted = true;
        self.fontes_last = -100.0;
        self.usage_force = true;
        for conta in self.ag.accounts.clone() {
            self.refresh_claude(ctx, &conta);
        }
        self.refresh_history(ctx, true);
    }

    fn uso_relendo(&self) -> bool {
        self.ex.lendo() || self.fontes_rx.is_some() || self.codex_rx.is_some() || self.ag.accounts.iter().any(|a| self.ag.lendo_conta(&format!("claude:{}", a.id)))
    }

    /// A barra da página Uso.
    pub(in crate::desktop) fn uso_cabecalho(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let metrica = self.uso_metrica(&ctx);
        let ocultos = self.uso_ocultos(&ctx);
        let conhecidos = self.uso_provedores_conhecidos();
        let visiveis = conhecidos.iter().filter(|p| !ocultos.contains(*p)).count();
        let maquina = if self.ex.host.is_empty() { "Todas as máquinas".to_owned() } else { self.ex.host.clone() };
        let provedores = match visiveis {
            1 => "1 provedor".to_owned(),
            n => format!("{n} provedores"),
        };
        let menus = migalha(ui, &[Migalha::Texto("Uso"), Migalha::Menu(&maquina), Migalha::Menu(&provedores)]);
        if let [m_maquina, m_provedores] = menus.as_slice() {
            let mut hosts: Vec<String> = self.ex.linhas().iter().map(|r| r.host.clone()).filter(|h| !h.is_empty()).collect();
            hosts.sort();
            hosts.dedup();
            egui::Popup::menu(m_maquina).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                ui.set_min_width(200.0);
                if ui.selectable_label(self.ex.host.is_empty(), "Todas as máquinas").clicked() {
                    self.ex.host.clear();
                    ui.close();
                }
                for host in &hosts {
                    if ui.selectable_label(&self.ex.host == host, host).clicked() {
                        self.ex.host = host.clone();
                        ui.close();
                    }
                }
            });
            egui::Popup::menu(m_provedores).align(egui::RectAlign::BOTTOM_START).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(200.0);
                let mut lista = ocultos.clone();
                for id in &conhecidos {
                    let mut ligado = !lista.contains(id);
                    if ui.checkbox(&mut ligado, provedor(id).nome).changed() {
                        if ligado {
                            lista.remove(id);
                        } else {
                            lista.insert(id.clone());
                        }
                    }
                }
                if lista != ocultos {
                    let v: Vec<String> = lista.into_iter().collect();
                    ui.ctx().data_mut(|d| d.insert_persisted(chave_ocultos(), v));
                }
            });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if botao_do_cabecalho(ui, Icon::Refresh, if metrica == Metrica::Limites { "Reler os limites" } else { "Reler o uso" }, self.uso_relendo()).clicked() {
                self.uso_reler(&ctx);
            }
            ui.add_space(espaco::XS);
            // Da direita para a esquerda: reler, a métrica e, antes dela, o período (que some em Limites, porque limite
            // é sempre "agora"; a métrica não sai do lugar).
            let rotulos: Vec<&str> = METRICAS.iter().map(|(_, r)| *r).collect();
            let atual = METRICAS.iter().position(|(m, _)| *m == metrica).unwrap_or(2);
            if let Some(novo) = segmentado(ui, "uso-metrica", &rotulos, atual) {
                ui.ctx().data_mut(|d| d.insert_persisted(chave_metrica(), novo));
            }
            if metrica != Metrica::Limites {
                ui.add_space(espaco::S);
                let atual = PERIODOS.iter().position(|(i, _)| *i == self.ex.period).unwrap_or(0);
                let rotulos: Vec<&str> = PERIODOS.iter().map(|(_, r)| *r).collect();
                if let Some(novo) = segmentado(ui, "uso-periodo", &rotulos, atual) {
                    self.ex.period = PERIODOS[novo].0;
                }
            }
        });
    }

    /// O corpo da página Uso (dentro da rolagem).
    pub(in crate::desktop) fn uso_corpo(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.refresh_history(&ctx, false);
        let metrica = self.uso_metrica(&ctx);
        content(ui, |ui| {
            ui.spacing_mut().item_spacing.y = espaco::XS;
            match metrica {
                Metrica::Limites => self.uso_limites(ui),
                Metrica::Custo | Metrica::Tokens => self.uso_visao_geral(ui, metrica),
            }
        });
    }

    // -----------------------------------------------------------------------------------------------------------------
    // Custo e Tokens
    // -----------------------------------------------------------------------------------------------------------------

    fn uso_visao_geral(&mut self, ui: &mut Ui, metrica: Metrica) {
        let ctx = ui.ctx().clone();
        if self.ex.linhas().is_empty() {
            ui.add_space(espaco::XXL);
            ui.vertical_centered(|ui| {
                if self.ex.lendo() {
                    ui.spinner();
                    apoio(ui, "Lendo as transcrições do Claude Code e do Codex…");
                } else {
                    apoio(ui, "Ainda não há uso registrado neste computador.");
                }
            });
            return;
        }
        let dias = extras::PERIODS[self.ex.period.min(extras::PERIODS.len() - 1)].0;
        let hoje = crate::ledger::local_day(crate::threads::now_ms() as i64, crate::ledger::local_offset_secs());
        let ocultos = self.uso_ocultos(&ctx);
        let r = resumir(self.ex.linhas(), &hoje, dias, &self.ex.host, &ocultos, self.ex.precos());
        let custo = metrica == Metrica::Custo;
        let valor_de = |tokens: u64, c: f64| if custo { fontes::money(c) } else { fontes::human_tokens(tokens) };
        let pedidos = r.total.requests;

        // Número grande + provedores | gráfico por dia (lado a lado na janela larga).
        let largo = ui.available_width() >= 820.0;
        let esquerda = |this: &mut Self, ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = espaco::XS;
            ui.label(RichText::new(valor_de(r.total.total(), r.custo)).font(font(36.0, "dm-bold")).color(c_ink()));
            let mut linha = format!("{} pedidos", extras::int_br(pedidos));
            if custo {
                linha.push_str(" · estimativa a preço de API");
            }
            let resposta = apoio(ui, linha);
            if custo && r.sem_preco > 0 {
                resposta.on_hover_text(format!("{} tokens de modelos sem preço na tabela ficaram fora do custo.", fontes::human_tokens(r.sem_preco)));
            }
            ui.add_space(espaco::L);
            let mut ordem = r.provedores.clone();
            ordem.sort_by(|a, b| if custo { b.custo.total_cmp(&a.custo) } else { b.tokens.total().cmp(&a.tokens.total()) });
            for p in &ordem {
                let info = provedor(&p.id);
                let fatia = if custo { if r.custo > 0.0 { p.custo / r.custo } else { 0.0 } } else if r.total.total() > 0 { p.tokens.total() as f64 / r.total.total() as f64 } else { 0.0 };
                let largura = ui.available_width();
                let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 22.0), Sense::hover());
                let rotulo_acessivel = format!("{} · {}", info.nome, valor_de(p.tokens.total(), p.custo));
                resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_acessivel));
                let pintor = ui.painter();
                pintor.circle_filled(pos2(linha.left() + 4.0, linha.center().y), 4.0, info.cor);
                icones::logo(pintor, &this.logos, info.logo, Rect::from_center_size(pos2(linha.left() + 20.0, linha.center().y), Vec2::splat(icone::PADRAO)), 1.0);
                pintor.text(pos2(linha.left() + 34.0, linha.center().y), Align2::LEFT_CENTER, info.nome, font(tipo::CORPO, "dm"), c_ink());
                pintor.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, valor_de(p.tokens.total(), p.custo), font(tipo::CORPO, "dm-bold"), c_ink());
                let detalhe = if custo {
                    format!("{} do custo · {} tokens · {} pedidos", pct(fatia), fontes::human_tokens(p.tokens.total()), extras::int_br(p.tokens.requests))
                } else {
                    format!("{} dos tokens · {} · {} pedidos", pct(fatia), fontes::money(p.custo), extras::int_br(p.tokens.requests))
                };
                apoio(ui, detalhe);
                ui.add_space(espaco::S);
            }
        };
        let direita = |this: &mut Self, ui: &mut Ui| {
            secao(ui, if custo { "Custo por dia" } else { "Tokens processados por dia" });
            ui.add_space(espaco::S);
            this.uso_grafico(ui, &r, custo);
        };
        if largo {
            let total = ui.available_width();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = espaco::XL;
                ui.allocate_ui_with_layout(vec2(288.0, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(288.0);
                    esquerda(self, ui)
                });
                ui.allocate_ui_with_layout(vec2(total - 288.0 - espaco::XL, 0.0), Layout::top_down(Align::Min), |ui| direita(self, ui));
            });
        } else {
            esquerda(self, ui);
            ui.add_space(espaco::L);
            direita(self, ui);
        }

        // Totais (`Metric`): rótulo cinza, número em negrito.
        ui.add_space(espaco::XL);
        secao(ui, "Totais");
        ui.add_space(espaco::S);
        let totais = [
            ("Tokens processados", fontes::human_tokens(r.total.total())),
            ("Entrada do cache", fontes::human_tokens(r.total.cache_read)),
            ("Entrada sem cache", fontes::human_tokens(r.total.uncached + r.total.cache_write)),
            ("Saída", fontes::human_tokens(r.total.output)),
            ("Economia do cache", fontes::money(r.economia_do_cache)),
        ];
        let colunas = if ui.available_width() >= 640.0 { 5 } else { 2 };
        egui::Grid::new("uso-totais").num_columns(colunas).spacing(vec2(espaco::XL, espaco::L)).min_col_width((ui.available_width() - espaco::XL * (colunas as f32 - 1.0)) / colunas as f32).show(ui, |ui| {
            for (i, (rotulo, valor)) in totais.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = espaco::XXS;
                    apoio(ui, *rotulo);
                    ui.label(RichText::new(valor).font(font(tipo::TITULO_SECAO, "dm-bold")).color(c_ink()));
                });
                if (i + 1) % colunas == 0 {
                    ui.end_row();
                }
            }
        });

        // Tokens por tipo (`UsageShareBar`).
        if r.total.total() > 0 {
            ui.add_space(espaco::XL);
            let partes = [
                ("Leitura do cache", r.total.cache_read, mix(c_paper(), c_ink(), 0.35)),
                ("Entrada sem cache", r.total.uncached, mix(c_paper(), c_ink(), 0.6)),
                ("Escrita no cache", r.total.cache_write, Color32::from_rgb(0xd9, 0x77, 0x57)),
                ("Saída", r.total.output, c_ink()),
            ];
            barra_de_fatias(ui, "Tokens por tipo", &partes);
        }

        // Detalhamento por modelo (a tabela do T3).
        ui.add_space(espaco::XL);
        secao(ui, "Por modelo");
        ui.add_space(espaco::S);
        self.uso_tabela_modelos(ui, &r, custo);
    }

    /// O gráfico por dia, barras empilhadas por provedor (`UsageProviderChart`). Passar o mouse mostra o dia.
    fn uso_grafico(&self, ui: &mut Ui, r: &Resumo, custo: bool) {
        let largura = ui.available_width();
        let altura = 224.0;
        let (area, resposta) = ui.allocate_exact_size(vec2(largura, altura + 22.0), Sense::hover());
        let eixo = 56.0;
        let grafico = Rect::from_min_max(pos2(area.left() + eixo, area.top() + 6.0), pos2(area.right(), area.top() + altura));
        let valor = |(_, t, c): &(String, u64, f64)| if custo { *c } else { *t as f64 };
        let maximo = r.dias.iter().map(|(_, v)| v.iter().map(valor).sum::<f64>()).fold(0.0_f64, f64::max).max(if custo { 0.01 } else { 1.0 });
        let teto = escala_bonita(maximo);
        let divisoes = divisoes_do_eixo(teto);
        let pintor = ui.painter();
        for k in 0..=divisoes {
            let f = k as f32 / divisoes as f32;
            let y = grafico.bottom() - grafico.height() * f;
            pintor.line_segment([pos2(grafico.left(), y), pos2(grafico.right(), y)], Stroke::new(1.0_f32, c_line().gamma_multiply(if k == 0 { 1.0 } else { 0.5 })));
            let v = teto * f as f64;
            let rotulo = if custo { fontes::money(v).replace(",00", "") } else { fontes::human_tokens(v as u64) };
            pintor.text(pos2(grafico.left() - espaco::S, y), Align2::RIGHT_CENTER, rotulo, font(tipo::META, "dm"), c_muted());
        }
        let n = r.dias.len().max(1);
        let passo = grafico.width() / n as f32;
        let barra = (passo * 0.7).clamp(2.0, 28.0);
        let mut sob_o_mouse = None;
        let ponteiro = resposta.hover_pos();
        for (i, (dia, valores)) in r.dias.iter().enumerate() {
            let cx = grafico.left() + passo * (i as f32 + 0.5);
            let coluna = Rect::from_min_max(pos2(cx - passo / 2.0, grafico.top()), pos2(cx + passo / 2.0, grafico.bottom()));
            let destaque = ponteiro.is_some_and(|p| coluna.x_range().contains(p.x));
            if destaque {
                pintor.rect_filled(coluna, raio::SELO, camada(estado::HOVER, 1.0));
                sob_o_mouse = Some(i);
            }
            let mut y = grafico.bottom();
            for v in valores {
                let h = (valor(v) / teto) as f32 * grafico.height();
                if h <= 0.0 {
                    continue;
                }
                let seg = Rect::from_min_max(pos2(cx - barra / 2.0, y - h), pos2(cx + barra / 2.0, y));
                pintor.rect_filled(seg, 2, provedor(&v.0).cor);
                y -= h;
            }
            // Rótulos do eixo de baixo: o primeiro, o último e uns poucos no meio.
            let cada = (n / 6).max(1);
            if i == 0 || i == n - 1 || (i % cada == 0 && n - 1 - i >= cada / 2) {
                pintor.text(pos2(cx, grafico.bottom() + 6.0), Align2::CENTER_TOP, dia_curto(dia), font(tipo::META, "dm"), c_muted());
            }
        }
        if let Some(i) = sob_o_mouse {
            let (dia, valores) = &r.dias[i];
            resposta.on_hover_ui_at_pointer(|ui| {
                ui.label(bold(dia_curto(dia), tipo::CONTROLE, c_ink()));
                if valores.is_empty() {
                    apoio(ui, "Sem uso");
                }
                for v in valores {
                    ui.horizontal(|ui| {
                        let (p, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().rect_filled(p.shrink(1.0), 2, provedor(&v.0).cor);
                        ui.label(RichText::new(provedor(&v.0).nome).size(tipo::SECUNDARIO).color(c_muted()));
                        ui.label(RichText::new(if custo { fontes::money(v.2) } else { fontes::human_tokens(v.1) }).size(tipo::SECUNDARIO).color(c_ink()));
                    });
                }
            });
        }
    }

    fn uso_tabela_modelos(&self, ui: &mut Ui, r: &Resumo, custo: bool) {
        let largura = ui.available_width();
        let colunas = [largura - 360.0, 110.0, 110.0, 110.0];
        let cabeca = ["Modelo", "Tokens", "Pedidos", "Custo"];
        let (linha, _) = ui.allocate_exact_size(vec2(largura, 30.0), Sense::hover());
        let mut x = linha.left();
        for (i, (titulo, w)) in cabeca.iter().zip(colunas).enumerate() {
            let (pos, alinhar) = if i == 0 { (pos2(x + 50.0, linha.center().y), Align2::LEFT_CENTER) } else { (pos2(x + w, linha.center().y), Align2::RIGHT_CENTER) };
            ui.painter().text(pos, alinhar, *titulo, font(tipo::META, "dm"), c_muted());
            x += w;
        }
        ui.painter().line_segment([pos2(linha.left(), linha.bottom()), pos2(linha.right(), linha.bottom())], Stroke::new(1.0_f32, c_line()));
        if r.modelos.is_empty() {
            ui.add_space(espaco::L);
            ui.vertical_centered(|ui| apoio(ui, "Sem uso no período."));
            return;
        }
        let pico = r.modelos.iter().map(|m| if custo { m.custo.unwrap_or(0.0) } else { m.tokens.total() as f64 }).fold(0.0_f64, f64::max).max(f64::MIN_POSITIVE);
        for (n, m) in r.modelos.iter().take(24).enumerate() {
            let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 40.0), Sense::hover());
            let rotulo_acessivel = format!(
                "{} · {} · {}",
                extras::model_name(&m.modelo),
                fontes::human_tokens(m.tokens.total()),
                m.custo.map(fontes::money).unwrap_or_else(|| "sem preço".into())
            );
            resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_acessivel));
            let pintor = ui.painter();
            if resposta.hovered() {
                pintor.rect_filled(linha, raio::LINHA, camada(estado::HOVER, 1.0));
            }
            pintor.line_segment([pos2(linha.left(), linha.bottom()), pos2(linha.right(), linha.bottom())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.5)));
            pintor.text(pos2(linha.left() + 8.0, linha.center().y), Align2::LEFT_CENTER, (n + 1).to_string(), font(tipo::META, "dm"), c_muted());
            let info = provedor(&m.provedor);
            icones::logo(pintor, &self.logos, info.logo, Rect::from_center_size(pos2(linha.left() + 36.0, linha.center().y - 4.0), Vec2::splat(icone::PEQUENO)), 1.0);
            let nome = extras::model_name(&m.modelo);
            let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.left() + colunas[0] - 8.0, linha.bottom())));
            clip.text(pos2(linha.left() + 50.0, linha.center().y - 4.0), Align2::LEFT_CENTER, nome, font(tipo::CORPO, "dm"), c_ink());
            // A fatia do modelo, num fio de 2 px embaixo do nome (`h-0.5 max-w-48`).
            let fatia = (if custo { m.custo.unwrap_or(0.0) } else { m.tokens.total() as f64 } / pico) as f32;
            let fio = Rect::from_min_size(pos2(linha.left() + 50.0, linha.center().y + 8.0), vec2(192.0 * fatia.clamp(0.0, 1.0), 2.0));
            pintor.rect_filled(fio, 1, info.cor);
            let mut x = linha.left() + colunas[0];
            let valores = [fontes::human_tokens(m.tokens.total()), extras::int_br(m.tokens.requests), m.custo.map(fontes::money).unwrap_or_else(|| "sem preço".into())];
            for (i, v) in valores.iter().enumerate() {
                x += colunas[i + 1];
                pintor.text(pos2(x, linha.center().y), Align2::RIGHT_CENTER, v, font(tipo::CONTROLE, "dm"), if i == 0 { c_ink() } else { c_muted() });
            }
        }
    }

    // -----------------------------------------------------------------------------------------------------------------
    // Limites
    // -----------------------------------------------------------------------------------------------------------------

    fn uso_limites(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let ocultos = self.uso_ocultos(&ctx);
        let mut algum = false;

        if !ocultos.contains("claude") {
            let contas = self.ag.accounts.clone();
            let mut grupos: Vec<(String, Vec<Cartao>)> = Vec::new();
            for conta in &contas {
                let chave = format!("claude:{}", conta.id);
                let janelas = self.ag.janelas_da_conta(&chave).to_vec();
                if janelas.is_empty() && !self.ag.lendo_conta(&chave) && self.ag.conta_lida_em(&chave).is_none() {
                    // Nunca lida: pede uma vez (sem gastar cota: `/usage`).
                    self.refresh_claude(&ctx, conta);
                }
                let cartoes = janelas.into_iter().map(|j| Cartao { rotulo: rotulo_da_janela(&j), janela: j }).collect();
                grupos.push((conta.name.clone(), cartoes));
            }
            let com_dado = grupos.iter().any(|(_, c)| !c.is_empty());
            let desktop: Vec<Cartao> = self
                .fontes
                .as_ref()
                .and_then(|f| f.subs.desktop.clone())
                .map(|d| {
                    [(d.five, "5 horas", 300), (d.week, "Semana", 10_080)]
                        .into_iter()
                        .filter_map(|(w, nome, min)| w.map(|w| Cartao { rotulo: format!("Claude Desktop · {nome}"), janela: Janela { id: nome.into(), label: nome.into(), used: w.pct, resets_at: instante_local(&w.resets), minutes: Some(min) } }))
                        .collect()
                })
                .unwrap_or_default();
            if com_dado || !desktop.is_empty() {
                algum = true;
                cabecalho_de_provedor(ui, &self.logos, "claude");
                let varias = grupos.len() > 1;
                for (nome, cartoes) in grupos {
                    for c in cartoes {
                        let rotulo = if varias { format!("{nome} · {}", c.rotulo) } else { c.rotulo };
                        cartao_de_limite(ui, &rotulo, &c.janela, provedor("claude").cor, agora);
                    }
                }
                for c in desktop {
                    cartao_de_limite(ui, &c.rotulo, &c.janela, provedor("claude").cor, agora);
                }
                ui.add_space(espaco::L);
            }
        }

        if !ocultos.contains("codex")
            && let Some(codex) = self.codex_live.clone().or_else(|| self.fontes.as_ref().and_then(|f| f.subs.codex.clone()))
        {
            let cartoes: Vec<Cartao> = [codex.primary, codex.secondary]
                .into_iter()
                .flatten()
                .map(|w| {
                    let nome = rotulo_de_minutos(w.minutes);
                    Cartao { rotulo: nome.clone(), janela: Janela { id: nome.clone(), label: nome, used: w.pct, resets_at: instante_local(&w.resets), minutes: w.minutes } }
                })
                .collect();
            if !cartoes.is_empty() {
                algum = true;
                cabecalho_de_provedor(ui, &self.logos, "codex");
                for c in cartoes {
                    cartao_de_limite(ui, &c.rotulo, &c.janela, provedor("codex").cor, agora);
                }
                if !codex.credits.is_empty() {
                    apoio(ui, format!("Créditos: {}", codex.credits));
                }
                ui.add_space(espaco::L);
            }
        }

        let grok_plano = self.fontes.as_ref().and_then(|f| f.subs.grok.as_ref()).map(|g| g.plan.clone());
        let grok_uso = self.grok_uso.clone().filter(|u| u.sessoes > 0);
        if !ocultos.contains("grok") && (grok_plano.is_some() || grok_uso.is_some()) {
            algum = true;
            cabecalho_de_provedor(ui, &self.logos, "grok");
            let mut linha = match grok_plano.filter(|p| !p.is_empty()) {
                Some(p) => format!("Plano {p} · o Grok não informa limite"),
                None => "O Grok não informa limite".to_owned(),
            };
            if let Some(u) = grok_uso {
                linha.push_str(&format!(
                    " · 30 dias: {} de entrada · {} de saída · {} mensagens em {} sessões",
                    fontes::human_tokens(u.entrada),
                    fontes::human_tokens(u.saida),
                    u.mensagens,
                    u.sessoes
                ));
            }
            apoio(ui, linha);
            ui.add_space(espaco::L);
        }

        if !algum {
            ui.add_space(espaco::XXL);
            ui.vertical_centered(|ui| {
                if self.uso_relendo() {
                    ui.spinner();
                    apoio(ui, "Lendo os limites das contas…");
                } else {
                    apoio(ui, "Nenhum limite lido ainda.");
                    ui.add_space(espaco::S);
                    if botao_texto(ui, Some(Icon::Refresh), "Ler agora", false).clicked() {
                        self.uso_reler(&ctx);
                    }
                }
            });
        }
    }
}

/// O nome de uma janela do Claude como no T3 ("5 horas", "Semana", "Semana · Fable").
fn rotulo_da_janela(j: &Janela) -> String {
    let base = rotulo_de_minutos(j.minutes);
    match j.id.as_str() {
        "five_hour" | "session" | "seven_day" | "week" | "" => base,
        _ if !j.label.is_empty() && j.label != base => {
            // `seven_day_fable` → "Semana · Fable"
            let extra = j.id.rsplit('_').next().unwrap_or("");
            let mut c = extra.chars();
            match c.next() {
                Some(p) => format!("{base} · {}{}", p.to_uppercase(), c.as_str()),
                None => j.label.clone(),
            }
        }
        _ => base,
    }
}

fn rotulo_de_minutos(minutos: Option<u32>) -> String {
    match minutos {
        Some(300) => "5 horas".into(),
        Some(10_080) => "Semana".into(),
        Some(m) if m % 1440 == 0 => format!("{} dias", m / 1440),
        Some(m) if m % 60 == 0 => format!("{} horas", m / 60),
        Some(m) => format!("{m} min"),
        None => "Janela".into(),
    }
}

/// `h2` do provedor: logo e nome.
fn cabecalho_de_provedor(ui: &mut Ui, logos: &crate::ecosystem::Logos, id: &str) {
    let info = provedor(id);
    let (linha, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    icones::logo(ui.painter(), logos, info.logo, Rect::from_center_size(pos2(linha.left() + 9.0, linha.center().y), Vec2::splat(icone::PADRAO + 2.0)), 1.0);
    ui.painter().text(pos2(linha.left() + 28.0, linha.center().y), Align2::LEFT_CENTER, info.nome, font(tipo::CORPO, "dm-bold"), c_ink());
    ui.add_space(espaco::XXS);
}

/// Uma janela de limite numa linha, como o `LimitWindows` do T3 (`grid-cols-[11rem_1fr_7rem]`): à esquerda o nome em
/// cinza e o "96% restante" encostado na coluna; no meio a barra fina do que resta, com o corte da marca do ritmo
/// uniforme; à direita o ícone do ritmo e quando volta. Sem cartão, sem número gigante: o Bernardo achou os cartões
/// "AI slop". Passar o mouse na linha explica a barra.
pub(in crate::desktop) fn cartao_de_limite(ui: &mut Ui, rotulo: &str, janela: &Janela, cor: Color32, agora: i64) {
    let largura = ui.available_width();
    let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 28.0), Sense::hover());
    let rotulo_acessivel = format!("{rotulo}: {}% restante", lim::remaining(janela));
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_acessivel));
    let pintor = ui.painter();
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
    if hover > 0.0 {
        pintor.rect_filled(linha.expand2(vec2(6.0, 0.0)), raio::LINHA, camada(estado::HOVER, hover * 0.7));
    }
    let estreita = largura < 520.0;
    let col_a = if estreita { (largura * 0.5).min(220.0) } else { 280.0 };
    let col_c = if estreita { 64.0 } else { 120.0 };
    let folga = espaco::L;
    let resta = lim::remaining(janela);
    let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.left() + col_a - 96.0, linha.bottom())));
    clip.text(pos2(linha.left(), linha.center().y), Align2::LEFT_CENTER, rotulo, font(tipo::SECUNDARIO, "dm"), c_muted());
    pintor.text(pos2(linha.left() + col_a, linha.center().y), Align2::RIGHT_CENTER, format!("{resta}% restante"), font(tipo::SECUNDARIO, "dm-bold"), c_ink());
    // A barra: trilho de 8 px, o que resta na cor do provedor.
    let barra = Rect::from_min_max(pos2(linha.left() + col_a + folga, linha.center().y - 4.0), pos2(linha.right() - col_c - folga, linha.center().y + 4.0));
    pintor.rect_filled(barra, 4, mix(c_paper(), c_ink(), 0.1));
    if resta > 0 {
        let w = (barra.width() * resta as f32 / 100.0).max(4.0);
        pintor.rect_filled(Rect::from_min_size(barra.min, vec2(w, barra.height())), 4, cor);
    }
    if let Some(passou) = lim::pace_mark(janela, agora) {
        let x = (barra.left() + barra.width() * (100.0 - passou.min(100) as f32) / 100.0).clamp(barra.left() + 3.0, barra.right() - 3.0);
        pintor.rect_filled(Rect::from_min_max(pos2(x - 3.0, barra.top() - 1.0), pos2(x + 3.0, barra.bottom() + 1.0)), 0, c_paper());
        pintor.rect_filled(Rect::from_min_max(pos2(x - 1.0, barra.top() - 4.0), pos2(x + 1.0, barra.bottom() + 4.0)), 1, c_ink());
    }
    let volta = lim::resets_in(janela, agora).map(|v| v.replace("Redefine em ", ""));
    if let Some(volta) = &volta {
        pintor.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, volta, font(tipo::SECUNDARIO, "dm"), c_muted());
    }
    if let Some(ritmo) = lim::pace(janela, agora) {
        let largura_volta = volta.as_ref().map(|v| pintor.layout_no_wrap(v.clone(), font(tipo::SECUNDARIO, "dm"), c_muted()).size().x).unwrap_or(0.0);
        icone_de_ritmo(pintor, pos2(linha.right() - largura_volta - 14.0, linha.center().y), ritmo, c_muted());
    }
    resposta.on_hover_ui(|ui| {
        let mut texto = format!("{resta}% restante");
        if let Some(passou) = lim::pace_mark(janela, agora) {
            texto.push_str(&format!(" · {}% da janela pela frente", 100 - passou.min(100)));
        }
        ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink()));
        if lim::pace_mark(janela, agora).is_some() {
            apoio(ui, "A linha marca onde estaria um gasto uniforme.");
        }
        if let Some(ritmo) = lim::pace(janela, agora) {
            apoio(ui, lim::pace_label(ritmo));
        }
        if let Some(volta) = lim::resets_in(janela, agora) {
            apoio(ui, volta);
        }
    });
    ui.add_space(espaco::XXS);
}

/// O ícone do ritmo (`TrendingUp`, `Gauge`, `TrendingDown` do T3), desenhado em traços.
fn icone_de_ritmo(pintor: &egui::Painter, centro: egui::Pos2, ritmo: lim::Pace, cor: Color32) {
    let s = Stroke::new(1.4_f32, cor);
    let (a, b) = (5.5_f32, 3.5_f32);
    match ritmo {
        lim::Pace::Ahead | lim::Pace::Under => {
            let sobe = ritmo == lim::Pace::Ahead;
            let dir = if sobe { -1.0 } else { 1.0 };
            let pontos = vec![
                pos2(centro.x - a, centro.y - dir * b),
                pos2(centro.x - 1.0, centro.y + dir * 0.5),
                pos2(centro.x + 1.0, centro.y - dir * 1.5),
                pos2(centro.x + a, centro.y + dir * b),
            ];
            pintor.add(egui::Shape::line(pontos, s));
            let ponta = pos2(centro.x + a, centro.y + dir * b);
            pintor.line_segment([ponta, pos2(ponta.x - 3.0, ponta.y)], s);
            pintor.line_segment([ponta, pos2(ponta.x, ponta.y - dir * 3.0)], s);
        }
        lim::Pace::On => {
            pintor.circle_stroke(centro, a, s);
            pintor.line_segment([centro, pos2(centro.x + 3.0, centro.y - 3.0)], s);
        }
    }
}

/// A barra de fatias com legenda (`UsageShareBar`).
fn barra_de_fatias(ui: &mut Ui, titulo: &str, partes: &[(&str, u64, Color32)]) {
    let total: u64 = partes.iter().map(|p| p.1).sum();
    if total == 0 {
        return;
    }
    secao(ui, titulo);
    ui.add_space(espaco::S);
    let largura = ui.available_width();
    let (barra, _) = ui.allocate_exact_size(vec2(largura, 8.0), Sense::hover());
    let visiveis: Vec<_> = partes.iter().filter(|p| p.1 > 0).collect();
    let folgas = 2.0 * (visiveis.len().saturating_sub(1)) as f32;
    let mut x = barra.left();
    for (i, (_, v, cor)) in visiveis.iter().enumerate() {
        let w = ((largura - folgas) * *v as f32 / total as f32).max(4.0);
        let r = Rect::from_min_size(pos2(x, barra.top()), vec2(w, barra.height()));
        let cantos = egui::CornerRadius { nw: if i == 0 { 4 } else { 1 }, sw: if i == 0 { 4 } else { 1 }, ne: if i + 1 == visiveis.len() { 4 } else { 1 }, se: if i + 1 == visiveis.len() { 4 } else { 1 } };
        ui.painter().rect_filled(r, cantos, *cor);
        x += w + 2.0;
    }
    ui.add_space(espaco::S);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        for (rotulo, v, cor) in visiveis {
            let (p, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().rect_filled(p.shrink(1.0), 2, *cor);
            ui.label(RichText::new(*rotulo).size(tipo::SECUNDARIO).color(c_muted()));
            ui.label(RichText::new(fontes::human_tokens(*v)).size(tipo::SECUNDARIO).color(c_ink()));
            ui.add_space(espaco::M);
        }
    });
}

/// Em quantas faixas dividir o eixo para os rótulos saírem redondos (500 → 5 de 100; 200 → 4 de 50; 250 → 5 de 50).
pub(in crate::desktop) fn divisoes_do_eixo(teto: f64) -> usize {
    if teto <= 0.0 {
        return 4;
    }
    let mantissa = teto / 10f64.powf(teto.log10().floor());
    if (mantissa - 2.0).abs() < 1e-6 { 4 } else { 5 }
}

/// O teto do eixo: 1, 2 ou 5 vezes uma potência de 10, logo acima do máximo.
pub(in crate::desktop) fn escala_bonita(maximo: f64) -> f64 {
    if maximo <= 0.0 {
        return 1.0;
    }
    let potencia = 10f64.powf(maximo.log10().floor());
    for m in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if m * potencia >= maximo {
            return m * potencia;
        }
    }
    10.0 * potencia
}

#[cfg(test)]
#[path = "../../tests/regression/uso-pagina-pilha-de-textos.rs"]
mod uso_pagina_pilha_de_textos;

impl Desktop {
    /// Escolhe a métrica da página Uso (0 Custo, 1 Tokens, 2 Limites), como o clique no segmentado.
    pub(in crate::desktop) fn escolher_metrica_do_uso(&mut self, ctx: &egui::Context, i: usize) {
        ctx.data_mut(|d| d.insert_persisted(chave_metrica(), i.min(METRICAS.len() - 1)));
    }
}
