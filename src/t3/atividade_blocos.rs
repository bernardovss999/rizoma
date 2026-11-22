//! Blocos de trabalho da conversa: comando de shell, saída, falha, limite, diff no passo, plano,
//! dica do subagente, compactação, aprovação e selo de verificação.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origem: `ShellCommandBlock.tsx`, `CommandOutputPanel.tsx`, `TimelineWorkEntryRow.logic.ts`,
//! `TimelineToolActivityIcon.tsx`, `ProposedPlanCard.tsx`, `proposedPlan.ts`, `proposedPlanText.ts`,
//! `SubagentTooltipContent.tsx`, `TimelinePendingApprovalRow.tsx`, `ComposerPendingApprovalActions.tsx`.
//! Textos em português. A paleta da tela continua só em preto, branco e cinza.

use serde::{Deserialize, Serialize};

use super::timeline::{self, StepKind};

/// Saída máxima guardada num passo. O que ficou para trás some com o aviso "Saída anterior oculta".
pub const SAIDA_MAX: usize = 8_000;
pub const SEM_SAIDA: &str = "Sem saída";
pub const SAIDA_OCULTA: &str = "Saída anterior oculta";
/// Tradução de "Tool call failed" (`TimelineWorkGroupRows`).
pub const FALHA_DA_FERRAMENTA: &str = "A chamada da ferramenta falhou";
pub const SEMPRE_NA_SESSAO: &str = "Sempre nesta sessão";
/// O mesmo prefixo do t3code (`PLAN_IMPLEMENTATION_PROMPT_PREFIX`).
pub const PROMPT_IMPLEMENTAR: &str = "PLEASE IMPLEMENT THIS PLAN:\n";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passo {
    pub name: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compactacao {
    pub before: u64,
    pub after: u64,
}

/// Um evento de ferramenta sem nome é só a saída do passo anterior (o comando já foi aberto).
pub fn so_saida(name: &str, detail: &str) -> bool {
    name.is_empty() && detail.is_empty()
}

/// Guarda o passo. Saída nova do mesmo comando preenche o passo aberto em vez de duplicar a linha.
pub fn registrar(passos: &mut Vec<Passo>, name: &str, detail: &str, output: &str, truncated: bool) {
    let (output, cortou) = cortar_saida(output);
    let truncated = truncated || cortou;
    if so_saida(name, detail) {
        if let Some(ultimo) = passos.last_mut() {
            if !output.is_empty() {
                ultimo.output = output;
            }
            ultimo.truncated |= truncated;
        }
        return;
    }
    if let Some(ultimo) = passos.last_mut()
        && ultimo.name == name
        && ultimo.detail == detail
        && ultimo.output.is_empty()
        && !output.is_empty()
    {
        ultimo.output = output;
        ultimo.truncated |= truncated;
        return;
    }
    passos.push(Passo { name: name.to_string(), detail: detail.to_string(), output, truncated, failed: false });
}

pub fn marcar_falha(passos: &mut Vec<Passo>) {
    if let Some(ultimo) = passos.last_mut() {
        ultimo.failed = true;
    }
}

pub fn cortar_saida(texto: &str) -> (String, bool) {
    let n = texto.chars().count();
    if n <= SAIDA_MAX {
        return (texto.to_string(), false);
    }
    let inicio = n - SAIDA_MAX;
    let cauda: String = texto.chars().skip(inicio).collect();
    (cauda, true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PainelSaida {
    pub vazio: bool,
    pub truncada: bool,
    pub carregando: bool,
}

pub fn painel_saida(output: &str, truncated: bool, rodando: bool) -> PainelSaida {
    PainelSaida {
        vazio: output.is_empty() && !rodando,
        truncada: truncated && !output.is_empty(),
        carregando: output.is_empty() && rodando,
    }
}

/// Caracteres de controle invisíveis viram o desenho Unicode (ESC → ␛), como `withVisibleControlCharacters`.
pub fn comando_visivel(comando: &str) -> String {
    let mut saida = String::new();
    for ch in comando.trim().chars() {
        let codigo = ch as u32;
        if ch == '\u{7f}' {
            saida.push('\u{2421}');
        } else if codigo < 0x20 && ch != '\t' && ch != '\n' && ch != '\r' {
            saida.push(char::from_u32(0x2400 + codigo).unwrap_or(ch));
        } else {
            saida.push(ch);
        }
    }
    saida
}

pub fn linguagem_do_comando(comando: &str) -> &'static str {
    let t = comando.trim();
    let baixo = t.to_ascii_lowercase();
    if baixo.contains("powershell")
        || baixo.contains("pwsh")
        || t.starts_with('&')
        || t.contains("$") && t.contains('=')
        || t.split_whitespace().next().is_some_and(|w| w.contains('-') && w.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
    {
        "powershell"
    } else {
        "shell"
    }
}

/// Ícones de passo que o t3code distingue e o grupo antigo não tinha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconePasso {
    Terminal,
    Olho,
    Lapis,
    Busca,
    Globo,
    Conversa,
    Check,
    Cadeado,
    Chave,
    PullRequest,
    Browser,
    Device,
    Computer,
    Code,
    Todo,
    Zap,
}

pub fn icone_do_passo(nome: &str, tipo: StepKind) -> IconePasso {
    let n = nome.to_ascii_lowercase();
    if n.contains("pull_request") || n.contains("pull request") || n.contains("pull-request") || n == "pr" || n.contains("gh pr") {
        return IconePasso::PullRequest;
    }
    if n.contains("browser") || n.contains("navegador") {
        return IconePasso::Browser;
    }
    if n.contains("device") || n.contains("phone") || n.contains("android") || n.contains("dispositivo") || n.contains("smartphone") {
        return IconePasso::Device;
    }
    if n.contains("computer") || n.contains("computador") || n == "desktop" {
        return IconePasso::Computer;
    }
    if (n.contains("code") && !n.contains("encode")) || n.contains("repl") || n.contains("javascript") {
        return IconePasso::Code;
    }
    if n.contains("todo") {
        return IconePasso::Todo;
    }
    if n.contains("zap") || n.contains("notify") || n.contains("notifica") {
        return IconePasso::Zap;
    }
    match tipo {
        StepKind::Command => IconePasso::Terminal,
        StepKind::Read => IconePasso::Olho,
        StepKind::Edit => IconePasso::Lapis,
        StepKind::Search => IconePasso::Busca,
        StepKind::Web => IconePasso::Globo,
        StepKind::Delegate | StepKind::Note => IconePasso::Conversa,
        StepKind::Plan => IconePasso::Check,
        StepKind::Denied => IconePasso::Cadeado,
        StepKind::Other => IconePasso::Chave,
    }
}

pub fn texto_limite(mensagem: &str) -> Option<String> {
    if !timeline::is_usage_limit(mensagem) {
        return None;
    }
    let hora = hora_na_mensagem(mensagem).unwrap_or_else(|| "--:--".into());
    Some(format!("Limite de uso atingido. Tente após {hora}"))
}

pub fn hhmm_utc(unix: i64) -> String {
    let segs = unix.rem_euclid(86_400);
    format!("{:02}:{:02}", segs / 3600, (segs % 3600) / 60)
}

fn hora_na_mensagem(mensagem: &str) -> Option<String> {
    let b = mensagem.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let dois = i + 4 < b.len()
            && b[i].is_ascii_digit()
            && b[i + 1].is_ascii_digit()
            && b[i + 2] == b':'
            && b[i + 3].is_ascii_digit()
            && b[i + 4].is_ascii_digit();
        if dois {
            let h: u32 = mensagem[i..i + 2].parse().unwrap_or(99);
            let m: u32 = mensagem[i + 3..i + 5].parse().unwrap_or(99);
            if h < 24 && m < 60 {
                return Some(mensagem[i..i + 5].to_string());
            }
        }
        i += 1;
    }
    if let Some(pos) = mensagem.to_ascii_lowercase().find("resets_at") {
        let cauda = &mensagem[pos..];
        let digitos: String = cauda.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        let n: i64 = digitos.parse().ok()?;
        let unix = if n > 10_000_000_000 { n / 1000 } else { n };
        if unix > 1_000_000_000 {
            return Some(hhmm_utc(unix));
        }
    }
    None
}

/// Trecho de diff do arquivo deste passo, ou o próprio detalhe quando ele já é um diff.
pub fn diff_do_passo(tipo: StepKind, detalhe: &str, diff_do_turno: &str) -> String {
    if parece_diff(detalhe) {
        return limitar_linhas(detalhe, 24);
    }
    if !matches!(tipo, StepKind::Edit | StepKind::Command) || diff_do_turno.is_empty() || detalhe.trim().is_empty() {
        return String::new();
    }
    let base = detalhe.trim().rsplit(['/', '\\']).next().unwrap_or(detalhe.trim());
    if base.len() < 3 || base.contains(' ') {
        return String::new();
    }
    let arquivos = crate::t3::diff::parse_unified(diff_do_turno);
    let Some(arquivo) = arquivos.iter().find(|f| f.path().ends_with(base)) else {
        return String::new();
    };
    let mut saida = String::new();
    let mut n = 0;
    for bloco in &arquivo.hunks {
        if n >= 24 {
            break;
        }
        saida.push_str(&bloco.header);
        saida.push('\n');
        for linha in &bloco.lines {
            if n >= 24 {
                break;
            }
            let prefixo = match linha.kind {
                crate::t3::diff::LineKind::Add => '+',
                crate::t3::diff::LineKind::Del => '-',
                crate::t3::diff::LineKind::Context => ' ',
            };
            saida.push(prefixo);
            saida.push_str(&linha.text);
            saida.push('\n');
            n += 1;
        }
    }
    saida
}

fn parece_diff(texto: &str) -> bool {
    texto.lines().any(|l| l.starts_with("@@") || l.starts_with("diff --git") || l.starts_with("+++ ") || l.starts_with("--- "))
}

fn limitar_linhas(texto: &str, max: usize) -> String {
    texto.lines().take(max).collect::<Vec<_>>().join("\n")
}

pub fn eh_plano(nome: &str) -> bool {
    let n = nome.to_ascii_lowercase().replace('_', " ").replace('-', " ");
    n.contains("proposed plan") || n.contains("exitplanmode") || n == "plan" || n.contains("create plan") || n.contains("plano proposto")
}

pub fn titulo_plano(markdown: &str) -> String {
    proposed_plan_title(markdown).unwrap_or_else(|| "Plano proposto".into())
}

fn proposed_plan_title(markdown: &str) -> Option<String> {
    for linha in markdown.lines() {
        let t = linha.trim();
        if let Some(resto) = t.strip_prefix('#') {
            let titulo = resto.trim_start_matches('#').trim();
            if !titulo.is_empty() {
                return Some(titulo.to_string());
            }
        }
        if !t.is_empty() && !t.starts_with('#') {
            break;
        }
    }
    None
}

pub fn markdown_exibido(markdown: &str) -> String {
    let linhas: Vec<&str> = markdown.trim_end().split('\n').collect();
    let mut i = 0;
    if linhas.first().is_some_and(|l| titulo_de_md(l)) {
        i = 1;
    }
    while linhas.get(i).is_some_and(|l| l.trim().is_empty()) {
        i += 1;
    }
    if linhas.get(i).and_then(|l| texto_do_titulo(l)).is_some_and(|t| t.eq_ignore_ascii_case("summary")) {
        i += 1;
        while linhas.get(i).is_some_and(|l| l.trim().is_empty()) {
            i += 1;
        }
    }
    linhas[i..].join("\n")
}

fn titulo_de_md(linha: &str) -> bool {
    let t = linha.trim_start();
    let n = t.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&n) && t.chars().nth(n).is_some_and(|c| c == ' ')
}

