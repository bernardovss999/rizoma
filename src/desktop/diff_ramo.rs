//! Escopo "Ramo" do painel de diff com o seletor da base de comparação (`DiffPanel.tsx` + `baseRefChoices.ts` do T3;
//! no servidor, `resolveReviewMergeBase` e `resolveBaseBranchForNoUpstream` de `GitVcsDriverCore.ts`).
//!
//! O T3 mostra "Changes": tudo o que o ramo da conversa mudou desde o ponto em que saiu da base (commits e pasta),
//! com "ramo → base ▾" e um seletor com busca, "Automático", e uma chave por ref que existe local e remota.
//! Aqui o git roda no próprio app, numa thread à parte, como o resto do diff ao vivo.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::*;
use crate::contratos::colar_e_refs::{EscolhaBase, RefVcs, build_base_ref_choices, filter_base_ref_choices};
use std::path::Path;
use std::process::{Command, Stdio};

/// Os candidatos do T3 quando o ramo não tem base configurada (`DEFAULT_BASE_BRANCH_CANDIDATES`).
const CANDIDATOS: [&str; 2] = ["main", "master"];
const LIMITE_DIFF: usize = 1_500_000;
const LIMITE_NOVOS: usize = 200;

fn git(cwd: &Path, args: &[&str]) -> Option<(i32, String)> {
    let mut comando = Command::new("git");
    comando.arg("-c").arg("core.quotepath=false").args(crate::gitops::DIFF_SEM_REGRAVAR).args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let saida = crate::local::hidden(&mut comando).output().ok()?;
    Some((saida.status.code()?, String::from_utf8_lossy(&saida.stdout).into_owned()))
}

fn git_ok(cwd: &Path, args: &[&str]) -> Option<String> {
    git(cwd, args).filter(|(c, _)| *c == 0).map(|(_, t)| t.trim().to_owned())
}

fn existe(cwd: &Path, refname: &str) -> bool {
    git_ok(cwd, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{refname}^{{commit}}")]).is_some()
}

/// A base escolhida: o nome mostrado (`origin/main`, `main`) e a ref usada no `merge-base`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Base {
    pub nome: String,
    pub comparacao: String,
}

/// O ramo de agora (`None` com HEAD solto).
pub(crate) fn ramo_atual(cwd: &Path) -> Option<String> {
    git_ok(cwd, &["symbolic-ref", "--quiet", "--short", "HEAD"]).filter(|s| !s.is_empty())
}

/// Refs locais e remotas para o seletor (`refs/remotes/*/HEAD` fica de fora, como no T3).
pub(crate) fn listar_refs(cwd: &Path) -> (Vec<RefVcs>, Vec<RefVcs>) {
    let mut locais = Vec::new();
    let mut remotas = Vec::new();
    let texto = git_ok(cwd, &["for-each-ref", "--format=%(refname)", "refs/heads", "refs/remotes"]).unwrap_or_default();
    for linha in texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(nome) = linha.strip_prefix("refs/heads/") {
            locais.push(RefVcs { name: nome.to_owned(), remote_name: None });
        } else if let Some(resto) = linha.strip_prefix("refs/remotes/")
            && let Some((remoto, nome)) = resto.split_once('/')
            && nome != "HEAD"
        {
            remotas.push(RefVcs { name: resto.to_owned(), remote_name: Some(remoto.to_owned()) });
        }
    }
    (locais, remotas)
}

fn remoto_principal(cwd: &Path) -> Option<String> {
    let lista = git_ok(cwd, &["remote"])?;
    let nomes: Vec<&str> = lista.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    nomes.iter().find(|n| **n == "origin").or(nomes.first()).map(|n| (*n).to_owned())
}

