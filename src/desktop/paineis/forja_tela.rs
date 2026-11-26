//! Telas de Pull requests e Issues na área principal, abertas pela barra lateral (as rotas `/pull-requests` e `/issues`
//! do T3): cabeçalho com o seletor de repositório, a lista com filtros e o detalhe, e "Iniciar conversa" a partir de um
//! item. A leitura do disco, do `git` e da `gh` acontece fora da thread da janela.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::pr_painel::{self, PrCompartilhado};
use crate::desktop::carga_bg::CargaBg;
use crate::desktop::*;
use crate::t3::paineis::forja::{self, Acao, Repo};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const ARQUIVO: &str = "forja.json";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::desktop) enum Tela {
    Prs,
    Issues,
}

impl Tela {
    pub(in crate::desktop) fn titulo(self) -> &'static str {
        match self {
            Tela::Prs => "Pull requests",
            Tela::Issues => "Issues",
        }
    }
}

/// Uma conversa nova pedida a partir de um pull request ou de uma issue.
pub(in crate::desktop) struct PedidoDeConversa {
    /// A pasta do repositório; `None` fica com a pasta do rascunho.
    pub pasta: Option<String>,
    pub pedido: String,
    pub aviso: String,
}

/// O que fica guardado entre uma abertura e outra.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Salvo {
    /// Pastas acrescentadas à mão.
    #[serde(default)]
    pastas: Vec<String>,
    /// O repositório escolhido (`dono/repositório`).
    #[serde(default)]
    escolhido: String,
}

/// A pasta que o diálogo devolveu e o repositório dela (`None` por fora: o diálogo foi cancelado).
type PastaEscolhida = Option<(String, Option<String>)>;

pub(in crate::desktop) struct Forja {
    tela: Option<Tela>,
    /// A conversa aberta quando a tela abriu: abrir outra fecha a tela.
    ancora: Option<String>,
    salvo: Salvo,
    lido: bool,
    /// O repositório na tela, para a pasta dele não trocar sozinha quando a ordem das conversas muda.
    em_uso: Option<Repo>,
    escolhendo: Option<Arc<Mutex<Option<PastaEscolhida>>>>,
    aviso: String,
    /// Sobe a cada "Atualizar": as issues são relidas.
    geracao: u32,
    /// Consultar o disco, o `git` e a rede (os testes de tela desligam).
    pub buscar: bool,
}

impl Default for Forja {
    fn default() -> Self {
        Self { tela: None, ancora: None, salvo: Salvo::default(), lido: false, em_uso: None, escolhendo: None, aviso: String::new(), geracao: 0, buscar: !cfg!(test) }
    }
}

impl Forja {
    pub(in crate::desktop) fn fechar(&mut self) {
        self.tela = None;
    }
}

/// Os repositórios de um conjunto de pastas (`pasta -> dono/repo`), lidos uma vez em segundo plano.
fn mapa_de_repos() -> &'static CargaBg<Vec<String>, Arc<HashMap<String, String>>> {
    static C: OnceLock<CargaBg<Vec<String>, Arc<HashMap<String, String>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn salvos() -> &'static CargaBg<PathBuf, Salvo> {
    static C: OnceLock<CargaBg<PathBuf, Salvo>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Vazio ou erro: uma frase curta cinza (o texto técnico na dica do mouse) e o que fazer num botão pequeno.
pub(in crate::desktop) fn frase_com_acao(ui: &mut Ui, frase: &str, dica: &str, acao: Option<&str>) -> bool {
    ui.horizontal_wrapped(|ui| {
        let r = ui.label(RichText::new(frase).size(tipo::SECUNDARIO).color(c_muted()));
        if !dica.is_empty() {
            r.on_hover_text(dica);
        }
        acao.is_some_and(|a| small_btn(ui, a).clicked())
    })
    .inner
}

/// A falha da `gh` em uma linha com a ação. "Instalar" e "Entrar" resolvem aqui; o resto volta para quem chamou.
pub(in crate::desktop) fn falha_da_gh(ui: &mut Ui, cru: &str, pode_escolher_pasta: bool) -> Option<Acao> {
    let (frase, acao) = forja::explicar_falha(cru);
    let oferecer = pode_escolher_pasta || acao != Acao::EscolherPasta;
    if !frase_com_acao(ui, &frase, cru, oferecer.then(|| acao.rotulo())) {
        return None;
    }
    match acao {
        Acao::Instalar => {
            super::painel_direito::abrir_no_sistema(Path::new("https://cli.github.com/"));
            None
        }
        Acao::Entrar => {
            entrar_no_github();
            None
        }
        outra => Some(outra),
    }
}

