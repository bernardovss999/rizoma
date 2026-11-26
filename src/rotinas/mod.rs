//! Rotinas do Rizoma: o lugar único de fazer um agente (um CLI instalado) trabalhar sozinho num projeto, em hora
//! marcada ou por gatilho. Motor próprio do Rizoma.
//!
//! - [`Motor`] é a porta de entrada: guarda as rotinas e o histórico em `rotinas.json` (gravação atômica), confere
//!   o que venceu em [`Motor::tick`] e entrega [`Pedido`]s para a interface rodar pelo caminho normal de um turno
//!   (executor fora da janela, sem console, com a resposta numa thread). A interface devolve o desfecho.
//! - `calendario`: quando uma rotina vence e quando é a próxima (fuso local, horário de verão, atrasos).
//! - `cron`: cron de 5 campos (parte da tela atual de tarefas agendadas).
//! - `armazem`: o arquivo, a trava entre quem grava, cópia do arquivo ilegível.
//! - `ponte`: a visão antiga (`agenda::Agendado`) da tela atual e a migração da `agenda.json`.
//! - `conferencia`: uma passada que marca o que venceu e o que se perdeu, sem rajada.

// O contrato é o que a tela de bots e automações usa; nem tudo é chamado pela janela de hoje.
#![allow(dead_code)]

pub mod armazem;
pub mod calendario;
mod conferencia;
pub mod cron;
mod motor;
pub(crate) mod ponte;

#[cfg(test)]
pub(crate) use conferencia::conferir;
pub use motor::{Motor, ha_janela_aberta};

use serde::{Deserialize, Serialize};

/// Uma instrução permanente para um agente.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rotina {
    /// Vazio numa rotina nova: [`Motor::salvar`] escolhe um.
    pub id: String,
    pub nome: String,
    pub ativa: bool,
    pub agente: Agente,
    /// Pasta de trabalho.
    pub projeto: Option<String>,
    pub instrucoes: String,
    pub gatilho: Gatilho,
    pub destino: Destino,
    pub criada_ms: i64,
    pub atualizada_ms: i64,
    /// Ajustes finos (todos com padrão): `..Default::default()` num literal.
    pub opcoes: Opcoes,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agente {
    /// `"claude"`, `"codex"` ou `"grok"`. Vazio = o agente do projeto ou da thread (tarefas antigas).
    pub cli: String,
    pub modelo: Option<String>,
    pub esforco: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Gatilho {
    #[default]
    Manual,
    Intervalo { minutos: u32 },
    /// `dias`: domingo a sábado.
    Diario { hora: u8, minuto: u8, dias: [bool; 7] },
    Unica { quando_ms: i64 },
    AoAbrirApp,
    /// Cron de 5 campos (`minuto hora dia mês dia-da-semana`), da tela de tarefas agendadas.
    Cron { expressao: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "thread", rename_all = "snake_case")]
pub enum Destino {
    #[default]
    ThreadNova,
    Thread(String),
    /// O resultado vira uma nota na memória do projeto; a thread da execução fica arquivada.
    Memoria,
}

/// Ajustes que não aparecem no contrato principal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opcoes {
    /// Projeto do Rizoma (nome na lista). Vazio = o nome da pasta.
    pub projeto_nome: String,
    /// Rótulo exato do CLI (ex.: "Codex CLI"). Vale enquanto combinar com `agente.cli`.
    pub cli_rotulo: String,
    /// Com thread nova: a thread de onde copiar agente, pasta e acesso (tarefas antigas).
    pub thread_base: String,
    /// Uma thread só: a primeira execução liga a thread criada ao destino.
    pub fixar_conversa: bool,
    /// Cada execução numa sessão nova do agente.
    pub sessao_nova: bool,
    /// Thread nova numa worktree nova.
    pub worktree: bool,
    /// Checkout específico para a thread nova.
    pub checkout: String,
    /// Worktree nova: branch base (vazio = automática) e se parte do remoto.
    pub branch_base: String,
    pub do_remoto: bool,
    /// Horário perdido com o app fechado roda uma vez ao abrir (até 12 h de atraso; a data única, sempre).
    pub recuperar: bool,
    /// Também no Agendador do Windows (abre o app para rodar).
    pub com_app_fechado: bool,
    /// Intervalo exato em ms quando não é um número inteiro de minutos (0 = usar o gatilho).
    pub intervalo_ms: i64,
    /// Hora e minuto guardados pelos gatilhos sem horário (cron, intervalo, data única).
    pub hora: u8,
    pub minuto: u8,
    /// Prazo de uma execução em minutos (0 = [`PRAZO_PADRAO_MIN`]).
    pub prazo_min: u32,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self {
            projeto_nome: String::new(),
            cli_rotulo: String::new(),
            thread_base: String::new(),
            fixar_conversa: false,
            sessao_nova: false,
            worktree: false,
            checkout: String::new(),
            branch_base: String::new(),
            do_remoto: true,
            recuperar: false,
            com_app_fechado: false,
            intervalo_ms: 0,
            hora: 0,
            minuto: 0,
            prazo_min: 0,
        }
    }
}

