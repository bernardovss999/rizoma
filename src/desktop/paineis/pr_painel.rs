//! Aba de pull requests: lista com filtros/grupos/visões salvas e detalhe com Resumo, Linha do tempo, Código e Guia.
//! Origem: PullRequestsPage, PullRequestDetailPanel e as abas de `components/pullRequest/**`. A forge é o `gh` local.
use crate::desktop::*;
use crate::desktop::visual;
use crate::tema::c_visual;
use crate::t3::paineis::forja::Acao;
use crate::t3::paineis::pr_detalhe::{self as det, Aba, Detalhe, TipoEvento};
use crate::t3::paineis::pr_lista::{self as lista, Checagens, Entrada, EstadoLista, Preferencias, Revisao, VisaoSalva};
use crate::t3::paineis::vistos::{self, Vistos};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[cfg(test)]
#[path = "../../../tests/regression/pr_lista_antiga_cai_no_outro_repositorio.rs"]
mod pr_lista_antiga_cai_no_outro_repositorio;
#[cfg(test)]
#[path = "../../../tests/regression/pr_abertos_somem_atras_dos_fechados.rs"]
mod pr_abertos_somem_atras_dos_fechados;

#[derive(Default)]
pub(in crate::desktop) struct EstadoPr {
    pub cwd: String,
    pub pedido: String,
    pub eu: String,
    pub lista: Vec<Entrada>,
    pub carregando: bool,
    pub nota: String,
    pub prefs: Preferencias,
    pub visoes: Vec<VisaoSalva>,
    pub nome_visao: String,
    pub selecionado: Option<u64>,
    pub detalhe: Option<Detalhe>,
    pub detalhe_carregando: bool,
    pub aba: Option<Aba>,
    pub rascunho_comentario: String,
    pub novo_titulo: Option<String>,
    pub novo_rotulo: String,
    pub novo_revisor: String,
    pub resultado: String,
    pub vistos: Vistos,
    pub carregado_do_disco: bool,
    pub nova_base: String,
    /// PRs ligados à conversa desta pasta (guardados no `.rizoma`).
    pub vinculos: Vec<u64>,
    /// Segundos (relógio do egui) em que o detalhe foi lido; para reler as checagens.
    pub detalhe_em: f64,
    /// Nos testes: guarda os comandos do `gh` em vez de rodá-los.
    pub gravar_comandos: Option<Vec<Vec<String>>>,
    /// O endereço do PR ligado à conversa aberta (`useOpenPanelPullRequestUrl` usa como reserva).
    pub url_ligada: String,
    /// Dentro da tela de PRs, que já tem título, "Atualizar" e o seletor de repositório.
    pub na_tela: bool,
    /// Um PR pedido de fora (`abrir_pr_no_painel`), lido no próximo desenho, já com a pasta certa.
    pub pedido_externo: Option<u64>,
    /// "Iniciar conversa" num PR: o número e o pedido que vai para o compositor.
    pub conversa: Option<(u64, String)>,
    /// "Adicionar pasta" na tela de PRs.
    pub pede_pasta: bool,
}

pub(in crate::desktop) type PrCompartilhado = Arc<Mutex<EstadoPr>>;

/// O estado da aba de PRs do painel direito.
pub(in crate::desktop) fn estado_pr(ctx: &egui::Context) -> PrCompartilhado {
    estado_em(ctx, egui::Id::new("t3-prs-estado"))
}

/// O estado da tela de PRs: separado do painel, que segue a pasta da conversa.
pub(super) fn estado_pr_da_tela(ctx: &egui::Context) -> PrCompartilhado {
    let estado = estado_em(ctx, egui::Id::new("rz-prs-tela"));
    travar(&estado).na_tela = true;
    estado
}

/// A próxima passada relê a lista.
pub(super) fn reler_lista(estado: &PrCompartilhado) {
    travar(estado).pedido.clear();
}

/// A conversa pedida num PR, pronta para abrir na pasta `pasta`.
pub(super) fn conversa_pedida(estado: &PrCompartilhado, pasta: &str) -> Option<super::forja_tela::PedidoDeConversa> {
    let (numero, pedido) = travar(estado).conversa.take()?;
    Some(super::forja_tela::PedidoDeConversa { pasta: Some(pasta.to_owned()), pedido, aviso: format!("PR #{numero} no compositor de uma conversa nova. Revise e envie.") })
}

pub(super) fn pasta_pedida(estado: &PrCompartilhado) -> bool {
    std::mem::take(&mut travar(estado).pede_pasta)
}

fn estado_em(ctx: &egui::Context, id: egui::Id) -> PrCompartilhado {
    ctx.data_mut(|d| {
        d.get_temp::<PrCompartilhado>(id).unwrap_or_else(|| {
            let novo: PrCompartilhado = Arc::new(Mutex::new(EstadoPr::default()));
            d.insert_temp(id, novo.clone());
            novo
        })
    })
}

fn travar(e: &PrCompartilhado) -> std::sync::MutexGuard<'_, EstadoPr> {
    e.lock().unwrap_or_else(|x| x.into_inner())
}

#[cfg(test)]
fn arquivo_prefs(cwd: &str) -> PathBuf {
    super::super::estado_da_interface::pasta_do_projeto(std::path::Path::new(cwd)).join("pr-lista.json")
}

/// `pr-lista.json` por projeto: na pasta de dados do app (migra o antigo de `<projeto>/.rizoma/`), lido em segundo plano.
fn leituras_da_lista() -> &'static super::super::carga_bg::CargaBg<String, Option<String>> {
    static C: std::sync::OnceLock<super::super::carga_bg::CargaBg<String, Option<String>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

fn carregar_do_disco(ctx: &egui::Context, e: &mut EstadoPr) {
    let cwd = e.cwd.clone();
    let c = cwd.clone();
    let Some(texto) = leituras_da_lista().obter(ctx, cwd, move || super::super::estado_da_interface::ler_migrando(std::path::Path::new(&c), "pr-lista.json")) else { return };
    let v: serde_json::Value = texto.as_deref().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
    e.prefs = lista::ler_preferencias(v.get("preferencias").map(|p| p.to_string()).as_deref());
    e.visoes = v.get("visoes").and_then(|x| serde_json::from_value(x.clone()).ok()).unwrap_or_default();
    e.vistos = Vistos::de_json(&v.get("vistos").map(|p| p.to_string()).unwrap_or_default());
    e.vinculos = v.get("vinculos").and_then(|x| serde_json::from_value(x.clone()).ok()).unwrap_or_default();
    e.carregado_do_disco = true;
}

fn gravar_no_disco(e: &EstadoPr) {
    // Ainda não leu o salvo: gravar agora apagaria o que está lá com os padrões.
    if !e.carregado_do_disco {
        return;
    }
    let v = serde_json::json!({ "preferencias": e.prefs, "visoes": e.visoes, "vistos": serde_json::from_str::<serde_json::Value>(&e.vistos.para_json()).unwrap_or_default(), "vinculos": e.vinculos });
    let texto = v.to_string();
    leituras_da_lista().definir(e.cwd.clone(), Some(texto.clone()));
    super::super::estado_da_interface::gravar_em_segundo_plano(std::path::Path::new(&e.cwd), "pr-lista.json", texto);
}

fn buscar_lista(estado: &PrCompartilhado, ctx: &egui::Context) {
    let (cwd, ja) = {
        let mut e = travar(estado);
        let ja = e.carregando;
        e.carregando = true;
        e.pedido = e.cwd.clone();
        (e.cwd.clone(), ja)
    };
    if ja {
        return;
    }
    let (estado, ctx) = (estado.clone(), ctx.clone());
    std::thread::spawn(move || {
        let dir = PathBuf::from(&cwd);
        let eu = crate::gitops::run_program("gh", &dir, &["api", "user", "--jq", ".login"], None).unwrap_or_default();
        let r = ler_lista_com(&|args| crate::gitops::run_program("gh", &dir, args, None));
        aplicar_lista(&mut travar(&estado), &cwd, eu.trim(), r);
        ctx.request_repaint();
    });
}

