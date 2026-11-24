//! Reações e conversas de revisão do PR que pedem o GraphQL do GitHub (`PullRequestReactions.tsx` e
//! `PullRequestResolveThreadButton.tsx` do T3; no servidor, `setReaction` e `setThreadResolution`).
//!
//! O `gh pr view --json` traz só as contagens das reações. Para saber se você já reagiu (`viewerHasReacted`), o id de
//! cada comentário e as conversas de revisão (com `viewerCanResolve`), uma consulta `gh api graphql` por PR, rodada
//! numa thread à parte. As pílulas alternam a sua reação na hora (pendente por cima do que o GitHub disse, como o
//! `applyPendingPullRequestReactions`) e voltam atrás com aviso se o GitHub recusar.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::*;
use crate::contratos::reacoes_pr::{
    ConteudoReacao, PULL_REQUEST_REACTION_ORDER, ReacaoPr, apply_pending_pull_request_reactions, pull_request_reaction_emoji, pull_request_reaction_name, pull_request_reaction_tooltip,
    pull_request_reactions_signature,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// A consulta: o PR (id e reações), os comentários (id, autor, data, reações) e as conversas de revisão.
pub(crate) const CONSULTA: &str = "query($owner:String!,$name:String!,$n:Int!){repository(owner:$owner,name:$name){pullRequest(number:$n){id \
reactionGroups{content viewerHasReacted reactors(first:3){totalCount nodes{... on Actor{login}}}} \
comments(first:100){nodes{id author{login} createdAt reactionGroups{content viewerHasReacted reactors(first:3){totalCount nodes{... on Actor{login}}}}}} \
reviewThreads(first:100){nodes{id isResolved viewerCanResolve viewerCanUnresolve path line comments(first:1){nodes{author{login} body}}}}}}}";

pub(crate) fn args_consulta(numero: u64) -> Vec<String> {
    ["api", "graphql", "-F", "owner={owner}", "-F", "name={repo}", "-F", &format!("n={numero}"), "-f", &format!("query={CONSULTA}")].iter().map(|s| (*s).to_owned()).collect()
}

/// O nome do GraphQL (`THUMBS_UP`...).
pub(crate) fn nome_graphql(c: ConteudoReacao) -> &'static str {
    match c {
        ConteudoReacao::ThumbsUp => "THUMBS_UP",
        ConteudoReacao::ThumbsDown => "THUMBS_DOWN",
        ConteudoReacao::Laugh => "LAUGH",
        ConteudoReacao::Hooray => "HOORAY",
        ConteudoReacao::Confused => "CONFUSED",
        ConteudoReacao::Heart => "HEART",
        ConteudoReacao::Rocket => "ROCKET",
        ConteudoReacao::Eyes => "EYES",
    }
}

fn de_graphql(s: &str) -> Option<ConteudoReacao> {
    PULL_REQUEST_REACTION_ORDER.into_iter().find(|c| nome_graphql(*c) == s)
}

/// `addReaction`/`removeReaction` no comentário ou no PR (`subjectId`).
pub(crate) fn args_reagir(sujeito: &str, conteudo: ConteudoReacao, reagir: bool) -> Vec<String> {
    let mutacao = if reagir { "addReaction" } else { "removeReaction" };
    let q = format!("query=mutation($id:ID!,$c:ReactionContent!){{{mutacao}(input:{{subjectId:$id,content:$c}}){{reaction{{content}}}}}}");
    ["api", "graphql", "-f", &q, "-f", &format!("id={sujeito}"), "-f", &format!("c={}", nome_graphql(conteudo))].iter().map(|s| (*s).to_owned()).collect()
}

/// Uma conversa de revisão (um fio de comentários numa linha do diff).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Conversa {
    pub id: String,
    pub resolvida: bool,
    pub pode_resolver: bool,
    pub pode_reabrir: bool,
    pub caminho: String,
    pub linha: Option<u64>,
    pub autor: String,
    pub texto: String,
}

impl Conversa {
    /// `canResolvePullRequestThread`: o botão só aparece quando o GitHub deixa fazer a troca.
    pub fn pode_alternar(&self) -> bool {
        if self.resolvida { self.pode_reabrir } else { self.pode_resolver }
    }
}

