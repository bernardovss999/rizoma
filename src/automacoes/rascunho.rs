//! A lógica do editor de tarefa agendada, sem interface: destino (ligar, desligar e trocar de conversa), projeto,
//! data única pelo horário de parede (com horário pulado ou repetido), branch base automática, modelo padrão, o
//! projeto de uma tarefa nova e a validação do envio.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/scheduledTasksSettings.logic.ts`,
//! `apps/web/src/components/settings/ScheduledTasksSettings.tsx` (`submit`) e
//! `packages/client-runtime/src/scheduledTaskWorktree.ts`.

use crate::agenda::{Agendado, Espaco, ModoConversa};

/// `moveDraftToThread`: liga a tarefa à conversa e ao projeto dela. O modo conversa nova vira "continuar".
pub fn mover_para_conversa(a: &mut Agendado, conversa: &str, projeto: &str) {
    a.thread = conversa.to_owned();
    a.project = projeto.to_owned();
    if a.modo() == ModoConversa::NovaConversa {
        a.set_modo(ModoConversa::Continuar);
    }
}

/// `unbindDraftFromThread`: deixa a conversa e mantém o modo. Saindo do checkout compartilhado, a conversa nova
/// vai para uma worktree nova a partir do remoto (como o MCP do T3).
pub fn desligar_conversa(a: &mut Agendado) {
    if a.thread.is_empty() {
        return;
    }
    a.thread.clear();
    if a.espaco() == Espaco::Raiz {
        a.set_espaco(Espaco::Worktree, "");
        a.from_origin = true;
    }
}

/// `changeDraftProject`: outro projeto desliga a conversa (ela pertence ao projeto antigo).
pub fn trocar_projeto(a: &mut Agendado, projeto: &str) {
    if projeto == a.project {
        return;
    }
    desligar_conversa(a);
    a.project = projeto.to_owned();
}

/// A troca de modo no seletor do destino: "conversa nova" desliga a conversa.
pub fn trocar_modo(a: &mut Agendado, modo: ModoConversa) {
    if modo == ModoConversa::NovaConversa {
        desligar_conversa(a);
    }
    a.set_modo(modo);
}

/// Uma conversa candidata a destino.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidata {
    pub id: String,
    pub title: String,
    pub project: String,
    pub archived: bool,
    /// Subagentes e conversas laterais moram dentro da conversa-mãe (`isListedThreadLineage`).
    pub listed: bool,
    pub updated: String,
}

/// `scheduledTaskDestinationThreads`: as conversas para onde a tarefa pode ir. A atual fica de fora (o seletor
/// sempre a mostra); arquivadas, de outro projeto e fora da lista também. Mais recentes primeiro.
pub fn conversas_destino<'a>(conversas: &'a [Candidata], projeto: &str, atual: Option<&str>, busca: &str) -> Vec<&'a Candidata> {
    let busca = busca.trim().to_lowercase();
    let mut out: Vec<&Candidata> = conversas
        .iter()
        .filter(|c| c.project == projeto && Some(c.id.as_str()) != atual && !c.archived && c.listed && c.title.to_lowercase().contains(&busca))
        .collect();
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    out
}

/// Um projeto para a tarefa nova.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjetoEscolha {
    pub id: String,
    pub pinned: bool,
    pub archived: bool,
}

/// `defaultScheduledTaskProjectId`: um projeto aberto fixado, senão qualquer aberto. Um arquivado só quando a tela
/// está filtrada nele, para esse filtro ainda conseguir salvar.
pub fn projeto_padrao(projetos: &[ProjetoEscolha], filtrado_no_projeto: bool) -> String {
    let abertos: Vec<&ProjetoEscolha> = projetos.iter().filter(|p| !p.archived).collect();
    abertos
        .iter()
        .find(|p| p.pinned)
        .or_else(|| abertos.first())
        .map(|p| p.id.clone())
        .or_else(|| if filtrado_no_projeto { projetos.first().map(|p| p.id.clone()) } else { None })
        .unwrap_or_default()
}

/// `scheduledTaskWorktreeBaseRef`: base vazia é automática — a branch padrão do projeto, senão `main` ou `master`.
pub fn base_da_worktree(base: &str, refs: &[(String, bool)]) -> String {
    let escolhida = base.trim();
    if !escolhida.is_empty() {
        return escolhida.to_owned();
    }
    if let Some((nome, _)) = refs.iter().find(|(_, padrao)| *padrao) {
        return nome.clone();
    }
    for nome in ["main", "master"] {
        if let Some((achado, _)) = refs.iter().find(|(r, _)| r == nome || *r == format!("origin/{nome}")) {
            return achado.clone();
        }
    }
    "main".into()
}

