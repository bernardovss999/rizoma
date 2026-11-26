//! v0.2.2: a página Uso no desenho do vídeo promocional (quadros q_063–075).
//!
//! - Barra da página: `Uso / Todas as máquinas ˅ / N provedores ˅`, o período (7, 30, 90 dias) e o botão de reler.
//! - O cartão "Uso" (ícone de medidor e título à esquerda, segmentado Custo/Tokens/Limites à direita):
//!   - Limites: uma linha por janela — "Claude Code · 5 horas" com "renova em 1h 12min" embaixo, a barra fina branca
//!     do que resta e a porcentagem à direita. Sem cor de provedor.
//!   - Tokens e Custo: o número grande com "tokens em 30 dias · lidos ao vivo, sem gastar cota" ao lado e o gráfico de
//!     linha branca com área, grade, guia tracejada e o balão branco do dia sob o mouse.
//! - Embaixo, em cartões do mesmo desenho, o que o T3 mostra a mais: provedores com a fatia de cada um, totais, a
//!   divisão por tipo de token e a tabela por modelo. Tudo do histórico local (`ledger.rs`: as transcrições do Claude
//!   Code e do Codex), sem credencial e sem gastar cota.
//!
//! Até a v0.2.1 era o `UsagePage` do T3 com as cores dos provedores (laranja do Claude nas barras) e o gráfico de
//! barras empilhadas; até a v0.2.0, uma pilha de textos.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/usage/UsagePage.tsx,
//! UsageLimits.tsx, UsageLimitsPooled.tsx, UsageProviderChart.tsx, UsageShareBar.tsx, usageProviders.ts).

use super::pagina::{Migalha, botao_do_cabecalho, migalha};
use super::visual::{self, Segmentos};
use super::*;
use crate::tema::c_visual;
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

/// Como cada provedor aparece (`PROVIDER_PRESENTATION` do T3). v0.2.2: sem cor própria — o vídeo é só preto, branco
/// e cinza (nada do laranja do Claude); o logo vai em cinza.
pub(in crate::desktop) struct Provedor {
    pub nome: &'static str,
    pub logo: crate::ecosystem::Logo,
}