/// O que a consulta devolve, já lido.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Vivo {
    pub pr_id: String,
    pub pr: Vec<ReacaoPr>,
    /// Por `autor|createdAt` (a chave que o `gh pr view` também tem): o id do comentário e as reações.
    pub comentarios: HashMap<String, (String, Vec<ReacaoPr>)>,
    pub conversas: Vec<Conversa>,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn reacoes(v: &Value) -> Vec<ReacaoPr> {
    let mut por: HashMap<ConteudoReacao, ReacaoPr> = HashMap::new();
    for g in v.get("reactionGroups").and_then(Value::as_array).into_iter().flatten() {
        let Some(c) = de_graphql(&s(g, "content")) else { continue };
        let reatores = g.get("reactors");
        let total = reatores.and_then(|r| r.get("totalCount")).and_then(Value::as_u64).unwrap_or(0) as u32;
        if total == 0 {
            continue;
        }
        let atores = reatores.and_then(|r| r.get("nodes")).and_then(Value::as_array).map(|n| n.iter().map(|a| s(a, "login")).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
        por.insert(c, ReacaoPr { content: c, count: total, actors: atores, viewer_has_reacted: g.get("viewerHasReacted").and_then(Value::as_bool).unwrap_or(false) });
    }
    PULL_REQUEST_REACTION_ORDER.iter().filter_map(|c| por.remove(c)).collect()
}

pub(crate) fn chave_do_comentario(autor: &str, criado: &str) -> String {
    format!("{autor}|{criado}")
}

/// Lê a resposta de `args_consulta`.
pub(crate) fn ler_vivo(raw: &str) -> std::result::Result<Vivo, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("Resposta do GitHub ilegível: {e}"))?;
    if let Some(erro) = v.get("errors").and_then(Value::as_array).and_then(|a| a.first()) {
        return Err(s(erro, "message"));
    }
    let pr = v.pointer("/data/repository/pullRequest").filter(|p| !p.is_null()).ok_or("O GitHub não achou o pull request.")?;
    let mut vivo = Vivo { pr_id: s(pr, "id"), pr: reacoes(pr), ..Default::default() };
    for c in pr.pointer("/comments/nodes").and_then(Value::as_array).into_iter().flatten() {
        let autor = c.pointer("/author/login").and_then(Value::as_str).unwrap_or_default();
        vivo.comentarios.insert(chave_do_comentario(autor, &s(c, "createdAt")), (s(c, "id"), reacoes(c)));
    }
    for t in pr.pointer("/reviewThreads/nodes").and_then(Value::as_array).into_iter().flatten() {
        let primeiro = t.pointer("/comments/nodes/0");
        vivo.conversas.push(Conversa {
            id: s(t, "id"),
            resolvida: t.get("isResolved").and_then(Value::as_bool).unwrap_or(false),
            pode_resolver: t.get("viewerCanResolve").and_then(Value::as_bool).unwrap_or(false),
            pode_reabrir: t.get("viewerCanUnresolve").and_then(Value::as_bool).unwrap_or(false),
            caminho: s(t, "path"),
            linha: t.get("line").and_then(Value::as_u64),
            autor: primeiro.and_then(|p| p.pointer("/author/login")).and_then(Value::as_str).unwrap_or_default().to_owned(),
            texto: primeiro.map(|p| s(p, "body")).unwrap_or_default(),
        });
    }
    Ok(vivo)
}

// --- carga, pendentes e o gh --------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum Carga {
    Carregando,
    Pronto(Arc<Vivo>),
    Erro(String),
}

#[derive(Default)]
struct Estado {
    cargas: HashMap<(String, u64), Carga>,
    /// Por sujeito (id do comentário ou do PR): a assinatura do que o GitHub disse e as trocas ainda não confirmadas.
    pendentes: HashMap<String, (String, HashMap<ConteudoReacao, bool>)>,
    /// Conversas com a troca a caminho (o botão fica desligado).
    resolvendo: HashSet<String>,
    aviso: Option<String>,
    /// Nos testes: guarda os comandos do `gh` em vez de rodá-los.
    gravar: Option<Vec<Vec<String>>>,
    /// Nos testes: a resposta que o próximo comando gravado devolve (`Err` simula a recusa do GitHub).
    resposta: Option<std::result::Result<String, String>>,
}

type Compartilhado = Arc<Mutex<Estado>>;

fn estado(ctx: &egui::Context) -> Compartilhado {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with::<Compartilhado>(egui::Id::new("t3-pr-graphql"), Default::default).clone())
}

