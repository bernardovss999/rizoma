//! Lógica das Configurações, sem desenho. Portada do T3 Code v0.1.11 (settings, modelos, notificações, editor, MCP
//! local, preços de uso, busca). Não pinta a tela e não troca a paleta padrão.

#[cfg(test)]
use std::collections::BTreeMap;

/// Páginas locais. Dispositivo, nuvem, pareamento, Clerk e telemetria ficam de fora.
pub const PAGINAS: &[&str] = &[
    "geral",
    "aparencia",
    "conversas",
    "diffs",
    "atalhos",
    "voz",
    "provedores",
    "modelos",
    "threads",
    "navegador",
    "tarefas",
    "mcp",
    "projetos",
    "fonte",
    "worktrees",
    "editor",
    "uso",
    "notificacoes",
    "manutencao",
    "laboratorio",
    "sobre",
    "arquivadas",
    "avancado",
];

pub const GRUPOS: &[(&str, &[&str])] = &[
    ("Preferências", &["geral", "aparencia", "conversas", "diffs", "atalhos", "voz"]),
    ("Agentes", &["provedores", "modelos", "threads", "navegador", "tarefas", "mcp"]),
    ("Código", &["projetos", "fonte", "worktrees", "editor"]),
    ("Mais", &["uso", "notificacoes", "manutencao", "laboratorio", "sobre", "arquivadas", "avancado"]),
];

pub fn nome_pagina(id: &str) -> &'static str {
    match id {
        "geral" => "Geral",
        "aparencia" => "Aparência",
        "conversas" => "Conversas",
        "diffs" => "Diffs",
        "atalhos" => "Atalhos",
        "voz" => "Voz",
        "provedores" => "Provedores",
        "modelos" => "Modelos",
        "threads" => "Threads",
        "navegador" => "Navegador",
        "tarefas" => "Tarefas agendadas",
        "mcp" => "MCP",
        "projetos" => "Projetos",
        "fonte" => "Código-fonte",
        "worktrees" => "Worktrees",
        "editor" => "Editor",
        "uso" => "Uso",
        "notificacoes" => "Notificações",
        "manutencao" => "Manutenção",
        "laboratorio" => "Laboratório",
        "sobre" => "Sobre",
        "arquivadas" => "Arquivadas",
        "avancado" => "Avançado",
        _ => "Geral",
    }
}

pub struct ItemBusca {
    pub id: &'static str,
    pub pagina: &'static str,
    pub titulo: &'static str,
    pub termos: &'static str,
}

