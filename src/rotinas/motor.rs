//! O motor: a porta de entrada das rotinas. Guarda tudo em `rotinas.json`, confere o que venceu e entrega pedidos de
//! execução; quem roda o turno é a interface (executor fora da janela, sem console), que grava o desfecho no mesmo
//! arquivo. O motor nunca bloqueia: `tick` olha o disco no máximo uma vez por segundo e só relê quando o arquivo
//! muda ou algo vence.

use super::armazem::{self, Dados, Registro, Situacao};
use super::calendario::{MIN_MS, Quando};
use super::{Destino, Detalhe, EstadoExecucao, Execucao, Gatilho, Origem, PRAZO_PADRAO_MIN, Pedido, Rotina, cli_do_rotulo, conferencia, novo_id};
use crate::agenda::{self, Estado};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Intervalo mínimo entre duas olhadas no disco.
const OLHADA_MS: i64 = 1_000;
/// Mesmo sem nada marcado, o arquivo é relido a cada tanto (relógio acertado, horário de verão).
const REVISAO_MS: i64 = 10 * MIN_MS;
/// Arquivo vazio que cada motor vivo trava (compartilhado). O sistema solta a trava se o processo morrer.
const PRESENCA: &str = "rotinas.janela";

type Carimbo = Option<(SystemTime, u64)>;
type Fuso = Box<dyn Fn(i64) -> i64 + Send>;

pub struct Motor {
    pasta: PathBuf,
    arquivo: PathBuf,
    dados: Dados,
    rotinas: Vec<Rotina>,
    carimbo: Carimbo,
    fuso: Fuso,
    olhada_ms: Option<i64>,
    proxima_conferencia_ms: i64,
    ao_abrir: bool,
    pedidos: Vec<Pedido>,
    cancelamentos: Vec<Execucao>,
    perdidas_na_abertura: Vec<Execucao>,
    /// Nenhum outro motor estava vivo na pasta ao abrir: o que ficou em aberto é de uma queda.
    abriu_sozinho: bool,
    /// A trava de presença, segurada enquanto o motor vive.
    _presenca: Option<File>,
    /// Quantas vezes o arquivo foi relido (os testes conferem que a conferência ociosa não relê).
    pub(crate) leituras: u64,
}