/// Um modelo oferecido por um agente instalado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeloDisponivel {
    pub agente: String,
    pub modelo: String,
    pub padrao: bool,
    pub legado: bool,
}

/// `scheduledTaskDefaultModel`: o padrão do projeto, senão o geral, se estiverem disponíveis e não forem legados;
/// senão o modelo marcado como padrão pelo agente, senão o primeiro.
pub fn modelo_padrao(do_projeto: Option<(&str, &str)>, geral: Option<(&str, &str)>, disponiveis: &[ModeloDisponivel]) -> Option<(String, String)> {
    for (agente, modelo) in [do_projeto, geral].into_iter().flatten() {
        if disponiveis.iter().any(|m| m.agente == agente && m.modelo == modelo && !m.legado) {
            return Some((agente.to_owned(), modelo.to_owned()));
        }
    }
    let atuais: Vec<&ModeloDisponivel> = disponiveis.iter().filter(|m| !m.legado).collect();
    atuais.iter().find(|m| m.padrao).or_else(|| atuais.first()).map(|m| (m.agente.clone(), m.modelo.clone()))
}

/// Os erros de agenda do editor (`scheduleDraftErrors`): título e descrição do aviso.
pub type ErroAgenda = (&'static str, &'static str);

pub const ERRO_HORARIO: ErroAgenda = ("Horário inválido", "Escolha um horário.");
pub const ERRO_DATA: ErroAgenda = ("Horário inválido", "Escolha uma data e um horário.");
pub const ERRO_HORARIO_INEXISTENTE: ErroAgenda = ("Horário inválido", "Esse horário não existe no seu fuso.");
pub const ERRO_INTERVALO: ErroAgenda = ("Intervalo inválido", "Informe um intervalo de pelo menos um minuto.");
pub const ERRO_INCOMPLETA: ErroAgenda = ("Tarefa agendada incompleta", "Adicione um título, um prompt, um projeto e um modelo.");
pub const ERRO_CHECKOUT: ErroAgenda = ("Caminho do checkout obrigatório", "Informe o caminho do checkout onde rodar.");