/// Todos os abertos e os mais novos de qualquer estado: um corte só por quantidade escondia os abertos antigos.
const PEDIDOS: [(&str, &str); 2] = [("open", "100"), ("all", "40")];

/// A lista de PRs do repositório, com a `gh` injetada (os testes respondem no lugar dela). As duas consultas vão juntas.
fn ler_lista_com(gh: &(dyn Fn(&[&str]) -> std::result::Result<String, String> + Sync)) -> std::result::Result<Vec<Entrada>, String> {
    let ler = |(estado, limite): (&str, &str)| gh(&["pr", "list", "--state", estado, "--limit", limite, "--json", lista::CAMPOS_GH]).and_then(|raw| lista::ler_lista_gh(&raw));
    let (abertos, recentes) = std::thread::scope(|s| {
        let abertos = s.spawn(|| ler(PEDIDOS[0]));
        let recentes = ler(PEDIDOS[1]);
        (abertos.join().unwrap_or_else(|_| Err("A leitura dos pull requests falhou.".into())), recentes)
    });
    let mut todos = abertos?;
    let vistos: std::collections::HashSet<u64> = todos.iter().map(|p| p.numero).collect();
    todos.extend(recentes?.into_iter().filter(|p| !vistos.contains(&p.numero)));
    Ok(todos)
}

/// Guarda no estado a lista lida da pasta `cwd`. Se o painel já trocou de pasta, a resposta atrasada é descartada.
fn aplicar_lista(e: &mut EstadoPr, cwd: &str, eu: &str, r: std::result::Result<Vec<Entrada>, String>) {
    if e.cwd != cwd {
        return;
    }
    e.eu = eu.to_owned();
    match r {
        Ok(l) => {
            e.lista = l;
            e.nota.clear();
        }
        Err(erro) => e.nota = erro,
    }
    e.carregando = false;
}

/// `useOpenPanelPullRequestUrl`: o endereço do PR aberto no painel (o do detalhe ou, antes dele, o ligado à conversa).
#[cfg(test)]
pub(in crate::desktop) fn url_no_painel(ctx: &egui::Context) -> Option<String> {
    let estado = estado_pr(ctx);
    let e = travar(&estado);
    super::ajuda_pr_url::url_do_pr_no_painel(e.selecionado, e.detalhe.as_ref().map(|d| (d.numero, d.url.as_str())), &e.url_ligada)
}

/// `useOpenPanelPullRequestUrl`: abre o PR `numero` no detalhe do painel de PRs.
pub(in crate::desktop) fn abrir_pr_no_painel(ctx: &egui::Context, numero: u64) {
    let estado = estado_pr(ctx);
    let mut e = travar(&estado);
    e.selecionado = Some(numero);
    e.detalhe = None;
    e.pedido_externo = Some(numero);
    ctx.request_repaint();
}

fn abrir_detalhe(estado: &PrCompartilhado, ctx: &egui::Context, numero: u64) {
    let cwd = {
        let mut e = travar(estado);
        e.selecionado = Some(numero);
        e.detalhe = None;
        e.detalhe_carregando = true;
        e.detalhe_em = 0.0;
        e.aba = Some(Aba::Resumo);
        e.cwd.clone()
    };
    let (estado, ctx) = (estado.clone(), ctx.clone());
    std::thread::spawn(move || {
        let n = numero.to_string();
        let r = crate::gitops::run_program("gh", &PathBuf::from(&cwd), &["pr", "view", &n, "--json", det::CAMPOS_DETALHE], None).and_then(|raw| det::ler_detalhe(&raw));
        let mut e = travar(&estado);
        if e.cwd != cwd || e.selecionado != Some(numero) {
            return;
        }
        match r {
            Ok(d) => e.detalhe = Some(d),
            Err(erro) => e.resultado = erro,
        }
        e.detalhe_carregando = false;
        ctx.request_repaint();
    });
}

/// Relê o detalhe sem mexer na aba nem mostrar o carregando (atualização periódica das checagens).
fn reler_detalhe(estado: &PrCompartilhado, ctx: &egui::Context, numero: u64) {
    let cwd = travar(estado).cwd.clone();
    let (estado, ctx) = (estado.clone(), ctx.clone());
    std::thread::spawn(move || {
        let n = numero.to_string();
        if let Ok(d) = crate::gitops::run_program("gh", &PathBuf::from(&cwd), &["pr", "view", &n, "--json", det::CAMPOS_DETALHE], None).and_then(|raw| det::ler_detalhe(&raw)) {
            let mut e = travar(&estado);
            if e.cwd == cwd && e.selecionado == Some(numero) {
                e.detalhe = Some(d);
            }
        }
        ctx.request_repaint();
    });
}

/// Roda `gh <args>` fora da janela e recarrega o detalhe.
fn executar(estado: &PrCompartilhado, ctx: &egui::Context, args: Vec<String>, numero: u64) {
    if let Some(registro) = travar(estado).gravar_comandos.as_mut() {
        registro.push(args);
        return;
    }
    let cwd = travar(estado).cwd.clone();
    let (estado, ctx) = (estado.clone(), ctx.clone());
    std::thread::spawn(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let r = crate::gitops::run_program("gh", &PathBuf::from(&cwd), &refs, None);
        {
            let mut e = travar(&estado);
            if e.cwd != cwd {
                return;
            }
            if r.is_ok() {
                // T3 #29438: o PR fechado/reaberto/mesclado muda já na lista e a lista é relida.
                crate::t3::paineis::pr_lista_apos_acao::aplicar_acao(&mut e.lista, &args);
                e.pedido.clear();
            }
            e.resultado = match r {
                Ok(_) => "Feito.".to_owned(),
                Err(erro) => erro,
            };
        }
        abrir_detalhe(&estado, &ctx, numero);
    });
}

/// O selo do estado na lista: "Aberto" em contorno, "Mesclado" na pílula branca (o estado final), como no vídeo.
fn selo_estado(ui: &mut Ui, e: &Entrada) {
    let (t, final_) = match (e.estado, e.rascunho) {
        (EstadoLista::Merged, _) => ("Mesclado", true),
        (_, true) => ("Rascunho", false),
        (EstadoLista::Closed, _) => ("Fechado", false),
        _ => ("Aberto", false),
    };
    visual::selo(ui, t, final_);
}

fn texto_revisao(r: Revisao) -> Option<&'static str> {
    match r {
        Revisao::Approved => Some("Aprovado"),
        Revisao::ChangesRequested => Some("Mudanças pedidas"),
        Revisao::Required => Some("Revisão pendente"),
        Revisao::None => None,
    }
}

fn texto_checagens(c: Checagens) -> Option<&'static str> {
    match c {
        Checagens::Passing => Some("Checagens ok"),
        Checagens::Failing => Some("Checagens falharam"),
        Checagens::Pending => Some("Checagens em andamento"),
        Checagens::None => None,
    }
}

/// Só nas capturas de comparação com o vídeo (`--features preview`, `RIZOMA_PREVIEW_PR_EXEMPLO`): o PR do quadro q_085–091,
/// aberto com as verificações rodando ou mesclado com as três concluídas. Nunca entra no app de verdade.
#[cfg(feature = "preview")]
pub(in crate::desktop) fn semear_exemplo_da_captura(estado: &PrCompartilhado, mesclado: bool) {
    let mut e = travar(estado);
    if e.detalhe.is_some() {
        return;
    }
    let resultado = if mesclado { "sucesso" } else { "pendente" };
    let arquivos = [("src/rotinas/cron.rs", 118, 0), ("src/rotinas/mod.rs", 12, 3), ("src/desktop/rotinas_pagina.rs", 4, 0)];
    *e = EstadoPr { cwd: "exemplo-da-captura".into(), pedido: "exemplo-da-captura".into(), carregado_do_disco: true, na_tela: true, selecionado: Some(42), detalhe_em: 1.0e12, ..Default::default() };
    e.detalhe = Some(Detalhe {
        numero: 42,
        titulo: "Gatilho por cron nas rotinas".into(),
        estado: if mesclado { "MERGED".into() } else { "OPEN".into() },
        autor: "bernardovss999".into(),
        base: "main".into(),
        ramo: "rotinas-cron".into(),
        adicoes: 134,
        remocoes: 3,
        mesclavel: "MERGEABLE".into(),
        arquivos: arquivos.iter().map(|(c, a, r)| det::Arquivo { caminho: (*c).into(), adicoes: *a, remocoes: *r }).collect(),
        checagens: ["cargo test", "cargo clippy", "build Windows (x86_64)"].iter().map(|n| ((*n).to_owned(), resultado.to_owned())).collect(),
        ..Default::default()
    });
}