const BUSCA: &[ItemBusca] = &[
    ItemBusca { id: "language", pagina: "geral", titulo: "Idioma", termos: "pt-br english language" },
    ItemBusca { id: "time-format", pagina: "geral", titulo: "Formato da hora", termos: "timestamp 12 24" },
    ItemBusca { id: "project-grouping", pagina: "geral", titulo: "Agrupar projetos", termos: "sidebar repositorio" },
    ItemBusca { id: "project-order", pagina: "geral", titulo: "Ordem dos projetos", termos: "sidebar sort" },
    ItemBusca { id: "working-shelf", pagina: "geral", titulo: "Seção Trabalhando", termos: "working shelf" },
    ItemBusca { id: "confirmations", pagina: "geral", titulo: "Confirmações", termos: "arquivar apagar terminal sair" },
    ItemBusca { id: "theme", pagina: "aparencia", titulo: "Tema", termos: "claro escuro sistema" },
    ItemBusca { id: "theme-import", pagina: "aparencia", titulo: "Importar tema do VS Code", termos: "vscode json paleta" },
    ItemBusca { id: "reduce-motion", pagina: "aparencia", titulo: "Reduzir movimento", termos: "animacao" },
    ItemBusca { id: "chat-width", pagina: "aparencia", titulo: "Largura da conversa", termos: "comfortable wide" },
    ItemBusca { id: "effort-display", pagina: "aparencia", titulo: "Mostrar esforço", termos: "barras palavra" },
    ItemBusca { id: "send-shortcut", pagina: "conversas", titulo: "Atalho de enviar", termos: "enter" },
    ItemBusca { id: "mode", pagina: "conversas", titulo: "Modo", termos: "criar planejar conversar" },
    ItemBusca { id: "diff", pagina: "diffs", titulo: "Diff lado a lado", termos: "quebra" },
    ItemBusca { id: "keybindings", pagina: "atalhos", titulo: "Atalhos de teclado", termos: "keybindings conflito" },
    ItemBusca { id: "providers", pagina: "provedores", titulo: "Provedores", termos: "cli login versao atualizacao" },
    ItemBusca { id: "models", pagina: "modelos", titulo: "Modelos", termos: "ordem favorito esconder custom" },
    ItemBusca { id: "notifications", pagina: "notificacoes", titulo: "Notificações", termos: "toast som segundo plano" },
    ItemBusca { id: "mcp", pagina: "mcp", titulo: "MCP", termos: "servidores" },
    ItemBusca { id: "usage", pagina: "uso", titulo: "Preços de uso", termos: "milhao cache" },
    ItemBusca { id: "editor", pagina: "editor", titulo: "Editor", termos: "vscode cursor zed tabulacao" },
    ItemBusca { id: "source-control", pagina: "fonte", titulo: "Commits e pull requests", termos: "git assinar fetch" },
    ItemBusca { id: "text-generators", pagina: "avancado", titulo: "Geradores de texto", termos: "titulo commit" },
    ItemBusca { id: "policy", pagina: "avancado", titulo: "Política gerenciada", termos: "organizacao trava" },
    ItemBusca { id: "worktrees", pagina: "worktrees", titulo: "Worktree automático", termos: "git" },
    ItemBusca { id: "threads", pagina: "threads", titulo: "Títulos automáticos", termos: "arquivar" },
    ItemBusca { id: "browser", pagina: "navegador", titulo: "Zoom do navegador", termos: "preview" },
    ItemBusca { id: "tasks", pagina: "tarefas", titulo: "Tarefas agendadas", termos: "scheduled" },
    ItemBusca { id: "labs", pagina: "laboratorio", titulo: "Barra simples", termos: "labs" },
    ItemBusca { id: "prompt-suggestions-beta", pagina: "laboratorio", titulo: "Sugerir o próximo pedido", termos: "beta tab autocompletar prever proxima mensagem claude sugestao" },
    ItemBusca { id: "about", pagina: "sobre", titulo: "Versão", termos: "about licenca" },
    ItemBusca { id: "maintenance", pagina: "manutencao", titulo: "Pasta local", termos: "diagnostico" },
    ItemBusca { id: "projects", pagina: "projetos", titulo: "Destino padrão", termos: "projeto conversa nova" },
];

pub fn buscar(consulta: &str) -> Vec<&'static ItemBusca> {
    let q = consulta.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut achados: Vec<_> = BUSCA
        .iter()
        .filter(|item| {
            item.titulo.to_lowercase().contains(&q)
                || item.termos.contains(&q)
                || item.id.contains(&q)
                || nome_pagina(item.pagina).to_lowercase().contains(&q)
        })
        .collect();
    achados.sort_by_key(|item| item.titulo);
    achados
}

pub fn pagina_valida(id: &str) -> bool {
    PAGINAS.contains(&id)
}

/// `system` segue o idioma do sistema; o Rizoma só oferece pt-BR e en.
pub fn resolver_idioma(escolha: &str, idioma_do_sistema: &str) -> &'static str {
    match escolha {
        "pt-BR" => "pt-BR",
        "en" => "en",
        _ => {
            if idioma_do_sistema.to_lowercase().starts_with("en") {
                "en"
            } else {
                "pt-BR"
            }
        }
    }
}