/// Abre um terminal já no `gh auth login` (o login pede o navegador e um código na tela).
fn entrar_no_github() {
    if cfg!(test) {
        return;
    }
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/c", "start", "GitHub", "cmd", "/k", "gh", "auth", "login"]);
    let _ = crate::local::hidden(&mut cmd).spawn();
}

impl Desktop {
    /// A tela aberta, se é ela que ocupa a área principal.
    pub(in crate::desktop) fn tela_da_forja(&self) -> Option<Tela> {
        self.forja.tela.filter(|_| self.page == Page::Home && self.forja.ancora == self.current)
    }

    /// Abrir outra conversa fecha a tela (senão ela voltaria ao reabrir a conversa de antes).
    pub(in crate::desktop) fn forja_sincronizar(&mut self) {
        if self.forja.tela.is_some() && self.forja.ancora != self.current {
            self.forja.fechar();
        }
    }

    pub(in crate::desktop) fn abrir_forja(&mut self, ctx: &egui::Context, tela: Tela) {
        if self.ag.overlay.is_some() {
            self.close_overlay(ctx);
        }
        self.page = Page::Home;
        self.t3.palette = None;
        self.forja.tela = Some(tela);
        self.forja.ancora = self.current.clone();
        self.forja.aviso.clear();
        self.forja.em_uso = None; // a pasta da conversa de agora volta a ter preferência
    }

    /// A conversa nova a partir de um item: na pasta e no projeto do repositório, com o pedido no compositor.
    pub(in crate::desktop) fn conversa_da_forja(&mut self, p: PedidoDeConversa) {
        if let Some(pasta) = &p.pasta {
            let das_conversas = self.threads.iter().filter(|t| &t.cwd == pasta && !t.project.is_empty()).max_by(|a, b| a.updated.cmp(&b.updated)).map(|t| t.project.clone());
            let das_configs = || self.of.configs.iter().flatten().find(|(_, c)| &c.cwd == pasta).map(|(id, _)| id.clone());
            if let Some(projeto) = das_conversas.or_else(das_configs) {
                self.project = projeto;
            }
        }
        self.new_thread();
        self.page = Page::Home;
        if let Some(pasta) = p.pasta.filter(|p| !p.is_empty()) {
            self.cwd = pasta;
            self.ler_t3_json_do_rascunho();
        }
        self.composer = p.pedido;
        self.notice(p.aviso, false);
    }

    /// As pastas onde procurar repositórios, na ordem de preferência: a conversa aberta, o rascunho, as acrescentadas à
    /// mão, as dos projetos e as das conversas (a mais recente primeiro).
    fn pastas_da_forja(&self) -> Vec<String> {
        let atual = self.current_index().map(|i| self.threads[i].cwd.clone());
        let mut conversas: Vec<&Thread> = self.threads.iter().collect();
        conversas.sort_by(|a, b| a.archived.cmp(&b.archived).then_with(|| b.updated.cmp(&a.updated)));
        let mut pastas: Vec<String> = Vec::new();
        let todas = atual
            .into_iter()
            .chain([self.cwd.clone()])
            .chain(self.forja.salvo.pastas.iter().cloned())
            .chain(self.of.configs.iter().flatten().map(|(_, c)| c.cwd.clone()))
            .chain(conversas.into_iter().map(|t| t.cwd.clone()));
        for pasta in todas {
            if !pasta.trim().is_empty() && !pastas.contains(&pasta) {
                pastas.push(pasta);
            }
        }
        pastas
    }

    /// Os repositórios conhecidos. `None` enquanto o `git` ainda lê as pastas.
    fn repos_da_forja(&mut self, ctx: &egui::Context) -> Option<Vec<Repo>> {
        if !self.forja.buscar {
            return Some(Vec::new());
        }
        if !self.forja.lido {
            if let Some(dir) = self.agenda_dir() {
                let caminho = dir.join(ARQUIVO);
                let c = caminho.clone();
                self.forja.salvo = salvos().obter(ctx, caminho, move || std::fs::read(c).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())?;
            }
            self.forja.lido = true;
        }
        let _ = self.project_config(&self.project.clone()); // carrega as configurações por projeto (pastas)
        let ordem = self.pastas_da_forja();
        let mut chave = ordem.clone();
        chave.sort();
        let ler = chave.clone();
        let mapa = mapa_de_repos().obter(ctx, chave, move || Arc::new(ler.iter().filter_map(|p| forja::repo_da_pasta(Path::new(p)).map(|r| (p.clone(), r))).collect()))?;
        Some(forja::repos_das_pastas(&ordem, |p| mapa.get(p).cloned()))
    }