/// A base que o T3 escolhe sozinho ("Automático"): a configurada no ramo (`branch.<ramo>.t3-merge-base` ou
/// `gh-merge-base`), o ramo padrão do remoto (`refs/remotes/<remoto>/HEAD`) e depois `main` e `master`; a versão
/// remota ganha da local. O próprio ramo só vale pela versão remota.
pub(crate) fn base_automatica(cwd: &Path, ramo: Option<&str>) -> Option<Base> {
    let remoto = remoto_principal(cwd);
    let mut candidatos: Vec<String> = Vec::new();
    if let Some(r) = ramo {
        for chave in ["t3-merge-base", "gh-merge-base"] {
            if let Some(v) = git_ok(cwd, &["config", "--get", &format!("branch.{r}.{chave}")]).filter(|v| !v.is_empty()) {
                candidatos.push(v);
            }
        }
    }
    if let Some(rm) = &remoto
        && let Some(cabeca) = git_ok(cwd, &["rev-parse", "--verify", "--quiet", "--symbolic-full-name", &format!("refs/remotes/{rm}/HEAD")])
        && let Some(nome) = cabeca.strip_prefix(&format!("refs/remotes/{rm}/"))
    {
        candidatos.push(nome.to_owned());
    }
    candidatos.extend(CANDIDATOS.iter().map(|c| (*c).to_owned()));
    for candidato in candidatos {
        let normal = remoto.as_deref().and_then(|rm| candidato.strip_prefix(&format!("{rm}/"))).or_else(|| candidato.strip_prefix("origin/")).unwrap_or(&candidato).to_owned();
        if normal.is_empty() {
            continue;
        }
        if let Some(rm) = &remoto
            && existe(cwd, &format!("refs/remotes/{rm}/{normal}"))
        {
            return Some(Base { nome: format!("{rm}/{normal}"), comparacao: format!("refs/remotes/{rm}/{normal}") });
        }
        if Some(normal.as_str()) == ramo {
            continue;
        }
        if existe(cwd, &format!("refs/heads/{normal}")) {
            return Some(Base { nome: normal.clone(), comparacao: format!("refs/heads/{normal}") });
        }
    }
    None
}

/// A base escolhida à mão: ramo local primeiro (`refs/heads/`), depois remota, senão o nome como veio.
pub(crate) fn base_explicita(cwd: &Path, nome: &str) -> Base {
    let comparacao = if nome.starts_with("refs/") {
        nome.to_owned()
    } else if existe(cwd, &format!("refs/heads/{nome}")) {
        format!("refs/heads/{nome}")
    } else if existe(cwd, &format!("refs/remotes/{nome}")) {
        format!("refs/remotes/{nome}")
    } else {
        nome.to_owned()
    };
    Base { nome: nome.to_owned(), comparacao }
}

/// O resultado de ler o diff do ramo: a base usada (para o rótulo) ou o erro mostrado no painel vazio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Leitura {
    pub ramo: Option<String>,
    pub base: Option<String>,
    pub erro: Option<String>,
}

/// `git diff <merge-base>` (commits do ramo + pasta) mais os arquivos novos. `None`: não é repositório git.
pub(crate) fn ler(cwd: &Path, escolhida: Option<&str>) -> Option<(String, Leitura)> {
    if git_ok(cwd, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") {
        return None;
    }
    let ramo = ramo_atual(cwd);
    let base = match escolhida {
        Some(nome) => Some(base_explicita(cwd, nome)),
        None => base_automatica(cwd, ramo.as_deref()),
    };
    let mut leitura = Leitura { ramo: ramo.clone(), base: base.as_ref().map(|b| b.nome.clone()), erro: None };
    let ponto = match &base {
        None => "HEAD".to_owned(),
        Some(b) => match git_ok(cwd, &["merge-base", "--end-of-options", &b.comparacao, "HEAD"]).filter(|s| !s.is_empty()) {
            Some(mb) => mb,
            None => {
                leitura.erro = Some(format!("Não há commit em comum entre '{}' e HEAD.", b.nome));
                return Some((String::new(), leitura));
            }
        },
    };
    let mut texto = match git(cwd, &["diff", &ponto, "--no-color", "--no-ext-diff"]) {
        Some((0, t)) => t,
        _ => String::new(),
    };
    if let Some((0, lista)) = git(cwd, &["ls-files", "--others", "--exclude-standard", "-z"]) {
        for caminho in lista.split('\0').filter(|p| !p.is_empty()).take(LIMITE_NOVOS) {
            if texto.len() > LIMITE_DIFF {
                break;
            }
            if let Some((_, t)) = git(cwd, &["diff", "--no-index", "--no-color", "--", "/dev/null", caminho]) {
                texto.push_str(&t);
            }
        }
    }
    Some((crate::sessions::limit_diff(texto), leitura))
}

// --- estado na memória do egui ---------------------------------------------------------------------------------------

fn id_ativo() -> egui::Id {
    egui::Id::new("t3-diff-ramo")
}
fn id_base(conversa: &str) -> egui::Id {
    egui::Id::new(("t3-diff-base", conversa))
}
fn id_pedido() -> egui::Id {
    egui::Id::new("t3-diff-ramo-pedido")
}
fn id_leitura(cwd: &str) -> egui::Id {
    egui::Id::new(("t3-diff-ramo-leitura", cwd))
}
fn id_busca() -> egui::Id {
    egui::Id::new("t3-diff-base-busca")
}