pub fn formatar_hora(hora: u32, minuto: u32, formato: &str, sistema_12h: bool) -> String {
    let hora = hora % 24;
    let minuto = minuto % 60;
    let doze = match formato {
        "12-hour" => true,
        "24-hour" => false,
        _ => sistema_12h,
    };
    if !doze {
        return format!("{hora:02}:{minuto:02}");
    }
    let (h, sufixo) = match hora {
        0 => (12, "AM"),
        1..=11 => (hora, "AM"),
        12 => (12, "PM"),
        _ => (hora - 12, "PM"),
    };
    format!("{h}:{minuto:02} {sufixo}")
}

pub fn tem_notificacao_do_sistema(modo: &str) -> bool {
    matches!(modo, "notifications" | "notifications-and-sound")
}

pub fn tem_som(modo: &str) -> bool {
    matches!(modo, "sound" | "notifications-and-sound")
}

/// O que o modo dispara: aviso do Windows, som, e o aviso dentro da janela (chave à parte).
pub fn canais_do_aviso(modo: &str, no_app: bool) -> (bool, bool, bool) {
    (tem_notificacao_do_sistema(modo), tem_som(modo), no_app)
}

pub fn rotulo_modo_notificacao(modo: &str) -> &'static str {
    match modo {
        "off" => "Desligadas",
        "sound" => "Só som",
        "notifications-and-sound" => "Aviso e som",
        _ => "Aviso do sistema",
    }
}

/// O mesmo critério de `projectGroupingModeFromToggle` do T3.
pub fn agrupamento_ao_ligar(ligado: bool, ultimo: &str) -> &'static str {
    if !ligado {
        "separate"
    } else if ultimo == "repository_path" {
        "repository_path"
    } else {
        "repository"
    }
}

pub fn agrupar_ids(ids: &[String], ordem: &[String], favoritos: &[String], agrupar_favoritos: bool) -> Vec<String> {
    let mut indexed: Vec<(usize, &String)> = ids.iter().enumerate().collect();
    indexed.sort_by(|(ia, a), (ib, b)| {
        let fa = agrupar_favoritos && favoritos.iter().any(|f| f == *a);
        let fb = agrupar_favoritos && favoritos.iter().any(|f| f == *b);
        fb.cmp(&fa)
            .then_with(|| rank(ordem, a).cmp(&rank(ordem, b)))
            .then_with(|| ia.cmp(ib))
    });
    indexed.into_iter().map(|(_, id)| id.clone()).collect()
}

fn rank(ordem: &[String], id: &str) -> usize {
    ordem.iter().position(|item| item == id).unwrap_or(usize::MAX)
}

pub fn modelos_visiveis<'a, T>(
    models: &'a [T],
    id_of: impl Fn(&T) -> &str,
    ordem: &[String],
    favoritos: &[String],
    escondidos: &[String],
    selecionado: &str,
) -> Vec<&'a T> {
    let ids: Vec<String> = models.iter().map(|m| id_of(m).to_owned()).collect();
    let ordenados = agrupar_ids(&ids, ordem, favoritos, true);
    ordenados
        .into_iter()
        .filter_map(|id| {
            if crate::padroes::is_hidden(escondidos, &id, selecionado) {
                return None;
            }
            models.iter().find(|m| id_of(m) == id)
        })
        .collect()
}