fn texto_do_titulo(linha: &str) -> Option<&str> {
    titulo_de_md(linha).then(|| {
        let t = linha.trim_start();
        let n = t.chars().take_while(|c| *c == '#').count();
        t[n..].trim()
    })
}

pub fn pode_recolher(markdown: &str) -> bool {
    markdown.len() > 900 || markdown.lines().count() > 20
}

pub fn previa_recolhida(markdown: &str, max_linhas: usize) -> String {
    let exibido = markdown_exibido(markdown);
    let linhas: Vec<&str> = exibido.trim_end().split('\n').map(|l| l.trim_end()).collect();
    let mut previa = Vec::new();
    let mut visiveis = 0;
    let mut sobrou = false;
    for linha in &linhas {
        let visivel = !linha.trim().is_empty();
        if visivel && visiveis >= max_linhas {
            sobrou = true;
            break;
        }
        previa.push(*linha);
        if visivel {
            visiveis += 1;
        }
    }
    while previa.last().is_some_and(|l| l.trim().is_empty()) {
        previa.pop();
    }
    if previa.is_empty() {
        return titulo_plano(markdown);
    }
    if sobrou {
        previa.push("");
        previa.push("...");
    }
    previa.join("\n")
}

pub fn nome_do_arquivo(markdown: &str) -> String {
    let titulo = proposed_plan_title(markdown).unwrap_or_else(|| "plan".into());
    let mut limpo = String::new();
    let mut traco = false;
    for ch in titulo.to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            limpo.push(ch);
            traco = false;
        } else if !traco && !limpo.is_empty() {
            limpo.push('-');
            traco = true;
        }
    }
    let limpo = limpo.trim_matches('-');
    format!("{}.md", if limpo.is_empty() { "plan" } else { limpo })
}