fn travar(e: &Compartilhado) -> std::sync::MutexGuard<'_, Estado> {
    e.lock().unwrap_or_else(|x| x.into_inner())
}

/// Os testes semeiam o que o GitHub responderia e passam a gravar os comandos.
pub(crate) fn semear(ctx: &egui::Context, cwd: &str, numero: u64, vivo: Vivo) {
    let e = estado(ctx);
    let mut g = travar(&e);
    g.cargas.insert((cwd.to_owned(), numero), Carga::Pronto(Arc::new(vivo)));
    g.gravar.get_or_insert_with(Vec::new);
}

/// Os comandos do `gh` gravados (só quando semeado).
pub(crate) fn comandos_gravados(ctx: &egui::Context) -> Vec<Vec<String>> {
    travar(&estado(ctx)).gravar.clone().unwrap_or_default()
}

/// A resposta do próximo comando gravado.
pub(crate) fn responder_com(ctx: &egui::Context, resposta: std::result::Result<String, String>) {
    travar(&estado(ctx)).resposta = Some(resposta);
}

fn rodar(e: &Compartilhado, cwd: &str, args: Vec<String>) -> std::result::Result<String, String> {
    {
        let mut g = travar(e);
        if let Some(lista) = g.gravar.as_mut() {
            lista.push(args);
            return g.resposta.take().unwrap_or_else(|| Ok("{}".to_owned()));
        }
    }
    if cfg!(test) {
        return Err("sem gh nos testes".to_owned());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::gitops::run_program("gh", std::path::Path::new(cwd), &refs, None)
}

fn carregar(ctx: &egui::Context, e: &Compartilhado, cwd: &str, numero: u64) {
    let chave = (cwd.to_owned(), numero);
    {
        let mut g = travar(e);
        if g.gravar.is_some() {
            return; // semeado: o teste diz o que o GitHub tem
        }
        g.cargas.insert(chave.clone(), Carga::Carregando);
    }
    let (e, wake) = (e.clone(), ctx.clone());
    std::thread::spawn(move || {
        let nova = match rodar(&e, &chave.0, args_consulta(numero)).and_then(|raw| ler_vivo(&raw)) {
            Ok(v) => Carga::Pronto(Arc::new(v)),
            Err(m) => Carga::Erro(m),
        };
        travar(&e).cargas.insert(chave, nova);
        wake.request_repaint();
    });
}

fn vivo(ctx: &egui::Context, cwd: &str, numero: u64) -> Option<Arc<Vivo>> {
    let e = estado(ctx);
    let atual = travar(&e).cargas.get(&(cwd.to_owned(), numero)).cloned();
    match atual {
        Some(Carga::Pronto(v)) => Some(v),
        Some(_) => None,
        None => {
            carregar(ctx, &e, cwd, numero);
            None
        }
    }
}

/// Manda a troca da reação; sem erro, relê o PR; com erro, desfaz a pendente e avisa.
fn reagir(ctx: &egui::Context, cwd: &str, numero: u64, sujeito: &str, assinatura: String, conteudo: ConteudoReacao, reagir: bool) {
    let e = estado(ctx);
    {
        let mut g = travar(&e);
        let entrada = g.pendentes.entry(sujeito.to_owned()).or_insert_with(|| (assinatura.clone(), HashMap::new()));
        if entrada.0 != assinatura {
            *entrada = (assinatura, HashMap::new());
        }
        entrada.1.insert(conteudo, reagir);
    }
    let (e2, wake, cwd, sujeito) = (e.clone(), ctx.clone(), cwd.to_owned(), sujeito.to_owned());
    let tarefa = move || {
        let r = rodar(&e2, &cwd, args_reagir(&sujeito, conteudo, reagir));
        if r.is_err() {
            let mut g = travar(&e2);
            if let Some((_, p)) = g.pendentes.get_mut(&sujeito)
                && p.get(&conteudo) == Some(&reagir)
            {
                p.remove(&conteudo);
            }
            g.aviso = Some("Não deu para salvar a reação.".to_owned());
        } else {
            // Aceita: passa a valer no que o GitHub disse (a releitura confirma) e sai das pendentes.
            let mut g = travar(&e2);
            if let Some(Carga::Pronto(v)) = g.cargas.get(&(cwd.clone(), numero)).cloned() {
                let mut novo = (*v).clone();
                let troca = HashMap::from([(conteudo, reagir)]);
                if novo.pr_id == sujeito {
                    novo.pr = apply_pending_pull_request_reactions(&novo.pr, &troca);
                }
                for (id, lista) in novo.comentarios.values_mut() {
                    if *id == sujeito {
                        *lista = apply_pending_pull_request_reactions(lista, &troca);
                    }
                }
                g.cargas.insert((cwd.clone(), numero), Carga::Pronto(Arc::new(novo)));
            }
            g.pendentes.remove(&sujeito);
            drop(g);
            carregar(&wake, &e2, &cwd, numero);
        }
        wake.request_repaint();
    };
    if travar(&e).gravar.is_some() { tarefa() } else { drop(std::thread::spawn(tarefa)) }
}

fn alternar_conversa(ctx: &egui::Context, cwd: &str, numero: u64, conversa: &Conversa) {
    let e = estado(ctx);
    travar(&e).resolvendo.insert(conversa.id.clone());
    let (e2, wake, cwd, id, resolver) = (e.clone(), ctx.clone(), cwd.to_owned(), conversa.id.clone(), !conversa.resolvida);
    let tarefa = move || {
        let r = rodar(&e2, &cwd, crate::t3::paineis::pr_detalhe::args_resolver_thread(&id, resolver));
        let mut g = travar(&e2);
        g.resolvendo.remove(&id);
        match r {
            Err(_) => g.aviso = Some("Não deu para atualizar a conversa.".to_owned()),
            Ok(_) => {
                // Mostra já o estado novo; a releitura confirma.
                if let Some(Carga::Pronto(v)) = g.cargas.get(&(cwd.clone(), numero)).cloned() {
                    let mut novo = (*v).clone();
                    if let Some(c) = novo.conversas.iter_mut().find(|c| c.id == id) {
                        c.resolvida = resolver;
                        std::mem::swap(&mut c.pode_resolver, &mut c.pode_reabrir);
                    }
                    g.cargas.insert((cwd.clone(), numero), Carga::Pronto(Arc::new(novo)));
                }
                drop(g);
                carregar(&wake, &e2, &cwd, numero);
            }
        }
        wake.request_repaint();
    };
    if travar(&e).gravar.is_some() { tarefa() } else { drop(std::thread::spawn(tarefa)) }
}

// --- tela ---------------------------------------------------------------------------------------------------------------

fn texto_estatico(estaticas: &[(String, u64)], sep: &str) -> String {
    estaticas.iter().map(|(em, n)| format!("{em} {n}")).collect::<Vec<_>>().join(sep)
}

/// A barra de reações (`ReactionBar`): pílulas que alternam a sua reação e o seletor "Adicionar uma reação".
fn barra(ui: &mut Ui, cwd: &str, numero: u64, sujeito: &str, reacoes: &[ReacaoPr]) {
    let e = estado(ui.ctx());
    let assinatura = pull_request_reactions_signature(reacoes);
    let pendentes = travar(&e).pendentes.get(sujeito).filter(|(a, _)| *a == assinatura).map(|(_, p)| p.clone()).unwrap_or_default();
    let mostradas = apply_pending_pull_request_reactions(reacoes, &pendentes);
    let mut troca: Option<(ConteudoReacao, bool)> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::XXS * 2.0;
        for r in &mostradas {
            let texto = RichText::new(format!("{} {}", pull_request_reaction_emoji(r.content), r.count)).size(tipo::META).color(if r.viewer_has_reacted { c_ink() } else { c_muted() });
            let botao = ui.add(egui::Button::new(texto).selected(r.viewer_has_reacted).corner_radius(255));
            let rotulo = format!("{}, {}", pull_request_reaction_name(r.content), r.count);
            let botao = botao.on_hover_text(pull_request_reaction_tooltip(r, "pt-BR"));
            botao.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, r.viewer_has_reacted, &rotulo));
            if botao.clicked() {
                troca = Some((r.content, !r.viewer_has_reacted));
            }
        }
        let mais = ui.add(egui::Button::new(RichText::new("☺+").size(tipo::META).color(c_muted())).corner_radius(255));
        let mais = labeled(mais, "Adicionar uma reação");
        egui::Popup::menu(&mais).align(egui::RectAlign::TOP_START).gap(4.0).show(|ui| {
            ui.horizontal(|ui| {
                for c in PULL_REQUEST_REACTION_ORDER {
                    let reagiu = mostradas.iter().find(|r| r.content == c).is_some_and(|r| r.viewer_has_reacted);
                    let b = ui.add(egui::Button::new(RichText::new(pull_request_reaction_emoji(c)).size(tipo::CORPO)).selected(reagiu).frame(reagiu));
                    b.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, reagiu, pull_request_reaction_name(c)));
                    if b.clicked() {
                        troca = Some((c, !reagiu));
                        ui.close();
                    }
                }
            });
        });
    });
    if let Some((c, reagiu)) = troca {
        reagir(ui.ctx(), cwd, numero, sujeito, assinatura, c, reagiu);
    }
    let aviso = travar(&e).aviso.clone(); // fora do `if let`: o cadeado não pode ficar preso no bloco
    if let Some(aviso) = aviso {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&aviso).size(tipo::META).color(c_perigo()));
            if ui.small_button("Fechar aviso").clicked() {
                travar(&e).aviso = None;
            }
        });
    }
}