pub const PRAZO_PADRAO_MIN: u32 = 120;
/// Execuções guardadas por rotina.
pub const HISTORICO: usize = 50;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoExecucao {
    #[default]
    NaFila,
    Rodando,
    Concluida,
    Falhou,
    Cancelada,
    /// O app estava fechado na hora (ou fechou no meio).
    Perdida,
}

impl EstadoExecucao {
    pub fn aberta(self) -> bool {
        matches!(self, EstadoExecucao::NaFila | EstadoExecucao::Rodando)
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            EstadoExecucao::NaFila => "Na fila",
            EstadoExecucao::Rodando => "Rodando",
            EstadoExecucao::Concluida => "Concluída",
            EstadoExecucao::Falhou => "Falhou",
            EstadoExecucao::Cancelada => "Cancelada",
            EstadoExecucao::Perdida => "Perdida",
        }
    }
}

/// O que disparou a execução.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origem {
    #[default]
    Agenda,
    /// "Executar agora".
    Manual,
    /// Horário perdido recuperado ao abrir o app.
    Recuperada,
    /// Pendente deixado pelo Agendador do Windows.
    Windows,
    /// Gatilho "ao abrir o Rizoma".
    AoAbrir,
}

impl Origem {
    pub fn label(self) -> &'static str {
        match self {
            Origem::Agenda => "no horário",
            Origem::Manual => "executada agora",
            Origem::Recuperada => "recuperada ao abrir",
            Origem::Windows => "pelo Agendador do Windows",
            Origem::AoAbrir => "ao abrir o Rizoma",
        }
    }
}

/// Distinção fina de uma execução encerrada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Detalhe {
    #[default]
    Nenhum,
    /// A ocorrência foi pulada (a anterior ainda estava aberta ou as rotinas estavam desligadas).
    Pulada,
    /// O app fechou (ou o turno parou) no meio.
    Interrompida,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Execucao {
    pub id: String,
    pub rotina_id: String,
    pub inicio_ms: i64,
    pub fim_ms: Option<i64>,
    pub estado: EstadoExecucao,
    /// Trecho da resposta do agente.
    pub resumo: String,
    pub thread_id: Option<String>,
    pub erro: Option<String>,
    pub origem: Origem,
    pub detalhe: Detalhe,
}

/// Uma execução que a interface precisa rodar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pedido {
    pub execucao_id: String,
    pub rotina_id: String,
    pub origem: Origem,
}

/// Um identificador novo (prefixo, hora em ms, processo e sequência).
pub(crate) fn novo_id(prefixo: char, agora_ms: i64) -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{prefixo}{agora_ms}-{}-{n}", std::process::id())
}

/// "Claude Code" → `claude`; vazio ou CLI fora do contrato → o próprio rótulo em minúsculas.
pub fn cli_do_rotulo(rotulo: &str) -> String {
    let r = rotulo.to_lowercase();
    for id in ["claude", "codex", "grok"] {
        if r.contains(id) {
            return id.into();
        }
    }
    r
}

/// O rótulo do CLI no app (`harness::catalog`).
pub fn rotulo_do_cli(cli: &str) -> String {
    match cli {
        "claude" => "Claude Code".into(),
        "codex" => "Codex CLI".into(),
        "grok" => "Grok CLI".into(),
        outro => outro.into(),
    }
}