pub fn mover_na_ordem(ordem: &mut Vec<String>, id: &str, subir: bool) {
    if !ordem.iter().any(|item| item == id) {
        ordem.push(id.to_owned());
    }
    let Some(i) = ordem.iter().position(|item| item == id) else { return };
    if subir && i > 0 {
        ordem.swap(i, i - 1);
    } else if !subir && i + 1 < ordem.len() {
        ordem.swap(i, i + 1);
    }
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Habilidade {
    pub nome: String,
    pub rotulo: String,
    pub descricao: String,
    pub invocavel: bool,
}

/// Busca local de habilidades do provedor (`providerSkillSearch`): menor pontuação vem primeiro.
#[cfg(test)]
pub fn buscar_habilidades<'a>(itens: &'a [Habilidade], consulta: &str, limite: usize) -> Vec<&'a Habilidade> {
    let q = consulta.trim().to_lowercase();
    let ativos: Vec<_> = itens.iter().filter(|h| h.invocavel && !h.nome.trim().is_empty()).collect();
    if q.is_empty() {
        return ativos.into_iter().take(limite).collect();
    }
    let mut ranqueados: Vec<(i32, &Habilidade)> = ativos
        .into_iter()
        .filter_map(|h| pontuar_habilidade(h, &q).map(|p| (p, h)))
        .collect();
    ranqueados.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.nome.cmp(&b.1.nome)));
    ranqueados.into_iter().take(limite).map(|(_, h)| h).collect()
}

#[cfg(test)]
fn pontuar_habilidade(h: &Habilidade, q: &str) -> Option<i32> {
    let mut melhor = None;
    let campos = [
        (h.nome.to_lowercase(), 0),
        (h.rotulo.to_lowercase(), 1),
        (h.descricao.to_lowercase(), 30),
    ];
    for (valor, base) in campos {
        if valor.is_empty() {
            continue;
        }
        let ponto = if valor == q {
            base
        } else if valor.starts_with(q) {
            base + 2
        } else if valor.contains(q) {
            base + 6
        } else {
            continue;
        };
        melhor = Some(melhor.map_or(ponto, |atual: i32| atual.min(ponto)));
    }
    melhor
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TomProvedor {
    Desligado,
    Erro,
    Neutro,
    Pronto,
    Atencao,
}

pub struct VistaProvedor<'a> {
    pub ligado: bool,
    pub instalado: bool,
    pub autenticado: bool,
    pub driver: &'a str,
    pub conta: &'a str,
}

#[cfg(test)]
pub fn tom_do_provedor(v: &VistaProvedor<'_>) -> TomProvedor {
    if !v.ligado {
        return TomProvedor::Desligado;
    }
    if !v.instalado {
        return TomProvedor::Atencao;
    }
    if v.driver == "antigravity" && !v.autenticado {
        return TomProvedor::Neutro;
    }
    if v.conta.to_ascii_lowercase().contains("erro") || v.conta.to_ascii_lowercase().contains("falhou") {
        return TomProvedor::Erro;
    }
    if !v.autenticado && v.conta != "o Rizoma não lê a conta deste CLI" && v.conta != "lendo…" {
        return TomProvedor::Atencao;
    }
    if v.conta == "lendo…" {
        return TomProvedor::Neutro;
    }
    TomProvedor::Pronto
}

pub fn resumo_do_provedor(v: &VistaProvedor<'_>) -> (&'static str, String) {
    if !v.ligado {
        return ("Desligado", "Instalado, mas fora das conversas novas.".into());
    }
    if !v.instalado {
        return ("Não encontrado", "O executável não está no caminho.".into());
    }
    if v.conta == "lendo…" {
        return ("Lendo o status", "Esperando a conta e a versão neste computador.".into());
    }
    if v.driver == "antigravity" && !v.autenticado {
        return ("Instalado · login não verificado", v.conta.to_owned());
    }
    if !v.autenticado && v.conta != "o Rizoma não lê a conta deste CLI" {
        return ("Sem login", v.conta.to_owned());
    }
    if v.autenticado {
        return ("Com login", v.conta.to_owned());
    }
    ("Instalado", v.conta.to_owned())
}

pub fn partes_de_versao(valor: &str) -> Vec<u32> {
    valor
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect()
}

pub fn atualizacao_disponivel(instalada: &str, anunciada: &str) -> bool {
    let anunciada = anunciada.trim();
    if anunciada.is_empty() || instalada.trim().is_empty() {
        return false;
    }
    let a = partes_de_versao(instalada);
    let b = partes_de_versao(anunciada);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let n = a.len().max(b.len());
    for i in 0..n {
        let da = a.get(i).copied().unwrap_or(0);
        let db = b.get(i).copied().unwrap_or(0);
        if db > da {
            return true;
        }
        if db < da {
            return false;
        }
    }
    false
}