/// Desenha a aba. `buscar` liga a consulta ao `gh` (desligada nos testes, que preenchem o estado direto).
pub(in crate::desktop) fn desenhar(ui: &mut Ui, estado: &PrCompartilhado, cwd: &str, buscar: bool) {
    {
        let mut e = travar(estado);
        if e.cwd != cwd {
            let url_ligada = std::mem::take(&mut e.url_ligada);
            let (na_tela, pedido_externo) = (e.na_tela, e.pedido_externo);
            *e = EstadoPr { cwd: cwd.to_owned(), url_ligada, na_tela, pedido_externo, ..Default::default() };
        }
        if !e.carregado_do_disco {
            carregar_do_disco(ui.ctx(), &mut e);
        }
    }
    let externo = travar(estado).pedido_externo.take();
    if let Some(numero) = externo {
        if buscar {
            abrir_detalhe(estado, ui.ctx(), numero);
        } else {
            let mut e = travar(estado);
            e.selecionado = Some(numero);
            e.aba = Some(Aba::Resumo);
        }
    }
    let (pedir, tem_detalhe) = {
        let e = travar(estado);
        (e.pedido != cwd && buscar, e.selecionado.is_some())
    };
    if pedir {
        buscar_lista(estado, ui.ctx());
    }
    if tem_detalhe {
        desenhar_detalhe(ui, estado);
    } else {
        desenhar_lista(ui, estado);
    }
}

fn desenhar_lista(ui: &mut Ui, estado: &PrCompartilhado) {
    let mut e = travar(estado);
    let antes = e.prefs.clone();
    let visoes_antes = e.visoes.clone();
    if !e.na_tela {
        ui.horizontal(|ui| {
            ui.label(display("Pull requests", tipo::TITULO_SECAO, c_ink()));
            if ui.small_button("Atualizar").clicked() {
                e.pedido.clear();
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (v, rotulo) in lista::ENVOLVIMENTOS {
            if chip(ui, rotulo, e.prefs.involvement == v).clicked() {
                e.prefs.involvement = v;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (v, rotulo) in lista::ESTADOS {
            if chip(ui, &format!("{rotulo} "), e.prefs.state == v).clicked() {
                e.prefs.state = v;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut q = e.prefs.q.clone().unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut q).hint_text("Buscar título, número, autor, ramo ou rótulo").desired_width(220.0)).changed() {
            e.prefs.q = Some(q);
        }
        egui::ComboBox::from_id_salt("pr-ordem").selected_text(lista::ORDENS.iter().find(|o| o.0 == e.prefs.sort).map(|o| o.1).unwrap_or("")).show_ui(ui, |ui| {
            for (v, rotulo) in lista::ORDENS {
                if ui.selectable_label(e.prefs.sort == v, rotulo).clicked() {
                    e.prefs.sort = v;
                }
            }
        });
        if chip(ui, "Só rascunhos", e.prefs.draft == Some(lista::Rascunho::Only)).clicked() {
            e.prefs.draft = if e.prefs.draft == Some(lista::Rascunho::Only) { None } else { Some(lista::Rascunho::Only) };
        }
        if chip(ui, "Sem rascunhos", e.prefs.draft == Some(lista::Rascunho::Hide)).clicked() {
            e.prefs.draft = if e.prefs.draft == Some(lista::Rascunho::Hide) { None } else { Some(lista::Rascunho::Hide) };
        }
    });
    // Visões salvas: atalhos para combinações de filtros.
    ui.horizontal_wrapped(|ui| {
        let visoes = e.visoes.clone();
        for v in &visoes {
            let ativa = lista::visao_confere(v, &e.prefs);
            if chip(ui, &v.nome, ativa).clicked() {
                e.prefs = v.preferences.clone();
            }
            if ativa && ui.small_button("Remover visão").clicked() {
                lista::remover_visao(&mut e.visoes, &v.id);
            }
        }
        let sugestao = lista::nome_sugerido(&e.prefs);
        let mut nome = std::mem::take(&mut e.nome_visao);
        ui.add(egui::TextEdit::singleline(&mut nome).hint_text(if sugestao.is_empty() { "Nome da visão" } else { sugestao }).desired_width(140.0));
        if ui.small_button("Salvar visão").clicked() {
            let usar = if nome.trim().is_empty() { sugestao.to_owned() } else { nome.clone() };
            let prefs = e.prefs.clone();
            if lista::salvar_visao(&mut e.visoes, &usar, &prefs).is_some() {
                nome.clear();
            }
        }
        e.nome_visao = nome;
    });
    if e.prefs != antes || e.visoes != visoes_antes {
        e.prefs = lista::normalizar(&e.prefs);
        gravar_no_disco(&e);
    }
    if e.carregando {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Lendo o GitHub…").size(tipo::SECUNDARIO).color(c_muted()));
        });
    }
    // A falha aparece mesmo com a lista anterior na tela.
    if !e.nota.is_empty() && !e.carregando {
        match super::forja_tela::falha_da_gh(ui, &e.nota, e.na_tela) {
            Some(Acao::TentarDeNovo) => e.pedido.clear(),
            Some(Acao::EscolherPasta) => e.pede_pasta = true,
            _ => {}
        }
    }
    let grupos = lista::grupos(&e.lista, &e.prefs, &e.eu);
    if grupos.is_empty() {
        if !e.carregando && e.nota.is_empty() {
            let texto = if e.lista.is_empty() { "Este repositório não tem pull requests." } else { "Nenhum pull request combina com os filtros." };
            super::forja_tela::frase_com_acao(ui, texto, "", None);
        }
        return;
    }
    let mut abrir = None;
    let mut conversa = None;
    let vinculados = e.vinculos.clone();
    egui::ScrollArea::vertical().id_salt("t3-prs-rolagem").auto_shrink([false, false]).show(ui, |ui| {
        for g in &grupos {
            if !g.rotulo.is_empty() {
                ui.add_space(espaco::XS);
                ui.label(RichText::new(format!("{} ({})", g.rotulo, g.itens.len())).size(tipo::META).color(c_muted()));
            }
            for it in &g.itens {
                linha_do_pr(ui, it, vinculados.contains(&it.numero), &mut abrir, &mut conversa);
            }
        }
    });
    if conversa.is_some() {
        e.conversa = conversa;
    }
    if let Some(n) = abrir {
        drop(e);
        abrir_detalhe(estado, ui.ctx(), n);
    }
}

/// Uma linha da lista (`PullRequestListRow`) no desenho do vídeo: "#42" mudo e o título à esquerda; o selo do estado
/// (Aberto em contorno, Mesclado em branco), checagens, revisão, autor e tamanho à direita.
fn linha_do_pr(ui: &mut Ui, it: &Entrada, vinculado: bool, abrir: &mut Option<u64>, conversa: &mut Option<(u64, String)>) {
    let v = c_visual();
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        let larga = ui.available_width() >= 640.0;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            if larga {
                let mut meta = vec![it.autor.clone(), format!("+{} −{}", it.adicoes, it.remocoes)];
                meta.extend(it.rotulos.iter().take(3).cloned());
                ui.label(RichText::new(meta.join(" · ")).font(font(12.5, "dm")).color(v.texto_2));
            }
            for t in [texto_checagens(it.checagens), texto_revisao(it.revisao)].into_iter().flatten() {
                ui.label(RichText::new(t).font(font(12.5, "dm")).color(v.texto_2));
            }
            selo_estado(ui, it);
            if vinculado {
                visual::selo(ui, "Desta conversa", false);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(format!("#{}", it.numero)).font(font(14.0, "dm")).color(v.texto_3));
                let titulo = RichText::new(format!("#{} {}", it.numero, it.titulo)).font(font(14.0, "medio")).color(v.texto);
                // O número já está à esquerda em cinza; o botão guarda "#N título" para o rótulo acessível e os testes.
                let r = ui.add(egui::Button::new(RichText::new(&it.titulo).font(font(14.0, "medio")).color(v.texto)).frame(false).truncate()).on_hover_text(format!("{} · {} → {}", it.autor, it.ramo, it.base));
                let r = labeled(r, titulo.text());
                if r.clicked() {
                    *abrir = Some(it.numero);
                }
                r.context_menu(|ui| {
                    if ui.button("Iniciar conversa").clicked() {
                        *conversa = Some((it.numero, crate::t3::paineis::forja::pedido_do_pr(it.numero, &it.titulo, &it.url, &it.ramo, &it.base)));
                        ui.close();
                    }
                    menu_do_link(ui, it.numero, &it.url);
                });
            });
        });
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, v.grade));
}

