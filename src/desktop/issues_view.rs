//! A seção de issues da aba Automações no molde do painel de issues do T3: filtros, busca, lista paginada com o
//! rastreador de cada ficha, detalhe com edição, comentários, troca de estado e as conversas ligadas.
//!
//! O estado da tela fica na memória do egui (sem campo novo em `Desktop`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — o serviço de issues
//! (`apps/server/src/issue/*`), portado em `crate::contratos::issues_servico`.

use super::*;
use crate::contratos::issues::{self, Category, Issue, ListState};
use crate::contratos::issues_servico::{self as servico, ConversaRef, Mudanca, OperacaoGh};
use crate::contratos::issue_apresentacao::{self as apresentar, Glifo, Tom};
use crate::contratos::issues_extras::{self as extras_mod, Campo};
use std::sync::{Arc, Mutex};

type Vindas = std::result::Result<(String, Vec<(u64, String, String, String)>), String>;
/// O que volta da thread do Linear.
#[derive(Clone)]
enum LinearFeito {
    Conectado(String, String),
    Trazidas(String, Vec<Issue>),
}
type ResultadoLinear = std::result::Result<LinearFeito, String>;
type Candidatos = std::result::Result<(String, Vec<String>, Vec<String>), String>;
type Escrita = (String, OperacaoGh, Arc<Mutex<Option<std::result::Result<String, String>>>>);

/// `IssueStateGlyph`: círculo com ponto (aberta), com visto (concluída) ou cortado (fechada sem concluir), 16 px.
fn glifo_do_estado(ui: &mut Ui, glifo: Glifo, tom: Tom) -> egui::Response {
    let (rect, resposta) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    let cor = match tom {
        Tom::Aberto => c_ink(),
        Tom::Mesclado => c_ink().gamma_multiply(0.72),
        Tom::Rascunho => c_muted(),
    };
    let traco = egui::Stroke::new(1.5_f32, cor);
    let centro = rect.center();
    let raio = 6.0;
    let p = ui.painter();
    p.circle_stroke(centro, raio, traco);
    match glifo {
        Glifo::Aberta => {
            p.circle_filled(centro, 1.6, cor);
        }
        Glifo::Concluida => {
            p.line_segment([centro + Vec2::new(-2.6, 0.2), centro + Vec2::new(-0.6, 2.2)], traco);
            p.line_segment([centro + Vec2::new(-0.6, 2.2), centro + Vec2::new(2.8, -1.8)], traco);
        }
        Glifo::Interrompida => {
            let d = raio * std::f32::consts::FRAC_1_SQRT_2;
            p.line_segment([centro + Vec2::new(-d, d), centro + Vec2::new(d, -d)], traco);
        }
    }
    resposta
}

#[derive(Clone)]
struct IssuesUi {
    filtro: ListState,
    busca: String,
    mostrar: usize,
    aberta: Option<String>,
    editando: Option<(String, String)>,
    comentario: String,
    titulo: String,
    corpo: String,
    url: String,
    nota: String,
    github: Option<Arc<Mutex<Option<Vindas>>>>,
    /// Com uma ficha aberta, editar ou comentar não faz a linha pular para o topo (`useOrderWhileOpen`).
    ordem: crate::contratos::ganchos::OrdemAoAbrir,
    /// A escrita no GitHub em andamento (a cópia local muda só quando a `gh` aceita).
    escrita: Option<Escrita>,
    nova_etiqueta: String,
    novo_responsavel: String,
    /// Etiquetas e responsáveis do repositório (`candidates`), lidos uma vez por repositório pela `gh`.
    candidatos_gh: Option<(String, Vec<String>, Vec<String>)>,
    lendo_candidatos: Option<Arc<Mutex<Option<Candidatos>>>>,
    /// Os modelos de `.github/ISSUE_TEMPLATE` da pasta da conversa aberta (`templates`).
    modelos: Option<(String, Vec<extras_mod::Modelo>)>,
    modelo_etiquetas: Vec<String>,
    /// A chave digitada para conectar o Linear (some depois de guardada no cofre).
    linear_chave: String,
    linear_equipe: String,
    linear: Option<Arc<Mutex<Option<ResultadoLinear>>>>,
    /// `useLiveRefresh`: relê GitHub/Linear a cada 5 min enquanto alguém mexe nesta tela.
    releitura: crate::contratos::ganchos_tempo::ReleituraViva,
    /// `useCommitOnBlur` da equipe do Linear (grava em `issues-ui.json` ao sair do campo).
    equipe_campo: crate::contratos::ganchos_tempo::RascunhoAoSair,
    /// `useDelayedStatus`: o aviso de trabalho em andamento só aparece depois de 400 ms.
    status: Option<crate::contratos::atraso::DelayedStatus<String>>,
    /// As preferências da tela já foram lidas do armazém local.
    carregado: bool,
}

impl Default for IssuesUi {
    fn default() -> Self {
        Self {
            filtro: ListState::Open,
            busca: String::new(),
            mostrar: servico::DEFAULT_LIST_LIMIT,
            aberta: None,
            editando: None,
            comentario: String::new(),
            titulo: String::new(),
            corpo: String::new(),
            url: String::new(),
            nota: String::new(),
            github: None,
            ordem: Default::default(),
            escrita: None,
            nova_etiqueta: String::new(),
            novo_responsavel: String::new(),
            candidatos_gh: None,
            lendo_candidatos: None,
            modelos: None,
            modelo_etiquetas: Vec::new(),
            linear_chave: String::new(),
            linear_equipe: String::new(),
            linear: None,
            releitura: Default::default(),
            equipe_campo: Default::default(),
            status: None,
            carregado: false,
        }
    }
}

fn now_ms() -> i64 {
    crate::threads::now_ms() as i64
}

/// Lê as issues abertas do GitHub do repositório da pasta, pela `gh`.
fn ler_github(cwd: std::path::PathBuf) -> Vindas {
    let remoto = crate::gitops::run_program("git", &cwd, &["remote", "get-url", "origin"], None)?;
    let repo = servico::repo_do_remoto(&remoto).ok_or("O remoto origin não é do GitHub.")?;
    let lidas = crate::gitops::issues(&cwd)?;
    Ok((repo, lidas.into_iter().map(|i| (i.number, i.title, i.url, i.body)).collect()))
}