pub(in crate::desktop) fn provedor(id: &str) -> Provedor {
    use crate::ecosystem::Logo;
    match id {
        "claude" => Provedor { nome: "Claude Code", logo: Logo::Claude },
        "codex" => Provedor { nome: "Codex", logo: Logo::OpenAi },
        "grok" => Provedor { nome: "Grok", logo: Logo::GrokBot },
        "opencode" => Provedor { nome: "OpenCode", logo: Logo::OpenCode },
        "antigravity" => Provedor { nome: "Antigravity", logo: Logo::Antigravity },
        _ => Provedor { nome: "Outro", logo: Logo::Initial('?') },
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
#[cfg_attr(not(test), allow(dead_code))]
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

    /// A barra da página Uso: a migalha, o período (só em Custo e Tokens: limite é sempre "agora") e reler. A métrica
    /// mudou para o cartão, como no vídeo.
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
            if metrica != Metrica::Limites {
                ui.add_space(espaco::S);
                let atual = PERIODOS.iter().position(|(i, _)| *i == self.ex.period).unwrap_or(0);
                let rotulos: Vec<&str> = PERIODOS.iter().map(|(_, r)| *r).collect();
                if let Some(novo) = visual::segmentado_compacto(ui, "uso-periodo", &rotulos, atual) {
                    self.ex.period = PERIODOS[novo].0;
                }
            }
        });
    }

    /// O corpo da página Uso (dentro da rolagem): o cartão "Uso" e, em Custo e Tokens, os cartões do detalhamento.
    pub(in crate::desktop) fn uso_corpo(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.refresh_history(&ctx, false);
        let metrica = self.uso_metrica(&ctx);
        let resumo = (metrica != Metrica::Limites && !self.ex.linhas().is_empty()).then(|| {
            let dias = self.uso_dias();
            let hoje = crate::ledger::local_day(crate::threads::now_ms() as i64, crate::ledger::local_offset_secs());
            let ocultos = self.uso_ocultos(&ctx);
            resumir(self.ex.linhas(), &hoje, dias, &self.ex.host, &ocultos, self.ex.precos())
        });
        content(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            visual::cartao_com(ui, vec2(30.0, 26.0), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.uso_titulo(ui, metrica);
                ui.add_space(22.0);
                match (metrica, &resumo) {
                    (Metrica::Limites, _) => self.uso_limites(ui),
                    (_, Some(r)) => self.uso_numero_e_grafico(ui, r, metrica == Metrica::Custo),
                    (_, None) => self.uso_sem_historico(ui),
                }
            });
            if let Some(r) = &resumo {
                self.uso_detalhes(ui, r, metrica == Metrica::Custo);
            }
            ui.add_space(espaco::XXL);
        });
    }

    fn uso_dias(&self) -> i64 {
        extras::PERIODS[self.ex.period.min(extras::PERIODS.len() - 1)].0
    }

    /// A primeira linha do cartão: ícone de medidor, "Uso" e o segmentado da métrica à direita (como no vídeo).
    fn uso_titulo(&mut self, ui: &mut Ui, metrica: Metrica) {
        let v = c_visual();
        let largura = ui.available_width();
        let (linha, _) = ui.allocate_exact_size(vec2(largura, visual::medida::SEGMENTADO), Sense::hover());
        icon(ui.painter(), Rect::from_center_size(pos2(linha.left() + 10.0, linha.center().y), Vec2::splat(20.0)), Icon::Gauge, v.texto);
        ui.painter().text(pos2(linha.left() + 30.0, linha.center().y), Align2::LEFT_CENTER, "Uso", font(22.0, "dm-bold"), v.texto);
        let rotulos: Vec<&str> = METRICAS.iter().map(|(_, r)| *r).collect();
        let atual = METRICAS.iter().position(|(m, _)| *m == metrica).unwrap_or(2);
        let seg = (largura - 96.0).min(334.0);
        let lugar = Rect::from_min_max(pos2(linha.right() - seg, linha.top()), linha.max);
        let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
        if let Some(novo) = visual::segmentado_em(&mut filho, "uso-metrica", &rotulos, atual, Segmentos { largura: Some(seg), ..Segmentos::NORMAL }) {
            ui.ctx().data_mut(|d| d.insert_persisted(chave_metrica(), novo));
        }
    }

    fn uso_sem_historico(&self, ui: &mut Ui) {
        let v = c_visual();
        ui.add_space(espaco::L);
        ui.horizontal(|ui| {
            if self.ex.lendo() {
                ui.spinner();
                ui.label(RichText::new("Lendo as transcrições do Claude Code e do Codex…").font(font(14.0, "dm")).color(v.texto_2));
            } else {
                ui.label(RichText::new("Ainda não há uso registrado neste computador.").font(font(14.0, "dm")).color(v.texto_2));
            }
        });
        ui.add_space(espaco::L);
    }

    // -----------------------------------------------------------------------------------------------------------------
    // Custo e Tokens
    // -----------------------------------------------------------------------------------------------------------------

    /// O número grande ("3,2 bi") com a explicação na linha de base e o gráfico de linha do período.
    fn uso_numero_e_grafico(&mut self, ui: &mut Ui, r: &Resumo, custo: bool) {
        let dias = self.uso_dias();
        let (numero, explicacao) = if custo {
            (fontes::money(r.custo), format!("em {dias} dias · estimativa a preço de API, sem gastar cota"))
        } else {
            (fontes::human_tokens(r.total.total()), format!("tokens em {dias} dias · lidos ao vivo, sem gastar cota"))
        };
        numero_enorme(ui, &numero, &explicacao);
        ui.add_space(18.0);
        let serie: Vec<(String, f64)> = r.dias.iter().map(|(dia, valores)| (dia.clone(), valores.iter().map(|(_, t, c)| if custo { *c } else { *t as f64 }).sum())).collect();
        grafico_de_linha(ui, ("uso-grafico", custo, dias), &serie, custo);
    }

    /// Os cartões do detalhamento: provedores, totais com a divisão por tipo e a tabela por modelo.
    fn uso_detalhes(&self, ui: &mut Ui, r: &Resumo, custo: bool) {
        let v = c_visual();
        let valor_de = |tokens: u64, c: f64| if custo { fontes::money(c) } else { fontes::human_tokens(tokens) };

        // Provedores: logo em cinza, nome, a fatia em texto e numa barra fina, o valor à direita.
        if !r.provedores.is_empty() {
            ui.add_space(espaco::L);
            visual::cartao(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                visual::titulo_de_cartao(ui, None, "Por provedor", None);
                ui.add_space(espaco::S);
                let mut ordem = r.provedores.clone();
                ordem.sort_by(|a, b| if custo { b.custo.total_cmp(&a.custo) } else { b.tokens.total().cmp(&a.tokens.total()) });
                for (i, p) in ordem.iter().enumerate() {
                    if i > 0 {
                        visual::divisor(ui);
                    }
                    let info = provedor(&p.id);
                    let fatia = if custo { if r.custo > 0.0 { p.custo / r.custo } else { 0.0 } } else if r.total.total() > 0 { p.tokens.total() as f64 / r.total.total() as f64 } else { 0.0 };
                    let largura = ui.available_width();
                    let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 56.0), Sense::hover());
                    let rotulo_acessivel = format!("{} · {}", info.nome, valor_de(p.tokens.total(), p.custo));
                    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_acessivel));
                    let pintor = ui.painter();
                    visual::logo_cinza(pintor, info.logo, Rect::from_center_size(pos2(linha.left() + 11.0, linha.center().y), Vec2::splat(visual::medida::LOGO)), 1.0);
                    let x = linha.left() + 36.0;
                    pintor.text(pos2(x, linha.center().y - 9.0), Align2::LEFT_CENTER, info.nome, font(15.0, "medio"), v.texto);
                    let detalhe = if custo {
                        format!("{} do custo · {} tokens · {} pedidos", pct(fatia), fontes::human_tokens(p.tokens.total()), extras::int_br(p.tokens.requests))
                    } else {
                        format!("{} dos tokens · {} · {} pedidos", pct(fatia), fontes::money(p.custo), extras::int_br(p.tokens.requests))
                    };
                    let direita = pintor.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, valor_de(p.tokens.total(), p.custo), font(15.0, "dm-bold"), v.texto);
                    let barra_w = (largura * 0.18).clamp(60.0, 140.0);
                    let barra = Rect::from_min_size(pos2(direita.left() - 20.0 - barra_w, linha.center().y - 2.0), vec2(barra_w, 4.0));
                    let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(barra.left() - 12.0, linha.bottom())));
                    clip.text(pos2(x, linha.center().y + 10.0), Align2::LEFT_CENTER, detalhe, font(12.5, "dm"), v.texto_2);
                    visual::pintar_barra_fina(pintor, barra, fatia as f32);
                }
                if custo && r.sem_preco > 0 {
                    ui.add_space(espaco::S);
                    ui.label(RichText::new(format!("{} tokens de modelos sem preço na tabela ficaram fora do custo.", fontes::human_tokens(r.sem_preco))).font(font(12.5, "dm")).color(v.texto_3));
                }
            });
        }

        // Totais e a divisão por tipo.
        ui.add_space(espaco::L);
        visual::cartao(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            visual::titulo_de_cartao(ui, None, "Totais", None);
            ui.add_space(espaco::L);
            let totais = [
                ("Tokens processados", fontes::human_tokens(r.total.total())),
                ("Entrada do cache", fontes::human_tokens(r.total.cache_read)),
                ("Entrada sem cache", fontes::human_tokens(r.total.uncached + r.total.cache_write)),
                ("Saída", fontes::human_tokens(r.total.output)),
                ("Economia do cache", fontes::money(r.economia_do_cache)),
            ];
            let colunas = if ui.available_width() >= 640.0 { 5 } else { 3 };
            let largura_col = ui.available_width() / colunas as f32;
            for linha in totais.chunks(colunas) {
                let (faixa, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
                for (i, (rotulo, valor)) in linha.iter().enumerate() {
                    let x = faixa.left() + largura_col * i as f32;
                    ui.painter().text(pos2(x, faixa.top() + 8.0), Align2::LEFT_CENTER, *rotulo, font(12.5, "dm"), v.texto_2);
                    ui.painter().text(pos2(x, faixa.top() + 32.0), Align2::LEFT_CENTER, valor, font(18.0, "dm-bold"), v.texto);
                }
            }
            if r.total.total() > 0 {
                ui.add_space(espaco::L);
                // Tons de cinza do mais claro (saída) ao mais escuro (leitura do cache), como o resto da página.
                let partes = [
                    ("Leitura do cache", r.total.cache_read, mix(v.cartao, v.texto, 0.30)),
                    ("Entrada sem cache", r.total.uncached, mix(v.cartao, v.texto, 0.50)),
                    ("Escrita no cache", r.total.cache_write, mix(v.cartao, v.texto, 0.72)),
                    ("Saída", r.total.output, v.texto),
                ];
                barra_de_fatias(ui, "Tokens por tipo", &partes);
            }
        });

        // Por modelo (a tabela do T3).
        ui.add_space(espaco::L);
        visual::cartao(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            visual::titulo_de_cartao(ui, None, "Por modelo", None);
            ui.add_space(espaco::S);
            self.uso_tabela_modelos(ui, r, custo);
        });
    }

    fn uso_tabela_modelos(&self, ui: &mut Ui, r: &Resumo, custo: bool) {
        let v = c_visual();
        let largura = ui.available_width();
        let num = if largura >= 600.0 { 110.0 } else { 84.0 };
        let colunas = [largura - 3.0 * num, num, num, num];
        let cabeca = ["Modelo", "Tokens", "Pedidos", "Custo"];
        let (linha, _) = ui.allocate_exact_size(vec2(largura, 30.0), Sense::hover());
        let mut x = linha.left();
        for (i, (titulo, w)) in cabeca.iter().zip(colunas).enumerate() {
            let (pos, alinhar) = if i == 0 { (pos2(x + 32.0, linha.center().y), Align2::LEFT_CENTER) } else { (pos2(x + w, linha.center().y), Align2::RIGHT_CENTER) };
            ui.painter().text(pos, alinhar, *titulo, font(12.0, "dm"), v.texto_3);
            x += w;
        }
        visual::divisor(ui);
        if r.modelos.is_empty() {
            ui.add_space(espaco::L);
            ui.label(RichText::new("Sem uso no período.").font(font(14.0, "dm")).color(v.texto_2));
            return;
        }
        let pico = r.modelos.iter().map(|m| if custo { m.custo.unwrap_or(0.0) } else { m.tokens.total() as f64 }).fold(0.0_f64, f64::max).max(f64::MIN_POSITIVE);
        for (n, m) in r.modelos.iter().take(24).enumerate() {
            if n > 0 {
                visual::divisor(ui);
            }
            let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 48.0), Sense::hover());
            let rotulo_acessivel = format!(
                "{} · {} · {}",
                extras::model_name(&m.modelo),
                fontes::human_tokens(m.tokens.total()),
                m.custo.map(fontes::money).unwrap_or_else(|| "sem preço".into())
            );
            resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_acessivel));
            let pintor = ui.painter();
            let info = provedor(&m.provedor);
            visual::logo_cinza(pintor, info.logo, Rect::from_center_size(pos2(linha.left() + 10.0, linha.center().y), Vec2::splat(20.0)), 1.0);
            let nome = extras::model_name(&m.modelo);
            let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.left() + colunas[0] - 8.0, linha.bottom())));
            clip.text(pos2(linha.left() + 32.0, linha.center().y - 5.0), Align2::LEFT_CENTER, nome, font(14.0, "medio"), v.texto);
            // A fatia do modelo, numa barra fina embaixo do nome.
            let fatia = (if custo { m.custo.unwrap_or(0.0) } else { m.tokens.total() as f64 } / pico) as f32;
            let barra = Rect::from_min_size(pos2(linha.left() + 32.0, linha.center().y + 10.0), vec2((colunas[0] - 48.0).clamp(40.0, 180.0), 3.0));
            visual::pintar_barra_fina(pintor, barra, fatia);
            let mut x = linha.left() + colunas[0];
            let valores = [fontes::human_tokens(m.tokens.total()), extras::int_br(m.tokens.requests), m.custo.map(fontes::money).unwrap_or_else(|| "sem preço".into())];
            for (i, valor) in valores.iter().enumerate() {
                x += colunas[i + 1];
                pintor.text(pos2(x, linha.center().y), Align2::RIGHT_CENTER, valor, font(13.5, if i == 0 { "medio" } else { "dm" }), if i == 0 { v.texto } else { v.texto_2 });
            }
        }
    }

    // -----------------------------------------------------------------------------------------------------------------
    // Limites
    // -----------------------------------------------------------------------------------------------------------------

    /// As janelas de limite, uma linha cada, como no vídeo: "Claude Code · 5 horas", "renova em 1h 12min", a barra fina
    /// do que resta e a porcentagem.
    fn uso_limites(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let fuso = crate::ledger::local_offset_secs();
        let ocultos = self.uso_ocultos(&ctx);
        let mut linhas: Vec<LinhaDeLimite> = Vec::new();

        if !ocultos.contains("claude") {
            let contas = self.ag.accounts.clone();
            let varias = contas.len() > 1;
            for conta in &contas {
                let chave = format!("claude:{}", conta.id);
                let janelas = self.ag.janelas_da_conta(&chave).to_vec();
                if janelas.is_empty() && !self.ag.lendo_conta(&chave) && self.ag.conta_lida_em(&chave).is_none() {
                    // Nunca lida: pede uma vez (sem gastar cota: `/usage`).
                    self.refresh_claude(&ctx, conta);
                }
                for j in janelas {
                    let nome = if varias { format!("Claude Code · {} · {}", conta.name, minuscula(&rotulo_da_janela(&j))) } else { format!("Claude Code · {}", minuscula(&rotulo_da_janela(&j))) };
                    linhas.push(LinhaDeLimite { rotulo: nome, janela: Some(j), nota: String::new() });
                }
            }
            if let Some(d) = self.fontes.as_ref().and_then(|f| f.subs.desktop.clone()) {
                for (w, nome, min) in [(d.five, "5 horas", 300), (d.week, "semana", 10_080)] {
                    if let Some(w) = w {
                        let janela = Janela { id: nome.into(), label: nome.into(), used: w.pct, resets_at: instante_local(&w.resets), minutes: Some(min) };
                        linhas.push(LinhaDeLimite { rotulo: format!("Claude Desktop · {nome}"), janela: Some(janela), nota: String::new() });
                    }
                }
            }
        }

        if !ocultos.contains("codex")
            && let Some(codex) = self.codex_live.clone().or_else(|| self.fontes.as_ref().and_then(|f| f.subs.codex.clone()))
        {
            let antes = linhas.len();
            for w in [codex.primary, codex.secondary].into_iter().flatten() {
                let nome = rotulo_de_minutos(w.minutes);
                let janela = Janela { id: nome.clone(), label: nome.clone(), used: w.pct, resets_at: instante_local(&w.resets), minutes: w.minutes };
                linhas.push(LinhaDeLimite { rotulo: format!("Codex · {}", minuscula(&nome)), janela: Some(janela), nota: String::new() });
            }
            if linhas.len() > antes && !codex.credits.is_empty() {
                linhas.last_mut().expect("acabou de entrar").nota = format!("créditos: {}", codex.credits);
            }
        }

        let grok_plano = self.fontes.as_ref().and_then(|f| f.subs.grok.as_ref()).map(|g| g.plan.clone());
        let grok_uso = self.grok_uso.clone().filter(|u| u.sessoes > 0);
        if !ocultos.contains("grok") && (grok_plano.is_some() || grok_uso.is_some()) {
            let mut nota = match grok_plano.filter(|p| !p.is_empty()) {
                Some(p) => format!("Plano {p}"),
                None => String::new(),
            };
            if let Some(u) = grok_uso {
                if !nota.is_empty() {
                    nota.push_str(" · ");
                }
                nota.push_str(&format!("30 dias: {} de entrada · {} de saída · {} mensagens em {} sessões", fontes::human_tokens(u.entrada), fontes::human_tokens(u.saida), u.mensagens, u.sessoes));
            }
            linhas.push(LinhaDeLimite { rotulo: "Grok".into(), janela: None, nota });
        }

        if linhas.is_empty() {
            let v = c_visual();
            ui.add_space(espaco::S);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = espaco::M;
                if self.uso_relendo() {
                    ui.spinner();
                    ui.label(RichText::new("Lendo os limites das contas…").font(font(14.0, "dm")).color(v.texto_2));
                } else {
                    ui.label(RichText::new("Nenhum limite lido ainda.").font(font(14.0, "dm")).color(v.texto_2));
                    if visual::botao_secundario_em(ui, Some(Icon::Refresh), "Ler agora", 32.0).clicked() {
                        self.uso_reler(&ctx);
                    }
                }
            });
            ui.add_space(espaco::S);
            return;
        }
        for l in &linhas {
            linha_de_limite(ui, l, agora, fuso);
        }
    }
}