/// O estado do PR como o vídeo diz: o selo e se é o final (Mesclado vira a pílula branca).
fn estado_do_detalhe(d: &Detalhe) -> (&'static str, bool) {
    match (d.estado.as_str(), d.rascunho) {
        ("MERGED", _) => ("Mesclado", true),
        ("CLOSED", _) => ("Fechado", false),
        (_, true) => ("Rascunho", false),
        _ => ("Aberto", false),
    }
}

/// O detalhe do PR no desenho do vídeo (q_085–091): o cartão com "#42" mudo + título e o selo do estado, o ramo em
/// mono, o cartão "Verificações N de M" com giro/✓ por checagem e, embaixo, as ações com o botão branco "Mesclar"
/// (que vira "✓ Mesclado" escuro). As abas Resumo, Linha do tempo, Código e Guia seguem embaixo, num segmentado.
fn desenhar_detalhe(ui: &mut Ui, estado: &PrCompartilhado) {
    let mut e = travar(estado);
    let v = c_visual();
    let mut voltar = false;
    let mut acoes: Vec<(Vec<String>, u64)> = Vec::new();
    let mut atualizar: Vec<u64> = Vec::new();
    let mut abrir_outro: Option<u64> = None;
    // A barra de cima do detalhe: voltar à lista e os atalhos do PR.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        if visual::chip(ui, None, "Voltar").clicked() {
            voltar = true;
        }
        // `useOpenPanelPullRequestUrl`: copiar e abrir valem já antes do detalhe chegar, com o endereço ligado.
        let url = super::ajuda_pr_url::url_do_pr_no_painel(e.selecionado, e.detalhe.as_ref().map(|d| (d.numero, d.url.as_str())), &e.url_ligada);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            if let Some(pedido) = e.detalhe.as_ref().map(|d| (d.numero, crate::t3::paineis::forja::pedido_do_pr(d.numero, &d.titulo, &d.url, &d.ramo, &d.base)))
                && visual::chip(ui, Some(Icon::Chat), "Iniciar conversa").on_hover_text("Abre uma conversa nova com este PR no compositor").clicked()
            {
                e.conversa = Some(pedido);
            }
            if let Some(url) = url {
                if visual::chip(ui, Some(Icon::External), "Abrir no GitHub").clicked() {
                    abrir_no_sistema_url(&url);
                }
                if visual::chip(ui, Some(Icon::Copy), "Copiar link").on_hover_text(&url).clicked() {
                    copiar(ui.ctx(), url.clone());
                    super::ajuda_anuncio::anunciar(ui.ctx(), "Link do PR copiado.");
                }
            }
        });
    });
    if voltar {
        e.selecionado = None;
        e.detalhe = None;
        return;
    }
    ui.add_space(espaco::M);
    if e.detalhe_carregando {
        ui.spinner();
        return;
    }
    let Some(d) = e.detalhe.clone() else {
        let r = e.resultado.clone();
        if r.is_empty() {
            super::forja_tela::frase_com_acao(ui, "Não consegui abrir este pull request.", "", None);
        } else if super::forja_tela::falha_da_gh(ui, &r, false) == Some(Acao::TentarDeNovo)
            && let Some(n) = e.selecionado
        {
            e.resultado.clear();
            drop(e);
            abrir_detalhe(estado, ui.ctx(), n);
        }
        return;
    };
    // Atualiza as checagens e o estado a cada 30 s enquanto o detalhe está aberto (`usePullRequestChecksRefresh`).
    let agora = ui.input(|i| i.time);
    if e.detalhe_em == 0.0 {
        e.detalhe_em = agora;
    }
    if agora - e.detalhe_em >= 30.0 && !e.detalhe_carregando {
        e.detalhe_em = agora;
        atualizar.push(d.numero);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
    let aberto = d.estado == "OPEN";
    let mesclado = d.estado == "MERGED";

    egui::ScrollArea::vertical().id_salt("t3-pr-detalhe").auto_shrink([false, false]).show(ui, |ui| {
        // T3 #39319: setas e PageUp/PageDown rolam o PR depois de um clique no painel ou quando ele abre.
        let id_aberto = egui::Id::new("t3-pr-detalhe-aberto");
        let abriu = ui.data(|dd| dd.get_temp::<Option<u64>>(id_aberto)).flatten() != e.selecionado;
        ui.data_mut(|dd| dd.insert_temp(id_aberto, e.selecionado));
        crate::desktop::rolar_por_teclado(ui, egui::Id::new("t3-pr-detalhe"), ui.clip_rect(), abriu);
        ui.spacing_mut().item_spacing.y = 0.0;

        // --- O cartão do PR.
        visual::cartao_com(ui, vec2(30.0, 26.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let largura = ui.available_width();
            match e.novo_titulo.clone() {
                Some(mut t) => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = espaco::S;
                        visual::campo(ui, &mut t, "Título do pull request", (largura - 240.0).max(160.0), false);
                        if visual::botao_principal_em(ui, None, "Salvar título", 32.0).clicked() {
                            if let Ok(a) = det::args_titulo(d.numero, &t) {
                                acoes.push((a, d.numero));
                            }
                            e.novo_titulo = None;
                        } else if visual::botao_secundario_em(ui, None, "Cancelar", 32.0).clicked() {
                            e.novo_titulo = None;
                        } else {
                            e.novo_titulo = Some(t);
                        }
                    });
                }
                None => {
                    let (selo, final_) = estado_do_detalhe(&d);
                    let (linha, _) = ui.allocate_exact_size(vec2(largura, 32.0), Sense::hover());
                    let p = ui.painter();
                    icon(p, Rect::from_center_size(pos2(linha.left() + 10.0, linha.center().y), Vec2::splat(20.0)), Icon::PullRequest, v.texto);
                    let numero = p.text(pos2(linha.left() + 30.0, linha.center().y), Align2::LEFT_CENTER, format!("#{}", d.numero), font(20.0, "dm"), v.texto_3);
                    let selo_w = ui.painter().layout_no_wrap(selo.to_owned(), font(13.0, "dm-bold"), v.texto).size().x + 24.0;
                    let fim_do_titulo = linha.right() - selo_w - 44.0;
                    let clip = p.with_clip_rect(Rect::from_min_max(linha.min, pos2(fim_do_titulo, linha.bottom())));
                    let titulo = clip.text(pos2(numero.right() + 8.0, linha.center().y), Align2::LEFT_CENTER, &d.titulo, font(20.0, "dm-bold"), v.texto);
                    let r = ui.interact(titulo.intersect(Rect::from_min_max(linha.min, pos2(fim_do_titulo, linha.bottom()))), ui.id().with("pr-titulo"), Sense::hover());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &d.titulo));
                    // O lápis de editar o título, logo depois dele.
                    let lapis = Rect::from_center_size(pos2((titulo.right() + 18.0).min(fim_do_titulo + 18.0), linha.center().y), Vec2::splat(28.0));
                    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lapis).layout(Layout::left_to_right(Align::Center)));
                    if super::super::pagina::botao_do_cabecalho(&mut filho, Icon::Pencil, "Editar título", false).clicked() {
                        e.novo_titulo = Some(d.titulo.clone());
                    }
                    visual::pintar_selo(ui.painter(), Rect::from_min_max(pos2(linha.right() - selo_w, linha.center().y - 13.0), pos2(linha.right(), linha.center().y + 13.0)), selo, final_);
                    let r = ui.interact(Rect::from_min_max(pos2(linha.right() - selo_w, linha.top()), linha.max), ui.id().with("pr-selo"), Sense::hover());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, selo));
                }
            }
            ui.add_space(10.0);
            let arquivos = d.arquivos.len();
            let mut ramo = format!("{} → {}", d.ramo, d.base);
            if arquivos > 0 {
                ramo.push_str(&format!(" · {arquivos} arquivo{}", if arquivos == 1 { "" } else { "s" }));
            }
            ramo.push_str(&format!(" · +{} −{}", d.adicoes, d.remocoes));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = espaco::S;
                ui.add(egui::Label::new(RichText::new(ramo).font(visual::mono(13.5)).color(v.texto_2)).truncate());
                if !d.autor.is_empty() {
                    ui.label(RichText::new(format!("· {}", d.autor)).font(font(13.5, "dm")).color(v.texto_3));
                }
            });

            // Verificações.
            if !d.checagens.is_empty() {
                ui.add_space(18.0);
                let ok = d.checagens.iter().filter(|c| c.1 == "sucesso").count();
                let falhas = d.checagens.iter().filter(|c| c.1 == "falha").count();
                let pendentes = d.checagens.iter().filter(|c| c.1 == "pendente").count();
                let fundo = ui.painter().add(egui::Shape::Noop);
                let dentro = Frame::new().inner_margin(margem(16.0, 4.0)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_min_width(ui.available_width());
                    let largura = ui.available_width();
                    let (cab, resposta) = ui.allocate_exact_size(vec2(largura, 38.0), Sense::hover());
                    let resumo = format!("Checagens: {ok} ok · {falhas} falhas · {pendentes} pendentes");
                    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &resumo));
                    ui.painter().text(pos2(cab.left(), cab.center().y), Align2::LEFT_CENTER, "Verificações", font(15.0, "dm-bold"), v.texto);
                    ui.painter().text(pos2(cab.right(), cab.center().y), Align2::RIGHT_CENTER, format!("{ok} de {}", d.checagens.len()), font(15.0, "dm"), v.texto_2);
                    for (nome, r) in &d.checagens {
                        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 41.0), Sense::hover());
                        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, nome));
                        let p = ui.painter();
                        p.line_segment([linha.left_top(), linha.right_top()], Stroke::new(1.0_f32, v.grade));
                        let c = pos2(linha.left() + 9.0, linha.center().y);
                        match r.as_str() {
                            "sucesso" => visual::check(p, c, 16.0, v.texto),
                            "falha" => {
                                let s = Stroke::new(1.8_f32, v.texto_2);
                                p.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], s);
                                p.line_segment([c + vec2(-4.5, 4.5), c + vec2(4.5, -4.5)], s);
                            }
                            _ => visual::giro(p, c, 6.5, v.texto_2),
                        }
                        let clip = p.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 90.0, linha.bottom())));
                        clip.text(pos2(linha.left() + 26.0, linha.center().y), Align2::LEFT_CENTER, nome, visual::mono(14.0), v.texto);
                        let direita = match r.as_str() {
                            "falha" => "falhou",
                            "pendente" => "rodando",
                            _ => "",
                        };
                        p.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, direita, font(14.0, "dm"), v.texto_2);
                    }
                });
                ui.painter().set(fundo, egui::Shape::rect_stroke(dentro.response.rect, 12, Stroke::new(1.0_f32, v.divisor), StrokeKind::Inside));
            }

            // As ações: o que dá para fazer com o PR à esquerda e o "Mesclar" branco à direita.
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.set_min_height(visual::medida::BOTAO);
                ui.spacing_mut().item_spacing.x = espaco::S;
                let mesclavel = match d.mesclavel.as_str() {
                    "MERGEABLE" if aberto => "Sem conflitos com a base",
                    "CONFLICTING" if aberto => "Tem conflitos com a base",
                    _ => "",
                };
                if !mesclavel.is_empty() {

                    ui.label(RichText::new(mesclavel).font(font(14.0, "dm")).color(v.texto_2));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::S;
                    if mesclado {
                        // "✓ Mesclado" escuro, como no fim do vídeo.
                        let g = ui.painter().layout_no_wrap("Mesclado".into(), font(14.0, "dm-bold"), v.texto);
                        let (r, resposta) = ui.allocate_exact_size(vec2(g.size().x + 54.0, visual::medida::BOTAO), Sense::hover());
                        ui.painter().rect_filled(r, 19, v.elevado);
                        visual::check(ui.painter(), pos2(r.left() + 22.0, r.center().y), 15.0, v.texto);
                        ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, v.texto);
                        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Mesclado"));
                    } else if aberto && !d.rascunho {
                        let mais = super::super::pagina::botao_do_cabecalho(ui, Icon::ChevronDown, "Outras formas de mesclar", false);
                        egui::Popup::menu(&mais).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                            ui.set_min_width(180.0);
                            for (m, rotulo) in [("squash", "Mesclar (squash)"), ("rebase", "Mesclar (rebase)")] {
                                if ui.button(rotulo).clicked() {
                                    acoes.push((crate::gitops::merge_args(&d.numero.to_string(), m), d.numero));
                                    ui.close();
                                }
                            }
                        });
                        if visual::botao_principal(ui, Some(Icon::PullRequest), "Mesclar").clicked() {
                            acoes.push((crate::gitops::merge_args(&d.numero.to_string(), "merge"), d.numero));
                        }
                    }
                    if !mesclado && visual::botao_secundario(ui, None, if aberto { "Fechar" } else { "Reabrir" }).clicked() {
                        acoes.push((det::args_fechar_ou_reabrir(d.numero, !aberto), d.numero));
                    }
                    if d.rascunho {
                        if visual::botao_secundario(ui, None, "Marcar como pronto").clicked() {
                            acoes.push((det::args_rascunho(d.numero, false), d.numero));
                        }
                    } else if aberto && visual::botao_secundario(ui, None, "Voltar para rascunho").clicked() {
                        acoes.push((det::args_rascunho(d.numero, true), d.numero));
                    }
                });
            });
        });

        // --- As abas.
        ui.add_space(espaco::L);
        let aba_atual = e.aba.unwrap_or(Aba::Resumo);
        let rotulos: Vec<&str> = det::ABAS.iter().map(|(_, r)| *r).collect();
        let atual = det::ABAS.iter().position(|(a, _)| *a == aba_atual).unwrap_or(0);
        if let Some(novo) = visual::segmentado_compacto(ui, "pr-abas", &rotulos, atual) {
            e.aba = Some(det::ABAS[novo].0);
        }
        ui.add_space(espaco::M);
        let aba = e.aba.unwrap_or(Aba::Resumo);
        visual::cartao(ui, |ui| {
            ui.spacing_mut().item_spacing.y = espaco::S;
            match aba {
                Aba::Resumo => resumo_do_pr(ui, &mut e, &d, &mut acoes, &mut abrir_outro),
                Aba::LinhaDoTempo => linha_do_tempo_do_pr(ui, &mut e, &d, &mut acoes),
                Aba::Codigo => codigo_do_pr(ui, &mut e, &d),
                Aba::Guia => guia_do_pr(ui, &d),
            }
        });
        ui.add_space(espaco::XL);
    });
    if !e.resultado.is_empty() {
        ui.label(RichText::new(e.resultado.clone()).font(font(12.5, "dm")).color(v.texto_2));
    }
    drop(e);
    for (a, n) in acoes {
        executar(estado, ui.ctx(), a, n);
    }
    for n in atualizar {
        reler_detalhe(estado, ui.ctx(), n);
    }
    if let Some(n) = abrir_outro {
        abrir_detalhe(estado, ui.ctx(), n);
    }
}