pub fn texto_de_atualizacao(cli: &str, instalada: &str, anunciada: &str) -> Option<String> {
    atualizacao_disponivel(instalada, anunciada)
        .then(|| format!("{cli} está em {instalada}; a versão anunciada é {anunciada}."))
}

pub const EDITORES: &[(&str, &str)] = &[
    ("vscode", "VS Code"),
    ("cursor", "Cursor"),
    ("zed", "Zed"),
    ("notepad", "Bloco de notas"),
];

pub fn editor_efetivo(preferido: &str, disponiveis: &[&str]) -> Option<String> {
    if disponiveis.iter().any(|id| *id == preferido) {
        return Some(preferido.to_owned());
    }
    EDITORES.iter().find(|(id, _)| disponiveis.contains(id)).map(|(id, _)| (*id).to_owned())
}

pub fn rotulo_editor(id: &str) -> &'static str {
    EDITORES.iter().find(|(k, _)| *k == id).map(|(_, n)| *n).unwrap_or("O que estiver instalado")
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrecoUso {
    pub modelo: String,
    pub entrada: f64,
    pub saida: f64,
    pub cache_leitura: Option<f64>,
    pub cache_escrita: Option<f64>,
}

#[cfg(test)]
pub fn edicao_de_preco_valida(anterior: &str, proximo: &str) -> bool {
    let ok = proximo.trim().is_empty()
        || proximo.trim().chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | 'e' | 'E' | '+' | '-'));
    if ok && proximo.chars().filter(|c| *c == 'e' || *c == 'E').count() <= 1 {
        let nucleo = proximo.trim().trim_start_matches(['+', '-']);
        if nucleo.is_empty() || !nucleo.starts_with(['e', 'E']) {
            return true;
        }
    }
    proximo.chars().count() < anterior.chars().count()
}

pub fn ler_preco(modelo: &str, entrada: &str, saida: &str, cache_leitura: &str, cache_escrita: &str) -> Option<PrecoUso> {
    let modelo = modelo.trim();
    if modelo.is_empty() {
        return None;
    }
    Some(PrecoUso {
        modelo: modelo.to_owned(),
        entrada: numero_obrigatorio(entrada)?,
        saida: numero_obrigatorio(saida)?,
        cache_leitura: numero_opcional(cache_leitura)?,
        cache_escrita: numero_opcional(cache_escrita)?,
    })
}

