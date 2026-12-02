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

mod detalhe_ui;
mod links;
mod lista_tela;
mod lista_ui;
use self::{detalhe_ui::*, links::*, lista_tela::*, lista_ui::*};
pub(in crate::desktop) use self::links::abrir_link_da_descricao;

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
        let h = mostrar(&estado, &cwd);
        h.get_by_label_contains("Detalhamento das mudanças");
        h.get_by_label_contains("+4 −1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
