//! A ponte entre o formato do motor e a visão da tela de tarefas agendadas (`agenda::Agendado`), que também é o
//! formato da `agenda.json` antiga. Ida e volta sem perda.

use super::armazem::{Dados, Registro, Situacao};
use super::{Agente, Destino, Detalhe, Execucao, Gatilho, Opcoes, Rotina, cli_do_rotulo, rotulo_do_cli};
use crate::agenda::{self, Agendado, Status};
use serde_json::Value;

/// O gatilho de uma tarefa da tela. Mesma precedência de `Agendado::freq`.
pub(crate) fn gatilho_de(a: &Agendado) -> Gatilho {
    if a.manual {
        Gatilho::Manual
    } else if a.on_open {
        Gatilho::AoAbrirApp
    } else if a.once_ms > 0 {
        Gatilho::Unica { quando_ms: a.once_ms }
    } else if a.every_minutes > 0 {
        Gatilho::Intervalo { minutos: a.every_minutes }
    } else if !a.cron.trim().is_empty() {
        Gatilho::Cron { expressao: a.cron.trim().to_owned() }
    } else {
        let mut dias = [true; 7];
        if !a.weekdays.is_empty() && a.weekdays.len() < 7 {
            dias = std::array::from_fn(|d| a.weekdays.contains(&(d as u8)));
        } else if a.weekdays_only {
            dias = std::array::from_fn(|d| (1..=5).contains(&d));
        }
        Gatilho::Diario { hora: a.hour, minuto: a.minute, dias }
    }
}

fn cheio(texto: &str) -> Option<String> {
    (!texto.is_empty()).then(|| texto.to_owned())
}

fn execucao_da_visao(rotina: &str, indice: usize, r: &agenda::Execucao) -> Execucao {
    use super::EstadoExecucao as E;
    let (estado, detalhe) = match r.status {
        Status::Rodando => (E::Rodando, Detalhe::Nenhum),
        Status::NaFila => (E::NaFila, Detalhe::Nenhum),
        Status::Ok => (E::Concluida, Detalhe::Nenhum),
        Status::Falhou => (E::Falhou, Detalhe::Nenhum),
        Status::Pulada => (E::Cancelada, Detalhe::Pulada),
        Status::Cancelada => (E::Cancelada, Detalhe::Nenhum),
        Status::Perdida => (E::Perdida, Detalhe::Nenhum),
        Status::Interrompida => (E::Perdida, Detalhe::Interrompida),
    };
    let falhou = matches!(estado, E::Falhou | E::Perdida);
    Execucao {
        id: if r.id.is_empty() { format!("x{}-{rotina}-{indice}", r.at_ms) } else { r.id.clone() },
        rotina_id: rotina.to_owned(),
        inicio_ms: r.at_ms,
        fim_ms: (r.end_ms != 0).then_some(r.end_ms),
        estado,
        resumo: r.output.clone(),
        thread_id: cheio(&r.thread),
        erro: (falhou && !r.output.is_empty()).then(|| agenda::failure_message(&r.output)),
        origem: r.trigger,
        detalhe,
    }
}

pub(crate) fn execucao_para_visao(e: &Execucao) -> agenda::Execucao {
    use super::EstadoExecucao as E;
    let status = match (e.estado, e.detalhe) {
        (E::Rodando, _) => Status::Rodando,
        (E::NaFila, _) => Status::NaFila,
        (E::Concluida, _) => Status::Ok,
        (E::Falhou, _) => Status::Falhou,
        (E::Cancelada, Detalhe::Pulada) => Status::Pulada,
        (E::Cancelada, _) => Status::Cancelada,
        (E::Perdida, Detalhe::Interrompida) => Status::Interrompida,
        (E::Perdida, _) => Status::Perdida,
    };
    agenda::Execucao {
        id: e.id.clone(),
        at_ms: e.inicio_ms,
        end_ms: e.fim_ms.unwrap_or(0),
        status,
        trigger: e.origem,
        thread: e.thread_id.clone().unwrap_or_default(),
        output: if e.resumo.is_empty() { e.erro.clone().unwrap_or_default() } else { e.resumo.clone() },
    }
}

/// A tarefa da tela vira o registro do motor. `antes` guarda o que a tela não mostra.
pub(crate) fn de_visao(a: &Agendado, antes: Option<&Registro>) -> Registro {
    let destino = if a.memory {
        Destino::Memoria
    } else if !a.new_thread && !a.thread.is_empty() {
        Destino::Thread(a.thread.clone())
    } else {
        Destino::ThreadNova
    };
    let ligada = matches!(destino, Destino::Thread(_));
    Registro {
        rotina: Rotina {
            id: a.id.clone(),
            nome: a.name.clone(),
            ativa: a.enabled,
            agente: Agente { cli: if a.cli.is_empty() { String::new() } else { cli_do_rotulo(&a.cli) }, modelo: cheio(&a.model), esforco: cheio(&a.effort) },
            projeto: cheio(&a.folder),
            instrucoes: a.prompt.clone(),
            gatilho: gatilho_de(a),
            destino,
            criada_ms: a.created_ms,
            atualizada_ms: antes.map_or(a.created_ms, |r| r.rotina.atualizada_ms),
            opcoes: Opcoes {
                projeto_nome: a.project.clone(),
                cli_rotulo: a.cli.clone(),
                thread_base: if ligada { String::new() } else if a.new_thread || a.memory { a.thread.clone() } else { String::new() },
                fixar_conversa: !a.new_thread && !a.memory && a.thread.is_empty(),
                sessao_nova: a.fresh_session,
                worktree: a.worktree,
                checkout: a.checkout.clone(),
                branch_base: a.base_ref.clone(),
                do_remoto: a.from_origin,
                recuperar: a.catch_up,
                com_app_fechado: a.closed_too,
                intervalo_ms: a.every_ms,
                hora: a.hour,
                minuto: a.minute,
                prazo_min: antes.map_or(0, |r| r.rotina.opcoes.prazo_min),
            },
        },
        situacao: Situacao { ultimo_ms: a.last_ms, ultimo_estado: a.last_status, ultimo_erro: a.last_error.clone(), vezes: a.run_count, ultima_execucao_ms: a.last_run_ms },
    }
}

