//! Painel direito com abas (`RightPanel*`, `components/files/**`, `ProjectScriptsControl` e `components/preview/**` do T3):
//! Alterações (o diff), Arquivos (árvore com ícones), Prévia e Scripts do projeto.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::desktop::*;
use std::path::{Path, PathBuf};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use egui::Id;

mod aba_arquivos;
mod aba_git;
mod aba_scripts;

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



    fn t3_previa(&mut self, ui: &mut Ui, cwd: &str, _index: usize) {
        super::previa_aba::desenhar(ui, cwd);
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
