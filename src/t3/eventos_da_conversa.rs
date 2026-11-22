//! Fatia da conversa: conversa pai/filha do subagente, tarefas em segundo plano, setup da worktree,
//! imagens vistas, quadro de HTML e de app MCP, e a linha de evento v2 (nascimento, passagem de contexto,
//! divisores). O egui não embute um navegador: HTML e app MCP viram um quadro com o trecho e um arquivo
//! que abre no navegador.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origem: `BackgroundWorkDetails.tsx`, `backgroundThreadAnnouncement.ts`,
//! `packages/shared/src/orchestrationV2PendingBackgroundWork.ts`, `WorktreeSetupCard.tsx`,
//! `packages/contracts/src/worktreeSetup.ts`, `TimelineWorkEntryRow.tsx` (viewed images, open subagent),
//! `MessagesTimeline.tsx` (open parent), `TimelineV2EventRow.tsx`, `V2LifecycleRow.tsx`,
//! `TimelineSystemDivider.tsx`, `McpAppFrame.tsx`, `packages/shared/src/mcpApp.ts`.

use std::collections::HashMap;

use serde_json::Value;

/// Pedido que a conversa filha ainda espera da pessoa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedidoFilha {
    Nenhum,
    Aprovacao,
    Pergunta,
}

pub fn rotulo_abrir_pai() -> &'static str {
    "Abrir conversa pai"
}

pub fn rotulo_abrir_filha(pedido: PedidoFilha) -> &'static str {
    match pedido {
        PedidoFilha::Aprovacao => "Abrir aprovação",
        PedidoFilha::Pergunta => "Abrir pergunta",
        PedidoFilha::Nenhum => "Abrir conversa do subagente",
    }
}

pub fn rotulo_subagente_de(titulo_pai: &str) -> String {
    format!("Subagente de {titulo_pai}")
}

/// A conversa é a thread filha de um subagente? O vínculo fica em `forked_from` e em `subagente_de`.
pub fn e_filha_de_subagente(forked_from: &str, meta: Option<&Value>) -> bool {
    !forked_from.is_empty() && meta.and_then(|v| v.get("subagente_de")).and_then(Value::as_str).is_some()
}

pub fn id_do_pai(meta: Option<&Value>, forked_from: &str) -> String {
    meta.and_then(|v| v.get("subagente_de")).and_then(Value::as_str).unwrap_or(forked_from).to_owned()
}

pub fn pedido_da_meta(meta: Option<&Value>, tem_pergunta_aberta: bool) -> PedidoFilha {
    match meta.and_then(|v| v.get("pedido")).and_then(Value::as_str) {
        Some("aprovacao") => PedidoFilha::Aprovacao,
        Some("pergunta") => PedidoFilha::Pergunta,
        _ if tem_pergunta_aberta => PedidoFilha::Pergunta,
        _ => PedidoFilha::Nenhum,
    }
}

pub fn nota_de_filha(titulo_pai: &str) -> String {
    format!("Subagente de «{titulo_pai}».")
}

pub fn meta_de_filha(pai_id: &str) -> Value {
    serde_json::json!({ "subagente_de": pai_id })
}

pub fn id_da_filha(pai_id: &str, sub_id: &str) -> String {
    let limpo = |s: &str| {
        let t: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
        let t = t.trim_matches('-').to_owned();
        if t.is_empty() { "x".into() } else { t }
    };
    format!("{}-sub-{}", limpo(pai_id), limpo(sub_id))
}

// --- tarefas de fundo -------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoTarefa {
    Comando,
    Monitor,
    Tarefa,
    Subagente,
}

impl TipoTarefa {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Comando => "command",
            Self::Monitor => "monitor",
            Self::Tarefa => "background_task",
            Self::Subagente => "subagent",
        }
    }
}

