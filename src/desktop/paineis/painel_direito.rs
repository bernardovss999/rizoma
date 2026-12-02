//! Painel direito com abas (`RightPanel*`, `components/files/**`, `ProjectScriptsControl` e `components/preview/**` do T3):
//! Alterações (o diff), Arquivos (árvore com ícones), Prévia e Scripts do projeto.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::desktop::*;
use std::path::{Path, PathBuf};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use egui::Id;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(in crate::desktop) enum AbaDireita {
    #[default]
    Alteracoes,
    Arquivos,
    Previa,
    Scripts,
    Git,
    Prs,
}

impl AbaDireita {
    pub(in crate::desktop) const TODAS: [AbaDireita; 6] = [AbaDireita::Alteracoes, AbaDireita::Arquivos, AbaDireita::Previa, AbaDireita::Scripts, AbaDireita::Git, AbaDireita::Prs];
    pub(in crate::desktop) fn rotulo(self) -> &'static str {
        match self {
            AbaDireita::Alteracoes => "Alterações",
            AbaDireita::Arquivos => "Arquivos",
            AbaDireita::Previa => "Prévia",
            AbaDireita::Scripts => "Scripts",
            AbaDireita::Git => "Git",
            AbaDireita::Prs => "PRs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Entrada {
    pub nome: String,
    pub caminho: PathBuf,
    pub pasta: bool,
}

const IGNORADAS: [&str; 8] = [".git", "node_modules", "target", ".next", "dist", "build", ".turbo", "__pycache__"];

pub(in crate::desktop) fn ignorada(nome: &str) -> bool {
    IGNORADAS.contains(&nome)
}

/// Conteúdo de uma pasta: pastas primeiro, depois arquivos, cada grupo em ordem alfabética sem diferenciar maiúsculas.
#[cfg(test)]
pub(in crate::desktop) fn listar(dir: &Path) -> Vec<Entrada> {
    listar_com_estado(dir).1
}

/// `listar` e se a pasta pôde ser lida (a pasta que não existe mais não é "vazia").
fn listar_com_estado(dir: &Path) -> (bool, Vec<Entrada>) {
    let Ok(lendo) = std::fs::read_dir(dir) else { return (false, Vec::new()) };
    let mut itens: Vec<Entrada> = lendo
        .flatten()
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().into_owned();
            if ignorada(&nome) {
                return None;
            }
            let pasta = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            Some(Entrada { nome, caminho: e.path(), pasta })
        })
        .collect();
    itens.sort_by(|a, b| b.pasta.cmp(&a.pasta).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
    (true, itens)
}

/// A lista de uma pasta já lida (em `Arc`: o quadro não copia as entradas) e se a pasta existe.
#[derive(Clone)]
struct Listagem {
    ok: bool,
    itens: Arc<Vec<Entrada>>,
}

/// As pastas do painel Arquivos, lidas em segundo plano e renovadas de tempos em tempos (e no fim de cada turno).
fn listagens() -> &'static super::super::carga_bg::CargaBg<PathBuf, Listagem> {
    static C: std::sync::OnceLock<super::super::carga_bg::CargaBg<PathBuf, Listagem>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

fn listagem(ctx: &egui::Context, dir: &Path) -> Option<Listagem> {
    let d = dir.to_path_buf();
    listagens().obter_renovando(ctx, dir.to_path_buf(), std::time::Duration::from_secs(3), move || {
        super::super::carga_bg::registrar_leitura("pasta", &d.to_string_lossy());
        let (ok, itens) = listar_com_estado(&d);
        Listagem { ok, itens: Arc::new(itens) }
    })
}

/// O que o visualizador carrega de um arquivo (lido e decodificado numa thread).
struct Carregado {
    extra: Option<std::result::Result<super::arquivos_visualizador::Extra, String>>,
    imagem: Option<std::result::Result<(usize, usize, Vec<u8>), String>>,
    conteudo: std::result::Result<String, String>,
    bytes: Option<u64>,
}

fn carregados() -> &'static super::super::carga_bg::CargaBg<(PathBuf, u64, bool), Arc<Carregado>> {
    static C: std::sync::OnceLock<super::super::carga_bg::CargaBg<(PathBuf, u64, bool), Arc<Carregado>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

fn metadados_em_cache() -> &'static super::super::carga_bg::CargaBg<String, Option<super::ajuda_metadados::Metadados>> {
    static C: std::sync::OnceLock<super::super::carga_bg::CargaBg<String, Option<super::ajuda_metadados::Metadados>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// Lê o arquivo para o visualizador (extra, imagem, texto e tamanho). Rodar só fora do quadro.
fn carregar_para_visualizar(caminho: &Path, cwd: &str, so_texto_ate: Option<usize>) -> Carregado {
    if let Some(limite) = so_texto_ate {
        return Carregado { extra: None, imagem: None, conteudo: ler_texto_com_limite(caminho, limite), bytes: None };
    }
    let extra = super::arquivos_visualizador::modo_extra(caminho).map(|m| super::arquivos_visualizador::carregar(caminho, m));
    let bytes = super::ajuda_metadados::ler(&caminho.to_string_lossy(), cwd).and_then(|m| m.bytes);
    if super::arquivos_extra::tipo_de_visualizacao(caminho) == super::arquivos_extra::Visualizacao::Imagem {
        return Carregado { extra, imagem: Some(super::arquivos_extra::ler_imagem(caminho)), conteudo: Ok(String::new()), bytes };
    }
    // T3 #39846: o RTF vira o texto do documento (Windows-1252, Mac Roman ou UTF-8), não o código cru.
    let conteudo = if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf")) {
        std::fs::read(caminho).map_err(|e| e.to_string()).and_then(|b| crate::contratos::rtf_texto::rtf_para_texto(&b))
    } else {
        ler_texto_limitado(caminho)
    };
    Carregado { extra, imagem: None, conteudo, bytes }
}

/// Os scripts de uma pasta (`t3.json`, `package.json`, `Cargo.toml` e os próprios), lidos fora do quadro.
struct DadosScripts {
    aviso: Option<&'static str>,
    scripts: Vec<Script>,
    proprios: Vec<super::arquivos_extra::ScriptPersonalizado>,
}

fn scripts_em_cache() -> &'static super::super::carga_bg::CargaBg<String, Arc<DadosScripts>> {
    static C: std::sync::OnceLock<super::super::carga_bg::CargaBg<String, Arc<DadosScripts>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