    fn repo_na_tela(&mut self, repos: &[Repo]) -> Option<Repo> {
        let atual = self.current_index().map(|i| self.threads[i].cwd.clone()).unwrap_or_default();
        let escolhido = repos
            .iter()
            .find(|r| r.nome.eq_ignore_ascii_case(&self.forja.salvo.escolhido))
            .or_else(|| repos.iter().find(|r| r.pasta == atual))
            .or_else(|| repos.first())?
            .clone();
        let manter = self.forja.em_uso.as_ref().filter(|u| u.nome == escolhido.nome && self.pastas_da_forja().contains(&u.pasta));
        let na_tela = manter.cloned().unwrap_or(escolhido);
        self.forja.em_uso = Some(na_tela.clone());
        Some(na_tela)
    }

    fn salvar_forja(&self) {
        let Some(dir) = self.agenda_dir() else { return };
        let caminho = dir.join(ARQUIVO);
        let salvo = self.forja.salvo.clone();
        salvos().definir(caminho.clone(), salvo.clone());
        std::thread::spawn(move || {
            if let Ok(bytes) = serde_json::to_vec_pretty(&salvo) {
                let _ = crate::contratos::escrita_atomica::escrever_atomico(&caminho, &bytes);
            }
        });
    }

    fn escolher_pasta_da_forja(&mut self, ctx: &egui::Context) {
        if self.forja.escolhendo.is_some() {
            return;
        }
        let slot: Arc<Mutex<Option<PastaEscolhida>>> = Arc::default();
        let (saida, ctx) = (slot.clone(), ctx.clone());
        std::thread::spawn(move || {
            let escolha = crate::pick::pick_folder().map(|pasta| {
                let repo = forja::repo_da_pasta(Path::new(&pasta));
                (pasta, repo)
            });
            if let Ok(mut s) = saida.lock() {
                *s = Some(escolha);
            }
            ctx.request_repaint();
        });
        self.forja.escolhendo = Some(slot);
    }

    fn receber_pasta_da_forja(&mut self) {
        let Some(escolha) = self.forja.escolhendo.as_ref().and_then(|s| s.lock().ok().and_then(|mut s| s.take())) else { return };
        self.forja.escolhendo = None;
        match escolha {
            Some((pasta, Some(repo))) => {
                if !self.forja.salvo.pastas.contains(&pasta) {
                    self.forja.salvo.pastas.push(pasta);
                }
                self.forja.salvo.escolhido = repo;
                self.forja.em_uso = None;
                self.forja.aviso.clear();
                self.salvar_forja();
            }
            Some((_, None)) => self.forja.aviso = "A pasta escolhida não tem repositório no GitHub.".into(),
            None => {}
        }
    }