/// Um rótulo cinza de propriedade ("Etiquetas", "Revisores", "Base"), na coluna da esquerda do Resumo.
fn rotulo_de_propriedade(ui: &mut Ui, texto: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(88.0, visual::medida::CHIP), Sense::hover());
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, texto, font(13.0, "dm"), c_visual().texto_2);
}

/// A aba Resumo: etiquetas, revisores, base, vínculo com a conversa, pilha, reações, detalhamento e a descrição.
fn resumo_do_pr(ui: &mut Ui, e: &mut EstadoPr, d: &Detalhe, acoes: &mut Vec<(Vec<String>, u64)>, abrir_outro: &mut Option<u64>) {
    let v = c_visual();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        rotulo_de_propriedade(ui, "Etiquetas");
        for r in &d.rotulos {
            if visual::chip(ui, None, &format!("{r} ✕")).on_hover_text("Remover etiqueta").clicked() {
                acoes.push((det::args_rotulo(d.numero, r, false), d.numero));
            }
        }
        visual::campo(ui, &mut e.novo_rotulo, "Nova etiqueta", 130.0, false);
        ui.add_space(6.0); // TODO v022: tirar quando o `visual::campo` deixar o cursor no fim do campo (PEDIDOS.md)
        if visual::chip(ui, Some(Icon::Plus), "Adicionar etiqueta").clicked() && !e.novo_rotulo.trim().is_empty() {
            acoes.push((det::args_rotulo(d.numero, e.novo_rotulo.trim(), true), d.numero));
            e.novo_rotulo.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        rotulo_de_propriedade(ui, "Revisores");
        for r in &d.revisores {
            if visual::chip(ui, None, &format!("{r} ✕")).on_hover_text("Remover revisor").clicked() {
                acoes.push((det::args_revisor(d.numero, r, false), d.numero));
            }
        }
        visual::campo(ui, &mut e.novo_revisor, "login", 110.0, false);
        ui.add_space(6.0); // TODO v022: idem
        if visual::chip(ui, Some(Icon::Plus), "Adicionar revisor").clicked() && !e.novo_revisor.trim().is_empty() {
            acoes.push((det::args_revisor(d.numero, e.novo_revisor.trim(), true), d.numero));
            e.novo_revisor.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        rotulo_de_propriedade(ui, "Base");
        visual::campo(ui, &mut e.nova_base, d.base.as_str(), 130.0, true);
        ui.add_space(6.0); // TODO v022: idem
        if visual::chip(ui, None, "Mudar base").clicked() {
            match det::args_base(d.numero, e.nova_base.trim()) {
                Ok(a) => {
                    acoes.push((a, d.numero));
                    e.nova_base.clear();
                }
                Err(m) => e.resultado = m,
            }
        }
        let ligado = e.vinculos.contains(&d.numero);
        if visual::chip_alternavel(ui, Some(Icon::Chat), if ligado { "Desligar da conversa" } else { "Ligar à conversa" }, ligado).clicked() {
            if ligado {
                e.vinculos.retain(|n| *n != d.numero);
            } else {
                e.vinculos.push(d.numero);
            }
            gravar_no_disco(e);
        }
    });
    let tuplas: Vec<(u64, String, String)> = e.lista.iter().map(|p| (p.numero, p.ramo.clone(), p.base.clone())).collect();
    let pilha = det::pilha(&tuplas, d.numero);
    if !pilha.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            rotulo_de_propriedade(ui, "Pilha");
            for n in &pilha {
                let rotulo = format!("#{n}");
                let r = if *n == d.numero { visual::chip_ligado(ui, None, &rotulo) } else { visual::chip(ui, None, &rotulo) };
                if r.clicked() && *n != d.numero {
                    *abrir_outro = Some(*n);
                }
            }
        });
    }
    crate::desktop::pr_graphql::barra_do_pr(ui, &e.cwd, d.numero, &d.reacoes); // ENCAIXE paridade-c: reagir ao PR (T3 PullRequestReactions)
    let partes = det::detalhamento(&d.arquivos);
    if !partes.is_empty() {
        ui.add_space(espaco::S);
        visual::divisor(ui);
        ui.add_space(espaco::S);
        ui.label(RichText::new("Detalhamento das mudanças").font(font(14.0, "medio")).color(v.texto));
        for (c, a, r) in partes {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}: +{a} −{r}", det::rotulo_categoria(c))).font(font(13.0, "dm")).color(v.texto_2));
            });
        }
    }
    ui.add_space(espaco::S);
    visual::divisor(ui);
    ui.add_space(espaco::S);
    if d.corpo.trim().is_empty() {
        ui.label(RichText::new("Sem descrição.").font(font(14.0, "dm")).color(v.texto_2));
    } else {
        // T3 #41073: a descrição é Markdown, e o link de arquivo abre na aba Arquivos pela raiz do repositório do PR.
        let mut link: Option<String> = None;
        crate::desktop::inicio::markdown(ui, &d.corpo, &mut |href: &str| link = Some(href.to_owned()));
        if let Some(href) = link {
            abrir_link_da_descricao(ui.ctx(), &e.cwd, &href);
        }
    }
}