pub fn markdown_para_gravar(markdown: &str) -> String {
    format!("{}\n", markdown.trim_end())
}

pub fn prompt_implementar(markdown: &str) -> String {
    format!("{PROMPT_IMPLEMENTAR}{}", markdown_para_gravar(markdown))
}

/// Caminho relativo seguro para gravar o plano na pasta da conversa.
pub fn caminho_relativo_seguro(caminho: &str) -> Option<String> {
    let t = caminho.trim().replace('\\', "/");
    if t.is_empty() || t.starts_with('/') || t.chars().nth(1) == Some(':') {
        return None;
    }
    if t.split('/').any(|p| p == ".." || p.is_empty() && t.contains("//")) {
        return None;
    }
    if t.split('/').any(|p| p == "..") {
        return None;
    }
    Some(t)
}

pub fn compactou(antes: u64, depois: u64) -> Option<Compactacao> {
    (antes > 0 && depois > 0 && depois.saturating_mul(2) < antes).then_some(Compactacao { before: antes, after: depois })
}

pub fn notar_ferramenta_compactacao(atual: &mut Option<Compactacao>, nome: &str, detalhe: &str) {
    let n = nome.to_ascii_lowercase();
    let d = detalhe.to_ascii_lowercase();
    if !(n.contains("compact") || d.contains("context compacted") || d.contains("contexto compactado")) {
        return;
    }
    if let Some(par) = par_de_tokens(detalhe) {
        *atual = Some(par);
    }
}