fn numero_obrigatorio(bruto: &str) -> Option<f64> {
    let raw = bruto.trim().replace(',', ".");
    if raw.is_empty() {
        return None;
    }
    let v: f64 = raw.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// Vazio omite o campo. Texto inválido invalida o formulário inteiro.
fn numero_opcional(bruto: &str) -> Option<Option<f64>> {
    let raw = bruto.trim().replace(',', ".");
    if raw.is_empty() {
        return Some(None);
    }
    let v: f64 = raw.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(Some(v))
}

pub fn chaves_travadas(json: &str) -> Vec<String> {
    let valor: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    let lista = valor.get("travadas").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut chaves: Vec<String> = lista.into_iter().filter_map(|v| v.as_str().map(|s| s.trim().to_owned())).filter(|s| !s.is_empty()).collect();
    chaves.sort();
    chaves.dedup();
    chaves
}

pub fn pode_alterar(travadas: &[String], chave: &str) -> bool {
    !travadas.iter().any(|t| t == chave)
}

pub fn proximo_id_de_gerador(base: &str, ocupados: &[&str]) -> String {
    if !ocupados.contains(&base) {
        return base.to_owned();
    }
    let mut n = 2;
    loop {
        let id = format!("{base}-{n}");
        if !ocupados.iter().any(|o| *o == id) {
            return id;
        }
        n += 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortaoMcpLocal {
    Desligado,
    Aberto,
}

/// Sem túnel nem login em nuvem: a chave local abre ou fecha o MCP.
pub fn portao_mcp_local(ligado: bool) -> PortaoMcpLocal {
    if ligado { PortaoMcpLocal::Aberto } else { PortaoMcpLocal::Desligado }
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservacaoThread {
    pub atencao: Option<String>,
    pub pedido: Option<String>,
    pub assentada: bool,
    pub concluida_em: Option<i64>,
    pub despertar_fundo: bool,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoAviso {
    Nada,
    Entrada,
    Conclusao,
    AdiarConclusao,
}

#[cfg(test)]
#[derive(Default)]
pub struct PortaoAvisos {
    tratados: BTreeMap<String, i64>,
    adiados: BTreeMap<String, i64>,
    vistos: BTreeMap<String, Vec<String>>,
}

#[cfg(test)]
impl PortaoAvisos {
    pub fn observar(
        &mut self,
        chave: &str,
        anterior: Option<&ObservacaoThread>,
        proxima: &ObservacaoThread,
        arquivada: bool,
        quieta: bool,
        adiada: bool,
    ) -> AcaoAviso {
        let calada = arquivada || quieta || adiada;
        if let Some(em) = self.adiados.get(chave).copied() {
            if Some(em) == proxima.concluida_em && !calada {
                return AcaoAviso::AdiarConclusao;
            }
            self.adiados.remove(chave);
        }
        if anterior.is_none() || calada {
            if let Some(em) = proxima.concluida_em {
                let ja = self.tratados.get(chave).copied().unwrap_or(i64::MIN);
                if em > ja {
                    self.tratados.insert(chave.to_owned(), em);
                }
            }
        }
        let fresca = self.entrada_nova(chave, proxima);
        if anterior.is_none() || arquivada {
            return AcaoAviso::Nada;
        }
        if fresca {
            return AcaoAviso::Entrada;
        }
        let Some(em) = proxima.concluida_em else { return AcaoAviso::Nada };
        if !proxima.assentada || em <= self.tratados.get(chave).copied().unwrap_or(i64::MIN) {
            return AcaoAviso::Nada;
        }
        if proxima.despertar_fundo {
            self.adiados.insert(chave.to_owned(), em);
            return AcaoAviso::AdiarConclusao;
        }
        self.tratados.insert(chave.to_owned(), em);
        AcaoAviso::Conclusao
    }

    pub fn soltar_adiado(&mut self, chave: &str) -> bool {
        let Some(em) = self.adiados.remove(chave) else { return false };
        self.tratados.insert(chave.to_owned(), em);
        true
    }

    fn entrada_nova(&mut self, chave: &str, proxima: &ObservacaoThread) -> bool {
        let Some(atencao) = proxima.atencao.as_deref() else {
            self.vistos.remove(chave);
            return false;
        };
        if proxima.pedido.is_none() {
            return true;
        }
        let vistos = self.vistos.entry(chave.to_owned()).or_default();
        if vistos.iter().any(|v| v == atencao) {
            return false;
        }
        vistos.push(atencao.to_owned());
        true
    }
}

/// Contagem de seletores de modelo abertos (`modelPickerVisibility`).
#[cfg(test)]
#[derive(Default)]
pub struct VisibilidadeDoSeletor {
    abertos: u32,
}

#[cfg(test)]
impl VisibilidadeDoSeletor {
    pub fn registrar(&mut self) {
        self.abertos = self.abertos.saturating_add(1);
    }
    pub fn soltar(&mut self) {
        self.abertos = self.abertos.saturating_sub(1);
    }
    pub fn aberto(&self) -> bool {
        self.abertos > 0
    }
}

pub fn aviso_de_conflito(outro: Option<&str>) -> Option<String> {
    outro.filter(|s| !s.is_empty()).map(|nome| format!("Esta tecla já é de “{nome}”."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busca_acha_idioma_e_ignora_vazio() {
        assert!(buscar("   ").is_empty());
        let achados = buscar("idioma");
        assert!(achados.iter().any(|i| i.id == "language"));
    }

    #[test]
    fn idioma_do_sistema_ingles_cai_em_en_e_o_resto_em_pt() {
        assert_eq!(resolver_idioma("system", "en-US"), "en");
        assert_eq!(resolver_idioma("system", "pt-BR"), "pt-BR");
        assert_eq!(resolver_idioma("en", "pt-BR"), "en");
        assert_eq!(resolver_idioma("pt-BR", "en-US"), "pt-BR");
    }

    #[test]
    fn som_nao_abre_a_central_e_o_aviso_dentro_do_app_e_a_parte() {
        assert_eq!(canais_do_aviso("sound", true), (false, true, true));
        assert_eq!(canais_do_aviso("notifications", false), (true, false, false));
        assert_eq!(canais_do_aviso("off", true), (false, false, true));
        assert_eq!(canais_do_aviso("notifications-and-sound", true), (true, true, true));
    }

    #[test]
    fn hora_12_e_24() {
        assert_eq!(formatar_hora(0, 5, "12-hour", false), "12:05 AM");
        assert_eq!(formatar_hora(15, 5, "12-hour", false), "3:05 PM");
        assert_eq!(formatar_hora(15, 5, "24-hour", true), "15:05");
        assert_eq!(formatar_hora(15, 5, "locale", true), "3:05 PM");
    }

    #[test]
    fn ordem_poe_favoritos_na_frente_e_respeita_a_lista() {
        let ids = vec!["c".into(), "a".into(), "b".into()];
        let ordem = vec!["b".into(), "a".into()];
        let fav = vec!["c".into()];
        assert_eq!(agrupar_ids(&ids, &ordem, &fav, true), vec!["c", "b", "a"]);
        assert_eq!(agrupar_ids(&ids, &ordem, &fav, false), vec!["b", "a", "c"]);
    }

    #[test]
    fn seletor_esconde_o_modelo_mas_nunca_o_escolhido() {
        let models = vec!["opus".to_string(), "sonnet".to_string()];
        let esconde_outro = modelos_visiveis(&models, |m| m.as_str(), &[], &[], &["sonnet".into()], "opus");
        assert_eq!(esconde_outro.iter().map(|m| m.as_str()).collect::<Vec<_>>(), vec!["opus"]);
        let mantem_escolhido = modelos_visiveis(&models, |m| m.as_str(), &[], &[], &["opus".into()], "opus");
        assert_eq!(mantem_escolhido.iter().map(|m| m.as_str()).collect::<Vec<_>>(), vec!["opus", "sonnet"]);
    }

    #[test]
    fn habilidade_do_provedor_prioriza_o_nome() {
        let itens = vec![
            Habilidade { nome: "revisar".into(), rotulo: "Revisar diff".into(), descricao: "olha o codigo".into(), invocavel: true },
            Habilidade { nome: "outra".into(), rotulo: "x".into(), descricao: "revisar depois".into(), invocavel: true },
            Habilidade { nome: "sumida".into(), rotulo: "revisar".into(), descricao: String::new(), invocavel: false },
        ];
        let achados = buscar_habilidades(&itens, "revisar", 10);
        assert_eq!(achados[0].nome, "revisar");
        assert!(achados.iter().all(|h| h.nome != "sumida"));
    }

    #[test]
    fn versao_anunciada_maior_pede_atualizacao() {
        assert!(atualizacao_disponivel("1.2.3", "1.3.0"));
        assert!(!atualizacao_disponivel("2.0.0", "1.9.9"));
        assert!(!atualizacao_disponivel("1.0", ""));
        assert_eq!(tom_do_provedor(&VistaProvedor { ligado: false, instalado: true, autenticado: true, driver: "claude", conta: "conta lida neste computador" }), TomProvedor::Desligado);
        assert_eq!(resumo_do_provedor(&VistaProvedor { ligado: true, instalado: false, autenticado: false, driver: "codex", conta: "nenhuma conta lida" }).0, "Não encontrado");
    }

    #[test]
    fn preco_aceita_virgula_e_rejeita_vazio() {
        assert!(edicao_de_preco_valida("1", "1,5"));
        assert!(ler_preco("", "1", "2", "", "").is_none());
        let p = ler_preco("opus", "1,5", "2", "", "0").unwrap();
        assert_eq!(p.entrada, 1.5);
        assert_eq!(p.cache_leitura, None);
        assert_eq!(p.cache_escrita, Some(0.0));
    }

    #[test]
    fn politica_trava_so_as_chaves_listadas() {
        let t = chaves_travadas(r#"{"travadas":["theme","theme"," idioma "]}"#);
        assert_eq!(t, vec!["idioma", "theme"]);
        assert!(!pode_alterar(&t, "theme"));
        assert!(pode_alterar(&t, "mcp"));
        assert!(chaves_travadas("nao-json").is_empty());
    }

    #[test]
    fn gerador_ganha_sufixo_quando_o_id_existe() {
        assert_eq!(proximo_id_de_gerador("claude", &["codex"]), "claude");
        assert_eq!(proximo_id_de_gerador("claude", &["claude", "claude-2"]), "claude-3");
    }

    #[test]
    fn aviso_de_thread_nao_repete_e_adia_despertar_de_fundo() {
        let mut p = PortaoAvisos::default();
        let ociosa = ObservacaoThread { atencao: None, pedido: None, assentada: false, concluida_em: None, despertar_fundo: false };
        assert_eq!(p.observar("t", None, &ociosa, false, false, false), AcaoAviso::Nada);
        let fim = ObservacaoThread { atencao: None, pedido: None, assentada: true, concluida_em: Some(10), despertar_fundo: false };
        assert_eq!(p.observar("t", Some(&ociosa), &fim, false, false, false), AcaoAviso::Conclusao);
        assert_eq!(p.observar("t", Some(&fim), &fim, false, false, false), AcaoAviso::Nada);
        let acorda = ObservacaoThread { concluida_em: Some(20), despertar_fundo: true, ..fim.clone() };
        assert_eq!(p.observar("t", Some(&fim), &acorda, false, false, false), AcaoAviso::AdiarConclusao);
        assert!(p.soltar_adiado("t"));
        let pede = ObservacaoThread { atencao: Some("aprova".into()), pedido: Some("1".into()), assentada: false, concluida_em: None, despertar_fundo: false };
        assert_eq!(p.observar("t", Some(&fim), &pede, false, false, false), AcaoAviso::Entrada);
        assert_eq!(p.observar("t", Some(&pede), &pede, false, false, false), AcaoAviso::Nada);
    }

    #[test]
    fn editor_preferido_so_vale_se_estiver_disponivel() {
        assert_eq!(editor_efetivo("zed", &["vscode", "zed"]).as_deref(), Some("zed"));
        assert_eq!(editor_efetivo("zed", &["notepad", "vscode"]).as_deref(), Some("vscode"));
        assert_eq!(editor_efetivo("", &[]), None);
    }

    #[test]
    fn seletor_de_modelo_abre_e_fecha() {
        let mut v = VisibilidadeDoSeletor::default();
        assert!(!v.aberto());
        v.registrar();
        v.registrar();
        v.soltar();
        assert!(v.aberto());
        v.soltar();
        assert!(!v.aberto());
    }

    #[test]
    fn agrupamento_desliga_para_separado_e_lembra_o_caminho() {
        assert_eq!(agrupamento_ao_ligar(false, "repository_path"), "separate");
        assert_eq!(agrupamento_ao_ligar(true, "repository_path"), "repository_path");
        assert_eq!(agrupamento_ao_ligar(true, "repository"), "repository");
    }
}