/// A aba Linha do tempo: eventos, conversas de revisão e o campo de comentar/revisar.
fn linha_do_tempo_do_pr(ui: &mut Ui, e: &mut EstadoPr, d: &Detalhe, acoes: &mut Vec<(Vec<String>, u64)>) {
    let v = c_visual();
    if d.eventos.is_empty() {
        ui.label(RichText::new("Nada na linha do tempo ainda.").font(font(14.0, "dm")).color(v.texto_2));
    }
    for ev in &d.eventos {
        let verbo = match ev.tipo {
            TipoEvento::Commit => "fez commit",
            TipoEvento::Comentario => "comentou",
            TipoEvento::Aprovou => "aprovou",
            TipoEvento::PediuMudancas => "pediu mudanças",
            TipoEvento::Revisou => "revisou",
        };
        crate::desktop::linha_de_autor(ui, RichText::new(format!("{} {verbo} · {}", ev.autor, ev.data.get(..10).unwrap_or(&ev.data))).font(font(12.5, "dm")).color(v.texto_2));
        if !ev.texto.trim().is_empty() {
            ui.add(egui::Label::new(RichText::new(&ev.texto).font(font(14.0, "dm")).color(v.texto)).wrap());
        }
        if ev.tipo == TipoEvento::Comentario {
            crate::desktop::pr_graphql::barra_do_comentario(ui, &e.cwd, d.numero, &ev.autor, &ev.data, &ev.reacoes); // ENCAIXE paridade-c
        } else if !ev.reacoes.is_empty() {
            ui.label(ev.reacoes.iter().map(|(em, n)| format!("{em} {n}")).collect::<Vec<_>>().join("  "));
        }
        ui.add_space(espaco::XS);
    }
    crate::desktop::pr_graphql::conversas_de_revisao(ui, &e.cwd, d.numero); // ENCAIXE paridade-c: resolver conversa (T3 PullRequestResolveThreadButton)
    visual::divisor(ui);
    ui.add(egui::TextEdit::multiline(&mut e.rascunho_comentario).hint_text("Comentar neste pull request").desired_rows(3).desired_width(f32::INFINITY));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::S;
        let corpo = e.rascunho_comentario.clone();
        if ui.add_enabled_ui(!corpo.trim().is_empty(), |ui| visual::botao_principal_em(ui, None, "Comentar", 32.0)).inner.clicked() {
            acoes.push((det::args_comentar(d.numero, &corpo), d.numero));
            e.rascunho_comentario.clear();
        }
        for (acao, rotulo) in [("approve", "Aprovar"), ("request-changes", "Pedir mudanças"), ("comment", "Enviar revisão")] {
            if visual::botao_secundario_em(ui, None, rotulo, 32.0).clicked() {
                match det::args_revisar(d.numero, acao, &corpo) {
                    Ok(a) => {
                        acoes.push((a, d.numero));
                        e.rascunho_comentario.clear();
                    }
                    Err(m) => e.resultado = m,
                }
            }
        }
    });
}