pub fn linha_compactacao(c: &Compactacao) -> String {
    format!("{} → {} tokens", crate::fontes::human_tokens(c.before), crate::fontes::human_tokens(c.after))
}

fn par_de_tokens(texto: &str) -> Option<Compactacao> {
    let partes: Vec<&str> = texto.split(['→', '→']).collect();
    let partes = if partes.len() >= 2 {
        partes
    } else {
        texto.split("->").collect()
    };
    if partes.len() < 2 {
        return None;
    }
    let before = primeiro_numero(partes[0])?;
    let after = primeiro_numero(partes[1])?;
    Some(Compactacao { before, after })
}

fn primeiro_numero(texto: &str) -> Option<u64> {
    let digitos: String = texto.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    let limpo: String = digitos.chars().filter(|c| c.is_ascii_digit()).collect();
    limpo.parse().ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoDica {
    Idle,
    Waiting,
    Interrupted,
    Cancelled,
    Running,
    Done,
    Failed,
}

impl EstadoDica {
    pub fn rotulo(self) -> &'static str {
        match self {
            EstadoDica::Idle => "ocioso",
            EstadoDica::Waiting => "aguardando",
            EstadoDica::Interrupted => "interrompido",
            EstadoDica::Cancelled => "cancelado",
            EstadoDica::Running => "rodando",
            EstadoDica::Done => "concluído",
            EstadoDica::Failed => "falhou",
        }
    }
}

pub fn estado_explicito(texto: &str) -> Option<EstadoDica> {
    let t = texto.trim().to_ascii_lowercase();
    match t.as_str() {
        "idle" | "ocioso" => Some(EstadoDica::Idle),
        "waiting" | "pending" | "aguardando" => Some(EstadoDica::Waiting),
        "interrupted" | "interrompido" => Some(EstadoDica::Interrupted),
        "cancelled" | "canceled" | "cancelado" => Some(EstadoDica::Cancelled),
        "running" | "rodando" => Some(EstadoDica::Running),
        "completed" | "done" | "concluído" | "concluido" => Some(EstadoDica::Done),
        "failed" | "error" | "falhou" => Some(EstadoDica::Failed),
        _ => None,
    }
}

pub fn classificar_subagente(status: super::subagentes::Status, passos: usize, resumo: &str) -> EstadoDica {
    if let Some(explicito) = estado_explicito(resumo.lines().next().unwrap_or("")) {
        return explicito;
    }
    match status {
        super::subagentes::Status::Running if passos == 0 => EstadoDica::Idle,
        super::subagentes::Status::Running => EstadoDica::Waiting,
        super::subagentes::Status::Stopped => EstadoDica::Interrupted,
        super::subagentes::Status::Failed => {
            if resumo.to_ascii_lowercase().contains("cancel") { EstadoDica::Cancelled } else { EstadoDica::Failed }
        }
        super::subagentes::Status::Done => EstadoDica::Done,
    }
}