/// Uma linha da aba Limites.
struct LinhaDeLimite {
    rotulo: String,
    /// `None`: o provedor não informa limite (Grok); a linha só diz o que se sabe.
    janela: Option<Janela>,
    /// Complemento da linha de baixo (créditos do Codex, plano e uso do Grok).
    nota: String,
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

/// O número enorme do vídeo ("3,2 bi" em 86 px de vídeo → 56 no app, espaçamento −3 %) com a explicação em 14 texto 2 na
/// linha de base.
// TODO v022: trocar pelo primitivo (`numero_grande` com tamanho, pedido em ops/fundacao/PEDIDOS.md).
fn numero_enorme(ui: &mut Ui, numero: &str, explicacao: &str) {
    let v = c_visual();
    let fonte = font(56.0, "dm-bold");
    let mut job = egui::text::LayoutJob::default();
    job.append(numero, 0.0, egui::TextFormat { font_id: fonte.clone(), color: v.texto, extra_letter_spacing: -1.6, ..Default::default() });
    let g = ui.painter().layout_job(job);
    let e = ui.painter().layout_no_wrap(explicacao.to_owned(), font(14.0, "dm"), v.texto_2);
    let largura = ui.available_width();
    let (r, resposta) = ui.allocate_exact_size(vec2(largura, g.size().y), Sense::hover());
    let rotulo = format!("{numero} {explicacao}");
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo));
    // A base do número fica a ~80 % da altura da linha; a explicação senta nela.
    let base = r.top() + g.size().y * 0.80;
    let x = r.left() + g.size().x + 14.0;
    ui.painter().galley(r.min, g, v.texto);
    let clip = ui.painter().with_clip_rect(r);
    clip.galley(pos2(x, base - e.size().y * 0.80), e, v.texto_2);
}