fn carimbo(path: &Path) -> Carimbo {
    std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

fn agora() -> i64 {
    crate::threads::now_ms() as i64
}

fn arquivo_de_presenca(pasta: &Path) -> Option<File> {
    File::options().create(true).truncate(false).read(true).write(true).open(pasta.join(PRESENCA)).ok()
}

/// A trava exclusiva só falha com `WouldBlock` quando outro motor está vivo. Outro erro (disco sem travas) não conta.
fn ninguem_mais(presenca: &File) -> bool {
    !matches!(presenca.try_lock(), Err(TryLockError::WouldBlock))
}

/// Há uma janela viva usando esta pasta. Diferente do carimbo `agenda-vivo`, não envelhece na suspensão.
pub fn ha_janela_aberta(pasta: &Path) -> bool {
    arquivo_de_presenca(pasta).is_some_and(|f| !ninguem_mais(&f))
}

fn prazo_ms(r: &Rotina) -> i64 {
    let minutos = if r.opcoes.prazo_min == 0 { PRAZO_PADRAO_MIN } else { r.opcoes.prazo_min };
    minutos as i64 * MIN_MS
}

fn passou_do_prazo(dados: &Dados, e: &Execucao, agora_ms: i64) -> bool {
    e.estado == EstadoExecucao::Rodando && dados.registro(&e.rotina_id).is_some_and(|r| agora_ms - e.inicio_ms > prazo_ms(&r.rotina))
}

/// Confere o que a pessoa preencheu e completa o que dá para completar.
fn validar(r: &mut Rotina) -> Result<(), String> {
    r.instrucoes = r.instrucoes.trim().to_owned();
    r.nome = r.nome.trim().to_owned();
    if r.instrucoes.is_empty() {
        return Err("Escreva a instrução que vai rodar.".into());
    }
    if r.nome.is_empty() {
        r.nome = r.instrucoes.lines().next().unwrap_or("").chars().take(60).collect();
    }
    match &mut r.gatilho {
        Gatilho::Intervalo { minutos: 0 } => return Err("O intervalo mínimo é de 1 minuto.".into()),
        Gatilho::Diario { hora, minuto, dias } => {
            if *hora > 23 || *minuto > 59 {
                return Err("Horário inválido.".into());
            }
            if !dias.iter().any(|d| *d) {
                return Err("Marque pelo menos um dia da semana.".into());
            }
        }
        Gatilho::Cron { expressao } => *expressao = super::cron::Cron::parse(expressao)?.canonical(),
        _ => {}
    }
    let cli = r.agente.cli.as_str();
    if !(matches!(cli, "" | "claude" | "codex" | "grok") || cli_do_rotulo(&r.opcoes.cli_rotulo) == cli) {
        return Err("Escolha Claude Code, Codex ou Grok.".into());
    }
    r.projeto = r.projeto.take().filter(|p| !p.trim().is_empty());
    if !matches!(r.destino, Destino::Thread(_)) && r.projeto.is_none() && r.opcoes.projeto_nome.is_empty() && r.opcoes.thread_base.is_empty() {
        return Err("Escolha a pasta do projeto.".into());
    }
    Ok(())
}

/// Registra ou apaga a tarefa do Agendador do Windows, fora da thread de quem chamou.
fn sincronizar_windows(registro: Registro, apagar: bool) {
    if cfg!(test) {
        return;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let _ = std::thread::Builder::new().name("rotinas-windows".into()).spawn(move || {
        if apagar {
            agenda::remove_windows_task(&registro.rotina.id);
        } else if let Err(erro) = agenda::sync_windows_task(&super::ponte::para_visao(&registro, []), &exe) {
            eprintln!("rotinas: {erro}");
        }
    });
}

impl Motor {
    /// Lê do disco. Na primeira vez, migra a `agenda.json` (que fica como está). O que estava rodando quando o app
    /// fechou vira "perdida", a não ser que outra janela esteja viva na mesma pasta: aí a execução é dela.
    pub fn abrir(pasta_dados: &Path) -> Self {
        Self::abrir_com(pasta_dados, Box::new(crate::automacoes::fuso::offset_at), agora())
    }

    /// Como [`Motor::abrir`], com o fuso e a hora escolhidos (testes).
    pub(crate) fn abrir_com(pasta_dados: &Path, fuso: Fuso, agora_ms: i64) -> Self {
        let arquivo = pasta_dados.join(armazem::ARQUIVO);
        let mut motor = Self {
            pasta: pasta_dados.to_owned(),
            arquivo,
            dados: Dados::default(),
            rotinas: Vec::new(),
            carimbo: None,
            fuso,
            olhada_ms: None,
            proxima_conferencia_ms: i64::MIN,
            ao_abrir: true,
            pedidos: Vec::new(),
            cancelamentos: Vec::new(),
            perdidas_na_abertura: Vec::new(),
            abriu_sozinho: true,
            _presenca: None,
            leituras: 0,
        };
        let presenca = arquivo_de_presenca(pasta_dados);
        motor.abriu_sozinho = presenca.as_ref().is_none_or(ninguem_mais);
        motor.recarregar();
        if motor.abriu_sozinho {
            motor.recuperar(agora_ms);
        }
        if let Some(arquivo) = &presenca {
            if motor.abriu_sozinho {
                let _ = arquivo.unlock();
            }
            // Espera, no máximo, a recuperação de quem está abrindo ao mesmo tempo.
            let _ = arquivo.lock_shared();
        }
        motor._presenca = presenca;
        motor
    }

    /// Falso quando outra janela já estava viva na pasta: as execuções em aberto são dela.
    pub fn abriu_sozinho(&self) -> bool {
        self.abriu_sozinho
    }

    /// Depois de uma queda: execução que estava rodando (ou que nunca chegou a uma thread) vira "perdida".
    fn recuperar(&mut self, agora_ms: i64) {
        if !self.arquivo.exists() {
            return;
        }
        let perdidas = self.mudar(|d| {
            let mut perdidas = Vec::new();
            for e in &mut d.execucoes {
                if e.estado == EstadoExecucao::Rodando || (e.estado == EstadoExecucao::NaFila && e.thread_id.is_none()) {
                    e.estado = EstadoExecucao::Perdida;
                    e.detalhe = Detalhe::Interrompida;
                    e.fim_ms = Some(agora_ms);
                    e.erro = Some("O Rizoma fechou antes do fim do turno.".into());
                    perdidas.push(e.clone());
                }
            }
            for r in &mut d.rotinas {
                if r.situacao.ultimo_estado == Estado::Running {
                    r.situacao.ultimo_estado = Estado::Failed;
                    r.situacao.ultimo_erro = agenda::INTERRUPTED_ERROR.into();
                    r.situacao.vezes = r.situacao.vezes.saturating_add(1);
                }
            }
            perdidas
        });
        self.perdidas_na_abertura = perdidas.unwrap_or_default();
    }

    fn guardar_cache(&mut self, dados: Dados) {
        self.rotinas = dados.rotinas.iter().map(|r| r.rotina.clone()).collect();
        self.dados = dados;
    }

    /// Primeira vez: copia a `agenda.json`. Sem conseguir lê-la, nada é gravado e a próxima releitura tenta de novo.
    fn migrar(&self) {
        let antigo = self.pasta.join(armazem::ARQUIVO_ANTIGO);
        if !self.arquivo.exists()
            && antigo.exists()
            && armazem::erro_de_leitura(&antigo).is_none()
            && let Ok(dados) = armazem::ler(&antigo)
        {
            let _ = armazem::gravar(&self.arquivo, &dados);
        }
    }

    /// Relê o arquivo se ele mudou por fora (a tela atual grava nele). Verdadeiro se releu.
    fn recarregar(&mut self) -> bool {
        self.migrar();
        let atual = carimbo(&self.arquivo);
        if atual == self.carimbo {
            return false;
        }
        // Sem conseguir ler, a lista fica como estava e o carimbo continua por ler.
        let Ok(dados) = armazem::ler_e_arrumar(&self.arquivo) else { return false };
        self.carimbo = atual;
        self.leituras += 1;
        self.guardar_cache(dados);
        true
    }

    /// Altera partindo do disco, sob a trava, e atualiza o que está na memória.
    fn mudar<R>(&mut self, f: impl FnOnce(&mut Dados) -> R) -> Result<R, String> {
        let (resultado, dados) = armazem::atualizar(&self.arquivo, |d| {
            let r = f(d);
            (r, d.clone())
        })
        .map_err(|e| format!("Não consegui gravar as rotinas: {e}"))?;
        self.carimbo = carimbo(&self.arquivo);
        self.leituras += 1;
        self.guardar_cache(dados);
        // O que acabou de mudar pode adiantar trabalho.
        self.proxima_conferencia_ms = i64::MIN;
        Ok(resultado)
    }

    /// A pasta de dados do motor.
    pub fn pasta(&self) -> &Path {
        &self.pasta
    }

    pub fn rotinas(&self) -> &[Rotina] {
        &self.rotinas
    }

    /// Último horário tratado, estado e erro da última execução, e quantas já rodaram.
    pub fn situacao(&self, id: &str) -> Option<&Situacao> {
        self.dados.registro(id).map(|r| &r.situacao)
    }

    /// Cria (id vazio) ou altera uma rotina. Mudar o gatilho ou ligar recomeça a contagem a partir de agora.
    pub fn salvar(&mut self, r: Rotina) -> Result<(), String> {
        self.salvar_em(r, agora())
    }

    pub(crate) fn salvar_em(&mut self, mut r: Rotina, agora_ms: i64) -> Result<(), String> {
        validar(&mut r)?;
        self.recarregar();
        if r.id.is_empty() {
            r.id = novo_id('a', agora_ms);
        }
        let antes = self.dados.registro(&r.id).cloned();
        let agenda_mudou = antes.as_ref().is_none_or(|a| a.rotina.gatilho != r.gatilho || (r.ativa && !a.rotina.ativa));
        if let Gatilho::Unica { quando_ms } = r.gatilho
            && r.ativa
            && agenda_mudou
            && quando_ms <= agora_ms
        {
            return Err(agenda::PAST_ONCE_ERROR.into());
        }
        r.criada_ms = antes.as_ref().map(|a| a.rotina.criada_ms).filter(|c| *c > 0).unwrap_or(agora_ms);
        r.atualizada_ms = agora_ms;
        let novo = self.mudar(|d| {
            let mut situacao = d.registro(&r.id).map(|a| a.situacao.clone()).unwrap_or_default();
            if agenda_mudou {
                situacao.ultimo_ms = agora_ms;
            }
            let novo = Registro { rotina: r, situacao };
            match d.registro_mut(&novo.rotina.id) {
                Some(r) => *r = novo.clone(),
                None => d.rotinas.push(novo.clone()),
            }
            novo
        })?;
        let usava_windows = antes.is_some_and(|a| a.rotina.opcoes.com_app_fechado);
        if novo.rotina.opcoes.com_app_fechado || usava_windows {
            sincronizar_windows(novo, false);
        }
        Ok(())
    }

    /// Apaga a rotina e o histórico dela (a thread fica). Execuções abertas são canceladas.
    pub fn apagar(&mut self, id: &str) -> Result<(), String> {
        let (registro, abertas) = self.mudar(|d| {
            let i = d.rotinas.iter().position(|r| r.rotina.id == id)?;
            let registro = d.rotinas.remove(i);
            let abertas: Vec<Execucao> = d.execucoes.iter().filter(|e| e.rotina_id == id && e.estado.aberta()).cloned().collect();
            d.execucoes.retain(|e| e.rotina_id != id);
            Some((registro, abertas))
        })?
        .ok_or(crate::automacoes::rascunho::ERRO_NAO_EXISTE)?;
        self.pedidos.retain(|p| p.rotina_id != id);
        self.cancelamentos.extend(abertas);
        if registro.rotina.opcoes.com_app_fechado {
            sincronizar_windows(registro, true);
        }
        Ok(())
    }

    pub fn ativar(&mut self, id: &str, ativa: bool) -> Result<(), String> {
        self.recarregar();
        let Some(mut r) = self.dados.registro(id).map(|r| r.rotina.clone()) else { return Err(crate::automacoes::rascunho::ERRO_NAO_EXISTE.into()) };
        if r.ativa == ativa {
            return Ok(());
        }
        let agora_ms = agora();
        if let Gatilho::Unica { quando_ms } = r.gatilho
            && ativa
            && quando_ms <= agora_ms
        {
            return Err(agenda::PAST_ONCE_ERROR.into());
        }
        r.ativa = ativa;
        r.atualizada_ms = agora_ms;
        let windows = r.opcoes.com_app_fechado;
        let novo = self.mudar(|d| {
            let registro = d.registro_mut(id)?;
            registro.rotina = r;
            if ativa {
                registro.situacao.ultimo_ms = agora_ms;
            }
            Some(registro.clone())
        })?;
        if windows && let Some(novo) = novo {
            sincronizar_windows(novo, false);
        }
        Ok(())
    }

    /// Cria uma execução agora (vale com a rotina pausada). O pedido sai em [`Motor::pedidos`].
    pub fn rodar_agora(&mut self, id: &str) -> Result<String, String> {
        self.recarregar();
        let Some(registro) = self.dados.registro(id) else { return Err(crate::automacoes::rascunho::ERRO_NAO_EXISTE.into()) };
        if registro.rotina.instrucoes.trim().is_empty() {
            return Err("Escreva a instrução que vai rodar.".into());
        }
        if registro.situacao.ultimo_estado == Estado::Running || self.dados.execucoes.iter().any(|e| e.rotina_id == id && e.estado.aberta()) {
            return Err(crate::automacoes::rascunho::ERRO_JA_RODANDO.into());
        }
        let agora_ms = agora();
        let execucao = Execucao { id: novo_id('x', agora_ms), rotina_id: id.to_owned(), inicio_ms: agora_ms, origem: Origem::Manual, ..Default::default() };
        let (execucao_id, rotina_id) = (execucao.id.clone(), execucao.rotina_id.clone());
        self.mudar(|d| d.registrar(execucao))?;
        self.pedidos.push(Pedido { execucao_id: execucao_id.clone(), rotina_id, origem: Origem::Manual });
        Ok(execucao_id)
    }

    /// Cancela uma execução aberta. A interface para o turno ([`Motor::cancelamentos`]).
    pub fn cancelar(&mut self, execucao_id: &str) -> Result<(), String> {
        let agora_ms = agora();
        let cancelada = self
            .mudar(|d| {
                let e = d.execucoes.iter_mut().find(|e| e.id == execucao_id && e.estado.aberta())?;
                e.estado = EstadoExecucao::Cancelada;
                e.fim_ms = Some(agora_ms);
                e.erro = Some("A execução foi cancelada.".into());
                let e = e.clone();
                if let Some(r) = d.registro_mut(&e.rotina_id)
                    && r.situacao.ultimo_estado == Estado::Running
                {
                    r.situacao.ultimo_estado = Estado::Failed;
                    r.situacao.ultimo_erro = "A execução foi cancelada.".into();
                }
                Some(e)
            })?
            .ok_or("Essa execução já terminou.")?;
        self.pedidos.retain(|p| p.execucao_id != execucao_id);
        self.cancelamentos.push(cancelada);
        Ok(())
    }

    /// As execuções (de uma rotina ou de todas), mais recentes primeiro.
    pub fn execucoes(&self, rotina_id: Option<&str>, limite: usize) -> Vec<Execucao> {
        let mut lista: Vec<&Execucao> = self.dados.execucoes.iter().rev().filter(|e| rotina_id.is_none_or(|id| e.rotina_id == id)).collect();
        lista.sort_by_key(|e| std::cmp::Reverse(e.inicio_ms));
        lista.into_iter().take(limite).cloned().collect()
    }

    /// A próxima execução prevista. `None` pausada, manual, "ao abrir" ou data única já tratada.
    pub fn proxima(&self, id: &str, agora_ms: i64) -> Option<i64> {
        let r = self.dados.registro(id).filter(|r| r.rotina.ativa)?;
        Quando::de(&r.rotina.gatilho, &r.rotina.opcoes, r.situacao.ultimo_ms).proxima_no_fuso(agora_ms, &self.fuso)
    }

    /// Dispara o que venceu e devolve os ids das execuções criadas. Barato: chame a cada quadro ou a cada segundo.
    pub fn tick(&mut self, agora_ms: i64) -> Vec<String> {
        if self.olhada_ms.is_some_and(|o| (0..OLHADA_MS).contains(&(agora_ms - o))) {
            return Vec::new();
        }
        self.olhada_ms = Some(agora_ms);
        let mudou = self.recarregar();
        let windows = self.pasta.join(agenda::PENDING).exists();
        let vencido = self.dados.execucoes.iter().any(|e| passou_do_prazo(&self.dados, e, agora_ms));
        if !(mudou || windows || vencido || self.ao_abrir || agora_ms >= self.proxima_conferencia_ms) {
            return Vec::new();
        }
        let pendentes = agenda::take_pending(&self.pasta);
        let ao_abrir = std::mem::take(&mut self.ao_abrir);
        if !self.arquivo.exists() {
            self.proxima_conferencia_ms = agora_ms + REVISAO_MS;
            return Vec::new();
        }
        let offset = (self.fuso)(agora_ms);
        let resultado = self.mudar(|d| {
            let mut novos = Vec::new();
            for (rotina_id, origem) in conferencia::conferir(d, &pendentes, agora_ms, offset, ao_abrir) {
                let execucao = Execucao { id: novo_id('x', agora_ms), rotina_id: rotina_id.clone(), inicio_ms: agora_ms, origem, ..Default::default() };
                novos.push(Pedido { execucao_id: execucao.id.clone(), rotina_id, origem });
                d.registrar(execucao);
            }
            let estouradas: Vec<String> = d.execucoes.iter().filter(|e| passou_do_prazo(d, e, agora_ms)).map(|e| e.id.clone()).collect();
            let mut paradas = Vec::new();
            for id in estouradas {
                let Some(e) = d.execucoes.iter_mut().find(|e| e.id == id) else { continue };
                e.estado = EstadoExecucao::Falhou;
                e.fim_ms = Some(agora_ms);
                e.erro = Some("A execução passou do prazo e foi parada.".into());
                let e = e.clone();
                if let Some(r) = d.registro_mut(&e.rotina_id) {
                    r.situacao.ultimo_estado = Estado::Failed;
                    r.situacao.ultimo_erro = "A execução passou do prazo e foi parada.".into();
                }
                paradas.push(e);
            }
            (novos, paradas)
        });
        let Ok((novos, paradas)) = resultado else {
            // Nada foi gravado: o disparo pendente e a abertura do app ficam para a próxima passada.
            for id in &pendentes {
                let _ = agenda::mark_pending(&self.pasta, id);
            }
            self.ao_abrir = ao_abrir;
            self.proxima_conferencia_ms = agora_ms + 5_000;
            return Vec::new();
        };
        let ids = novos.iter().map(|p| p.execucao_id.clone()).collect();
        self.pedidos.extend(novos);
        self.cancelamentos.extend(paradas);
        let proxima = self
            .dados
            .rotinas
            .iter()
            .filter(|r| r.rotina.ativa)
            .filter_map(|r| Quando::de(&r.rotina.gatilho, &r.rotina.opcoes, r.situacao.ultimo_ms).proxima(agora_ms, offset))
            .min()
            .unwrap_or(i64::MAX);
        // Um horário já vencido que não saiu (rotina ainda começando) é revisto em 5 s.
        self.proxima_conferencia_ms = if proxima > agora_ms { proxima.min(agora_ms + REVISAO_MS) } else { agora_ms + 5_000 };
        ids
    }

    /// Os pedidos de execução ainda não retirados (de `tick` e `rodar_agora`).
    pub fn pedidos(&mut self) -> Vec<Pedido> {
        std::mem::take(&mut self.pedidos)
    }

    /// Execuções que a interface precisa parar (canceladas, apagadas ou fora do prazo).
    pub fn cancelamentos(&mut self) -> Vec<Execucao> {
        std::mem::take(&mut self.cancelamentos)
    }

    /// O que a abertura marcou como perdido: se a thread ainda existe, a interface volta a acompanhar.
    pub fn perdidas_na_abertura(&mut self) -> Vec<Execucao> {
        std::mem::take(&mut self.perdidas_na_abertura)
    }
}