/// Manda a escrita para a `gh` numa thread própria.
fn iniciar_gh(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, key: &str, op: OperacaoGh) {
    if st.escrita.is_some() {
        st.nota = "Espere a escrita anterior no GitHub terminar.".into();
        return;
    }
    let Some((args, stdin)) = servico::gh_issue_args(key, &op) else {
        st.nota = format!("Chave de issue do GitHub inválida: {key}");
        return;
    };
    let slot: Arc<Mutex<Option<std::result::Result<String, String>>>> = Arc::default();
    let (saida, wake, cwd) = (slot.clone(), ctx.clone(), dir.to_path_buf());
    let _ = std::thread::Builder::new().name("issues-gh".into()).spawn(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let feito = crate::gitops::run_program("gh", &cwd, &refs, stdin.as_deref());
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.nota = "Enviando ao GitHub…".into();
    st.escrita = Some((key.to_owned(), op, slot));
}

/// Lê pela `gh` as etiquetas e os responsáveis possíveis do repositório.
fn ler_candidatos(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, repo: &str) {
    let slot: Arc<Mutex<Option<Candidatos>>> = Arc::default();
    let (saida, wake, cwd, repo) = (slot.clone(), ctx.clone(), dir.to_path_buf(), repo.to_owned());
    let _ = std::thread::Builder::new().name("issues-candidatos".into()).spawn(move || {
        let etiquetas = crate::gitops::run_program("gh", &cwd, &["label", "list", "--repo", &repo, "--json", "name", "--limit", "100"], None);
        let pessoas = crate::gitops::run_program("gh", &cwd, &["api", &format!("repos/{repo}/assignees")], None);
        let feito = match (etiquetas, pessoas) {
            (Err(e), _) => Err(e),
            (Ok(l), p) => Ok((repo, extras_mod::ler_etiquetas_gh(&l), p.map(|p| extras_mod::ler_responsaveis_gh(&p)).unwrap_or_default())),
        };
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.lendo_candidatos = Some(slot);
}

/// Conecta (testa a chave lendo o `viewer` e guarda no cofre) ou traz as issues abertas da equipe, numa thread.
fn iniciar_linear(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, chave_nova: Option<String>, equipe: String) {
    use crate::contratos::linear_api as linear;
    let slot: Arc<Mutex<Option<ResultadoLinear>>> = Arc::default();
    let (saida, wake, pasta) = (slot.clone(), ctx.clone(), dir.to_path_buf());
    let _ = std::thread::Builder::new().name("issues-linear".into()).spawn(move || {
        let feito = match chave_nova {
            Some(chave) => linear::testar_chave(&chave)
                .map_err(|e| e.to_string())
                .and_then(|(nome, org)| linear::guardar_chave(&pasta, &chave).map(|_| LinearFeito::Conectado(nome, org)).map_err(|e| format!("Não consegui guardar a chave no cofre: {e}"))),
            None => {
                let filtro = linear::filtro_lista(&equipe, linear::EstadoLista::Abertas, None, &[], None);
                let corpo = linear::corpo(&linear::doc_issues(), serde_json::json!({ "first": 50, "after": null, "filter": filtro, "orderBy": "updatedAt" }));
                linear::pedir(linear::ler_chave(&pasta).as_deref(), &corpo).map(|dados| LinearFeito::Trazidas(equipe, linear::pagina(&dados).0)).map_err(|e| e.to_string())
            }
        };
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.linear = Some(slot);
}

/// Escrita numa issue do Linear pela API, no mesmo trilho da `gh` (a cópia local só muda quando o Linear aceita).
fn iniciar_escrita_linear(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, key: &str, op: OperacaoGh) {
    if st.escrita.is_some() {
        st.nota = "Espere a escrita anterior terminar.".into();
        return;
    }
    let slot: Arc<Mutex<Option<std::result::Result<String, String>>>> = Arc::default();
    let (saida, wake, pasta, chave_issue, operacao) = (slot.clone(), ctx.clone(), dir.to_path_buf(), key.to_owned(), op.clone());
    let _ = std::thread::Builder::new().name("issues-linear-escrita".into()).spawn(move || {
        let chave = crate::contratos::linear_api::ler_chave(&pasta);
        let feito = crate::contratos::linear_api::escrever(chave.as_deref(), &chave_issue, &operacao).map_err(|e| e.to_string());
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.nota = "Enviando ao Linear…".into();
    st.escrita = Some((key.to_owned(), op, slot));
}

/// Manda a escrita para o rastreador da issue: Linear pela API, GitHub pela `gh`.
fn iniciar_escrita(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, issue: &Issue, op: OperacaoGh) {
    if issue.tracker == "linear" {
        iniciar_escrita_linear(st, ctx, dir, &issue.key, op);
    } else {
        iniciar_gh(st, ctx, dir, &issue.key, op);
    }
}

fn do_github(issue: &Issue) -> bool {
    issue.tracker == "github"
}

impl Desktop {
    fn conversas_para_issues(&self, links: &[servico::Ligacao], list: &[Issue]) -> Vec<ConversaRef> {
        self.threads
            .iter()
            .map(|t| ConversaRef {
                id: t.id.clone(),
                project: t.project.clone(),
                title: t.title.clone(),
                archived: t.archived,
                updated: t.updated.clone(),
                deleted: false,
                side_chat: false,
                settled: false,
                issues: servico::issues_da_conversa(&t.id, links, list),
            })
            .collect()
    }

    pub(super) fn issues_t3(&mut self, ui: &mut Ui, dir: &std::path::Path) {
        let id = ui.make_persistent_id("issues-t3");
        let mut st: IssuesUi = ui.data_mut(|d| d.get_temp::<IssuesUi>(id)).unwrap_or_default();
        let path = dir.join(issues::FILE);
        let links_path = dir.join(servico::LINKS_FILE);
        let mut list = issues::load(&path);
        let mut links = servico::load_links(&links_path);
        let registro = servico::registro_padrao();
        let now = now_ms();
        let (mut mudou, mut mudou_links) = (false, false);
        // `useLocalStorage`: filtro e equipe do Linear ficam no armazém local da pasta.
        let armazem = crate::contratos::armazem_local::ArmazemLocal::new(dir.join("issues-ui.json"));
        if !st.carregado {
            st.carregado = true;
            match armazem.ler::<String>("filtro").ok().flatten().as_deref() {
                Some("closed") => st.filtro = ListState::Closed,
                Some("all") => st.filtro = ListState::All,
                Some("open") => st.filtro = ListState::Open,
                _ => {}
            }
            if let Ok(Some(e)) = armazem.ler::<String>("linearEquipe") {
                st.linear_equipe = e;
            }
        }
        let extras_path = dir.join(extras_mod::FILE);
        let mut extras = extras_mod::load(&extras_path);
        let mut mudou_extras = false;
        let do_linear = st.linear.as_ref().and_then(|slot| slot.lock().ok().and_then(|mut s| s.take()));
        if let Some(resultado) = do_linear {
            st.linear = None;
            match resultado {
                Ok(LinearFeito::Conectado(nome, org)) => {
                    st.linear_chave.clear();
                    st.nota = if org.is_empty() { format!("Linear conectado como {nome}.") } else { format!("Linear conectado como {nome} ({org}).") };
                }
                Ok(LinearFeito::Trazidas(equipe, vindas)) => {
                    let n = vindas.len();
                    let novas = crate::contratos::linear_api::importar(&mut list, vindas);
                    st.nota = format!("{equipe}: {n} issue(s) aberta(s) no Linear, {novas} nova(s).");
                    mudou = true;
                }
                Err(erro) => st.nota = erro,
            }
        } else if st.linear.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        let lidos = st.lendo_candidatos.as_ref().and_then(|slot| slot.lock().ok().and_then(|mut s| s.take()));
        if let Some(resultado) = lidos {
            st.lendo_candidatos = None;
            match resultado {
                Ok(c) => st.candidatos_gh = Some(c),
                Err(erro) => st.nota = servico::tracker_detail(&erro),
            }
        }

        // Resultado da leitura do GitHub em segundo plano.
        let chegou = st.github.as_ref().and_then(|slot| slot.lock().ok().and_then(|mut s| s.take()));
        if let Some(resultado) = chegou {
            st.github = None;
            match resultado {
                Ok((repo, vindas)) => {
                    let novas = servico::importar_github(&mut list, &repo, &vindas, now);
                    st.nota = format!("{repo}: {} issue(s) aberta(s), {novas} nova(s).", vindas.len());
                    mudou = true;
                }
                Err(erro) => st.nota = servico::tracker_detail(&erro),
            }
        } else if st.github.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }

        // Resultado da escrita no GitHub.
        let escrita = st.escrita.as_ref().and_then(|(k, op, slot)| slot.lock().ok().and_then(|mut s| s.take()).map(|r| (k.clone(), op.clone(), r)));
        if let Some((key, op, resultado)) = escrita {
            st.escrita = None;
            match resultado.map_err(|e| servico::tracker_detail(&e)).and_then(|_| servico::aplicar_gh(&mut list, &registro, &key, &op, now).map_err(|e| e.to_string())) {
                Ok(()) => {
                    match &op {
                        OperacaoGh::Etiqueta { nome, acrescentar } => mudou_extras |= extras_mod::alterar(&mut extras, &key, Campo::Etiqueta, nome, *acrescentar),
                        OperacaoGh::Responsavel { login, acrescentar } => mudou_extras |= extras_mod::alterar(&mut extras, &key, Campo::Responsavel, login, *acrescentar),
                        _ => {}
                    }
                    st.nota = if key.contains('#') { format!("{key} atualizada no GitHub.") } else { format!("{key} atualizada no Linear.") };
                    st.comentario.clear();
                    st.editando = None;
                    mudou = true;
                }
                Err(erro) => st.nota = erro,
            }
        } else if st.escrita.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }

        // `useLiveRefresh`: com issues do GitHub ou do Linear na lista, relê a cada 5 min enquanto alguém mexe aqui.
        {
            use crate::contratos::ganchos_tempo::INTERVALO_PADRAO_MS;
            if ui.input(|i| i.pointer.is_moving() || !i.events.is_empty()) {
                st.releitura.interagiu(now);
            }
            if !st.releitura.habilitada("issues") {
                st.releitura.habilitar("issues", now, Some(INTERVALO_PADRAO_MS), false, true);
            }
            if !st.releitura.avancar(now, true).is_empty() {
                let cwd = self.current.as_deref().and_then(|c| self.thread_index(c)).map(|i| self.threads[i].cwd.clone()).filter(|c| !c.is_empty());
                if st.github.is_none()
                    && list.iter().any(|i| i.tracker == "github")
                    && let Some(cwd) = cwd
                {
                    let slot: Arc<Mutex<Option<Vindas>>> = Arc::default();
                    let (saida, wake) = (slot.clone(), ui.ctx().clone());
                    let _ = std::thread::Builder::new().name("issues-github".into()).spawn(move || {
                        let lido = ler_github(std::path::PathBuf::from(cwd));
                        if let Ok(mut s) = saida.lock() {
                            *s = Some(lido);
                        }
                        wake.request_repaint();
                    });
                    st.github = Some(slot);
                }
                let linear_ok = std::env::var("LINEAR_API_KEY").is_ok_and(|k| !k.trim().is_empty()) || super::carga_bg::arquivo_existe(ui.ctx(), &crate::contratos::linear_api::arquivo_do_cofre(dir));
                if st.linear.is_none() && linear_ok && !st.linear_equipe.trim().is_empty() && list.iter().any(|i| i.tracker == "linear") {
                    let equipe = st.linear_equipe.trim().to_uppercase();
                    iniciar_linear(&mut st, ui.ctx(), dir, None, equipe);
                }
            }
            if let Some(proximo) = st.releitura.proximo_disparo() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis((proximo - now).clamp(1_000, INTERVALO_PADRAO_MS) as u64));
            }
        }
        // `useDelayedStatus`: o aviso de trabalho em andamento não pisca em leituras rápidas.
        let trabalho = if st.github.is_some() {
            Some("Lendo o GitHub…".to_owned())
        } else if st.linear.is_some() {
            Some("Falando com o Linear…".to_owned())
        } else if st.escrita.is_some() || st.lendo_candidatos.is_some() {
            Some("Enviando…".to_owned())
        } else {
            None
        };
        {
            use crate::contratos::atraso::*;
            let passou = st.status.as_ref().and_then(delayed_status_deadline).is_some_and(|d| d <= now);
            let proximo = step_delayed_status(st.status.take(), "issues", trabalho, passou, STATUS_SHOW_DELAY_MS, now);
            if let Some(d) = delayed_status_deadline(&proximo) {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis((d - now).max(16) as u64));
            }
            st.status = Some(proximo);
        }
        ui.horizontal(|ui| {
            ui.label(display("Issues", 18.0, c_ink()));
            if let Some(texto) = st.status.as_ref().and_then(|s| crate::contratos::atraso::shown_delayed_status(s, "issues")) {
                ui.label(RichText::new(texto).size(12.0).color(c_muted()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cwd = self.current.as_deref().and_then(|c| self.thread_index(c)).map(|i| self.threads[i].cwd.clone()).filter(|c| !c.is_empty());
                let ocupado = st.github.is_some();
                let rotulo = if ocupado { "Lendo o GitHub…" } else { "Trazer do GitHub" };
                let botao = ui.add_enabled(cwd.is_some() && !ocupado, egui::Button::new(RichText::new(rotulo).size(12.5)));
                let botao = botao.on_disabled_hover_text("Abra uma conversa com pasta de um repositório do GitHub.");
                if botao.clicked()
                    && let Some(cwd) = cwd
                {
                    let slot: Arc<Mutex<Option<Vindas>>> = Arc::default();
                    let (saida, wake) = (slot.clone(), ui.ctx().clone());
                    let _ = std::thread::Builder::new().name("issues-github".into()).spawn(move || {
                        let lido = ler_github(std::path::PathBuf::from(cwd));
                        if let Ok(mut s) = saida.lock() {
                            *s = Some(lido);
                        }
                        wake.request_repaint();
                    });
                    st.github = Some(slot);
                }
            });
        });
        ui.label(RichText::new("Quadro local, issues do Linear pela API (ou pela URL) e as issues abertas do GitHub pela gh.").size(12.5).color(c_muted()));
        // Linear: a chave fica no cofre do usuário (DPAPI) ou em LINEAR_API_KEY; a conexão é testada antes de guardar.
        let linear_ligado = std::env::var("LINEAR_API_KEY").is_ok_and(|k| !k.trim().is_empty()) || super::carga_bg::arquivo_existe(ui.ctx(), &crate::contratos::linear_api::arquivo_do_cofre(dir));
        if st.linear_equipe.is_empty()
            && let Some(i) = list.iter().find(|i| i.tracker == "linear" && !i.scope.is_empty())
        {
            st.linear_equipe = i.scope.clone();
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Linear").size(12.5).color(c_ink()));
            let ocupado = st.linear.is_some();
            if linear_ligado {
                let salvo = st.linear_equipe.clone();
                let mut texto = st.equipe_campo.mostrado(&salvo).to_owned();
                let campo = ui.add(egui::TextEdit::singleline(&mut texto).hint_text("Equipe (ENG)").desired_width(90.0));
                if campo.gained_focus() {
                    st.equipe_campo.focar(&salvo);
                }
                if campo.changed() {
                    st.equipe_campo.mudar(&salvo, &texto, Some(&|_: &str, novo: &str| novo.trim().to_uppercase()));
                }
                if campo.lost_focus()
                    && let Some(nova) = st.equipe_campo.sair(&salvo)
                {
                    st.linear_equipe = nova.clone();
                    if let Err(e) = armazem.gravar("linearEquipe", &nova) {
                        st.nota = e.to_string();
                    }
                }
                let rotulo = if ocupado { "Lendo o Linear…" } else { "Trazer do Linear" };
                let pode = !ocupado && !st.linear_equipe.trim().is_empty();
                if ui.add_enabled(pode, egui::Button::new(RichText::new(rotulo).size(12.5))).on_disabled_hover_text("Escreva a chave da equipe, como ENG.").clicked() {
                    let equipe = st.linear_equipe.trim().to_uppercase();
                    iniciar_linear(&mut st, ui.ctx(), dir, None, equipe);
                }
                if small_btn(ui, "Desconectar").on_hover_text("Apaga a chave do cofre deste computador.").clicked() {
                    st.nota = if crate::contratos::linear_api::esquecer_chave(dir) { "Chave do Linear apagada do cofre.".into() } else { "A chave vem de LINEAR_API_KEY; tire a variável para desconectar.".into() };
                }
            } else {
                ui.add(egui::TextEdit::singleline(&mut st.linear_chave).password(true).hint_text("Chave da API do Linear (lin_api_…)").desired_width(240.0));
                let rotulo = if ocupado { "Conectando…" } else { "Conectar" };
                if ui.add_enabled(!ocupado && !st.linear_chave.trim().is_empty(), egui::Button::new(RichText::new(rotulo).size(12.5))).clicked() {
                    let chave = st.linear_chave.trim().to_owned();
                    iniciar_linear(&mut st, ui.ctx(), dir, Some(chave), String::new());
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (rotulo, estado) in [("Abertas", ListState::Open), ("Fechadas", ListState::Closed), ("Todas", ListState::All)] {
                let n = issues::list_filtered(&list, estado).len();
                if ui.selectable_label(st.filtro == estado, format!("{rotulo} {n}")).clicked() {
                    st.filtro = estado;
                    let nome = match estado {
                        ListState::Open => "open",
                        ListState::Closed => "closed",
                        ListState::All => "all",
                    };
                    if let Err(e) = armazem.gravar("filtro", &nome) {
                        st.nota = e.to_string();
                    }
                    st.mostrar = servico::DEFAULT_LIST_LIMIT;
                }
            }
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut st.busca).hint_text("Buscar por chave, título ou texto").desired_width(240.0));
        });
        ui.add_space(4.0);

        let (shown, proximo) = servico::pagina(&list, st.filtro, &st.busca, 0, st.mostrar);
        let shown: Vec<Issue> = shown.into_iter().cloned().collect();
        let aberta = st.aberta.is_some();
        let shown = st.ordem.aplicar(&shown, |i: &Issue| i.key.clone(), aberta);
        if shown.is_empty() {
            ui.label(RichText::new(if st.busca.trim().is_empty() { "Nenhuma issue nesta lista." } else { "Nenhuma issue com essa busca." }).size(12.5).color(c_muted()));
        }
        let conversas = self.conversas_para_issues(&links, &list);
        let mut abrir: Option<String> = None;
        for issue in &shown {
            let rastreador = registro.get(&servico::key_of_issue(issue).tracker).map(|t| t.nome).unwrap_or("?");
            let pode = servico::writable(&registro, issue);
            let aberta = st.aberta.as_deref() == Some(issue.key.as_str());
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                let seta = if aberta { "▾" } else { "▸" };
                if ui.add(egui::Label::new(RichText::new(seta).size(12.0).color(c_muted())).sense(egui::Sense::click())).clicked() {
                    st.aberta = if aberta { None } else { Some(issue.key.clone()) };
                    st.editando = None;
                }
                ui.label(RichText::new(&issue.key).size(12.5).color(c_muted()).monospace());
                if ui.add(egui::Label::new(RichText::new(&issue.title).size(13.0).color(c_ink())).sense(egui::Sense::click())).clicked() {
                    st.aberta = if aberta { None } else { Some(issue.key.clone()) };
                    st.editando = None;
                }
                ui.label(RichText::new(rastreador).size(11.5).color(c_muted()));
                let apresentacao = apresentar::estado(issue.category, &issue.state, None);
                glifo_do_estado(ui, apresentacao.glifo, apresentacao.tom).on_hover_text(&apresentacao.rotulo);
                ui.label(RichText::new(&apresentacao.rotulo).size(12.0).color(c_muted()));
                // `useRelativeTimeState`: o rótulo só redesenha quando o texto muda.
                if let crate::contratos::ganchos::EstadoTempoRelativo::Relative(t) = crate::contratos::ganchos::relative_time_state(Some(issue.updated_ms), now) {
                    ui.label(RichText::new(t.label).size(11.5).color(c_muted()));
                    let falta = crate::contratos::ganchos::ms_until_relative_time_change(issue.updated_ms, now).max(1_000);
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(falta as u64));
                }
                if pode {
                    // Aberta: fechar como concluída ou como não planejada (o T3 separa os dois); fechada: reabrir.
                    let mut escolha: Option<OperacaoGh> = None;
                    if issue.category == Category::Open {
                        ui.menu_button(RichText::new("Fechar issue").size(12.0), |ui| {
                            if ui.button("Como concluída").clicked() {
                                escolha = Some(OperacaoGh::Fechar);
                                ui.close();
                            }
                            if ui.button("Como não planejada").clicked() {
                                escolha = Some(OperacaoGh::FecharNaoPlanejada);
                                ui.close();
                            }
                        });
                    } else if small_btn(ui, "Reabrir").clicked() {
                        escolha = Some(OperacaoGh::Reabrir);
                    }
                    if let Some(op) = escolha {
                        if do_github(issue) || (issue.tracker == "linear" && linear_ligado) {
                            iniciar_escrita(&mut st, ui.ctx(), dir, issue, op);
                        } else {
                            let feito = match op {
                                OperacaoGh::FecharNaoPlanejada => servico::fechar_nao_planejada(&mut list, &registro, &issue.key, now),
                                OperacaoGh::Fechar => servico::mudar_estado(&mut list, &registro, &issue.key, Category::Closed, now),
                                _ => servico::mudar_estado(&mut list, &registro, &issue.key, Category::Open, now),
                            };
                            match feito {
                                Ok(()) => mudou = true,
                                Err(e) => st.nota = e.to_string(),
                            }
                        }
                    }
                }
                if !issue.url.is_empty() && small_btn(ui, "Abrir").on_hover_text(&issue.url).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&issue.url));
                }
            });
            if !aberta {
                continue;
            }
            ui.indent(("issue", &issue.key), |ui| {
                let mut para_gh: Option<OperacaoGh> = None;
                match &mut st.editando {
                    Some((titulo, corpo)) => {
                        ui.add(egui::TextEdit::singleline(titulo).hint_text("Título").desired_width(ui.available_width().min(520.0)));
                        ui.add(egui::TextEdit::multiline(corpo).hint_text("Descrição").desired_rows(3).desired_width(ui.available_width().min(520.0)));
                        let mut fechar = false;
                        ui.horizontal(|ui| {
                            let salvar = small_btn(ui, "Salvar").clicked();
                            if salvar && (do_github(issue) || (issue.tracker == "linear" && linear_ligado)) && !titulo.trim().is_empty() {
                                para_gh = Some(OperacaoGh::Editar { title: titulo.clone(), body: corpo.clone() });
                            } else if salvar {
                                let mudanca = Mudanca { title: Some(titulo.clone()), body: Some(corpo.clone()), ..Default::default() };
                                match servico::atualizar(&mut list, &registro, &issue.key, mudanca, now) {
                                    Ok(()) => {
                                        mudou = true;
                                        fechar = true;
                                    }
                                    Err(e) => st.nota = e.to_string(),
                                }
                            }
                            if small_btn(ui, "Cancelar").clicked() {
                                fechar = true;
                            }
                        });
                        if fechar {
                            st.editando = None;
                        }
                    }
                    None => {
                        let corpo = if issue.body.is_empty() { RichText::new("Sem descrição.").size(12.0).color(c_muted()) } else { RichText::new(&issue.body).size(12.5).color(c_ink()) };
                        ui.label(corpo);
                        if pode && small_btn(ui, "Editar").clicked() {
                            st.editando = Some((issue.title.clone(), issue.body.clone()));
                        }
                    }
                }
                ui.add_space(4.0);
                let caps = registro.get(&servico::key_of_issue(issue).tracker).map(|t| t.caps).unwrap_or_default();
                if do_github(issue)
                    && st.lendo_candidatos.is_none()
                    && st.candidatos_gh.as_ref().map(|c| c.0.as_str()) != Some(issue.scope.as_str())
                    && !issue.scope.is_empty()
                {
                    let repo = issue.scope.clone();
                    ler_candidatos(&mut st, ui.ctx(), dir, &repo);
                }
                for (campo, ligado, titulo) in [(Campo::Etiqueta, caps.labels, "Etiquetas"), (Campo::Responsavel, caps.assignees, "Responsáveis")] {
                    if !ligado {
                        continue;
                    }
                    let atuais = extras.get(&issue.key).map(|e| if campo == Campo::Etiqueta { e.labels.clone() } else { e.assignees.clone() }).unwrap_or_default();
                    let do_repo = st.candidatos_gh.as_ref().filter(|c| do_github(issue) && c.0 == issue.scope).map(|c| if campo == Campo::Etiqueta { c.1.clone() } else { c.2.clone() }).unwrap_or_default();
                    let possiveis: Vec<String> = extras_mod::candidatos(&extras, campo, &do_repo).into_iter().filter(|c| !atuais.iter().any(|a| a.eq_ignore_ascii_case(c))).collect();
                    let mut mudanca: Option<(String, bool)> = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(titulo).size(12.0).color(c_muted()));
                        if atuais.is_empty() {
                            ui.label(RichText::new("nenhum").size(12.0).color(c_muted()));
                        }
                        for a in &atuais {
                            let rotulo = if campo == Campo::Responsavel { format!("@{a}  ×") } else { format!("{a}  ×") };
                            if pode && small_btn(ui, rotulo).on_hover_text("Tirar").clicked() {
                                mudanca = Some((a.clone(), false));
                            }
                        }
                        if pode {
                            let texto = if campo == Campo::Etiqueta { &mut st.nova_etiqueta } else { &mut st.novo_responsavel };
                            let dica = if campo == Campo::Etiqueta { "etiqueta" } else { "login" };
                            let campo_txt = ui.add(egui::TextEdit::singleline(texto).hint_text(dica).desired_width(110.0));
                            let enter = campo_txt.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (small_btn(ui, "Acrescentar").clicked() || enter) && !texto.trim().is_empty() {
                                mudanca = Some((std::mem::take(texto), true));
                            }
                            if !possiveis.is_empty() {
                                ui.menu_button(RichText::new("Escolher").size(12.0), |ui| {
                                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                        for c in &possiveis {
                                            if ui.button(c).clicked() {
                                                mudanca = Some((c.clone(), true));
                                                ui.close();
                                            }
                                        }
                                    });
                                });
                            }
                        }
                    });
                    if let Some((valor, acrescentar)) = mudanca {
                        if do_github(issue) {
                            let op = if campo == Campo::Etiqueta { OperacaoGh::Etiqueta { nome: valor, acrescentar } } else { OperacaoGh::Responsavel { login: valor, acrescentar } };
                            para_gh = Some(op);
                        } else {
                            mudou_extras |= extras_mod::alterar(&mut extras, &issue.key, campo, &valor, acrescentar);
                        }
                    }
                }
                if !issue.comments.is_empty() {
                    ui.label(bold(format!("Comentários ({})", issue.comments.len()), 12.5, c_ink()));
                    for c in &issue.comments {
                        ui.label(RichText::new(format!("· {}", c.body)).size(12.0).color(c_muted()));
                    }
                }
                if pode {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut st.comentario).hint_text("Comentário").desired_width(280.0));
                        let publicar = small_btn(ui, "Publicar").clicked();
                        if publicar && (do_github(issue) || (issue.tracker == "linear" && linear_ligado)) && !st.comentario.trim().is_empty() {
                            para_gh = Some(OperacaoGh::Comentar(st.comentario.clone()));
                        } else if publicar {
                            match servico::comentar(&mut list, &registro, &issue.key, &st.comentario, now) {
                                Ok(()) => {
                                    st.comentario.clear();
                                    st.nota.clear();
                                    mudou = true;
                                }
                                Err(e) => st.nota = e.to_string(),
                            }
                        }
                    });
                }
                if let Some(op) = para_gh.take() {
                    iniciar_escrita(&mut st, ui.ctx(), dir, issue, op);
                }
                ui.add_space(4.0);
                let chave = servico::key_of_issue(issue);
                let ligadas = servico::conversas_ligadas(&chave, &conversas);
                ui.label(bold(format!("Conversas ligadas ({})", ligadas.len()), 12.5, c_ink()));
                if ligadas.is_empty() {
                    ui.label(RichText::new("Nenhuma conversa ligada a esta issue.").size(12.0).color(c_muted()));
                }
                for c in &ligadas {
                    ui.horizontal(|ui| {
                        let titulo = if c.archived { format!("{} · arquivada", c.title) } else { c.title.clone() };
                        if ui.link(RichText::new(titulo).size(12.5)).clicked() {
                            abrir = Some(c.id.clone());
                        }
                        if !c.project.is_empty() {
                            ui.label(RichText::new(&c.project).size(11.5).color(c_muted()));
                        }
                        if links.iter().any(|l| l.thread == c.id && servico::keys_equal(&l.issue, &chave)) && small_btn(ui, "Desligar").clicked() {
                            mudou_links |= servico::desligar(&mut links, &c.id, &chave);
                        }
                    });
                }
                if let Some(atual) = self.current.clone()
                    && !ligadas.iter().any(|c| c.id == atual)
                    && small_btn(ui, "Ligar à conversa aberta").clicked()
                {
                    mudou_links |= servico::ligar(&mut links, &atual, &chave, now);
                }
            });
        }
        if let Some(fim) = proximo
            && small_btn(ui, format!("Mostrar mais ({} restantes)", issues::list_filtered(&list, st.filtro).len().saturating_sub(fim))).clicked()
        {
            st.mostrar += servico::DEFAULT_LIST_LIMIT;
        }

        ui.add_space(6.0);
        ui.label(bold("Nova issue", 13.5, c_ink()));
        let pasta_modelos = self.current.as_deref().and_then(|c| self.thread_index(c)).map(|i| self.threads[i].cwd.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| dir.to_string_lossy().into_owned());
        if st.modelos.as_ref().map(|m| m.0.as_str()) != Some(pasta_modelos.as_str()) {
            st.modelos = Some((pasta_modelos.clone(), extras_mod::modelos(std::path::Path::new(&pasta_modelos))));
        }
        let modelos = st.modelos.as_ref().map(|m| m.1.clone()).unwrap_or_default();
        if !modelos.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Modelo").size(12.0).color(c_muted()));
                for m in &modelos {
                    let dica = if m.sobre.is_empty() { m.arquivo.clone() } else { m.sobre.clone() };
                    if small_btn(ui, &m.nome).on_hover_text(dica).clicked() {
                        if st.titulo.trim().is_empty() {
                            st.titulo = m.titulo.clone();
                        }
                        st.corpo = m.corpo.clone();
                        st.modelo_etiquetas = m.etiquetas.clone();
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut st.titulo).hint_text("Título").desired_width(220.0));
            ui.add(egui::TextEdit::singleline(&mut st.url).hint_text("https://linear.app/espaço/issue/EQUIPE-1").desired_width(320.0));
        });
        ui.add(egui::TextEdit::multiline(&mut st.corpo).hint_text("Descrição").desired_rows(2).desired_width(ui.available_width()));
        if small_btn(ui, "Criar issue").clicked() {
            let resolvida = (!st.url.trim().is_empty()).then(|| servico::resolver_url(&st.url, &registro, &list));
            match resolvida {
                Some(Ok(r)) if r.key.tracker == "github" => st.nota = "Issues do GitHub entram por \"Trazer do GitHub\".".into(),
                Some(Ok(servico::UrlResolvida { existente: Some(k), .. })) => {
                    st.nota = format!("A issue {k} já está na lista.");
                    st.aberta = Some(k);
                }
                _ => {
                    let thread = self.default_automation_thread();
                    let project = self.thread_index(&thread).map(|i| self.threads[i].project.clone()).unwrap_or_default();
                    match issues::create(&mut list, &st.titulo, &st.corpo, &st.url, &thread, &project, now) {
                        Ok(nova) => {
                            for e in std::mem::take(&mut st.modelo_etiquetas) {
                                mudou_extras |= extras_mod::alterar(&mut extras, &nova, Campo::Etiqueta, &e, true);
                            }
                            st.titulo.clear();
                            st.corpo.clear();
                            st.url.clear();
                            st.nota.clear();
                            mudou = true;
                        }
                        Err(erro) => st.nota = erro,
                    }
                }
            }
        }
        if !st.nota.is_empty() {
            ui.label(RichText::new(&st.nota).size(12.0).color(c_muted()));
        }
        if mudou && let Err(erro) = issues::save(&path, &list) {
            st.nota = format!("Não consegui gravar as issues: {erro}");
        }
        if mudou_extras && let Err(erro) = extras_mod::save(&extras_path, &extras) {
            st.nota = format!("Não consegui gravar as etiquetas: {erro}");
        }
        if mudou_links && let Err(erro) = servico::save_links(&links_path, &links) {
            st.nota = format!("Não consegui gravar as ligações: {erro}");
        }
        ui.data_mut(|d| d.insert_temp(id, st));
        if let Some(thread) = abrir {
            self.current = Some(thread);
            self.page = Page::Home;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::Thread;
    use egui_kittest::{Harness, kittest::Queryable};

    fn conversa(id: &str, title: &str, updated: &str) -> Thread {
        serde_json::from_value(serde_json::json!({
            "id": id, "title": title, "project": "rizoma", "updated": updated,
            "target": {"kind": "cli", "label": "CLI de teste inexistente"}, "cwd": "", "access": "read",
            "messages": [],
        }))
        .unwrap()
    }

    #[test]
    fn ficha_aberta_mostra_conversas_ligadas_liga_a_aberta_e_abre_a_conversa() {
        let dir = std::env::temp_dir().join(format!("rizoma-issues-ui-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut list = Vec::new();
        issues::create(&mut list, "Menu não fecha", "No celular.", "", "t1", "rizoma", 1).unwrap();
        servico::importar_github(&mut list, "o/r", &[(9, "Vinda do GitHub".into(), "https://github.com/o/r/issues/9".into(), String::new())], 2);
        issues::save(&dir.join(issues::FILE), &list).unwrap();
        let mut links = Vec::new();
        servico::ligar(&mut links, "t2", &servico::key_of_issue(&list[0]), 3);
        servico::save_links(&dir.join(servico::LINKS_FILE), &links).unwrap();

        let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2600.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app
        });
        {
            let app = h.state_mut();
            app.agenda.dir_override = Some(dir.clone());
            app.page = Page::Auto;
            app.threads.push(conversa("t1", "Conversa de origem", "2026-11-01T00:00:00Z"));
            app.threads.push(conversa("t2", "Conversa ligada depois", "2026-11-02T00:00:00Z"));
            app.threads.push(conversa("t3", "Conversa aberta agora", "2026-11-03T00:00:00Z"));
            app.current = Some("t3".into());
        }
        h.run_steps(6);
        h.get_by_label("Vinda do GitHub");
        h.get_by_label("GitHub");
        // Os títulos das conversas também aparecem na barra lateral: a ficha aberta soma uma ocorrência.
        let antes = h.query_all_by_label("Conversa ligada depois").count();
        h.get_by_label("Menu não fecha").click();
        h.run_steps(4);
        h.get_by_label("Conversas ligadas (2)");
        assert_eq!(h.query_all_by_label("Conversa ligada depois").count(), antes + 1);
        h.get_by_label("Ligar à conversa aberta").click();
        h.run_steps(4);
        let gravadas = servico::load_links(&dir.join(servico::LINKS_FILE));
        assert!(gravadas.iter().any(|l| l.thread == "t3"), "a ligação foi gravada");
        h.get_by_label("Conversas ligadas (3)");
        h.query_all_by_label("Conversa de origem").last().expect("link da conversa ligada").click();
        h.run_steps(4);
        assert_eq!(h.state().current.as_deref(), Some("t1"));
        assert!(h.state().page == Page::Home, "o link abre a conversa");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn etiqueta_escolhida_fechar_como_nao_planejada_e_modelo_de_issue() {
        let dir = std::env::temp_dir().join(format!("rizoma-issues-extras-ui-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(dir.join(".github").join("ISSUE_TEMPLATE")).unwrap();
        std::fs::write(dir.join(".github/ISSUE_TEMPLATE/bug.md"), "---
name: Relato de bug
about: Algo quebrou
title: \"[bug] \"
labels: bug
---
## Passos
").unwrap();
        let mut list = Vec::new();
        let alvo = issues::create(&mut list, "Menu não fecha", "", "", "t1", "rizoma", 1).unwrap();
        let outra = issues::create(&mut list, "Outra", "", "", "t1", "rizoma", 2).unwrap();
        // Fechada: não aparece na lista de abertas, mas a etiqueta dela ainda vira candidata.
        issues::set_category(&mut list, &outra, Category::Closed, 2);
        issues::save(&dir.join(issues::FILE), &list).unwrap();
        let mut extras = extras_mod::Mapa::new();
        extras_mod::alterar(&mut extras, &outra, Campo::Etiqueta, "interface", true);
        extras_mod::save(&dir.join(extras_mod::FILE), &extras).unwrap();

        let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2600.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app
        });
        {
            let app = h.state_mut();
            app.agenda.dir_override = Some(dir.clone());
            app.page = Page::Auto;
            app.threads.push(conversa("t1", "Conversa de origem", "2026-11-01T00:00:00Z"));
        }
        h.run_steps(6);
        h.get_by_label("Menu não fecha").click();
        h.run_steps(4);
        h.get_by_label("Etiquetas");
        h.get_by_label("Responsáveis");
        h.query_all_by_label("Escolher").next().expect("menu de etiquetas").click();
        h.run_steps(3);
        h.get_by_label("interface").click();
        h.run_steps(4);
        let gravadas = extras_mod::load(&dir.join(extras_mod::FILE));
        assert_eq!(gravadas[&alvo].labels, ["interface"], "a etiqueta escolhida foi gravada");

        h.get_by_label("Fechar issue").click();
        h.run_steps(3);
        h.get_by_label("Como não planejada").click();
        h.run_steps(4);
        let lista = issues::load(&dir.join(issues::FILE));
        let fechada = lista.iter().find(|i| i.key == alvo).unwrap();
        assert_eq!((fechada.category, fechada.state.as_str()), (Category::Closed, "Não planejada"));

        h.get_by_label("Relato de bug").click();
        h.run_steps(3);
        h.get_by_label("Criar issue").click();
        h.run_steps(4);
        let lista = issues::load(&dir.join(issues::FILE));
        let nova = lista.iter().find(|i| i.title == "[bug]").expect("issue criada pelo modelo");
        assert_eq!(nova.body, "## Passos");
        assert_eq!(extras_mod::load(&dir.join(extras_mod::FILE))[&nova.key].labels, ["bug"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn linha_do_linear_conecta_com_chave_e_desconecta_apagando_o_cofre() {
        let dir = std::env::temp_dir().join(format!("rizoma-issues-linear-ui-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut list = Vec::new();
        issues::create(&mut list, "Do Linear", "", "https://linear.app/acme/issue/ENG-7", "", "", 1).unwrap();
        issues::save(&dir.join(issues::FILE), &list).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2000.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app
        });
        {
            let app = h.state_mut();
            app.agenda.dir_override = Some(dir.clone());
            app.page = Page::Auto;
        }
        h.run_steps(6);
        if std::env::var("LINEAR_API_KEY").is_err() {
            h.get_by_label("Conectar");
            assert!(h.query_by_label("Trazer do Linear").is_none());
        }
        // Com a chave no cofre, a linha oferece trazer as issues da equipe (já preenchida pela ficha ENG-7).
        std::fs::write(crate::contratos::linear_api::arquivo_do_cofre(&dir), b"cifrado").unwrap();
        h.run_steps(4);
        h.get_by_label("Trazer do Linear");
        h.get_by_label("Desconectar").click();
        h.run_steps(4);
        assert!(!crate::contratos::linear_api::arquivo_do_cofre(&dir).exists(), "desconectar apaga o cofre");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn filtro_escolhido_fica_guardado_e_volta_na_proxima_abertura() {
        let dir = std::env::temp_dir().join(format!("rizoma-issues-filtro-ui-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut list = Vec::new();
        let fechada = issues::create(&mut list, "Já resolvida", "", "", "", "", 1).unwrap();
        issues::set_category(&mut list, &fechada, Category::Closed, 2);
        issues::create(&mut list, "Ainda aberta", "", "", "", "", 3).unwrap();
        issues::save(&dir.join(issues::FILE), &list).unwrap();
        let abrir = |dir: &std::path::Path| {
            let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2000.0)).build_eframe(|cc| {
                let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
                app.motion_on = false;
                app
            });
            h.state_mut().agenda.dir_override = Some(dir.to_path_buf());
            h.state_mut().page = Page::Auto;
            h.run_steps(6);
            h
        };
        let mut h = abrir(&dir);
        assert!(h.query_by_label("Já resolvida").is_none(), "começa nas abertas");
        h.get_by_label("Fechadas 1").click();
        h.run_steps(4);
        h.get_by_label("Já resolvida");
        let armazem = crate::contratos::armazem_local::ArmazemLocal::new(dir.join("issues-ui.json"));
        assert_eq!(armazem.ler::<String>("filtro").unwrap().as_deref(), Some("closed"));
        drop(h);
        // Outra abertura do app (memória do egui vazia) volta no filtro guardado.
        let h = abrir(&dir);
        h.get_by_label("Já resolvida");
        assert!(h.query_by_label("Ainda aberta").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