/// "Semana" → "semana" (o rótulo vai depois do provedor: "Claude Code · semana", como no vídeo).
fn minuscula(texto: &str) -> String {
    let mut c = texto.chars();
    match c.next() {
        Some(p) => p.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Quando a janela renova, no texto do vídeo: "renova em 1h 12min", "renova em 8min" e, a partir de um dia, o dia e a
/// hora locais ("renova sex., 09:00"). `agora` e `renova_em` em segundos Unix; `fuso` em segundos.
pub(in crate::desktop) fn renova(renova_em: Option<i64>, agora: i64, fuso: i64) -> Option<String> {
    let alvo = renova_em?;
    let s = (alvo - agora).max(0);
    if s < 86_400 {
        let (h, m) = (s / 3600, s % 3600 / 60);
        return Some(if h > 0 { format!("renova em {h}h {m:02}min") } else { format!("renova em {}min", m.max(1)) });
    }
    const DIAS: [&str; 7] = ["dom.", "seg.", "ter.", "qua.", "qui.", "sex.", "sáb."];
    let local = alvo + fuso;
    // 1º de janeiro de 1970 foi uma quinta-feira.
    let dia = DIAS[(local.div_euclid(86_400) + 4).rem_euclid(7) as usize];
    let seg = local.rem_euclid(86_400);
    Some(format!("renova {dia}, {:02}:{:02}", seg / 3600, seg % 3600 / 60))
}

/// "19 nov" a partir de "2026-11-19" (o balão do gráfico).
pub(in crate::desktop) fn dia_e_mes(dia: &str) -> String {
    const MESES: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    let partes: Vec<&str> = dia.split('-').collect();
    match partes.as_slice() {
        [_, m, d] => match (m.parse::<usize>(), d.parse::<u32>()) {
            (Ok(m @ 1..=12), Ok(d)) => format!("{d} {}", MESES[m - 1]),
            _ => dia.to_owned(),
        },
        _ => dia.to_owned(),
    }
}

/// Uma janela de limite como no vídeo (q_067): o nome em 16/500 com "renova em …" embaixo em texto 2, a barra fina
/// branca do que resta no meio e a porcentagem em 18/600 à direita. O ritmo uniforme fica como um risco discreto na
/// barra e por escrito no fim da linha de baixo; passar o mouse explica a barra.
fn linha_de_limite(ui: &mut Ui, l: &LinhaDeLimite, agora: i64, fuso: i64) {
    let v = c_visual();
    let largura = ui.available_width();
    let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 76.0), Sense::hover());
    let resta = l.janela.as_ref().map(lim::remaining);
    let rotulo_acessivel = match resta {
        Some(r) => format!("{}: {r}% restante", l.rotulo),
        None => format!("{}: não informa limite", l.rotulo),
    };
    // O complemento (plano e uso do Grok, créditos do Codex) também vai para a acessibilidade.
    let rotulo_acessivel = if l.nota.is_empty() { rotulo_acessivel } else { format!("{rotulo_acessivel} · {}", l.nota) };
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_acessivel));
    let estreita = largura < 560.0;
    let col_a = if estreita { (largura * 0.44).max(120.0) } else { (largura * 0.33).clamp(220.0, 330.0) };
    let col_c = if estreita { 56.0 } else { 84.0 };
    let pintor = ui.painter();
    let topo = linha.top() + 8.0;
    let nome = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.left() + col_a - 16.0, linha.bottom())));
    nome.text(pos2(linha.left(), topo + 12.0), Align2::LEFT_CENTER, &l.rotulo, font(16.0, "medio"), v.texto);
    let mut baixo: Vec<String> = Vec::new();
    if let Some(j) = &l.janela {
        if let Some(r) = renova(j.resets_at, agora, fuso) {
            baixo.push(r);
        }
        if let Some(ritmo) = lim::pace(j, agora) {
            baixo.push(lim::pace_label(ritmo).to_owned());
        }
    }
    if !l.nota.is_empty() {
        baixo.push(l.nota.clone());
    }
    let largura_de_baixo = if l.janela.is_some() { col_a - 16.0 } else { largura - col_c - 16.0 };
    let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.left() + largura_de_baixo, linha.bottom())));
    clip.text(pos2(linha.left(), topo + 37.0), Align2::LEFT_CENTER, baixo.join(" · "), font(13.0, "dm"), v.texto_2);
    let meio = topo + 24.0;
    let Some(janela) = &l.janela else {
        pintor.text(pos2(linha.right(), meio), Align2::RIGHT_CENTER, "sem limite", font(14.0, "dm"), v.texto_3);
        return;
    };
    let resta = resta.unwrap_or(0);
    let barra = Rect::from_min_max(pos2(linha.left() + col_a, meio - 4.0), pos2(linha.right() - col_c, meio + 4.0));
    // A barra enche até o valor quando a aba abre (o vídeo enche no tempo).
    let alvo = resta as f32 / 100.0;
    let f = ui.ctx().animate_value_with_time(resposta.id.with("enche"), alvo, 0.55);
    visual::pintar_barra_fina(pintor, barra, f);
    if let Some(passou) = lim::pace_mark(janela, agora) {
        // O ritmo uniforme: onde estaria o que resta com um gasto igual ao longo da janela.
        let x = (barra.left() + barra.width() * (100.0 - passou.min(100) as f32) / 100.0).clamp(barra.left() + 2.0, barra.right() - 2.0);
        pintor.rect_filled(Rect::from_min_max(pos2(x - 1.5, barra.top() - 1.0), pos2(x + 1.5, barra.bottom() + 1.0)), 0, v.cartao);
        pintor.line_segment([pos2(x, barra.top() - 4.0), pos2(x, barra.bottom() + 4.0)], Stroke::new(1.0_f32, v.texto_3));
    }
    pintor.text(pos2(linha.right(), meio), Align2::RIGHT_CENTER, format!("{resta}%"), font(18.0, "dm-bold"), v.texto);
    resposta.on_hover_ui(|ui| {
        let mut texto = format!("{resta}% restante");
        if let Some(passou) = lim::pace_mark(janela, agora) {
            texto.push_str(&format!(" · {}% da janela pela frente", 100 - passou.min(100)));
        }
        ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink()));
        if lim::pace_mark(janela, agora).is_some() {
            ui.label(RichText::new("O risco na barra marca onde estaria um gasto uniforme.").size(tipo::SECUNDARIO).color(c_muted()));
        }
        if let Some(volta) = lim::resets_in(janela, agora) {
            ui.label(RichText::new(volta).size(tipo::SECUNDARIO).color(c_muted()));
        }
    });
}

