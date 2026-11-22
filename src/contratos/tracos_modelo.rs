//! Traços do modelo no compositor (`packages/client-runtime/src/modelTraits.ts`): controle de raciocínio,
//! "Ultrathink" pelo texto, troca de opção e o rótulo do botão de traços ("Alto Fast · Ultracode").
//! Valor corrente como `getProviderOptionCurrentValue`/`Label` de `packages/shared/src/model.ts`.

pub const REASONING_EFFORT_OPTION_IDS: &[&str] = &["reasoningEffort", "effort", "reasoning", "variant", "reasoning_effort", "thinking_level"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpcaoSelect {
    pub id: String,
    pub label: String,
    pub padrao: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipoDescritor {
    Select { opcoes: Vec<OpcaoSelect>, atual: Option<String>, papel_raciocinio: bool, injetados_no_texto: Vec<String> },
    Boolean { atual: Option<bool> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descritor {
    pub id: String,
    pub label: String,
    pub tipo: TipoDescritor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValorOpcao {
    Texto(String),
    Bool(bool),
}

pub fn is_reasoning_control(d: &Descritor) -> bool {
    matches!(d.tipo, TipoDescritor::Select { papel_raciocinio: true, .. }) || REASONING_EFFORT_OPTION_IDS.contains(&d.id.as_str()) || d.id == "thinking"
}

pub fn is_reasoning_select(d: &Descritor) -> bool {
    matches!(d.tipo, TipoDescritor::Select { .. }) && is_reasoning_control(d)
}

/// Valor corrente: o informado pelo provedor (só exibição) vence; depois o atual; depois a opção padrão.
pub fn current_value(d: &Descritor, reportado: Option<&ValorOpcao>) -> Option<ValorOpcao> {
    if let Some(r) = reportado {
        return Some(r.clone());
    }
    match &d.tipo {
        TipoDescritor::Boolean { atual } => atual.map(ValorOpcao::Bool),
        TipoDescritor::Select { opcoes, atual, .. } => atual
            .clone()
            .filter(|a| !a.is_empty())
            .or_else(|| opcoes.iter().find(|o| o.padrao).map(|o| o.id.clone()))
            .map(ValorOpcao::Texto),
    }
}

pub fn current_label(d: &Descritor, reportado: Option<&ValorOpcao>) -> Option<String> {
    match &d.tipo {
        TipoDescritor::Boolean { atual } => atual.map(|v| if v { "On".into() } else { "Off".into() }),
        TipoDescritor::Select { opcoes, .. } => {
            let atual = current_value(d, reportado);
            opcoes
                .iter()
                .find(|o| Some(ValorOpcao::Texto(o.id.clone())) == atual)
                .map(|o| o.label.clone())
                .or_else(|| match reportado {
                    Some(ValorOpcao::Texto(t)) if t == "default" => Some("Default".into()),
                    _ => (d.id == "variant").then(|| "Unknown".into()),
                })
        }
    }
}

pub fn replace_descriptor_current_value(ds: &[Descritor], id: &str, valor: &ValorOpcao) -> Vec<Descritor> {
    ds.iter()
        .map(|d| {
            if d.id != id {
                return d.clone();
            }
            let mut n = d.clone();
            match (&mut n.tipo, valor) {
                (TipoDescritor::Boolean { atual }, ValorOpcao::Bool(b)) => *atual = Some(*b),
                (TipoDescritor::Select { atual, .. }, ValorOpcao::Texto(t)) => *atual = Some(t.clone()),
                _ => {}
            }
            n
        })
        .collect()
}

/// Escolhas que o usuário pode marcar (as injetadas pelo texto, como "ultrathink", ficam de fora).
pub fn selectable_provider_option_choices(d: &Descritor) -> Vec<OpcaoSelect> {
    match &d.tipo {
        TipoDescritor::Select { opcoes, injetados_no_texto, .. } => opcoes.iter().filter(|o| !injetados_no_texto.contains(&o.id)).cloned().collect(),
        _ => vec![],
    }
}

pub fn is_claude_ultrathink_prompt(texto: &str) -> bool {
    let l = texto.to_lowercase();
    let mut de = 0;
    while let Some(i) = l[de..].find("ultrathink") {
        let p = de + i;
        let antes = l[..p].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let depois = l[p + 10..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        if antes && depois {
            return true;
        }
        de = p + 10;
    }
    false
}

fn sem_prefixo_ultrathink(texto: &str) -> String {
    let t = texto;
    if t.len() >= 11 && t[..11].eq_ignore_ascii_case("ultrathink:") {
        t[11..].trim_start().to_string()
    } else {
        t.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracosDoTexto {
    pub principal: Option<String>,
    pub ultrathink_pelo_texto: bool,
    pub ultrathink_no_corpo: bool,
}

pub fn get_prompt_controlled_traits(ds: &[Descritor], texto: &str, permite_injetado: bool) -> TracosDoTexto {
    let principal = ds.iter().find(|d| matches!(d.tipo, TipoDescritor::Select { .. }));
    let tem_injetado = matches!(principal.map(|d| &d.tipo), Some(TipoDescritor::Select { injetados_no_texto, .. }) if !injetados_no_texto.is_empty());
    let pelo_texto = permite_injetado && tem_injetado && is_claude_ultrathink_prompt(texto);
    let no_corpo = pelo_texto && is_claude_ultrathink_prompt(&sem_prefixo_ultrathink(texto));
    TracosDoTexto { principal: principal.map(|d| d.id.clone()), ultrathink_pelo_texto: pelo_texto, ultrathink_no_corpo: no_corpo }
}

/// Troca de uma opção select: devolve o novo texto do pedido e os descritores, ou `None`.
pub fn get_trait_select_change(t: &TracosDoTexto, ds: &[Descritor], d: &Descritor, texto: &str, valor: &str) -> Option<(String, Vec<Descritor>)> {
    let injetado = matches!(&d.tipo, TipoDescritor::Select { injetados_no_texto, .. } if injetados_no_texto.iter().any(|v| v == valor));
    if valor.is_empty() || injetado {
        return None;
    }
    let principal = t.principal.as_deref() == Some(d.id.as_str());
    if principal && t.ultrathink_no_corpo {
        return None;
    }
    let novo = if principal && t.ultrathink_pelo_texto { sem_prefixo_ultrathink(texto) } else { texto.to_string() };
    Some((novo, replace_descriptor_current_value(ds, &d.id, &ValorOpcao::Texto(valor.into()))))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotuloTracos {
    pub rotulo: String,
    pub velocidade: Option<String>,
    pub ultracode: bool,
}

pub fn build_traits_trigger_display(ds: &[Descritor], principal: Option<&str>, ultrathink_pelo_texto: bool) -> RotuloTracos {
    let mut reserva: Option<String> = None;
    let mut velocidade: Option<String> = None;
    let mut i_raciocinio: Option<usize> = None;
    let mut ultracode = false;
    let mut rotulos: Vec<String> = Vec::new();
    for d in ds {
        if let (true, TipoDescritor::Boolean { atual }) = (d.id == "fastMode", &d.tipo) {
            velocidade = (*atual == Some(true)).then(|| "Fast".to_string());
            reserva = Some(velocidade.clone().unwrap_or_else(|| "Normal".into()));
            continue;
        }
        if let (true, TipoDescritor::Boolean { atual }) = (d.id == "ultracode", &d.tipo) {
            if *atual == Some(true) {
                ultracode = true;
                rotulos.push(d.label.clone());
            }
            continue;
        }
        if let (true, TipoDescritor::Select { opcoes, .. }) = (d.id == "serviceTier", &d.tipo) {
            let atual = match current_value(d, None) {
                Some(ValorOpcao::Texto(t)) => Some(t),
                _ => None,
            };
            let fast = opcoes.iter().find(|o| o.label == "Fast");
            let ultra = opcoes.iter().find(|o| o.label == "Ultrafast");
            let eh = |o: Option<&OpcaoSelect>| o.is_some_and(|o| atual.as_deref() == Some(o.id.as_str()));
            if ((fast.is_some() || ultra.is_some()) && atual.as_deref() == Some("default")) || eh(fast) || eh(ultra) {
                velocidade = if eh(ultra) { Some("Ultrafast".into()) } else if eh(fast) { Some("Fast".into()) } else { None };
                reserva = Some(opcoes.iter().find(|o| Some(o.id.as_str()) == atual.as_deref()).map(|o| o.label.clone()).unwrap_or_else(|| "Normal".into()));
                continue;
            }
        }
        let rotulo = if ultrathink_pelo_texto && Some(d.id.as_str()) == principal {
            Some("Ultrathink".to_string())
        } else {
            match &d.tipo {
                TipoDescritor::Boolean { atual } => Some(format!("{} {}", d.label, if *atual == Some(true) { "On" } else { "Off" })),
                TipoDescritor::Select { .. } => current_label(d, None).or_else(|| (d.id == "thinking").then(|| d.label.clone())),
            }
        };
        if let Some(r) = rotulo.filter(|r| !r.is_empty()) {
            if i_raciocinio.is_none() && is_reasoning_select(d) {
                i_raciocinio = Some(rotulos.len());
            }
            rotulos.push(r);
        }
    }
    if rotulos.is_empty() {
        if let Some(r) = reserva {
            return RotuloTracos { rotulo: r, velocidade, ultracode };
        }
    }
    if let Some(v) = &velocidade {
        match i_raciocinio {
            Some(i) => rotulos[i] = format!("{} {v}", rotulos[i]),
            None => rotulos.push(v.clone()),
        }
    }
    RotuloTracos { rotulo: rotulos.join(" · "), velocidade, ultracode }
}