pub fn tempo_do_subagente(inicio_ms: u64, fim_ms: u64, agora_ms: u64, estado: EstadoDica) -> String {
    let fim = if fim_ms > 0 { fim_ms } else { agora_ms };
    let rotulo = timeline::elapsed_label(fim.saturating_sub(inicio_ms) / 1000);
    match estado {
        EstadoDica::Running | EstadoDica::Waiting | EstadoDica::Idle => format!("há {rotulo}"),
        _ => format!("em {rotulo}"),
    }
}

pub fn dica_subagente(nome: &str, modelo: &str, tarefa: &str, estado: EstadoDica, tempo: &str) -> String {
    let mut linhas = vec![nome.to_string(), format!("{} · {tempo}", estado.rotulo())];
    if !modelo.is_empty() {
        linhas.push(modelo.to_string());
    }
    if !tarefa.is_empty() {
        linhas.push(tarefa.to_string());
    }
    linhas.join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoAprovacao {
    Comando,
    Edicao,
    Leitura,
    Permissao,
    Acesso,
}

pub fn tipo_aprovacao(ferramenta: &str) -> TipoAprovacao {
    let n = ferramenta.to_ascii_lowercase();
    if n.contains("mcp") || n.contains("elicitation") || n.contains("acesso") {
        TipoAprovacao::Acesso
    } else if n.contains("read") || n.contains("leitura") || n.contains("cat") {
        TipoAprovacao::Leitura
    } else if n.contains("edit") || n.contains("write") || n.contains("patch") || n.contains("arquivo") {
        TipoAprovacao::Edicao
    } else if n.contains("bash") || n.contains("shell") || n.contains("command") || n.contains("powershell") || n.contains("comando") || n.contains("exec") {
        TipoAprovacao::Comando
    } else {
        TipoAprovacao::Permissao
    }
}

pub fn rotulo_aprovacao(tipo: TipoAprovacao) -> &'static str {
    match tipo {
        TipoAprovacao::Comando => "Aprovar comando",
        TipoAprovacao::Edicao => "Aprovar alteração de arquivo",
        TipoAprovacao::Leitura => "Aprovar leitura",
        TipoAprovacao::Permissao => "Aprovar permissão",
        TipoAprovacao::Acesso => "Aprovar acesso do aplicativo",
    }
}

pub fn acao_aprovacao(tipo: TipoAprovacao) -> &'static str {
    match tipo {
        TipoAprovacao::Comando => "Autorizar o comando",
        TipoAprovacao::Edicao => "Autorizar a edição",
        TipoAprovacao::Leitura => "Autorizar a leitura",
        TipoAprovacao::Permissao => "Autorizar",
        TipoAprovacao::Acesso => "Autorizar o acesso",
    }
}

/// Nome da decisão que o Codex e o contrato do t3code usam para "sempre nesta sessão".
pub fn decisao_da_sessao() -> &'static str {
    "acceptForSession"
}

pub fn selo_verificacao(v: &crate::verify::Result) -> String {
    if v.failed() && !v.detail.trim().is_empty() {
        let linha = v.detail.lines().next().unwrap_or("").trim();
        let curto: String = linha.chars().take(80).collect();
        format!("{}: {curto}", v.label())
    } else {
        v.label().to_string()
    }
}

#[cfg(test)]
#[path = "../../tests/regression/bloco-de-comando-sem-cifrao-nem-saida.rs"]
mod bloco_de_comando;
#[cfg(test)]
#[path = "../../tests/regression/passo-com-falha-sem-tom-de-erro.rs"]
mod passo_com_falha;
#[cfg(test)]
#[path = "../../tests/regression/limite-de-uso-sem-horario.rs"]
mod limite_de_uso;
#[cfg(test)]
#[path = "../../tests/regression/diff-inline-sumia-no-passo.rs"]
mod diff_inline;
#[cfg(test)]
#[path = "../../tests/regression/plano-proposto-sem-acoes.rs"]
mod plano_proposto;
#[cfg(test)]
#[path = "../../tests/regression/tooltip-do-subagente-sem-estado.rs"]
mod tooltip_subagente;
#[cfg(test)]
#[path = "../../tests/regression/compactacao-sem-antes-e-depois.rs"]
mod compactacao;
#[cfg(test)]
#[path = "../../tests/regression/aprovacao-pendente-fora-da-timeline.rs"]
mod aprovacao;
#[cfg(test)]
#[path = "../../tests/regression/verificacao-sem-selo-na-resposta.rs"]
mod selo_verificacao;