/// O gráfico de linha do vídeo (q_073–075): grade horizontal fina, área branca a 7 %, linha branca de 2,3 px que se
/// desenha da esquerda para a direita quando aparece; com o mouse em cima, a guia tracejada, o ponto branco com
/// contorno escuro e o balão branco "**19 nov** · 182 mi tokens".
fn grafico_de_linha(ui: &mut Ui, id: impl std::hash::Hash, serie: &[(String, f64)], custo: bool) {
    let v = c_visual();
    let largura = ui.available_width();
    let (area, resposta) = ui.allocate_exact_size(vec2(largura, 210.0), Sense::hover());
    let g = Rect::from_min_max(pos2(area.left(), area.top() + 18.0), pos2(area.right(), area.bottom() - 4.0));
    let pintor = ui.painter();
    for k in 0..4 {
        let y = g.top() + g.height() * k as f32 / 3.0;
        pintor.line_segment([pos2(g.left(), y), pos2(g.right(), y)], Stroke::new(1.0_f32, v.grade));
    }
    if serie.is_empty() {
        return;
    }
    let maximo = serie.iter().map(|(_, x)| *x).fold(0.0_f64, f64::max);
    let teto = escala_bonita(maximo.max(if custo { 0.01 } else { 1.0 }));
    let n = serie.len();
    let x_de = |i: usize| if n == 1 { g.center().x } else { g.left() + g.width() * i as f32 / (n - 1) as f32 };
    let pontos: Vec<egui::Pos2> = serie.iter().enumerate().map(|(i, (_, valor))| pos2(x_de(i), g.bottom() - g.height() * (*valor / teto) as f32)).collect();
    // Revelação: a linha corre da esquerda para a direita na primeira vez que este gráfico aparece.
    let base = ui.id().with(("grafico-de-linha", id));
    let agora = ui.input(|i| i.time);
    let desde: f64 = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(base.with("desde"), || agora));
    let t = if ui.ctx().style().animation_time <= 0.0 { 1.0 } else { ((agora - desde) / 0.9).clamp(0.0, 1.0) as f32 };
    let p = 1.0 - (1.0 - t).powi(3);
    if p < 1.0 {
        ui.ctx().request_repaint();
    }
    let visivel = pintor.with_clip_rect(Rect::from_min_max(pos2(area.left() - 4.0, area.top()), pos2(g.left() + g.width() * p + 4.0, area.bottom())).intersect(pintor.clip_rect()));
    // Área: uma faixa por segmento (o polígono não é convexo).
    let cor_area = v.texto.gamma_multiply(0.07 * p);
    let mut malha = egui::Mesh::default();
    for par in pontos.windows(2) {
        let (a, b) = (par[0], par[1]);
        let i = malha.vertices.len() as u32;
        for q in [a, b, pos2(b.x, g.bottom()), pos2(a.x, g.bottom())] {
            malha.colored_vertex(q, cor_area);
        }
        malha.add_triangle(i, i + 1, i + 2);
        malha.add_triangle(i, i + 2, i + 3);
    }
    visivel.add(egui::Shape::mesh(malha));
    visivel.add(egui::Shape::line(pontos.clone(), Stroke::new(2.3_f32, v.texto)));
    // O dia sob o mouse.
    let Some(mouse) = resposta.hover_pos() else { return };
    let i = if n == 1 { 0 } else { (((mouse.x - g.left()) / g.width()) * (n - 1) as f32).round().clamp(0.0, (n - 1) as f32) as usize };
    let ponto = pontos[i];
    let guia = mix(v.texto_3, v.cartao, 0.35);
    pintor.add(egui::Shape::dashed_line(&[pos2(ponto.x, g.top() - 6.0), pos2(ponto.x, g.bottom())], Stroke::new(1.0_f32, guia), 3.0, 3.5));
    pintor.circle(ponto, 5.0, v.texto, Stroke::new(2.0_f32, v.fundo));
    let (dia, valor) = &serie[i];
    let mut job = egui::text::LayoutJob::default();
    job.append(&dia_e_mes(dia), 0.0, egui::TextFormat { font_id: font(13.5, "dm-bold"), color: v.sobre_principal, ..Default::default() });
    let resto = if custo { format!(" · {}", fontes::money(*valor)) } else { format!(" · {} tokens", fontes::human_tokens(*valor as u64)) };
    job.append(&resto, 0.0, egui::TextFormat { font_id: font(13.5, "dm"), color: v.sobre_principal, ..Default::default() });
    let galeria = ui.painter().layout_job(job);
    let tamanho = galeria.size() + vec2(22.0, 14.0);
    let cx = ponto.x.clamp(area.left() + tamanho.x / 2.0, area.right() - tamanho.x / 2.0);
    let balao = Rect::from_center_size(pos2(cx, ponto.y - 20.0 - tamanho.y / 2.0), tamanho);
    let balao = balao.translate(vec2(0.0, (area.top() - 26.0 - balao.top()).max(0.0)));
    let pintor = ui.painter().clone().with_layer_id(egui::LayerId::new(egui::Order::Tooltip, base.with("balao")));
    pintor.rect_filled(balao, 8, v.principal);
    pintor.galley(balao.min + vec2(11.0, 7.0), galeria, v.sobre_principal);
}