    /// A área principal quando a tela de PRs ou de issues está aberta.
    pub(in crate::desktop) fn forja_pagina(&mut self, ui: &mut Ui) {
        let Some(tela) = self.tela_da_forja() else { return };
        let ctx = ui.ctx().clone();
        self.receber_pasta_da_forja();
        let repos = self.repos_da_forja(&ctx);
        let repo = repos.as_deref().and_then(|r| self.repo_na_tela(r));
        // v0.2.1 (design): a mesma barra de 48 px das outras páginas, presa no alto; o conteúdo vem embaixo.
        self.cabecalho_da_forja(ui, tela, repos.as_deref().unwrap_or_default(), repo.as_ref());
        // Só nas capturas de comparação com o vídeo (q_085–091), build `--features preview`: um PR de exemplo, sem `gh`
        // (`RIZOMA_PREVIEW_PR_EXEMPLO=aberto|mesclado`). O app de verdade nunca passa por aqui.
        #[cfg(feature = "preview")]
        if tela == Tela::Prs
            && let Ok(qual) = std::env::var("RIZOMA_PREVIEW_PR_EXEMPLO")
        {
            let estado = pr_painel::estado_pr_da_tela(&ctx);
            pr_painel::semear_exemplo_da_captura(&estado, qual == "mesclado");
            egui::Frame::new().inner_margin(Margin { left: espaco::XL as i8, right: espaco::XL as i8, top: espaco::M as i8, bottom: espaco::S as i8 }).show(ui, |ui| {
                pr_painel::desenhar(ui, &estado, "exemplo-da-captura", false);
            });
            return;
        }
        egui::Frame::new().inner_margin(Margin { left: espaco::XL as i8, right: espaco::XL as i8, top: espaco::M as i8, bottom: espaco::S as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !self.forja.aviso.is_empty() {
                let aviso = self.forja.aviso.clone();
                frase_com_acao(ui, &aviso, "", None);
            }
            if repos.is_none() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Procurando repositórios nas suas pastas…").size(tipo::SECUNDARIO).color(c_muted()));
                });
                return;
            }
            if repo.is_none() && frase_com_acao(ui, "Nenhuma pasta dos seus projetos tem repositório no GitHub.", "", Some(Acao::EscolherPasta.rotulo())) {
                self.escolher_pasta_da_forja(ui.ctx());
            }
            match tela {
                Tela::Prs => {
                    if let Some(repo) = &repo {
                        self.forja_prs(ui, repo);
                    }
                }
                Tela::Issues => self.forja_issues(ui, repo.as_ref()),
            }
        });
    }

    fn cabecalho_da_forja(&mut self, ui: &mut Ui, tela: Tela, repos: &[Repo], repo: Option<&Repo>) {
        let mut escolher = None;
        let mut pasta_nova = false;
        let mut atualizar = false;
        let largura = ui.available_width();
        let (barra, _) = ui.allocate_exact_size(vec2(largura, super::super::pagina::CABECALHO), Sense::hover());
        ui.painter().line_segment([pos2(barra.left(), barra.bottom() - 0.5), pos2(barra.right(), barra.bottom() - 0.5)], Stroke::new(1.0_f32, c_line()));
        let dentro = Rect::from_min_max(pos2(barra.left() + espaco::M, barra.top()), pos2(barra.right() - espaco::M, barra.bottom() - 1.0));
        let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(dentro).layout(Layout::left_to_right(Align::Center)));
        {
            let ui = &mut filho;
            ui.spacing_mut().item_spacing.x = espaco::XS;
            self.sidebar_toggle(ui);
            ui.add_space(espaco::XS);
            use super::super::pagina::{Migalha, migalha};
            let nome_repo = repo.map(|r| r.nome.clone());
            let menus = match &nome_repo {
                Some(nome) => migalha(ui, &[Migalha::Texto(tela.titulo()), Migalha::Menu(nome)]),
                None => migalha(ui, &[Migalha::Texto(tela.titulo())]),
            };
            if let (Some(menu), Some(repo)) = (menus.first(), repo) {
                egui::Popup::menu(menu).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                    ui.set_min_width(240.0);
                    for r in repos {
                        if ui.selectable_label(r.nome == repo.nome, &r.nome).on_hover_text(&r.pasta).clicked() {
                            escolher = Some(r.nome.clone());
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Adicionar outra pasta…").clicked() {
                        pasta_nova = true;
                        ui.close();
                    }
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                atualizar = super::super::pagina::botao_do_cabecalho(ui, Icon::Refresh, "Atualizar", false).clicked();
                if let Some(repo) = repo
                    && super::super::pagina::botao_texto(ui, Some(Icon::External), "Abrir no GitHub", false).clicked()
                {
                    let caminho = if tela == Tela::Prs { "pulls" } else { "issues" };
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}/{caminho}", repo.nome)));
                }
            });
        }
        if let Some(nome) = escolher {
            self.forja.salvo.escolhido = nome;
            self.forja.em_uso = None;
            self.forja.aviso.clear();
            self.salvar_forja();
        }
        if pasta_nova {
            self.escolher_pasta_da_forja(ui.ctx());
        }
        if atualizar {
            self.forja.geracao += 1;
            // Um remoto acrescentado agora há pouco aparece.
            mapa_de_repos().limpar();
            pr_painel::reler_lista(&pr_painel::estado_pr_da_tela(ui.ctx()));
        }
    }

    fn forja_prs(&mut self, ui: &mut Ui, repo: &Repo) {
        let estado: PrCompartilhado = pr_painel::estado_pr_da_tela(ui.ctx());
        pr_painel::desenhar(ui, &estado, &repo.pasta, self.forja.buscar);
        if let Some(p) = pr_painel::conversa_pedida(&estado, &repo.pasta) {
            self.conversa_da_forja(p);
        }
        if pr_painel::pasta_pedida(&estado) {
            self.escolher_pasta_da_forja(ui.ctx());
        }
    }

    fn forja_issues(&mut self, ui: &mut Ui, repo: Option<&Repo>) {
        let Some(dir) = self.agenda_dir() else {
            frase_com_acao(ui, "Sem a pasta de dados do Rizoma não há onde guardar as issues.", "", None);
            return;
        };
        let (geracao, buscar) = (self.forja.geracao, self.forja.buscar);
        let saida = egui::ScrollArea::vertical().id_salt("forja-issues").auto_shrink([false, false]).show(ui, |ui| self.issues_t3(ui, &dir, repo, buscar.then_some(geracao))).inner;
        match saida {
            Some(crate::desktop::issues_view::PedidoDaTela::Conversa(p)) => self.conversa_da_forja(p),
            Some(crate::desktop::issues_view::PedidoDaTela::EscolherPasta) => self.escolher_pasta_da_forja(ui.ctx()),
            None => {}
        }
    }
}