pub fn tipo_de_nome(kind: &str) -> TipoTarefa {
    match kind.trim().to_ascii_lowercase().as_str() {
        "command" | "comando" => TipoTarefa::Comando,
        "monitor" => TipoTarefa::Monitor,
        "subagent" | "subagente" => TipoTarefa::Subagente,
        _ => TipoTarefa::Tarefa,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TarefaFundo {
    pub id: String,
    pub tipo: TipoTarefa,
    pub comando: String,
    pub descricao: String,
    pub filha: String,
    /// O agente disse que retoma quando isto acabar (`awaited` do T3).
    pub aguardada: bool,
}

/// Comando e monitor só seguram o fim do turno quando o agente marca `awaited`. Subagente e tarefa seguram sempre.
pub fn segura_conclusao(tarefas: &[TarefaFundo]) -> bool {
    tarefas.iter().any(|t| t.aguardada || matches!(t.tipo, TipoTarefa::Subagente | TipoTarefa::Tarefa))
}

pub fn rotulo_tipo(tipo: TipoTarefa) -> &'static str {
    match tipo {
        TipoTarefa::Subagente => "subagente",
        TipoTarefa::Comando => "comando",
        TipoTarefa::Monitor => "monitor",
        TipoTarefa::Tarefa => "tarefa de fundo",
    }
}

pub fn titulo_da_tarefa(tarefa: &TarefaFundo) -> String {
    let desc = tarefa.descricao.trim();
    let cmd = tarefa.comando.trim();
    if !desc.is_empty() && desc != cmd {
        desc.to_owned()
    } else if !cmd.is_empty() {
        "Comando".into()
    } else {
        rotulo_tipo(tarefa.tipo).to_owned()
    }
}

pub fn estado_da_tarefa(tarefa: &TarefaFundo) -> &'static str {
    if segura_conclusao(std::slice::from_ref(tarefa)) { "Aguardando" } else { "Rodando" }
}

/// Passos "fundo:command · npm run dev" ou um subagente ainda vivo.
pub fn tarefas_dos_passos(passos: &[String], subagentes_vivos: &[(String, String, String)]) -> Vec<TarefaFundo> {
    let mut out = Vec::new();
    for (id, nome, filha) in subagentes_vivos {
        out.push(TarefaFundo {
            id: id.clone(),
            tipo: TipoTarefa::Subagente,
            comando: String::new(),
            descricao: nome.clone(),
            filha: filha.clone(),
            aguardada: true,
        });
    }
    for passo in passos {
        if let Some(tarefa) = tarefa_de_passo(passo) {
            out.push(tarefa);
        }
    }
    out
}

fn tarefa_de_passo(passo: &str) -> Option<TarefaFundo> {
    let (nome, detalhe) = passo.split_once(" · ").unwrap_or((passo, ""));
    let bruto = nome.trim().trim_start_matches("fundo:").trim_start_matches("Fundo:");
    let marcado = nome.trim().to_ascii_lowercase().starts_with("fundo:");
    let tipo = if marcado {
        tipo_de_nome(bruto)
    } else {
        match bruto.to_ascii_lowercase().as_str() {
            "command" | "comando" => TipoTarefa::Comando,
            "monitor" => TipoTarefa::Monitor,
            "background_task" | "tarefa" => TipoTarefa::Tarefa,
            _ => return None,
        }
    };
    let (texto, aguardada) = partir_detalhe(detalhe);
    let (descricao, comando) = match tipo {
        TipoTarefa::Comando | TipoTarefa::Monitor => (String::new(), texto),
        TipoTarefa::Tarefa | TipoTarefa::Subagente => (texto, String::new()),
    };
    Some(TarefaFundo {
        id: format!("{bruto}:{detalhe}"),
        tipo,
        comando,
        descricao,
        filha: String::new(),
        aguardada: aguardada || matches!(tipo, TipoTarefa::Subagente | TipoTarefa::Tarefa),
    })
}

fn partir_detalhe(detalhe: &str) -> (String, bool) {
    let aguardada = detalhe.contains("awaited") || detalhe.contains("aguarda");
    let texto = detalhe.replace("awaited", "").replace("aguarda", "");
    (texto.trim().trim_matches('·').trim().to_owned(), aguardada)
}

// --- anúncio de thread em segundo plano ------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedidoFundo {
    Aprovacao,
    Pergunta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusRun {
    Concluida,
    Falhou,
    Interrompida,
    Cancelada,
    Desfeita,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FotoFundo {
    pub chave: String,
    pub titulo: String,
    pub pedido: Option<PedidoFundo>,
    pub pedido_id: Option<String>,
    pub run_id: Option<String>,
    pub run_status: Option<StatusRun>,
    pub active_run_id: Option<String>,
    pub adiada: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MemoriaFundo {
    pub pedido: Option<PedidoFundo>,
    pub pedido_id: Option<String>,
    pub run_assentada: Option<String>,
}

pub fn texto_do_pedido(pedido: PedidoFundo) -> &'static str {
    match pedido {
        PedidoFundo::Aprovacao => "Aprovação pendente",
        PedidoFundo::Pergunta => "Pergunta pendente",
    }
}

pub fn texto_do_fim(status: StatusRun) -> Option<&'static str> {
    match status {
        StatusRun::Concluida => Some("Concluída"),
        StatusRun::Falhou => Some("Falhou"),
        StatusRun::Interrompida => Some("Interrompida"),
        StatusRun::Cancelada => Some("Cancelada"),
        StatusRun::Desfeita => None,
    }
}