/// O nome de uma pasta (o projeto de uma rotina sem nome de projeto).
fn nome_da_pasta(pasta: &str) -> String {
    std::path::Path::new(pasta.trim_end_matches(['\\', '/'])).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Um registro e as execuções dele como a tela mostra.
pub(crate) fn para_visao<'a>(registro: &Registro, execucoes: impl IntoIterator<Item = &'a Execucao>) -> Agendado {
    let r = &registro.rotina;
    let o = &r.opcoes;
    let s = &registro.situacao;
    let folder = r.projeto.clone().unwrap_or_default();
    let mut a = Agendado {
        id: r.id.clone(),
        name: r.nome.clone(),
        enabled: r.ativa,
        prompt: r.instrucoes.clone(),
        model: r.agente.modelo.clone().unwrap_or_default(),
        effort: r.agente.esforco.clone().unwrap_or_default(),
        cli: if !o.cli_rotulo.is_empty() && cli_do_rotulo(&o.cli_rotulo) == r.agente.cli { o.cli_rotulo.clone() } else { rotulo_do_cli(&r.agente.cli) },
        project: if o.projeto_nome.is_empty() { nome_da_pasta(&folder) } else { o.projeto_nome.clone() },
        folder,
        hour: o.hora,
        minute: o.minuto,
        worktree: o.worktree,
        checkout: o.checkout.clone(),
        base_ref: o.branch_base.clone(),
        from_origin: o.do_remoto,
        catch_up: o.recuperar,
        closed_too: o.com_app_fechado,
        fresh_session: o.sessao_nova,
        every_ms: o.intervalo_ms,
        created_ms: r.criada_ms,
        last_ms: s.ultimo_ms,
        last_status: s.ultimo_estado,
        last_error: s.ultimo_erro.clone(),
        run_count: s.vezes,
        last_run_ms: s.ultima_execucao_ms,
        runs: execucoes.into_iter().filter(|e| e.rotina_id == r.id).map(execucao_para_visao).collect(),
        ..Default::default()
    };
    match &r.destino {
        Destino::Thread(id) => a.thread = id.clone(),
        Destino::Memoria => {
            a.memory = true;
            a.new_thread = true;
            a.thread = o.thread_base.clone();
        }
        Destino::ThreadNova => {
            a.new_thread = !o.fixar_conversa;
            if a.new_thread {
                a.thread = o.thread_base.clone();
            }
        }
    }
    match &r.gatilho {
        Gatilho::Manual => a.manual = true,
        Gatilho::AoAbrirApp => a.on_open = true,
        Gatilho::Unica { quando_ms } => a.once_ms = *quando_ms,
        Gatilho::Intervalo { minutos } => {
            a.every_minutes = (*minutos).max(1);
            if ((a.every_ms + 30_000) / 60_000).max(1) != a.every_minutes as i64 {
                a.every_ms = 0;
            }
        }
        Gatilho::Cron { expressao } => a.cron = expressao.clone(),
        Gatilho::Diario { hora, minuto, dias } => {
            (a.hour, a.minute) = (*hora, *minuto);
            if dias.iter().any(|d| !d) {
                a.weekdays = (0..7u8).filter(|d| dias[*d as usize]).collect();
            }
        }
    }
    a
}

/// A lista da tela a partir do conteúdo do arquivo, na ordem dele.
pub(crate) fn visao(dados: &Dados) -> Vec<Agendado> {
    dados
        .rotinas
        .iter()
        .map(|r| {
            let mut a = para_visao(r, &dados.execucoes);
            // Estado, contagem e criação de quem só tem histórico (arquivos antigos ou escritos à mão).
            agenda::normalize(&mut a);
            a
        })
        .collect()
}

/// Põe no conteúdo a lista alterada pela tela. O que não mudou volta como estava.
pub(crate) fn aplicar_visao(dados: &mut Dados, lista: &[Agendado]) {
    let rotinas = lista
        .iter()
        .map(|a| {
            let antes = dados.registro(&a.id);
            match antes {
                Some(r) if para_visao(r, &dados.execucoes) == *a => r.clone(),
                _ => de_visao(a, antes),
            }
        })
        .collect();
    let mut execucoes = Vec::new();
    for a in lista {
        for (i, run) in a.runs.iter().enumerate() {
            let antiga = dados.execucoes.iter().find(|e| e.rotina_id == a.id && e.id == run.id);
            execucoes.push(match antiga {
                Some(e) if execucao_para_visao(e) == *run => e.clone(),
                _ => execucao_da_visao(&a.id, i, run),
            });
        }
    }
    dados.rotinas = rotinas;
    dados.execucoes = execucoes;
}

/// A lista da `agenda.json` antiga (também aceita num arquivo escrito à mão). Linha ruim fica guardada como está.
pub(crate) fn da_lista_antiga(linhas: Vec<Value>) -> Dados {
    let mut lista = Vec::new();
    let mut ilegiveis = Vec::new();
    for linha in linhas {
        match serde_json::from_value::<Agendado>(linha.clone()) {
            Ok(mut a) => {
                agenda::normalize(&mut a);
                lista.push(a);
            }
            Err(_) => ilegiveis.push(linha),
        }
    }
    let mut dados = Dados { ilegiveis, ..Default::default() };
    aplicar_visao(&mut dados, &lista);
    dados
}