const DIAS: [&str; 7] = ["dom.", "seg.", "ter.", "qua.", "qui.", "sex.", "sáb."];

/// "Dias úteis às 08:00", "A cada 2 h", "Seg. e qua. às 09:30", "Manual", "Ao abrir o Rizoma".
pub fn descrever_gatilho(g: &Gatilho) -> String {
    descrever_no_fuso(g, &crate::automacoes::fuso::offset_at)
}

pub(crate) fn descrever_no_fuso(g: &Gatilho, fuso: &dyn Fn(i64) -> i64) -> String {
    match g {
        Gatilho::Manual => "Manual".into(),
        Gatilho::AoAbrirApp => "Ao abrir o Rizoma".into(),
        Gatilho::Intervalo { minutos } => match minutos {
            m if *m >= 1440 && m % 1440 == 0 && *m > 1440 => format!("A cada {} dias", m / 1440),
            m if *m >= 60 && m % 60 == 0 => format!("A cada {} h", m / 60),
            m if *m > 60 => format!("A cada {} h {:02}", m / 60, m % 60),
            m => format!("A cada {m} min"),
        },
        Gatilho::Diario { hora, minuto, dias } => {
            let as_ = format!("às {hora:02}:{minuto:02}");
            // Segunda primeiro, domingo por último.
            let marcados: Vec<usize> = [1, 2, 3, 4, 5, 6, 0].into_iter().filter(|d| dias[*d]).collect();
            match marcados.as_slice() {
                [] => "Nenhum dia marcado".into(),
                m if m.len() == 7 => format!("Todo dia {as_}"),
                [1, 2, 3, 4, 5] => format!("Dias úteis {as_}"),
                [6, 0] => format!("Fins de semana {as_}"),
                m => {
                    let nomes: Vec<&str> = m.iter().map(|d| DIAS[*d]).collect();
                    let (ultimo, antes) = nomes.split_last().unwrap_or((&"", &[]));
                    let lista = if antes.is_empty() { (*ultimo).to_owned() } else { format!("{} e {ultimo}", antes.join(", ")) };
                    let mut letras = lista.chars();
                    let primeira: String = letras.next().into_iter().flat_map(char::to_uppercase).collect();
                    format!("{primeira}{} {as_}", letras.as_str())
                }
            }
        }
        Gatilho::Unica { quando_ms } => {
            let (a, m, d, h, min) = calendario::civil(quando_ms + fuso(*quando_ms) * 1000);
            format!("Uma vez em {d:02}/{m:02}/{a} às {h:02}:{min:02}")
        }
        Gatilho::Cron { expressao } => match cron::Cron::parse(expressao) {
            Ok(c) => format!("Cron {}", c.canonical()),
            Err(_) => format!("Cron inválido: {expressao}"),
        },
    }
}

/// Rotinas prontas para começar (a pessoa escolhe a pasta e salva).
pub fn modelos() -> Vec<Rotina> {
    let rotina = |nome: &str, gatilho: Gatilho, instrucoes: &str| Rotina {
        nome: nome.into(),
        ativa: true,
        agente: Agente { cli: "claude".into(), modelo: None, esforco: None },
        instrucoes: instrucoes.into(),
        gatilho,
        destino: Destino::ThreadNova,
        ..Default::default()
    };
    // Os mesmos modelos da tela de tarefas agendadas, mais os gatilhos que só o motor tem.
    let mut lista: Vec<Rotina> = crate::agenda::MODELOS
        .iter()
        .map(|m| {
            let mut tarefa = crate::agenda::Agendado::default();
            m.apply(&mut tarefa);
            rotina(m.name, ponte::gatilho_de(&tarefa), m.prompt)
        })
        .collect();
    lista.push(rotina(
        "Onde parei",
        Gatilho::AoAbrirApp,
        "Olhe o estado do repositório (mudanças não commitadas, branches e commits recentes) e resuma em poucas linhas onde o trabalho parou e o próximo passo. Não altere arquivos.",
    ));
    lista
}

#[cfg(test)]
mod testes;