/// O escopo Ramo está escolhido no painel.
pub(in crate::desktop) fn ativo(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(id_ativo())).unwrap_or(false)
}

pub(in crate::desktop) fn definir_ativo(ctx: &egui::Context, valor: bool) {
    ctx.data_mut(|d| d.insert_temp(id_ativo(), valor));
}

/// A base que a conversa escolheu (`None` = Automático). Lembrada por conversa, como o `useDiffPanelStore` do T3.
pub(in crate::desktop) fn base_escolhida(ctx: &egui::Context, conversa: &str) -> Option<String> {
    ctx.data(|d| d.get_temp::<Option<String>>(id_base(conversa))).flatten()
}

pub(in crate::desktop) fn escolher_base(ctx: &egui::Context, conversa: &str, base: Option<String>) {
    ctx.data_mut(|d| d.insert_temp(id_base(conversa), base));
}

/// O pedaço da chave do diff ao vivo: muda com o escopo e com a base, o que faz o painel reler o git. Guarda também o
/// pedido de agora, que `refresh_live_diff` lê (`None` = pasta contra o último commit).
pub(in crate::desktop) fn sufixo_chave(ctx: &egui::Context, conversa: &str) -> String {
    let pedido: Option<Option<String>> = ativo(ctx).then(|| base_escolhida(ctx, conversa));
    ctx.data_mut(|d| d.insert_temp(id_pedido(), pedido.clone()));
    match pedido {
        None => String::new(),
        Some(None) => "|ramo".to_owned(),
        Some(Some(b)) => format!("|ramo|{b}"),
    }
}

/// O pedido que a última chave registrou: `Some(base)` lê o ramo, `None` lê a pasta.
pub(in crate::desktop) fn pedido_atual(ctx: &egui::Context) -> Option<Option<String>> {
    ctx.data(|d| d.get_temp::<Option<Option<String>>>(id_pedido())).flatten()
}

/// Lê o diff do pedido (na thread de fundo) e guarda a base resolvida para o rótulo.
pub(in crate::desktop) fn ler_pedido(ctx: &egui::Context, cwd: &Path, pedido: &Option<Option<String>>) -> Option<String> {
    match pedido {
        None => crate::sessions::git_diff(cwd),
        Some(base) => {
            let (texto, leitura) = ler(cwd, base.as_deref())?;
            ctx.data_mut(|d| d.insert_temp(id_leitura(&cwd.to_string_lossy()), leitura));
            Some(texto)
        }
    }
}

fn leitura(ctx: &egui::Context, cwd: &str) -> Leitura {
    ctx.data(|d| d.get_temp(id_leitura(cwd))).unwrap_or_default()
}

/// A frase do painel vazio no escopo Ramo (o erro do `merge-base`, se houve).
pub(in crate::desktop) fn frase_vazia(ctx: &egui::Context, cwd: &str) -> Option<String> {
    if !ativo(ctx) {
        return None;
    }
    let l = leitura(ctx, cwd);
    Some(match (l.erro, l.base) {
        (Some(e), _) => e,
        (None, Some(b)) => format!("Nenhuma alteração neste ramo em relação a {b}."),
        (None, None) => "Nenhuma alteração neste ramo.".to_owned(),
    })
}

/// O valor que uma escolha põe na base (`valueForBaseRefChoice`): a remota se ela é a escolhida agora, senão a local.
pub(crate) fn valor_da_escolha(escolha: &EscolhaBase, escolhida: Option<&str>) -> String {
    match (escolhida, &escolha.remote) {
        (Some(e), Some(r)) if e == r.name => e.to_owned(),
        _ => escolha.local.as_ref().or(escolha.remote.as_ref()).map(|r| r.name.clone()).unwrap_or_else(|| escolha.label.clone()),
    }
}

/// O chip "Ramo" ao lado de "Pasta agora".
pub(in crate::desktop) fn chip_ramo(ui: &mut Ui, live: &mut bool, commits: &mut bool) {
    let ligado = *live && !*commits && ativo(ui.ctx());
    if chip(ui, "Ramo", ligado).on_hover_text("Tudo o que este ramo mudou desde que saiu da base: commits e pasta.").clicked() {
        *live = true;
        *commits = false;
        definir_ativo(ui.ctx(), true);
    }
}