/// A primeira vez que uma conversa aparece fica em silêncio. A conversa aberta e a adiada também.
/// Cada pedido novo e cada fim de execução são anunciados uma vez.
pub fn proximo_anuncio(
    anterior: &HashMap<String, MemoriaFundo>,
    fotos: &[FotoFundo],
    aberta: Option<&str>,
) -> (HashMap<String, MemoriaFundo>, Option<String>) {
    let mut memoria = HashMap::new();
    let mut falas = Vec::new();
    for foto in fotos {
        let antes = anterior.get(&foto.chave);
        let fim = foto.run_status.and_then(texto_do_fim);
        let assentou = fim.is_some() || foto.run_status == Some(StatusRun::Desfeita);
        memoria.insert(
            foto.chave.clone(),
            MemoriaFundo {
                pedido: foto.pedido,
                pedido_id: foto.pedido_id.clone(),
                run_assentada: if assentou { foto.run_id.clone() } else { antes.and_then(|a| a.run_assentada.clone()) },
            },
        );
        let Some(antes) = antes else { continue };
        if Some(foto.chave.as_str()) == aberta || foto.adiada {
            continue;
        }
        if let Some(pedido) = foto.pedido
            && (Some(pedido) != antes.pedido || foto.pedido_id != antes.pedido_id)
        {
            falas.push(format!("{}: {}", texto_do_pedido(pedido), foto.titulo));
        }
        let outra_rodando = foto.active_run_id.is_some() && foto.active_run_id != foto.run_id;
        if fim.is_some() && foto.run_id.as_ref() != antes.run_assentada.as_ref() && !outra_rodando {
            falas.push(format!("{}: {}", fim.unwrap_or(""), foto.titulo));
        }
    }
    let texto = if falas.is_empty() { None } else { Some(falas.join(". ")) };
    (memoria, texto)
}