/// A aba Código: os arquivos com a caixa "Visto" e o diff de cada um.
fn codigo_do_pr(ui: &mut Ui, e: &mut EstadoPr, d: &Detalhe) {
    let v = c_visual();
    let itens: Vec<(String, String)> = d.arquivos.iter().map(|a| (a.caminho.clone(), vistos::revisao(&format!("{}:{}:{}", a.caminho, a.adicoes, a.remocoes)))).collect();
    ui.label(RichText::new(format!("{} de {} arquivos vistos", e.vistos.contar(&itens), itens.len())).font(font(13.0, "dm")).color(v.texto_2));
    for (a, (caminho, rev)) in d.arquivos.iter().zip(&itens) {
        let estado_v = e.vistos.estado(caminho, rev);
        ui.horizontal(|ui| {
            let mut visto = estado_v == vistos::Estado::Visto;
            if ui.checkbox(&mut visto, "").on_hover_text("Marcar como visto").changed() {
                e.vistos.alternar(caminho, rev);
                gravar_no_disco(e);
            }
            ui.label(RichText::new(caminho).font(visual::mono(13.5)).color(v.texto));
            ui.label(RichText::new(format!("+{} −{}", a.adicoes, a.remocoes)).font(visual::mono(12.5)).color(v.texto_2));
            if estado_v == vistos::Estado::Obsoleto {
                visual::selo(ui, "Mudou depois de visto", false);
            }
        });
        crate::desktop::pr_diff_arquivo::diff_do_arquivo(ui, &e.cwd, d.numero, caminho); // ENCAIXE paridade-c: diff do arquivo do PR (T3 PullRequestCodeTab)
    }
}

/// A aba Guia: as paradas sugeridas para ler o PR.
fn guia_do_pr(ui: &mut Ui, d: &Detalhe) {
    let v = c_visual();
    let paradas = det::guia(&d.arquivos);
    if paradas.is_empty() {
        ui.label(RichText::new("Sem arquivos para guiar.").font(font(14.0, "dm")).color(v.texto_2));
    }
    for (i, p) in paradas.iter().enumerate() {
        ui.label(RichText::new(format!("{}. {} (+{} −{})", i + 1, p.titulo, p.adicoes, p.remocoes)).font(font(14.0, "medio")).color(v.texto));
        for f in &p.arquivos {
            ui.label(RichText::new(f).font(visual::mono(13.0)).color(v.texto_2));
        }
    }
}

/// Menu de contexto de um link de PR (`pullRequestLinkContextMenu`): copiar número, copiar link e abrir.
fn menu_do_link(ui: &mut Ui, numero: u64, url: &str) {
    if ui.button("Copiar número").clicked() {
        copiar(ui.ctx(), format!("#{numero}"));
        ui.close();
    }
    if !url.is_empty() {
        if ui.button("Copiar link").clicked() {
            copiar(ui.ctx(), url.to_owned());
            ui.close();
        }
        if ui.button("Abrir no GitHub").clicked() {
            abrir_no_sistema_url(url);
            ui.close();
        }
    }
}

/// Copia para a área de transferência e guarda o último texto copiado (para os testes).
fn copiar(ctx: &egui::Context, texto: String) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-ultimo-copiado"), texto.clone()));
    ctx.copy_text(texto);
}

/// Link da descrição do PR: endereço da web vai ao navegador; arquivo abre na aba Arquivos, resolvido na raiz do
/// repositório do PR (`git rev-parse --show-toplevel`, fora da janela) quando ela não é a pasta da conversa.
pub(in crate::desktop) fn abrir_link_da_descricao(ctx: &egui::Context, cwd: &str, href: &str) {
    use crate::contratos::link_descricao_pr as ldp;
    if ldp::e_endereco_web(href) {
        abrir_no_sistema_url(href.trim());
        return;
    }
    let (ctx, cwd, href) = (ctx.clone(), cwd.to_owned(), href.to_owned());
    std::thread::spawn(move || {
        let raiz = crate::gitops::git_output(std::path::Path::new(&cwd), &["rev-parse", "--show-toplevel"]).unwrap_or_default();
        let destino = ldp::caminho_no_painel(&href, raiz.trim(), &cwd);
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("t3-arquivos-abrir"), destino);
            d.insert_temp(egui::Id::new("t3-aba-direita"), super::painel_direito::AbaDireita::Arquivos);
        });
        ctx.request_repaint();
    });
}