/// As reações da descrição do PR (Resumo). Antes da consulta chegar, as contagens do `gh pr view`.
pub(in crate::desktop) fn barra_do_pr(ui: &mut Ui, cwd: &str, numero: u64, estaticas: &[(String, u64)]) {
    match vivo(ui.ctx(), cwd, numero) {
        Some(v) if !v.pr_id.is_empty() => barra(ui, cwd, numero, &v.pr_id.clone(), &v.pr),
        _ => {
            if !estaticas.is_empty() {
                ui.label(texto_estatico(estaticas, "   "));
            }
        }
    }
}

/// As reações de um comentário da linha do tempo, achado pelo autor e pela data.
pub(in crate::desktop) fn barra_do_comentario(ui: &mut Ui, cwd: &str, numero: u64, autor: &str, criado: &str, estaticas: &[(String, u64)]) {
    let achado = vivo(ui.ctx(), cwd, numero).and_then(|v| v.comentarios.get(&chave_do_comentario(autor, criado)).cloned());
    match achado {
        Some((id, reacoes)) if !id.is_empty() => barra(ui, cwd, numero, &id, &reacoes),
        _ => {
            if !estaticas.is_empty() {
                ui.label(texto_estatico(estaticas, "  "));
            }
        }
    }
}

/// "Conversas de revisão": cada fio com o arquivo e a linha, o primeiro comentário e Resolver/Reabrir.
pub(in crate::desktop) fn conversas_de_revisao(ui: &mut Ui, cwd: &str, numero: u64) {
    let Some(v) = vivo(ui.ctx(), cwd, numero) else { return };
    if v.conversas.is_empty() {
        return;
    }
    let e = estado(ui.ctx());
    let resolvendo = travar(&e).resolvendo.clone();
    let abertas = v.conversas.iter().filter(|c| !c.resolvida).count();
    ui.add_space(espaco::XS);
    ui.label(RichText::new(format!("Conversas de revisão · {abertas} de {} abertas", v.conversas.len())).size(tipo::META).color(c_muted()));
    let mut alternar: Option<Conversa> = None;
    for c in &v.conversas {
        ui.horizontal(|ui| {
            let lugar = match c.linha {
                Some(l) => format!("{}:{l}", c.caminho),
                None => c.caminho.clone(),
            };
            ui.label(RichText::new(lugar).monospace().size(tipo::MONO).color(if c.resolvida { c_muted() } else { c_ink() }));
            if c.resolvida {
                ui.label(RichText::new("Resolvida").size(tipo::META).color(c_muted()));
            }
            if c.pode_alternar() {
                let rotulo = if c.resolvida { "Reabrir" } else { "Resolver" };
                if ui.add_enabled(!resolvendo.contains(&c.id), egui::Button::new(RichText::new(rotulo).size(tipo::META)).small()).clicked() {
                    alternar = Some(c.clone());
                }
            }
        });
        if !c.texto.trim().is_empty() {
            let resumo: String = c.texto.lines().next().unwrap_or_default().chars().take(160).collect();
            ui.label(RichText::new(format!("{}: {resumo}", c.autor)).size(tipo::SECUNDARIO).color(c_muted()));
        }
    }
    if let Some(c) = alternar {
        alternar_conversa(ui.ctx(), cwd, numero, &c);
    }
}