/// "20/11/2026" + "09:30" → o horário de parede em ms (como se fosse UTC). `None` se a data ou a hora não valem.
pub fn parede(data: &str, hora: &str) -> Option<i64> {
    let partes: Vec<&str> = data.trim().split(['/', '-', '.']).map(str::trim).collect();
    if partes.len() != 3 {
        return None;
    }
    let (d, m): (u32, u32) = (partes[0].parse().ok()?, partes[1].parse().ok()?);
    let y: i64 = match partes[2] {
        y if y.len() == 2 => 2000 + y.parse::<i64>().ok()?,
        y if y.len() == 4 => y.parse().ok()?,
        _ => return None,
    };
    let bissexto = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let max = [31, if bissexto { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].get(m.checked_sub(1)? as usize).copied()?;
    if d == 0 || d > max {
        return None;
    }
    let (h, min) = hora_do_campo(hora)?;
    Some(super::fuso::days_from_civil(y, m, d) * 86_400_000 + (h as i64 * 60 + min as i64) * 60_000)
}

/// "HH:MM" (como o `input type=time`; aceita também "9:05"). Vazio ou parcial = `None`.
pub fn hora_do_campo(texto: &str) -> Option<(u8, u8)> {
    let (h, m) = texto.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 || !h.chars().chain(m.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// Os campos de data e hora de um instante (`toDateTimeLocalValue`).
pub fn campos_da_data(utc_ms: i64, regra: &dyn Fn(i64) -> i64) -> (String, String) {
    let local = super::fuso::utc_to_local(utc_ms, regra);
    let (y, m, d) = super::fuso::civil_from_days(local.div_euclid(86_400_000));
    let resto = local.rem_euclid(86_400_000) / 60_000;
    (format!("{d:02}/{m:02}/{y}"), format!("{:02}:{:02}", resto / 60, resto % 60))
}

/// A data única do editor em UTC (`scheduleFromDraft` do tipo `once`). Sem edição, devolve o instante salvo; numa
/// hora que se repete, mantém o deslocamento do instante salvo; um horário pulado pelo horário de verão é erro.
pub fn data_unica(data: &str, hora: &str, salvo_ms: Option<i64>, regra: &dyn Fn(i64) -> i64) -> Result<i64, ErroAgenda> {
    let local = parede(data, hora).ok_or(ERRO_DATA)?;
    if let Some(salvo) = salvo_ms
        && super::fuso::utc_to_local(salvo, regra) - (super::fuso::utc_to_local(salvo, regra).rem_euclid(60_000)) == local
    {
        return Ok(salvo);
    }
    let preferido = salvo_ms.map(regra);
    super::fuso::local_to_utc(local, preferido, regra).ok_or(ERRO_HORARIO_INEXISTENTE)
}

/// A sugestão ao trocar para "Uma vez": a próxima hora cheia.
pub fn proxima_hora_cheia(agora_ms: i64) -> i64 {
    (agora_ms + 3_600_000 - 1).div_euclid(3_600_000) * 3_600_000
}

/// O intervalo do campo "Rodar a cada" (minutos, aceita fração) em ms. Menos de 1 minuto é erro.
pub fn intervalo_do_campo(texto: &str) -> Result<i64, ErroAgenda> {
    let minutos: f64 = texto.trim().replace(',', ".").parse().map_err(|_| ERRO_INTERVALO)?;
    let ms = (minutos * 60_000.0).round();
    if !ms.is_finite() || ms < 60_000.0 || ms > 9_007_199_254_740_991.0 {
        return Err(ERRO_INTERVALO);
    }
    Ok(ms as i64)
}

/// O campo de minutos de uma tarefa (`intervalMinutes`): o número sem zeros à toa.
pub fn campo_do_intervalo(ms: i64) -> String {
    let minutos = ms as f64 / 60_000.0;
    if minutos.fract() == 0.0 { format!("{}", minutos as i64) } else { format!("{minutos}") }
}

/// A validação do envio (`submit`): título, prompt, projeto e modelo; caminho para o checkout específico.
pub fn validar_envio(a: &Agendado, projeto_existe: bool, tem_modelo: bool) -> Result<(), ErroAgenda> {
    if a.name.trim().is_empty() || a.prompt.trim().is_empty() || !projeto_existe || !tem_modelo {
        return Err(ERRO_INCOMPLETA);
    }
    if a.espaco() == Espaco::Checkout && a.checkout.trim().is_empty() {
        return Err(ERRO_CHECKOUT);
    }
    Ok(())
}

/// Os erros de salvar na hora de gravar (o serviço do T3), com o texto em pt-BR.
pub const ERRO_NAO_EXISTE: &str = "A tarefa agendada não existe mais.";
pub const ERRO_CONVERSA_SUMIU: &str = "Essa conversa não existe mais.";
pub const ERRO_CONVERSA_ARQUIVADA: &str = "Essa conversa está arquivada. Desarquive ou escolha outro destino.";
pub const ERRO_OUTRO_PROJETO: &str = "Essa conversa pertence a outro projeto.";
pub const ERRO_JA_RODANDO: &str = "A tarefa agendada já está rodando.";

/// `requireDestinationThread`, só quando o destino muda: a conversa existe, não está arquivada e é do projeto.
pub fn conferir_destino(conversa: Option<&Candidata>, projeto: &str) -> Result<(), &'static str> {
    let Some(c) = conversa else { return Err(ERRO_CONVERSA_SUMIU) };
    if c.archived {
        return Err(ERRO_CONVERSA_ARQUIVADA);
    }
    if c.project != projeto {
        return Err(ERRO_OUTRO_PROJETO);
    }
    Ok(())
}

/// `resolveThreadMode` para quem não manda o modo: tarefa nova sem conversa = conversa nova; ligar uma conversa a
/// uma tarefa de conversa nova = continuar; senão o modo salvo.
pub fn resolver_modo(pedido: Option<ModoConversa>, conversa_pedida: bool, salvo: Option<ModoConversa>) -> ModoConversa {
    if let Some(modo) = pedido {
        return modo;
    }
    let salvo = salvo.unwrap_or(ModoConversa::NovaConversa);
    if salvo == ModoConversa::NovaConversa && conversa_pedida { ModoConversa::Continuar } else { salvo }
}

/// O texto do destino abaixo do seletor (`ScheduledTaskDestination`).
pub fn detalhe_do_destino(modo: ModoConversa, ligada: bool) -> &'static str {
    match (modo, ligada) {
        (ModoConversa::NovaConversa, _) => "Cada execução começa uma conversa nova com o espaço de trabalho e o modelo abaixo.",
        (ModoConversa::Continuar, false) => "A primeira execução começa uma conversa com o espaço de trabalho e o modelo abaixo. As seguintes continuam essa conversa.",
        (ModoConversa::SessaoNova, false) => "A primeira execução começa uma conversa com o espaço de trabalho e o modelo abaixo. As seguintes entram nela, cada uma numa sessão nova, sem o contexto das anteriores.",
        (ModoConversa::Continuar, true) => "Cada execução continua esta conversa, no espaço de trabalho dela e com o modelo atual dela.",
        (ModoConversa::SessaoNova, true) => "Cada execução começa uma sessão nova nesta conversa, sem o contexto das anteriores.",
    }
}