/// A barra de fatias com legenda (`UsageShareBar`), em tons de cinza.
fn barra_de_fatias(ui: &mut Ui, titulo: &str, partes: &[(&str, u64, Color32)]) {
    let v = c_visual();
    let total: u64 = partes.iter().map(|p| p.1).sum();
    if total == 0 {
        return;
    }
    ui.label(RichText::new(titulo).font(font(14.0, "medio")).color(v.texto));
    ui.add_space(espaco::S);
    let largura = ui.available_width();
    let (barra, _) = ui.allocate_exact_size(vec2(largura, 6.0), Sense::hover());
    let visiveis: Vec<_> = partes.iter().filter(|p| p.1 > 0).collect();
    let folgas = 2.0 * (visiveis.len().saturating_sub(1)) as f32;
    let mut x = barra.left();
    for (i, (_, valor, cor)) in visiveis.iter().enumerate() {
        let w = ((largura - folgas) * *valor as f32 / total as f32).max(4.0);
        let r = Rect::from_min_size(pos2(x, barra.top()), vec2(w, barra.height()));
        let cantos = egui::CornerRadius { nw: if i == 0 { 3 } else { 1 }, sw: if i == 0 { 3 } else { 1 }, ne: if i + 1 == visiveis.len() { 3 } else { 1 }, se: if i + 1 == visiveis.len() { 3 } else { 1 } };
        ui.painter().rect_filled(r, cantos, *cor);
        x += w + 2.0;
    }
    ui.add_space(espaco::M);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        for (rotulo, valor, cor) in visiveis {
            let (p, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().rect_filled(p.shrink(1.0), 2, *cor);
            ui.label(RichText::new(*rotulo).font(font(12.5, "dm")).color(v.texto_2));
            ui.label(RichText::new(fontes::human_tokens(*valor)).font(font(12.5, "medio")).color(v.texto));
            ui.add_space(espaco::M);
        }
    });
}

/// Em quantas faixas dividir o eixo para os rótulos saírem redondos (500 → 5 de 100; 200 → 4 de 50; 250 → 5 de 50).
#[cfg_attr(not(test), allow(dead_code))]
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
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::desktop) fn escolher_metrica_do_uso(&mut self, ctx: &egui::Context, i: usize) {
        ctx.data_mut(|d| d.insert_persisted(chave_metrica(), i.min(METRICAS.len() - 1)));
    }
}
