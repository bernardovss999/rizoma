//! Seleção de modelo e a faixa que a timeline mostra quando ela muda.
//! Origem: `packages/shared/src/model.ts`, `apps/server/src/codexModelOptions.ts`,
//! `apps/server/src/orchestration-v2/modelSwitch.ts`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Valor {
    Texto(String),
    Bool(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opcao {
    pub id: String,
    pub valor: Valor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selecao {
    pub instancia: String,
    pub modelo: String,
    pub opcoes: Vec<Opcao>,
}

pub fn opcao_texto<'a>(selecao: &'a Selecao, id: &str) -> Option<&'a str> {
    selecao.opcoes.iter().find(|o| o.id == id).and_then(|o| match &o.valor {
        Valor::Texto(t) => Some(t.as_str()),
        Valor::Bool(_) => None,
    })
}

pub fn opcao_bool(selecao: &Selecao, id: &str) -> Option<bool> {
    selecao.opcoes.iter().find(|o| o.id == id).and_then(|o| match o.valor {
        Valor::Bool(v) => Some(v),
        Valor::Texto(_) => None,
    })
}

pub fn selecoes_iguais(esquerda: &Selecao, direita: &Selecao) -> bool {
    if esquerda.instancia != direita.instancia || esquerda.modelo != direita.modelo {
        return false;
    }
    let mut a = pares(esquerda);
    let mut b = pares(direita);
    a.sort();
    b.sort();
    a == b
}

fn pares(selecao: &Selecao) -> Vec<(String, String)> {
    selecao.opcoes.iter().map(|o| {
        let valor = match &o.valor {
            Valor::Texto(t) => t.clone(),
            Valor::Bool(v) => v.to_string(),
        };
        (o.id.clone(), valor)
    }).collect()
}

/// `fastMode: false` conta como ausente: o rascunho da web e o do celular são o mesmo modelo.
pub fn rascunho_igual_a_thread(rascunho: &Selecao, thread: &Selecao) -> bool {
    selecoes_iguais(&sem_fast_desligado(rascunho), &sem_fast_desligado(thread))
}

fn sem_fast_desligado(selecao: &Selecao) -> Selecao {
    Selecao {
        opcoes: selecao.opcoes.iter().filter(|o| o.id != "fastMode" || o.valor != Valor::Bool(false)).cloned().collect(),
        ..selecao.clone()
    }
}

/// Codex: `serviceTier`, ou `fast` quando o modo rápido está ligado.
pub fn nivel_de_servico_codex(selecao: Option<&Selecao>) -> Option<String> {
    let selecao = selecao?;
    opcao_texto(selecao, "serviceTier").map(str::to_owned).or_else(|| {
        (opcao_bool(selecao, "fastMode") == Some(true)).then(|| "fast".to_owned())
    })
}

pub fn tipo_de_comando(instancia_atual: &str, selecao: &Selecao) -> &'static str {
    if instancia_atual == selecao.instancia { "thread.model-selection.set" } else { "provider.switch" }
}

#[derive(Clone, Debug)]
pub struct RunModelo<'a> {
    pub ordem: u64,
    pub status: &'a str,
    pub mensagem_id: &'a str,
    pub handoff_id: Option<&'a str>,
    pub terminou_em_ms: Option<i64>,
    pub selecao: &'a Selecao,
}

#[derive(Clone, Debug)]
pub struct ItemUsuario<'a> {
    pub mensagem_id: &'a str,
    pub intencao: Option<&'a str>,
    pub status: &'a str,
    pub texto: &'a str,
}

fn visivel(item: &ItemUsuario<'_>) -> bool {
    !(item.intencao == Some("queued_turn") && item.status == "pending")
        && !item.mensagem_id.starts_with("async-answer:")
        && !item.texto.trim().eq_ignore_ascii_case("/compact")
}

fn correu_depois(run: &RunModelo<'_>, outro: &RunModelo<'_>) -> bool {
    let fim = |r: &RunModelo<'_>| r.terminou_em_ms.unwrap_or(i64::MAX);
    if fim(run) == fim(outro) { run.ordem > outro.ordem } else { fim(run) > fim(outro) }
}

fn candidato(run: &RunModelo<'_>) -> bool {
    run.status != "rolled_back" && run.status != "queued"
}

/// A troca de modelo ou esforço que o turno novo traz, medida do último turno que a timeline mostra.
/// `None` quando a seleção é a mesma. O chamador pula um começo que já tem handoff.
pub fn troca_desde(runs: &[RunModelo<'_>], itens: &[ItemUsuario<'_>], destino: &Selecao, base: Option<&Selecao>) -> Option<(Selecao, Selecao)> {
    let mostrados: Vec<&str> = itens.iter().filter(|i| visivel(i)).map(|i| i.mensagem_id).collect();
    let mut anterior: Option<&RunModelo<'_>> = None;
    for run in runs {
        let ancora = candidato(run) && (mostrados.contains(&run.mensagem_id) || run.handoff_id.is_some());
        if !ancora {
            continue;
        }
        if anterior.is_none_or(|prev| correu_depois(run, prev)) {
            anterior = Some(run);
        }
    }
    let origem = anterior.map(|r| r.selecao).or(base)?;
    if selecoes_iguais(origem, destino) { None } else { Some((origem.clone(), destino.clone())) }
}