/// "ramo → base ▾" com o seletor da base (busca, Automático, uma linha por ref, chave local/remota).
pub(in crate::desktop) fn linha_da_base(ui: &mut Ui, cwd: &str, conversa: &str) {
    if !ativo(ui.ctx()) {
        return;
    }
    let caminho = Path::new(cwd);
    let cabeca = leitura(ui.ctx(), cwd).ramo.unwrap_or_else(|| "HEAD".to_owned());
    let escolhida = base_escolhida(ui.ctx(), conversa);
    let mostrada = escolhida.clone().or_else(|| leitura(ui.ctx(), cwd).base).unwrap_or_else(|| "Automático".to_owned());
    let mut nova: Option<Option<String>> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::XS;
        let dica = format!("{cabeca} → {mostrada}");
        ui.label(RichText::new(&cabeca).size(tipo::META).color(c_muted())).on_hover_text(&dica);
        ui.label(RichText::new("→").size(tipo::META).color(c_muted())).on_hover_text(&dica);
        let botao = ui.add(egui::Button::new(RichText::new(format!("{mostrada} ▾")).size(tipo::META).color(c_muted())).frame(false));
        let botao = labeled(botao, &format!("Trocar o alvo da comparação. Agora: {mostrada}"));
        let refs_id = egui::Id::new(("t3-diff-refs", cwd));
        if botao.clicked() {
            let refs = listar_refs(caminho);
            ui.ctx().data_mut(|d| d.insert_temp(refs_id, std::sync::Arc::new(refs)));
        }
        egui::Popup::menu(&botao).align(egui::RectAlign::BOTTOM_START).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(280.0);
            ui.set_max_width(288.0);
            let refs: std::sync::Arc<(Vec<RefVcs>, Vec<RefVcs>)> = ui.ctx().data(|d| d.get_temp(refs_id)).unwrap_or_default();
            let mut busca: String = ui.ctx().data(|d| d.get_temp(id_busca())).unwrap_or_default();
            let campo = ui.add(egui::TextEdit::singleline(&mut busca).hint_text("Buscar refs...").desired_width(f32::INFINITY));
            if campo.changed() {
                ui.ctx().data_mut(|d| d.insert_temp(id_busca(), busca.clone()));
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("RAMO").size(tipo::META - 1.0).color(c_muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new("REMOTO").size(tipo::META - 1.0).color(c_muted())));
            });
            ui.separator();
            let escolhas = build_base_ref_choices(&refs.0, &refs.1);
            let filtradas = filter_base_ref_choices(&escolhas, &busca);
            egui::ScrollArea::vertical().max_height(256.0).show(ui, |ui| {
                if busca.trim().is_empty() && ui.selectable_label(escolhida.is_none(), "Automático").clicked() {
                    nova = Some(None);
                    ui.close();
                }
                if filtradas.is_empty() && !busca.trim().is_empty() {
                    ui.label(RichText::new("Nenhuma ref encontrada.").size(tipo::SECUNDARIO).color(c_muted()));
                }
                for escolha in &filtradas {
                    let valor = valor_da_escolha(escolha, escolhida.as_deref());
                    ui.horizontal(|ui| {
                        let largura = ui.available_width() - 40.0;
                        let linha = ui.add_sized([largura.max(80.0), 22.0], egui::Button::selectable(escolhida.as_deref() == Some(valor.as_str()), &escolha.label));
                        if linha.clicked() {
                            nova = Some(Some(valor.clone()));
                            ui.close();
                        }
                        if let (Some(local), Some(remota)) = (&escolha.local, &escolha.remote) {
                            let mut usa_remota = escolha.remote.as_ref().is_some_and(|r| r.name == valor);
                            if super::ajustes::chave(ui, &mut usa_remota, &format!("Usar a versão remota de {}", escolha.label)).clicked() {
                                nova = Some(Some(if usa_remota { remota.name.clone() } else { local.name.clone() }));
                            }
                        } else if escolha.remote.is_some() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(icone::MINI + 4.0), Sense::hover());
                            icon(ui.painter(), r, Icon::Check, c_muted());
                            labeled(resp, "Só remoto").on_hover_text("Só remoto");
                        }
                    });
                }
            });
        });
        if !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&botao)) {
            ui.ctx().data_mut(|d| d.remove::<String>(id_busca()));
        }
    });
    if let Some(base) = nova {
        escolher_base(ui.ctx(), conversa, base);
    }
}