fn abrir_no_sistema_url(url: &str) {
    super::painel_direito::abrir_no_sistema(std::path::Path::new(url));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    fn entrada(n: u64, estado: EstadoLista, titulo: &str) -> Entrada {
        Entrada { numero: n, titulo: titulo.into(), estado, rascunho: false, autor: "ana".into(), rotulos: vec![], revisao: Revisao::None, checagens: Checagens::None, atualizado: String::new(), criado: String::new(), adicoes: 1, remocoes: 1, revisores: vec![], ramo: "b".into(), base: "main".into(), url: String::new() }
    }

    fn semeado(dir: &str) -> PrCompartilhado {
        let e: PrCompartilhado = Arc::new(Mutex::new(EstadoPr { cwd: dir.into(), pedido: dir.into(), carregado_do_disco: true, ..Default::default() }));
        travar(&e).lista = vec![entrada(1, EstadoLista::Open, "Primeiro aberto"), entrada(2, EstadoLista::Merged, "Segundo mesclado")];
        e
    }

    // Lista de PR: clicar em "Mesclados" troca o filtro de estado e a lista passa a mostrar só os mesclados.
    #[test]
    fn clicar_no_filtro_de_estado_muda_a_lista() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let estado = semeado(dir.to_str().unwrap());
        let e2 = estado.clone();
        let cwd = dir.to_str().unwrap().to_owned();
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &e2, &cwd, false)
        });
        h.run();
        h.get_by_label_contains("Primeiro aberto");
        assert!(h.query_by_label_contains("Segundo mesclado").is_none());
        h.get_by_label("Mesclados ").click();
        h.run();
        h.get_by_label_contains("Segundo mesclado");
        assert!(h.query_by_label_contains("Primeiro aberto").is_none());
        assert_eq!(travar(&estado).prefs.state, EstadoLista::Merged);
        assert!(arquivo_prefs(dir.to_str().unwrap()).exists(), "preferência gravada no disco");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Menu de contexto do link do PR (botão direito): "Copiar número" copia #1.
    #[test]
    fn menu_do_link_copia_o_numero() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui-menu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = semeado(&cwd);
        travar(&estado).vinculos = vec![1];
        let e2 = estado.clone();
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &e2, &cwd, false)
        });
        h.run();
        h.get_by_label_contains("Primeiro aberto").click_secondary();
        h.run();
        h.get_by_label("Copiar número").click();
        h.run();
        let copiado: Option<String> = h.ctx.data(|d| d.get_temp(egui::Id::new("t3-ultimo-copiado")));
        let copiado = copiado.as_deref() == Some("#1");
        assert!(copiado, "Copiar número copia #1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Detalhe de PR: as quatro abas existem e a aba Código marca arquivo como visto.
    #[test]
    fn detalhe_tem_quatro_abas_e_marca_arquivo_visto() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = semeado(&cwd);
        {
            let mut e = travar(&estado);
            e.selecionado = Some(1);
            e.detalhe = Some(Detalhe { numero: 1, titulo: "Primeiro aberto".into(), estado: "OPEN".into(), autor: "ana".into(), base: "main".into(), ramo: "b".into(), arquivos: vec![det::Arquivo { caminho: "src/a.rs".into(), adicoes: 3, remocoes: 1 }], ..Default::default() });
        }
        let e2 = estado.clone();
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &e2, &cwd, false)
        });
        h.run();
        for r in ["Resumo", "Linha do tempo", "Código", "Guia"] {
            h.get_by_label(r);
        }
        h.get_by_label("Código").click();
        h.run();
        h.get_by_label_contains("0 de 1 arquivos vistos");
        h.get_by_label_contains("src/a.rs");
        h.get_by_label("Guia").click();
        h.run();
        h.get_by_label_contains("1. src");
        h.get_by_label("Voltar").click();
        h.run();
        assert!(travar(&estado).selecionado.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Resumo do PR: checagens contadas, pilha de PRs, e "Ligar à conversa" grava o vínculo no disco.
    #[test]
    fn resumo_mostra_checagens_pilha_e_liga_a_conversa() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = semeado(&cwd);
        {
            let mut e = travar(&estado);
            let mut segundo = entrada(2, EstadoLista::Open, "Segundo");
            segundo.ramo = "topo".into();
            segundo.base = "b".into();
            e.lista.push(segundo);
            e.selecionado = Some(1);
            e.detalhe_em = 1.0e9;
            e.detalhe = Some(Detalhe { numero: 1, titulo: "Primeiro aberto".into(), estado: "OPEN".into(), autor: "ana".into(), base: "main".into(), ramo: "b".into(), checagens: vec![("build".into(), "sucesso".into()), ("lint".into(), "falha".into())], ..Default::default() });
        }
        let (e2, c2) = (estado.clone(), cwd.clone());
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &e2, &c2, false)
        });
        h.run();
        h.get_by_label_contains("Checagens: 1 ok · 1 falhas · 0 pendentes");
        h.get_by_label_contains("build");
        h.get_by_label("#2");
        h.get_by_label("Ligar à conversa").click();
        h.run();
        h.get_by_label("Desligar da conversa");
        assert_eq!(travar(&estado).vinculos, vec![1]);
        assert!(std::fs::read_to_string(arquivo_prefs(&cwd)).unwrap().contains("\"vinculos\":[1]"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn mostrar(estado: &PrCompartilhado, cwd: &str) -> Harness<'static> {
        let (e2, c2) = (estado.clone(), cwd.to_owned());
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &e2, &c2, false)
        });
        h.run();
        h
    }

    fn com_detalhe(dir: &str) -> PrCompartilhado {
        let estado = semeado(dir);
        {
            let mut e = travar(&estado);
            e.selecionado = Some(7);
            e.detalhe_em = 1.0e9;
            e.gravar_comandos = Some(Vec::new());
            e.detalhe = Some(Detalhe { numero: 7, titulo: "Sete".into(), estado: "OPEN".into(), autor: "ana".into(), base: "main".into(), ramo: "f".into(), rotulos: vec!["bug".into()], revisores: vec!["bia".into()], ..Default::default() });
        }
        estado
    }

    // Botões do detalhe do PR: cada clique monta o comando certo do `gh` (etiqueta, revisor, base, fechar, título).
    #[test]
    fn botoes_do_resumo_montam_os_comandos_do_gh() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = com_detalhe(&cwd);
        let mut h = mostrar(&estado, &cwd);
        {
            let mut e = travar(&estado);
            e.novo_rotulo = "ui".into();
            e.novo_revisor = "caio".into();
            e.nova_base = "develop".into();
        }
        h.run();
        h.get_by_label("Adicionar etiqueta").click();
        h.run();
        h.get_by_label("Adicionar revisor").click();
        h.run();
        h.get_by_label("Mudar base").click();
        h.run();
        h.get_by_label("bug ✕").click();
        h.run();
        h.get_by_label("Fechar").click();
        h.run();
        let cmds = travar(&estado).gravar_comandos.clone().unwrap();
        let junto: Vec<String> = cmds.iter().map(|c| c.join(" ")).collect();
        assert!(junto.iter().any(|c| c.contains("pr edit 7") && c.contains("--add-label") && c.contains("ui")), "{junto:?}");
        assert!(junto.iter().any(|c| c.contains("--add-reviewer") && c.contains("caio")), "{junto:?}");
        assert!(junto.iter().any(|c| c.contains("--base") && c.contains("develop")), "{junto:?}");
        assert!(junto.iter().any(|c| c.contains("--remove-label") && c.contains("bug")), "{junto:?}");
        assert!(junto.iter().any(|c| c.starts_with("pr close 7")), "{junto:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Aba Linha do tempo: Comentar e Aprovar mandam o texto escrito; "Pedir mudanças" sem texto é recusado.
    #[test]
    fn linha_do_tempo_comenta_aprova_e_exige_texto_para_pedir_mudancas() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui5-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = com_detalhe(&cwd);
        travar(&estado).aba = Some(Aba::LinhaDoTempo);
        let mut h = mostrar(&estado, &cwd);
        h.get_by_label("Pedir mudanças").click();
        h.run();
        assert!(travar(&estado).gravar_comandos.clone().unwrap().is_empty(), "sem texto não envia");
        travar(&estado).rascunho_comentario = "ficou bom".into();
        h.run();
        h.get_by_label("Aprovar").click();
        h.run();
        travar(&estado).rascunho_comentario = "outra coisa".into();
        h.run();
        h.get_by_label("Comentar").click();
        h.run();
        let junto: Vec<String> = travar(&estado).gravar_comandos.clone().unwrap().iter().map(|c| c.join(" ")).collect();
        assert!(junto.iter().any(|c| c.starts_with("pr review 7") && c.contains("--approve")), "{junto:?}");
        assert!(junto.iter().any(|c| c.starts_with("pr comment 7") && c.contains("outra coisa")), "{junto:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Título editável: "Editar título" abre o campo, "Salvar título" manda o `gh pr edit --title`.
    #[test]
    fn editar_titulo_manda_o_novo_titulo() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui6-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = com_detalhe(&cwd);
        let mut h = mostrar(&estado, &cwd);
        h.get_by_label("Editar título").click();
        h.run();
        travar(&estado).novo_titulo = Some("Sete melhor".into());
        h.run();
        h.get_by_label("Salvar título").click();
        h.run();
        let junto: Vec<String> = travar(&estado).gravar_comandos.clone().unwrap().iter().map(|c| c.join(" ")).collect();
        assert!(junto.iter().any(|c| c.starts_with("pr edit 7") && c.contains("--title") && c.contains("Sete melhor")), "{junto:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Visões salvas: salvar a visão atual grava no disco e aparece como chip; remover tira do disco.
    #[test]
    fn visao_salva_aparece_e_grava_no_disco() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui7-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = semeado(&cwd);
        travar(&estado).nome_visao = "Minhas abertas".into();
        let mut h = mostrar(&estado, &cwd);
        h.get_by_label("Salvar visão").click();
        h.run();
        h.get_by_label("Minhas abertas");
        assert!(std::fs::read_to_string(arquivo_prefs(&cwd)).unwrap().contains("Minhas abertas"));
        assert_eq!(travar(&estado).visoes.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Detalhamento das mudanças no Resumo do PR.
    #[test]
    fn resumo_mostra_detalhamento() {
        let dir = std::env::temp_dir().join(format!("rz-pr-ui8-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap().to_owned();
        let estado = com_detalhe(&cwd);
        {
            let mut e = travar(&estado);
            if let Some(d) = e.detalhe.as_mut() {
                d.arquivos = vec![det::Arquivo { caminho: "src/a.rs".into(), adicoes: 4, remocoes: 1 }, det::Arquivo { caminho: "docs/x.md".into(), adicoes: 2, remocoes: 0 }];
            }
        }
        let mut h = mostrar(&estado, &cwd);
        h.get_by_label_contains("Detalhamento das mudanças");
        h.get_by_label_contains("+4 −1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