fn ler_scripts(cwd: &str) -> DadosScripts {
    super::super::carga_bg::registrar_leitura("scripts", cwd);
    let pasta = Path::new(cwd);
    let (_, aviso) = super::ajuda_scripts::scripts_do_t3(pasta);
    let mut scripts = scripts_do_projeto(pasta);
    let proprios = super::arquivos_extra::scripts_personalizados(pasta);
    scripts.extend(proprios.iter().map(|p| Script { nome: p.nome.clone(), comando: p.comando.clone() }));
    DadosScripts { aviso, scripts, proprios }
}

/// A aba "Scripts" e o painel "Arquivos" olham o disco só quando isto é chamado: o agente pode ter mexido na pasta
/// (fim de turno), então as listas dela são marcadas como velhas e relidas em segundo plano.
pub(in crate::desktop) fn invalidar_pasta(cwd: &Path) {
    let dono = cwd.to_path_buf();
    listagens().envelhecer(|k| k.starts_with(&dono));
    let texto = cwd.to_string_lossy().into_owned();
    scripts_em_cache().envelhecer(|k| *k == texto);
}

/// Ícone por tipo de arquivo (`VscodeEntryIcon` do T3, reduzido aos ícones Lucide que o Rizoma tem).
pub(in crate::desktop) fn icone_do_arquivo(nome: &str) -> Icon {
    let ext = nome.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" | "css" | "svg" => Icon::Globe,
        "sh" | "ps1" | "bat" | "cmd" => Icon::Terminal,
        "json" | "toml" | "yaml" | "yml" | "lock" => Icon::Gear,
        _ => Icon::File,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Script {
    pub nome: String,
    pub comando: String,
}

/// Scripts detectados na pasta: `package.json` (`npm run <nome>`) e `Cargo.toml` (`cargo build/test/run`).
pub(in crate::desktop) fn scripts_do_projeto(cwd: &Path) -> Vec<Script> {
    // `useT3ProjectFileScripts`: primeiro os scripts compartilhados do `t3.json` (nome e comando do arquivo).
    let mut saida: Vec<Script> = crate::contratos::projeto_t3::scripts_da_pasta(Some(cwd)).into_iter().map(|s| Script { nome: s.name, comando: s.command }).collect();
    if let Ok(texto) = std::fs::read_to_string(cwd.join("package.json")) {
        saida.extend(scripts_do_package_json(&texto));
    }
    if cwd.join("Cargo.toml").is_file() {
        for (nome, comando) in [("build", "cargo build"), ("test", "cargo test"), ("run", "cargo run")] {
            saida.push(Script { nome: format!("cargo {nome}"), comando: comando.to_owned() });
        }
    }
    saida
}

pub(in crate::desktop) fn scripts_do_package_json(texto: &str) -> Vec<Script> {
    let Ok(valor) = serde_json::from_str::<serde_json::Value>(texto) else { return Vec::new() };
    let Some(mapa) = valor.get("scripts").and_then(|s| s.as_object()) else { return Vec::new() };
    mapa.iter().filter(|(_, v)| v.is_string()).map(|(k, _)| Script { nome: k.clone(), comando: format!("npm run {k}") }).collect()
}

pub(in crate::desktop) fn abrir_no_sistema(caminho: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(caminho).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(caminho).spawn();
}

#[derive(Default)]
struct EstadoArquivos {
    abertas: HashSet<PathBuf>,
    /// As pastas abertas guardadas já foram lidas (em segundo plano) e entraram em `abertas`.
    abertas_lidas: bool,
    raiz: String,
    /// O arquivo que o visualizador está lendo (caminho, número do pedido, "carregar mais").
    carregando: Option<(PathBuf, u64, bool)>,
    /// Tamanho do arquivo aberto, lido junto com ele (sem `stat` por quadro).
    tamanho: Option<u64>,
    visualizando: Option<(PathBuf, std::result::Result<String, String>)>,
    imagem: Option<egui::TextureHandle>,
    extra: Option<std::result::Result<super::arquivos_visualizador::Extra, String>>,
    linha: Option<u32>,
    edicao: Option<super::arquivos_visualizador::Edicao>,
    limite: usize,
}

const LIMITE_VISUALIZADOR: usize = 256 * 1024;

/// Lê até 256 KiB de texto; recusa binários (byte nulo) e UTF-8 inválido.
pub(in crate::desktop) fn ler_texto_limitado(caminho: &Path) -> std::result::Result<String, String> {
    ler_texto_com_limite(caminho, LIMITE_VISUALIZADOR)
}

/// Como `ler_texto_limitado`, com o limite em bytes (o botão "Carregar mais" quadruplica).
pub(in crate::desktop) fn ler_texto_com_limite(caminho: &Path, limite: usize) -> std::result::Result<String, String> {
    use std::io::Read;
    let arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    arquivo.take(limite as u64 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let cortado = bytes.len() > limite;
    bytes.truncate(limite);
    if bytes.contains(&0) {
        return Err("Arquivo binário: abra no sistema.".to_owned());
    }
    let mut texto = String::from_utf8_lossy(&bytes).into_owned();
    if cortado {
        texto.push_str(&format!("
… (arquivo cortado em {} KiB)", limite / 1024));
    }
    Ok(texto)
}

#[derive(Default)]
struct EstadoGit {
    cwd: String,
    ramos: Vec<crate::gitops::Branch>,
    worktrees: Vec<crate::gitops::Worktree>,
    prs: Vec<crate::gitops::PrItem>,
    nota: String,
    carregando: bool,
    pedido_prs: String,
}

type GitCompartilhado = Arc<Mutex<EstadoGit>>;

fn estado_git(ui: &Ui) -> GitCompartilhado {
    let id = Id::new("t3-git-estado");
    ui.ctx().data_mut(|d| {
        d.get_temp::<GitCompartilhado>(id).unwrap_or_else(|| {
            let novo: GitCompartilhado = Arc::new(Mutex::new(EstadoGit::default()));
            d.insert_temp(id, novo.clone());
            novo
        })
    })
}

fn travar(estado: &GitCompartilhado) -> std::sync::MutexGuard<'_, EstadoGit> {
    estado.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lê ramos e worktrees (e, se pedido, os PRs) fora da thread da janela.
fn carregar_git(estado: &GitCompartilhado, ctx: &egui::Context, cwd: &str, com_prs: bool) {
    {
        let mut e = travar(estado);
        if e.carregando {
            return;
        }
        if e.cwd != cwd {
            *e = EstadoGit { cwd: cwd.to_owned(), ..Default::default() };
        }
        e.carregando = true;
        if com_prs {
            e.pedido_prs = cwd.to_owned();
        }
    }
    let (estado, ctx, dir) = (estado.clone(), ctx.clone(), PathBuf::from(cwd));
    std::thread::spawn(move || {
        let ramos = crate::gitops::branches(&dir);
        let worktrees = crate::gitops::worktrees(&dir);
        let prs = if com_prs { Some(crate::gitops::pr_list(&dir)) } else { None };
        let mut e = travar(&estado);
        e.nota.clear();
        match ramos {
            Ok(r) => e.ramos = r,
            Err(erro) => e.nota = erro,
        }
        if let Ok(w) = worktrees {
            e.worktrees = w;
        }
        match prs {
            Some(Ok(p)) => e.prs = p,
            Some(Err(erro)) => e.nota = erro,
            None => {}
        }
        e.carregando = false;
        ctx.request_repaint();
    });
}

fn proximo_pedido() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn abertas_guardadas() -> &'static super::super::carga_bg::CargaBg<String, Option<String>> {
    static C: std::sync::OnceLock<super::super::carga_bg::CargaBg<String, Option<String>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// Põe no estado do visualizador o que a thread leu (a textura da imagem sobe aqui, na thread da janela).
fn aplicar_carregado(ctx: &egui::Context, estado: &mut EstadoArquivos, caminho: &Path, c: &Carregado, so_texto: bool) {
    if so_texto {
        estado.visualizando = Some((caminho.to_path_buf(), c.conteudo.clone()));
        return;
    }
    estado.imagem = None;
    estado.extra = c.extra.clone();
    estado.tamanho = c.bytes;
    let conteudo = match &c.imagem {
        Some(Ok((l, a, bytes))) => {
            estado.imagem = Some(ctx.load_texture("t3-arquivo-imagem", egui::ColorImage::from_rgba_unmultiplied([*l, *a], bytes), Default::default()));
            Ok(String::new())
        }
        Some(Err(e)) => Err(e.clone()),
        None => {
            estado.limite = 0;
            c.conteudo.clone()
        }
    };
    estado.visualizando = Some((caminho.to_path_buf(), conteudo));
}

type Linha = (Arc<Vec<Entrada>>, usize, usize);

/// As linhas visíveis da árvore (`(lista, posição, nível)`): as pastas vêm do cache em segundo plano e nada é copiado.
/// Uma pasta ainda sem leitura some da lista até chegar (a janela é acordada quando ela chega).
fn coletar(ctx: &egui::Context, dir: &Path, nivel: usize, abertas: &HashSet<PathBuf>, saida: &mut Vec<Linha>) {
    let Some(lista) = listagem(ctx, dir) else { return };
    for (i, item) in lista.itens.iter().enumerate() {
        saida.push((lista.itens.clone(), i, nivel));
        if item.pasta && nivel < 12 && abertas.contains(&item.caminho) {
            coletar(ctx, &item.caminho, nivel + 1, abertas, saida);
        }
    }
}

impl Desktop {
    pub(in crate::desktop) fn t3_painel_direito(&mut self, ui: &mut Ui, index: usize) {
        let Some(index) = self.indice_aberto(index) else { return };
        let id = Id::new("t3-aba-direita");
        let mut aba: AbaDireita = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
        // `useResizableWidth`: a largura arrastada é guardada ao soltar e volta (com os limites de agora) ao reabrir.
        let barra = if self.t3.side_open { egui::containers::panel::PanelState::load(ui.ctx(), Id::new("t3-barra")).map_or(0.0, |s| s.rect.width()) } else { 0.0 };
        let faixa = crate::desktop::t3::diff_width_range(ui.ctx().screen_rect().width() - barra);
        super::ajuda_largura::cuidar(ui.ctx(), self.local.as_ref().map(|l| l.data_path(super::ajuda_ajustes::ARQUIVO)), faixa);
        // `useSettings`: a aba ativa salva volta uma vez, depois de lida, se ninguém escolheu outra antes.
        aba = super::ajuda_ajustes::aba_salva(ui.ctx(), aba);
        let aba_antes = aba;
        let mut fechar = false;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                // `useRightPanelSurfaceClose`: o X fecha o painel (a tecla é `mod+w`).
                fechar = super::ajuda_fechar::botao_fechar(ui);
                ui.with_layout(Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::LINHA;
                    for candidata in AbaDireita::TODAS {
                        if chip(ui, candidata.rotulo(), aba == candidata).clicked() {
                            aba = candidata;
                        }
                    }
                });
            });
        });
        if aba != aba_antes {
            super::ajuda_ajustes::ajustar(ui.ctx(), serde_json::json!({ "aba": aba.rotulo() }));
        }
        if fechar && super::ajuda_fechar::plano_de_fechar(aba).ativa_depois.is_none() {
            self.t3.diff_open = false;
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, aba));
        ui.add_space(espaco::XS);
        let cwd = self.threads[index].cwd.clone();
        match aba {
            AbaDireita::Alteracoes => self.t3_diff(ui, index),
            AbaDireita::Arquivos => self.t3_arquivos(ui, &cwd),
            AbaDireita::Previa => self.t3_previa(ui, &cwd, index),
            AbaDireita::Scripts => self.t3_scripts(ui, &cwd),
            AbaDireita::Git => self.t3_git(ui, &cwd, index),
            AbaDireita::Prs => self.t3_prs(ui, &cwd, index),
        }
        // `useLiveRegion`: o que o painel anuncia ao leitor de tela.
        super::ajuda_anuncio::desenhar(ui);
    }

    fn t3_git(&mut self, ui: &mut Ui, cwd: &str, index: usize) {
        let estado = estado_git(ui);
        if travar(&estado).cwd != cwd {
            carregar_git(&estado, ui.ctx(), cwd, false);
        }
        egui::ScrollArea::vertical().id_salt("t3-git-rolagem").auto_shrink([false, false]).show(ui, |ui| {
            self.git_embutido(ui, index);
            ui.add_space(espaco::M);
            ui.horizontal(|ui| {
                ui.label(display("Ramos", tipo::TITULO_SECAO, c_ink()));
                if ui.small_button("Atualizar").clicked() {
                    carregar_git(&estado, ui.ctx(), cwd, false);
                }
            });
            let (ramos, worktrees, nota) = {
                let e = travar(&estado);
                (e.ramos.clone(), e.worktrees.clone(), e.nota.clone())
            };
            let mut trocar: Option<String> = None;
            for ramo in &ramos {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if ramo.current { "●" } else { " " }).size(tipo::META).color(c_ink()));
                    ui.label(RichText::new(&ramo.name).size(tipo::MONO).color(if ramo.current { c_ink() } else { c_muted() }));
                    if let Some(up) = &ramo.upstream {
                        ui.label(RichText::new(up).size(tipo::META).color(c_muted()));
                    }
                    if !ramo.current && ui.small_button("Trocar").clicked() {
                        trocar = Some(ramo.name.clone());
                    }
                });
            }
            if let Some(nome) = trocar {
                let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                std::thread::spawn(move || {
                    let resultado = crate::gitops::checkout(&dir, &nome);
                    let mut e = travar(&estado2);
                    e.nota = match resultado {
                        Ok(n) => format!("Agora no ramo {n}."),
                        Err(erro) => erro,
                    };
                    e.cwd.clear();
                    ctx2.request_repaint();
                });
            }
            ui.add_space(espaco::S);
            ui.label(display("Worktrees", tipo::TITULO_SECAO, c_ink()));
            let mut remover: Option<String> = None;
            for (i, wt) in worktrees.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(wt.branch.as_deref().unwrap_or("(sem ramo)")).size(tipo::MONO).color(c_ink()));
                    ui.label(RichText::new(&wt.path).size(tipo::META).color(c_muted()));
                    if ui.small_button("Abrir").clicked() {
                        abrir_no_sistema(Path::new(&wt.path));
                    }
                    if i > 0 && ui.small_button("Remover").clicked() {
                        remover = Some(wt.path.clone());
                    }
                });
            }
            let anteriores = super::arquivos_extra::worktrees_anteriores(&worktrees);
            if !anteriores.is_empty() {
                ui.label(RichText::new(format!("{} worktree(s) anterior(es) com a pasta apagada:", anteriores.len())).size(tipo::SECUNDARIO).color(c_muted()));
                for wt in &anteriores {
                    ui.label(RichText::new(&wt.path).size(tipo::META).color(c_muted()));
                }
                if ui.small_button("Limpar anteriores").clicked() {
                    let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                    std::thread::spawn(move || {
                        let resultado = crate::gitops::worktree_prune(&dir);
                        let mut e = travar(&estado2);
                        e.nota = match resultado {
                            Ok(()) => "Worktrees anteriores limpas.".into(),
                            Err(erro) => erro,
                        };
                        e.cwd.clear();
                        ctx2.request_repaint();
                    });
                }
            }
            let campo_id = Id::new("t3-worktree-novo");
            let mut nome: String = ui.ctx().data(|d| d.get_temp(campo_id)).unwrap_or_default();
            let mut criar = false;
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut nome).hint_text("ramo da nova worktree").desired_width(160.0));
                criar = ui.small_button("Criar worktree").clicked() && !nome.trim().is_empty();
            });
            if criar {
                let ramo = std::mem::take(&mut nome);
                let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                std::thread::spawn(move || {
                    let resultado = crate::gitops::worktree_add(&dir, &ramo);
                    let mut e = travar(&estado2);
                    e.nota = match resultado {
                        Ok(p) => format!("Worktree criada em {}.", p.display()),
                        Err(erro) => erro,
                    };
                    e.cwd.clear();
                    ctx2.request_repaint();
                });
            }
            ui.ctx().data_mut(|d| d.insert_temp(campo_id, nome));
            if let Some(caminho) = remover {
                let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                std::thread::spawn(move || {
                    let resultado = crate::gitops::worktree_remove(&dir, &caminho);
                    let mut e = travar(&estado2);
                    e.nota = match resultado {
                        Ok(()) => "Worktree removida.".into(),
                        Err(erro) => erro,
                    };
                    e.cwd.clear();
                    ctx2.request_repaint();
                });
            }
            if !nota.is_empty() {
                ui.label(RichText::new(nota).size(tipo::SECUNDARIO).color(c_muted()));
            }
        });
    }

    fn t3_prs(&mut self, ui: &mut Ui, cwd: &str, index: usize) {
        let estado = super::pr_painel::estado_pr(ui.ctx());
        // `useOpenPanelPullRequestUrl`: o PR ligado à conversa é a reserva do endereço.
        estado.lock().unwrap_or_else(|x| x.into_inner()).url_ligada.clone_from(&self.threads[index].watch_pr);
        super::pr_painel::desenhar(ui, &estado, cwd, true);
        if let Some(pedido) = super::pr_painel::conversa_pedida(&estado, cwd) {
            self.conversa_da_forja(pedido);
        }
    }

    fn t3_arquivos(&mut self, ui: &mut Ui, cwd: &str) {
        let id = Id::new("t3-arquivos-estado");
        let compartilhado: Arc<Mutex<EstadoArquivos>> = ui.ctx().data_mut(|d| {
            d.get_temp::<Arc<Mutex<EstadoArquivos>>>(id).unwrap_or_else(|| {
                let novo = Arc::new(Mutex::new(EstadoArquivos::default()));
                d.insert_temp(id, novo.clone());
                novo
            })
        });
        let mut estado = compartilhado.lock().unwrap_or_else(|e| e.into_inner());
        if estado.raiz != cwd {
            *estado = EstadoArquivos { raiz: cwd.to_owned(), ..Default::default() };
        }
        // As pastas abertas da última vez (guardadas na pasta de dados do app, não no projeto) chegam em segundo plano.
        if !estado.abertas_lidas {
            let c = cwd.to_owned();
            if let Some(guardado) = abertas_guardadas().obter(ui.ctx(), cwd.to_owned(), move || super::super::estado_da_interface::ler_migrando(Path::new(&c), "arquivos-abertas.json")) {
                let lidas: Vec<PathBuf> = crate::t3::paineis::arquivos::expansao_de_json(Path::new(cwd), &guardado.unwrap_or_default());
                estado.abertas.extend(lidas);
                estado.abertas_lidas = true;
            }
        }
        // O arquivo que o visualizador pediu chega de uma thread (arquivo grande, imagem, notebook): nada trava o quadro.
        if let Some(chave) = estado.carregando.clone()
            && let Some(carregado) = carregados().tirar(&chave)
        {
            estado.carregando = None;
            aplicar_carregado(ui.ctx(), &mut estado, &chave.0, &carregado, chave.2);
        }
        ui.horizontal(|ui| {
            ui.label(display("Arquivos", tipo::TITULO_SECAO, c_ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Atualizar").clicked() {
                    listagens().envelhecer(|_| true);
                }
            });
        });
        if estado.carregando.is_some() {
            ui.label(RichText::new("Carregando o arquivo…").size(tipo::META).color(c_muted()));
        }
        if let Some((caminho, conteudo)) = estado.visualizando.clone() {
            // T3 #40631: a prévia cortada carrega inteira fora da janela e entra no lugar dela (contratos/texto_inteiro.rs).
            let mut aviso_grande = false;
            if estado.edicao.is_none() && matches!(&conteudo, Ok(t) if t.contains("(arquivo cortado em")) {
                use crate::contratos::texto_inteiro::Carga;
                let id_inteiro = Id::new("t3-arquivo-inteiro");
                let agora = ui.input(|i| i.time);
                match ui.ctx().data(|d| d.get_temp::<Carga>(id_inteiro)).filter(|c| c.caminho == caminho) {
                    Some(carga) => {
                        if let Some(texto) = carga.tomar(agora) {
                            ui.ctx().data_mut(|d| d.remove::<Carga>(id_inteiro));
                            estado.visualizando = Some((caminho.clone(), Ok(texto)));
                            ui.ctx().request_repaint();
                            return;
                        }
                        aviso_grande = carga.grande();
                        if carga.lendo() {
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                        }
                    }
                    None => {
                        let acordar = ui.ctx().clone();
                        let carga = Carga::iniciar(caminho.clone(), agora, move || acordar.request_repaint());
                        ui.ctx().data_mut(|d| d.insert_temp(id_inteiro, carga));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                    }
                }
            }
            let mut fechar = false;
            let mut editar = false;
            let mut carregar_mais = false;
            ui.horizontal(|ui| {
                if ui.small_button("Voltar").clicked() {
                    fechar = true;
                }
                // O RTF aparece como texto convertido: editar gravaria o texto por cima do documento.
                let rtf = caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf"));
                if !rtf && estado.edicao.is_none() && estado.extra.is_none() && estado.imagem.is_none() && matches!(&conteudo, Ok(t) if t.len() < LIMITE_VISUALIZADOR) && ui.small_button("Editar").clicked() {
                    editar = true;
                }
                if matches!(&conteudo, Ok(t) if t.contains("(arquivo cortado em")) && estado.limite < LIMITE_VISUALIZADOR * 64 && ui.small_button("Carregar mais").clicked() {
                    estado.limite = estado.limite.max(LIMITE_VISUALIZADOR) * 4;
                    carregar_mais = true;
                }
                if ui.small_button("Abrir no sistema").clicked() {
                    abrir_no_sistema(&caminho);
                }
                // T3 #34769: copiar o conteúdo do arquivo de texto aberto inteiro (nem mídia, nem documento, nem cortado).
                if let Some(texto) = crate::t3::paineis::arquivos::conteudo_copiavel(estado.extra.is_some() || estado.imagem.is_some(), conteudo.as_ref().ok().map(String::as_str)) {
                    let id_copiado = egui::Id::new(("arquivo-copiado", &caminho));
                    let copiado = ui.data(|d| d.get_temp::<f64>(id_copiado)).is_some_and(|t| ui.input(|i| i.time) - t < 2.0);
                    if ui.small_button(if copiado { "Copiado" } else { "Copiar conteúdo" }).clicked() {
                        ui.ctx().copy_text(texto.to_owned());
                        let agora = ui.input(|i| i.time);
                        ui.data_mut(|d| d.insert_temp(id_copiado, agora));
                    }
                    if copiado {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                    }
                }
                let rel = caminho.strip_prefix(cwd).unwrap_or(&caminho).to_string_lossy().into_owned();
                let migalhas = crate::t3::paineis::arquivos::migalhas(&rel);
                let ultima = migalhas.len().saturating_sub(1);
                for (i, (parte, _)) in migalhas.iter().enumerate() {
                    if i > 0 {
                        ui.label(RichText::new("/").size(tipo::MONO).color(c_muted()));
                    }
                    let r = ui.add(egui::Label::new(RichText::new(parte).monospace().size(tipo::MONO).color(if i == ultima { c_ink() } else { c_muted() })).sense(Sense::click()));
                    if i != ultima && r.clicked() {
                        fechar = true;
                    }
                }
                // `useFileMetadata`: o tamanho do arquivo aberto, como na dica do T3.
                if let Some(bytes) = estado.tamanho {
                    ui.label(RichText::new(format!("· {}", super::ajuda_metadados::tamanho(bytes))).size(tipo::META).color(c_muted()));
                }
            });
            ui.add_space(espaco::XS);
            if carregar_mais {
                let chave = (caminho.clone(), proximo_pedido(), true);
                let (c, cw, limite) = (caminho.clone(), cwd.to_owned(), estado.limite);
                match carregados().obter(ui.ctx(), chave.clone(), move || Arc::new(carregar_para_visualizar(&c, &cw, Some(limite)))) {
                    Some(carregado) => {
                        carregados().tirar(&chave);
                        aplicar_carregado(ui.ctx(), &mut estado, &caminho, &carregado, true);
                    }
                    None => estado.carregando = Some(chave),
                }
                ui.ctx().request_repaint();
                return;
            }
            if editar && let Ok(t) = &conteudo {
                estado.edicao = Some(super::arquivos_visualizador::Edicao { texto: t.clone(), lido: crate::t3::paineis::arquivos::modificado_em(&caminho), erro: String::new() });
            }
            if fechar {
                estado.visualizando = None;
                estado.extra = None;
                estado.linha = None;
                estado.edicao = None;
                return;
            }
            if let Some(ed) = estado.edicao.as_mut() {
                match super::arquivos_visualizador::editor(ui, &caminho, ed) {
                    super::arquivos_visualizador::AcaoEdicao::Descartar => estado.edicao = None,
                    super::arquivos_visualizador::AcaoEdicao::Salvou(novo) => {
                        estado.edicao = None;
                        estado.tamanho = Some(novo.len() as u64);
                        estado.visualizando = Some((caminho.clone(), Ok(novo)));
                    }
                    super::arquivos_visualizador::AcaoEdicao::Nada => {}
                }
                return;
            }
            let tipo_arq = super::arquivos_extra::tipo_de_visualizacao(&caminho);
            let textura = estado.imagem.clone();
            let extra = estado.extra.clone();
            let linha_alvo = estado.linha;
            if aviso_grande {
                ui.label(RichText::new(crate::contratos::texto_inteiro::AVISO_GRANDE).size(tipo::META).color(c_muted()));
            }
            // T3 #39616: Ctrl+F busca no arquivo de texto aberto; Enter vai à próxima ocorrência e a rolagem a mostra.
            let mut achado: Option<u32> = None;
            let mut rolar_ao_achado = false;
            if let Ok(texto) = &conteudo
                && extra.is_none()
                && textura.is_none()
                && tipo_arq != super::arquivos_extra::Visualizacao::Markdown
            {
                let id_busca = egui::Id::new(("t3-arquivo-busca", &caminho));
                let (mut consulta, mut indice): (String, usize) = ui.data(|d| d.get_temp(id_busca)).unwrap_or_default();
                let antes = (consulta.clone(), indice);
                let linhas = crate::t3::paineis::arquivos::linhas_que_casam(texto, &consulta);
                ui.horizontal(|ui| {
                    let campo = ui.add(egui::TextEdit::singleline(&mut consulta).hint_text("Buscar no arquivo").desired_width(200.0));
                    // Com o ponteiro no painel, Ctrl+F é do arquivo (fora dele continua sendo a busca na conversa).
                    let no_painel = ui.ctx().pointer_hover_pos().is_some_and(|p| ui.clip_rect().contains(p));
                    if no_painel && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                        campo.request_focus();
                    }
                    let enter = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let voltar = ui.input(|i| i.modifiers.shift);
                    let n = linhas.len();
                    if !consulta.trim().is_empty() {
                        ui.label(RichText::new(if n == 0 { "Nenhuma ocorrência".to_owned() } else { format!("{} de {n}", indice.min(n - 1) + 1) }).size(tipo::META).color(c_muted()));
                    }
                    let anterior = ui.add_enabled(n > 0, egui::Button::new("↑").small()).on_hover_text("Ocorrência anterior").clicked();
                    let proxima = ui.add_enabled(n > 0, egui::Button::new("↓").small()).on_hover_text("Próxima ocorrência").clicked();
                    if n > 0 && (proxima || (enter && !voltar)) {
                        indice = (indice.min(n - 1) + 1) % n;
                    } else if n > 0 && (anterior || (enter && voltar)) {
                        indice = (indice.min(n - 1) + n - 1) % n;
                    }
                    if enter {
                        campo.request_focus();
                    }
                });
                if consulta != antes.0 {
                    indice = 0;
                }
                let linhas = crate::t3::paineis::arquivos::linhas_que_casam(texto, &consulta);
                achado = linhas.get(indice.min(linhas.len().saturating_sub(1))).copied();
                rolar_ao_achado = (consulta.clone(), indice) != antes && achado.is_some();
                ui.data_mut(|d| d.insert_temp(id_busca, (consulta, indice)));
            }
            egui::ScrollArea::both().id_salt("t3-arquivo-visualizador").max_height((ui.available_height() - 52.0).max(120.0)).auto_shrink([false, false]).show(ui, |ui| match &conteudo {
                _ if extra.is_some() => match &extra {
                    Some(Ok(e)) => super::arquivos_visualizador::desenhar(ui, &caminho, e),
                    Some(Err(m)) => {
                        ui.label(RichText::new(m).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    None => {}
                },
                Ok(_) if textura.is_some() => {
                    if let Some(t) = &textura {
                        let tam = t.size_vec2();
                        let escala = (ui.available_width() / tam.x).min(1.0);
                        let resposta = ui.add(egui::Image::new((t.id(), tam * escala)));
                        crate::desktop::compositor::copiar_imagem(ui, &resposta, &caminho);
                    }
                }
                Ok(texto) if tipo_arq == super::arquivos_extra::Visualizacao::Markdown => {
                    use super::arquivos_extra::Bloco;
                    for bloco in super::arquivos_extra::markdown_blocos(texto) {
                        match bloco {
                            Bloco::Titulo(n, t) => {
                                ui.label(display(&t, if n <= 1 { tipo::TITULO_SECAO + 4.0 } else { tipo::TITULO_SECAO }, c_ink()));
                            }
                            Bloco::Item(t) => {
                                ui.label(RichText::new(format!("•  {t}")).size(tipo::SECUNDARIO).color(c_ink()));
                            }
                            Bloco::Codigo(t) => {
                                ui.label(RichText::new(t).monospace().size(tipo::MONO).color(c_muted()));
                            }
                            Bloco::Paragrafo(t) => {
                                ui.label(RichText::new(t).size(tipo::SECUNDARIO).color(c_ink()));
                            }
                            Bloco::Vazio => {
                                ui.add_space(espaco::XS);
                            }
                        }
                    }
                }
                Ok(texto) => {
                    // T3 #40631: só as linhas à vista são desenhadas; as outras viram espaço da mesma altura.
                    use crate::contratos::texto_inteiro::{contar_linhas, faixa_visivel};
                    let altura = ui.fonts(|f| f.row_height(&egui::FontId::monospace(tipo::MONO))) + ui.spacing().item_spacing.y;
                    let total = contar_linhas(texto);
                    let (topo, clip) = (ui.cursor().top(), ui.clip_rect());
                    let (de, ate) = faixa_visivel(total, altura, topo, clip.top(), clip.bottom());
                    // ENCAIXE integração: a busca (T3 #39616) também rola até a linha achada fora da faixa desenhada (T3 #40631).
                    if let Some(n) = (if rolar_ao_achado { achado } else { linha_alvo }).map(|n| n as usize).filter(|n| *n >= 1 && *n <= total && !(de < *n && *n <= ate)) {
                        ui.scroll_to_rect(Rect::from_min_size(pos2(clip.left(), topo + (n - 1) as f32 * altura), vec2(1.0, altura)), Some(Align::Center));
                    }
                    ui.add_space(de as f32 * altura);
                    for (i, l) in texto.lines().enumerate().skip(de).take(ate - de) {
                        let n = i as u32 + 1;
                        let do_achado = achado == Some(n);
                        let alvo = linha_alvo == Some(n) || do_achado;
                        let r = ui.add(egui::Label::new(RichText::new(format!("{n:>4}  {l}")).monospace().size(tipo::MONO).color(if alvo { c_ink() } else { c_muted() }).background_color(if alvo { c_muted().gamma_multiply(0.2) } else { Color32::TRANSPARENT })).extend());
                        if (linha_alvo == Some(n) && achado.is_none()) || (do_achado && rolar_ao_achado) {
                            r.scroll_to_me(Some(Align::Center));
                        }
                    }
                    ui.add_space(total.saturating_sub(ate) as f32 * altura);
                }
                Err(erro) => {
                    ui.label(RichText::new(erro).size(tipo::SECUNDARIO).color(c_muted()));
                }
            });
            if conteudo.is_ok() && estado.extra.is_none() && estado.imagem.is_none() {
                let rel = caminho.strip_prefix(cwd).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
                if let Some(prompt) = super::caixa_de_comentario(ui, cwd, &rel) {
                    if !self.composer.is_empty() {
                        self.composer.push_str("

");
                    }
                    self.composer.push_str(&prompt);
                }
            }
            return;
        }
        let raiz = PathBuf::from(cwd);
        match listagem(ui.ctx(), &raiz) {
            None => {
                ui.label(RichText::new("Lendo a pasta…").size(tipo::SECUNDARIO).color(c_muted()));
                return;
            }
            Some(l) if !l.ok => {
                ui.label(RichText::new("Esta conversa não tem pasta de trabalho.").size(tipo::SECUNDARIO).color(c_muted()));
                return;
            }
            Some(_) => {}
        }
        let mut linhas: Vec<Linha> = Vec::new();
        coletar(ui.ctx(), &raiz, 0, &estado.abertas, &mut linhas);
        let mut alternar: Option<PathBuf> = None;
        let mut visualizar: Option<PathBuf> = None;
        let abertas = estado.abertas.clone();
        let composer_area = self.ag.composer_rect;
        let mut mencionar: Option<PathBuf> = None;
        egui::ScrollArea::vertical().id_salt("t3-arquivos-rolagem").auto_shrink([false, false]).show_rows(ui, altura::CONTROLE, linhas.len(), |ui, faixa| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (lista, posicao, nivel) in &linhas[faixa] {
                let entrada = &lista[*posicao];
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), altura::CONTROLE), Sense::click_and_drag());
                let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), estado::TRANSICAO);
                if hover > 0.0 {
                    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
                }
                let mut x = rect.left() + espaco::S + *nivel as f32 * espaco::M;
                if entrada.pasta {
                    let aberta = abertas.contains(&entrada.caminho);
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(icone::MINI)), if aberta { Icon::ChevronDown } else { Icon::ChevronRight }, c_muted());
                    x += espaco::L;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), if aberta { Icon::FolderOpen } else { Icon::Folder }, c_muted().gamma_multiply(0.75));
                } else {
                    x += espaco::L;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), icone_do_arquivo(&entrada.nome), c_muted().gamma_multiply(0.85));
                }
                ui.painter().with_clip_rect(rect).text(pos2(x + 20.0, rect.center().y), Align2::LEFT_CENTER, &entrada.nome, FontId::monospace(tipo::MONO), c_ink());
                if resp.clicked() {
                    if entrada.pasta {
                        alternar = Some(entrada.caminho.clone());
                    } else {
                        visualizar = Some(entrada.caminho.clone());
                    }
                }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, entrada.nome.as_str()));
                // `WorkspaceEntryTooltip`: nome · tamanho (`useFileMetadata`), lido só quando a dica aparece.
                let resp = resp.on_hover_ui(|ui| {
                    // O tamanho vem do cache em segundo plano (um `stat` por arquivo, uma vez), não do quadro.
                    let chave = entrada.caminho.to_string_lossy().into_owned();
                    let k = chave.clone();
                    let meta = metadados_em_cache().obter(ui.ctx(), chave, move || super::ajuda_metadados::ler(&k, "")).flatten();
                    ui.label(super::ajuda_metadados::dica(&entrada.nome, meta));
                });
                // Arrastar um arquivo da árvore até o compositor o menciona (`fileTreeDragMention`); o menu faz o mesmo.
                if !entrada.pasta && resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if !entrada.pasta && resp.drag_stopped() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| composer_area.is_some_and(|r| r.contains(p))) {
                    mencionar = Some(entrada.caminho.clone());
                }
                resp.context_menu(|ui| {
                    if !entrada.pasta && ui.button("Mencionar no pedido").clicked() {
                        mencionar = Some(entrada.caminho.clone());
                        ui.close();
                    }
                    if ui.button("Copiar caminho").clicked() {
                        ui.ctx().copy_text(entrada.caminho.to_string_lossy().into_owned());
                        ui.close();
                    }
                    if ui.button("Abrir").clicked() {
                        abrir_no_sistema(&entrada.caminho);
                        ui.close();
                    }
                });
            }
        });
        if let Some(caminho) = mencionar {
            let rel = caminho.strip_prefix(&raiz).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
            if !self.composer.is_empty() && !self.composer.ends_with(' ') {
                self.composer.push(' ');
            }
            self.composer.push_str(&format!("@{rel} "));
            self.t3.focus_composer = true;
        }
        let pedido_id = Id::new("t3-arquivos-abrir");
        if let Some(destino) = ui.ctx().data_mut(|d| d.remove_temp::<String>(pedido_id)) {
            let (rel, linha) = crate::t3::paineis::arquivos::caminho_e_linha(&destino);
            let c = PathBuf::from(&rel);
            visualizar = Some(if c.is_absolute() { c } else { raiz.join(c) });
            estado.linha = linha;
        }
        if let Some(caminho) = visualizar {
            let chave = (caminho.clone(), proximo_pedido(), false);
            let (c, cw) = (caminho.clone(), cwd.to_owned());
            match carregados().obter(ui.ctx(), chave.clone(), move || Arc::new(carregar_para_visualizar(&c, &cw, None))) {
                Some(carregado) => {
                    carregados().tirar(&chave);
                    aplicar_carregado(ui.ctx(), &mut estado, &caminho, &carregado, false);
                }
                None => estado.carregando = Some(chave),
            }
        }
        let alternar_foi = alternar.is_some();
        if let Some(caminho) = alternar
            && !estado.abertas.remove(&caminho)
        {
            estado.abertas.insert(caminho);
        }
        if alternar_foi {
            let lista: Vec<PathBuf> = estado.abertas.iter().cloned().collect();
            let json = crate::t3::paineis::arquivos::expansao_para_json(&raiz, &lista);
            // Fora da pasta do projeto (nada de `.rizoma/` no repositório do usuário) e fora da thread da janela.
            abertas_guardadas().definir(cwd.to_owned(), Some(json.clone()));
            super::super::estado_da_interface::gravar_em_segundo_plano(&raiz, "arquivos-abertas.json", json);
        }
    }

    fn t3_previa(&mut self, ui: &mut Ui, cwd: &str, _index: usize) {
        super::previa_aba::desenhar(ui, cwd);
    }

    fn t3_scripts(&mut self, ui: &mut Ui, cwd: &str) {
        ui.label(display("Scripts do projeto", tipo::TITULO_SECAO, c_ink()));
        // `useT3ProjectFileScripts`: os do `t3.json` vêm primeiro. As leituras (t3.json, package.json, Cargo.toml e os
        // próprios) acontecem numa thread e ficam em cache: o quadro não toca o disco.
        let c = cwd.to_owned();
        let Some(dados) = scripts_em_cache().obter_renovando(ui.ctx(), cwd.to_owned(), std::time::Duration::from_secs(15), move || Arc::new(ler_scripts(&c))) else {
            ui.label(RichText::new("Lendo os scripts…").size(tipo::SECUNDARIO).color(c_muted()));
            return;
        };
        if let Some(aviso) = dados.aviso {
            ui.label(RichText::new(aviso).size(tipo::SECUNDARIO).color(c_muted()));
        }
        let scripts: Vec<Script> = dados.scripts.clone();
        let proprios = dados.proprios.clone();
        let mut remover_proprio: Option<String> = None;
        let campo_id = Id::new("t3-script-novo");
        let (mut novo_nome, mut novo_cmd): (String, String) = ui.ctx().data(|d| d.get_temp(campo_id)).unwrap_or_default();
        let mut salvar = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut novo_nome).hint_text("nome").desired_width(80.0));
            ui.add(egui::TextEdit::singleline(&mut novo_cmd).hint_text("comando").desired_width(160.0));
            salvar = ui.small_button("Salvar script").clicked();
        });
        if salvar && super::arquivos_extra::salvar_script(Path::new(cwd), &novo_nome, &novo_cmd).is_ok() {
            novo_nome.clear();
            novo_cmd.clear();
            scripts_em_cache().envelhecer(|k| k == cwd);
        }
        ui.ctx().data_mut(|d| d.insert_temp(campo_id, (novo_nome, novo_cmd)));
        if scripts.is_empty() {
            ui.add_space(espaco::XL);
            ui.vertical_centered(|ui| ui.label(RichText::new("Nenhum script em t3.json, package.json ou Cargo.toml.").size(tipo::SECUNDARIO).color(c_muted())));
            return;
        }
        let mut rodar: Option<Script> = None;
        for script in &scripts {
            ui.horizontal(|ui| {
                if ui.button("Executar").on_hover_text(&script.comando).clicked() {
                    rodar = Some(script.clone());
                }
                ui.label(RichText::new(&script.nome).size(tipo::MONO).color(c_ink()));
                ui.label(RichText::new(&script.comando).size(tipo::META).color(c_muted()));
                if proprios.iter().any(|p| p.nome == script.nome) && ui.small_button("Excluir").clicked() {
                    remover_proprio = Some(script.nome.clone());
                }
            });
        }
        if let Some(nome) = remover_proprio {
            let _ = super::arquivos_extra::remover_script(Path::new(cwd), &nome);
            scripts_em_cache().envelhecer(|k| k == cwd);
        }
        if let Some(script) = rodar {
            super::ajuda_anuncio::anunciar(ui.ctx(), &format!("Script {} iniciado no terminal.", script.nome));
            self.t3.term_open = true;
            let id = self.t3.abas.add(cwd);
            if let Some(aba) = self.t3.abas.tabs.iter_mut().find(|t| t.id == id) {
                aba.title = script.nome.clone();
                aba.pending = Some(script.comando);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn scripts_do_package_json_listam_so_comandos_texto() {
        let s = scripts_do_package_json(r#"{"scripts":{"dev":"vite","build":"tsc","x":1}}"#);
        let nomes: Vec<_> = s.iter().map(|s| s.comando.as_str()).collect();
        assert_eq!(nomes, ["npm run build", "npm run dev"]);
        assert!(scripts_do_package_json("não é json").is_empty());
    }

    #[test]
    fn listar_poe_pastas_primeiro_e_ignora_node_modules() {
        let dir = std::env::temp_dir().join(format!("rz17-listar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("zeta")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules")).unwrap();
        std::fs::write(dir.join("Alfa.txt"), "").unwrap();
        std::fs::write(dir.join("beta.txt"), "").unwrap();
        let nomes: Vec<_> = listar(&dir).into_iter().map(|e| e.nome).collect();
        assert_eq!(nomes, ["zeta", "Alfa.txt", "beta.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn visualizador_le_texto_e_recusa_binario() {
        let dir = std::env::temp_dir().join(format!("rz-vis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = dir.join("a.txt");
        std::fs::write(&t, "olá").unwrap();
        assert_eq!(ler_texto_limitado(&t).unwrap(), "olá");
        let b = dir.join("b.bin");
        std::fs::write(&b, [1u8, 0, 2]).unwrap();
        assert!(ler_texto_limitado(&b).is_err());
        let g = dir.join("g.txt");
        std::fs::write(&g, "x".repeat(LIMITE_VISUALIZADOR + 10)).unwrap();
        assert!(ler_texto_limitado(&g).unwrap().contains("cortado"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn icones_por_extensao() {
        assert!(matches!(icone_do_arquivo("index.html"), Icon::Globe));
        assert!(matches!(icone_do_arquivo("Cargo.toml"), Icon::Gear));
        assert!(matches!(icone_do_arquivo("main.rs"), Icon::File));
    }
}

#[cfg(test)]
mod testes_abas {
    use super::*;

    // Recurso novo: o painel direito tem Alterações, Arquivos, Prévia, Scripts, Git e PRs (RightPanel do T3).
    #[test]
    fn painel_direito_tem_as_seis_abas_com_rotulo_unico() {
        let rotulos: HashSet<_> = AbaDireita::TODAS.iter().map(|a| a.rotulo()).collect();
        assert_eq!(rotulos.len(), 6);
    }
}