// --- setup da worktree ------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaseSetup {
    Rodando,
    Pronta,
    Falhou,
    Cancelada,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EtapaId {
    Fetch,
    Checkout,
    Submodulos,
    Script,
    Agente,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoEtapa {
    Pendente,
    Rodando,
    Pronta,
    Pulada,
    Aviso,
    Falhou,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EtapaSetup {
    pub id: EtapaId,
    pub estado: EstadoEtapa,
    pub detalhe: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupWorktree {
    pub fase: FaseSetup,
    pub ramo: String,
    pub base: String,
    pub caminho: String,
    pub etapas: Vec<EtapaSetup>,
    pub erro: String,
}

pub fn rotulo_etapa(id: EtapaId) -> &'static str {
    match id {
        EtapaId::Fetch => "Buscar o ramo base",
        EtapaId::Checkout => "Baixar os arquivos",
        EtapaId::Submodulos => "Iniciar submódulos",
        EtapaId::Script => "Rodar o script de setup",
        EtapaId::Agente => "Iniciar o agente",
    }
}

pub fn titulo_do_setup(setup: &SetupWorktree) -> String {
    match setup.fase {
        FaseSetup::Rodando => "Preparando a worktree…".into(),
        FaseSetup::Pronta if setup.etapas.iter().any(|e| e.estado == EstadoEtapa::Falhou) => {
            "Worktree pronta, o script de setup falhou".into()
        }
        FaseSetup::Pronta => "Worktree pronta".into(),
        FaseSetup::Falhou => "O setup da worktree falhou".into(),
        FaseSetup::Cancelada => "Setup da worktree cancelado".into(),
    }
}

/// Linha da conversa quando a thread já tem worktree, ou quando o metadado traz um snapshot.
pub fn setup_da_conversa(worktree_from: &str, cwd: &str, meta: Option<&Value>) -> Option<SetupWorktree> {
    if let Some(cru) = meta.and_then(|v| v.get("worktree_setup")) {
        return ler_setup(cru);
    }
    let ramo = worktree_from.trim();
    let caminho = cwd.trim();
    let parece = caminho.replace('\\', "/").contains("rizoma-worktrees") || caminho.replace('\\', "/").contains("/worktrees/");
    if ramo.is_empty() && !parece {
        return None;
    }
    let etapas = [EtapaId::Fetch, EtapaId::Checkout, EtapaId::Submodulos, EtapaId::Script, EtapaId::Agente]
        .into_iter()
        .map(|id| EtapaSetup {
            id,
            estado: if id == EtapaId::Script { EstadoEtapa::Pulada } else { EstadoEtapa::Pronta },
            detalhe: String::new(),
        })
        .collect();
    Some(SetupWorktree {
        fase: FaseSetup::Pronta,
        ramo: ramo.to_owned(),
        base: String::new(),
        caminho: caminho.to_owned(),
        etapas,
        erro: String::new(),
    })
}

fn ler_setup(cru: &Value) -> Option<SetupWorktree> {
    let fase = match cru.get("phase").and_then(Value::as_str).unwrap_or("running") {
        "done" => FaseSetup::Pronta,
        "failed" => FaseSetup::Falhou,
        "cancelled" => FaseSetup::Cancelada,
        _ => FaseSetup::Rodando,
    };
    let mut etapas = Vec::new();
    if let Some(lista) = cru.get("stages").and_then(Value::as_array) {
        for item in lista {
            let Some(id) = item.get("id").and_then(Value::as_str).and_then(etapa_de_nome) else { continue };
            etapas.push(EtapaSetup {
                id,
                estado: estado_de_nome(item.get("status").and_then(Value::as_str).unwrap_or("pending")),
                detalhe: cortar(item.get("detail").and_then(Value::as_str).unwrap_or(""), 200),
            });
        }
    }
    Some(SetupWorktree {
        fase,
        ramo: cru.get("branch").and_then(Value::as_str).unwrap_or("").to_owned(),
        base: cru.get("baseRef").and_then(Value::as_str).unwrap_or("").to_owned(),
        caminho: cru.get("worktreePath").and_then(Value::as_str).unwrap_or("").to_owned(),
        etapas,
        erro: cortar(cru.get("error").and_then(Value::as_str).unwrap_or(""), 1000),
    })
}

fn etapa_de_nome(id: &str) -> Option<EtapaId> {
    Some(match id {
        "fetch" => EtapaId::Fetch,
        "checkout" => EtapaId::Checkout,
        "submodules" => EtapaId::Submodulos,
        "setup-script" => EtapaId::Script,
        "agent" => EtapaId::Agente,
        _ => return None,
    })
}

fn estado_de_nome(status: &str) -> EstadoEtapa {
    match status {
        "running" => EstadoEtapa::Rodando,
        "done" => EstadoEtapa::Pronta,
        "skipped" => EstadoEtapa::Pulada,
        "warning" => EstadoEtapa::Aviso,
        "failed" => EstadoEtapa::Falhou,
        _ => EstadoEtapa::Pendente,
    }
}

fn cortar(texto: &str, max: usize) -> String {
    if texto.chars().count() <= max {
        texto.to_owned()
    } else {
        format!("{}…", texto.chars().take(max).collect::<String>())
    }
}

// --- imagens vistas ---------------------------------------------------------

const EXTENSOES: &[&str] = &[
    ".avif", ".bmp", ".gif", ".ico", ".heic", ".heif", ".jpeg", ".jpg", ".png", ".svg", ".tif", ".tiff", ".webp",
];

pub fn e_imagem(caminho: &str) -> bool {
    let limpo = caminho.trim().trim_matches(|c| c == '"' || c == '\'' || c == '`');
    if limpo.is_empty() || limpo.contains('\n') || limpo.contains('\r') {
        return false;
    }
    let baixo = limpo.to_ascii_lowercase();
    EXTENSOES.iter().any(|ext| baixo.ends_with(ext))
}

fn e_leitura(nome: &str) -> bool {
    let n = nome.trim().to_ascii_lowercase();
    n == "read" || n == "cat" || n == "view_image" || n.starts_with("read") || n.contains("view_image") || n.contains("read_file") || n == "imagem-vista"
}

/// Caminhos de imagem que o agente abriu, na ordem, sem repetir.
pub fn imagens_vistas(passos: &[String]) -> Vec<String> {
    let mut vistos = Vec::new();
    for passo in passos {
        let (nome, detalhe) = passo.split_once(" · ").unwrap_or((passo.as_str(), ""));
        if !e_leitura(nome) || !e_imagem(detalhe) {
            continue;
        }
        let caminho = detalhe.trim().to_owned();
        if !vistos.iter().any(|p: &String| p == &caminho) {
            vistos.push(caminho);
        }
    }
    vistos
}

// --- HTML e app MCP ---------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoQuadro {
    Html,
    Mcp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quadro {
    pub tipo: TipoQuadro,
    pub titulo: String,
    pub corpo: String,
    pub uri: String,
}

pub fn rotulo_quadro(tipo: TipoQuadro) -> &'static str {
    match tipo {
        TipoQuadro::Html => "Página HTML",
        TipoQuadro::Mcp => "App MCP",
    }
}

/// Páginas HTML em cercas e apps MCP (`ui://`) citados nos passos. O corpo é um trecho, não um documento executado.
pub fn quadros(texto: &str, passos: &[String]) -> Vec<Quadro> {
    let mut out = Vec::new();
    for pagina in paginas_html(texto) {
        out.push(Quadro { tipo: TipoQuadro::Html, titulo: "Página HTML".into(), corpo: cortar(&pagina, 500), uri: String::new() });
    }
    for passo in passos {
        let (nome, detalhe) = passo.split_once(" · ").unwrap_or((passo.as_str(), ""));
        if let Some(uri) = uri_mcp(detalhe) {
            let corpo = if super::html_render::is_page("html", detalhe) { detalhe.to_owned() } else { String::new() };
            out.push(Quadro {
                tipo: TipoQuadro::Mcp,
                titulo: if nome.trim().is_empty() { "App MCP".into() } else { nome.trim().to_owned() },
                corpo: cortar(&corpo, 500),
                uri,
            });
        }
    }
    out
}

fn paginas_html(texto: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut resto = texto;
    while let Some(inicio) = resto.find("```") {
        let depois = &resto[inicio + 3..];
        let Some(fim_lang) = depois.find('\n') else { break };
        let lang = depois[..fim_lang].trim();
        let corpo = &depois[fim_lang + 1..];
        let Some(fecha) = corpo.find("```") else { break };
        let codigo = &corpo[..fecha];
        if super::html_render::is_page(lang, codigo) {
            out.push(codigo.to_owned());
        }
        resto = &corpo[fecha + 3..];
    }
    out
}

fn uri_mcp(detalhe: &str) -> Option<String> {
    const MARCA: &str = "ui://";
    let at = detalhe.find(MARCA)?;
    let fim = detalhe[at..].find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',' || c == '}').unwrap_or(detalhe[at..].len());
    let uri = &detalhe[at..at + fim];
    if uri.len() <= MARCA.len() || uri.len() > 2048 { None } else { Some(uri.to_owned()) }
}

// --- linha de evento v2 e divisor ------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tom {
    Neutro,
    Falha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icone {
    Nenhum,
    Subagente,
    Handoff,
    Modelo,
    Conta,
    Falha,
    Worktree,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linha {
    pub rotulo: String,
    pub detalhe: String,
    pub tom: Tom,
    pub icone: Icone,
    pub acao: String,
    pub destino: String,
}

impl Linha {
    fn nova(rotulo: impl Into<String>, detalhe: impl Into<String>, tom: Tom, icone: Icone) -> Self {
        Self { rotulo: rotulo.into(), detalhe: detalhe.into(), tom, icone, acao: String::new(), destino: String::new() }
    }
}

/// Nascimento dos subagentes, troca de modelo e falha do turno.
pub fn linhas_do_turno(modelo_anterior: &str, modelo: &str, falhou: bool, subagentes: &[(String, String, String)]) -> Vec<Linha> {
    let mut linhas = Vec::new();
    if !modelo_anterior.is_empty() && !modelo.is_empty() && modelo_anterior != modelo {
        linhas.push(Linha::nova("Troca de modelo", format!("{modelo_anterior} → {modelo}"), Tom::Neutro, Icone::Modelo));
    }
    if falhou {
        linhas.push(Linha::nova("Falhou", "", Tom::Falha, Icone::Falha));
    }
    if subagentes.len() > 1 {
        let vivos = subagentes.iter().filter(|(_, _, estado)| estado == "vivo").count();
        let detalhe = if vivos == 0 {
            format!("{} concluídos", subagentes.len())
        } else {
            format!("{vivos} trabalhando")
        };
        linhas.push(Linha::nova(format!("{} subagentes", subagentes.len()), detalhe, Tom::Neutro, Icone::Subagente));
    }
    for (id, nome, _estado) in subagentes {
        let mut linha = Linha::nova("Subagente iniciado", nome.clone(), Tom::Neutro, Icone::Subagente);
        linha.acao = rotulo_abrir_filha(PedidoFilha::Nenhum).into();
        linha.destino = format!("sub:{id}");
        linhas.push(linha);
    }
    linhas
}

/// Notas do sistema que já existem na conversa, desenhadas como divisor (ícone, falha, troca, passagem).
pub fn classificar_nota(texto: &str) -> Linha {
    let t = texto.trim();
    if let Some(resto) = t.strip_prefix("Conversa passada de ") {
        let miolo = resto.split('.').next().unwrap_or(resto);
        let (de, para) = miolo.split_once(" para ").unwrap_or((miolo, ""));
        let mut linha = Linha::nova("Passagem de contexto", format!("{} → {}", de.trim(), para.trim()), Tom::Neutro, Icone::Handoff);
        if t.to_ascii_lowercase().contains("falhou") {
            linha.tom = Tom::Falha;
            linha.rotulo = "Passagem de contexto falhou".into();
        }
        return linha;
    }
    if let Some(resto) = t.strip_prefix("Modelo trocado para ") {
        return Linha::nova("Troca de modelo", resto.trim().trim_end_matches('.').to_owned(), Tom::Neutro, Icone::Modelo);
    }
    if let Some(resto) = t.strip_prefix("Conta do Claude trocada para ") {
        let nome = resto.split('.').next().unwrap_or(resto).trim();
        return Linha::nova("Troca de conta", nome.to_owned(), Tom::Neutro, Icone::Conta);
    }
    if t.starts_with("Sessão nova") {
        return Linha::nova("Sessão nova", "", Tom::Neutro, Icone::Nenhum);
    }
    if t.starts_with("Subagente de ") {
        return Linha::nova(t.to_owned(), "", Tom::Neutro, Icone::Subagente);
    }
    let mut linha = Linha::nova(t.to_owned(), "", Tom::Neutro, Icone::Nenhum);
    if t.to_ascii_lowercase().contains("falhou") || t.to_ascii_lowercase().contains("interromp") {
        linha.tom = Tom::Falha;
        linha.icone = Icone::Falha;
    }
    linha
}

/// Aviso preparado pelo handoff e ainda não enviado.
pub fn handoff_pendente(aviso: &str) -> Option<Linha> {
    let aviso = aviso.trim();
    let de = aviso.split("começou em ").nth(1)?.split(" e agora").next()?.trim();
    let para = aviso.split("continua com você (").nth(1)?.split(')').next()?.trim();
    if de.is_empty() || para.is_empty() {
        return None;
    }
    Some(Linha::nova("Passagem de contexto pendente", format!("{de} → {para}"), Tom::Neutro, Icone::Handoff))
}

pub fn linha_do_setup(setup: &SetupWorktree) -> Linha {
    let mut detalhe = titulo_do_setup(setup);
    if !setup.ramo.is_empty() {
        detalhe = format!("{detalhe} · {}", setup.ramo);
    }
    let tom = if matches!(setup.fase, FaseSetup::Falhou) { Tom::Falha } else { Tom::Neutro };
    Linha::nova("Worktree", detalhe, tom, Icone::Worktree)
}

#[cfg(test)]
#[path = "../../tests/regression/chat-abrir-pai-filha-e-aprovacao.rs"]
mod abrir_pai_filha;
#[cfg(test)]
#[path = "../../tests/regression/chat-trabalho-em-segundo-plano.rs"]
mod trabalho_fundo;
#[cfg(test)]
#[path = "../../tests/regression/chat-linha-de-setup-da-worktree.rs"]
mod setup_worktree;
#[cfg(test)]
#[path = "../../tests/regression/chat-imagens-vistas-e-quadro-html-mcp.rs"]
mod imagens_e_quadros;
#[cfg(test)]
#[path = "../../tests/regression/chat-linha-de-evento-v2.rs"]
mod linha_v2;
