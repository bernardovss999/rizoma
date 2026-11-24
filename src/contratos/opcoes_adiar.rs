//! As opções do menu "Adiar", editáveis (T3 `SnoozePresetSetting` em `packages/contracts/src/settings.ts`,
//! `resolveSnoozePreset`/`resolveSnoozePresets`/`pickSnoozePreset` em `client-runtime/state/threadSettled.ts` e
//! `SnoozePresetsSettings.tsx`/`.logic.ts`; #33279).
//!
//! Uma opção é "daqui a N minutos" (`after`) ou "no dia D às HH:MM" (`at`; um dia da semana é a próxima ocorrência
//! depois de hoje). O menu lista as opções pela hora de acordar, a mais cedo primeiro, uma por minuto, e deixa de fora
//! o "Hoje" cujo horário já passou. O relógio é o local do Rizoma (ms desde 1970 no horário da parede, a base de
//! `stamp_ms`), então o dia vira em múltiplos de 24 h.

use serde::{Deserialize, Serialize};

pub const MAX_OPCOES: usize = 8;
pub const MAX_MINUTOS: u32 = 30 * 24 * 60;
const MIN: u64 = 60_000;
const HORA: u64 = 60 * MIN;
const DIA: u64 = 24 * HORA;

/// Os dias de uma opção `at`, na ordem do seletor "Quando" do T3.
pub const DIAS: [&str; 9] = ["today", "tomorrow", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum OpcaoAdiar {
    #[serde(rename = "after")]
    Depois { minutes: u32 },
    #[serde(rename = "at")]
    Em { day: String, time: String },
}

/// `DEFAULT_SNOOZE_PRESETS`: 1 hora, 3 horas, hoje às 18:00, amanhã às 09:00 e segunda às 09:00.
pub fn padrao() -> Vec<OpcaoAdiar> {
    vec![
        OpcaoAdiar::Depois { minutes: 60 },
        OpcaoAdiar::Depois { minutes: 180 },
        em("today", "18:00"),
        em("tomorrow", "09:00"),
        em("monday", "09:00"),
    ]
}

pub fn em(day: &str, time: &str) -> OpcaoAdiar {
    OpcaoAdiar::Em { day: day.to_owned(), time: time.to_owned() }
}

/// `snoozePresetId`.
pub fn id(o: &OpcaoAdiar) -> String {
    match o {
        OpcaoAdiar::Depois { minutes } => format!("after:{minutes}"),
        OpcaoAdiar::Em { day, time } => format!("at:{day}:{time}"),
    }
}

/// `HH:MM` de 00:00 a 23:59 (o padrão do esquema do T3).
pub fn hora_valida(t: &str) -> Option<(u64, u64)> {
    let b = t.as_bytes();
    if b.len() != 5 || b[2] != b':' || !t.bytes().enumerate().all(|(i, c)| i == 2 || c.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (t[..2].parse::<u64>().ok()?, t[3..].parse::<u64>().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// A opção cabe no esquema do T3 (minutos de 1 a 30 dias, dia conhecido, hora `HH:MM`).
pub fn valida(o: &OpcaoAdiar) -> bool {
    match o {
        OpcaoAdiar::Depois { minutes } => (1..=MAX_MINUTOS).contains(minutes),
        OpcaoAdiar::Em { day, time } => DIAS.contains(&day.as_str()) && hora_valida(time).is_some(),
    }
}

/// O que vale de um arquivo: só as opções válidas, no máximo 8.
pub fn normalizar(opcoes: &[OpcaoAdiar]) -> Vec<OpcaoAdiar> {
    opcoes.iter().filter(|o| valida(o)).take(MAX_OPCOES).cloned().collect()
}

/// Índice do dia da semana à moda do `Date.getDay()` (domingo = 0) a partir do `weekday_of` do Rizoma (segunda = 0).
fn dia_js(now_ms: u64) -> u64 {
    (u64::from(crate::t3::navegacao::weekday_of(now_ms)) + 1) % 7
}

fn indice_semana(day: &str) -> Option<u64> {
    ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"].iter().position(|d| *d == day).map(|i| i as u64)
}

/// `snoozePresetDaysAhead`: hoje 0, amanhã 1, um dia da semana é o próximo depois de hoje (1 a 7).
fn dias_a_frente(day: &str, now_ms: u64) -> u64 {
    match day {
        "today" => 0,
        "tomorrow" => 1,
        d => match indice_semana(d) {
            Some(i) => match (i + 7 - dia_js(now_ms)) % 7 {
                0 => 7,
                n => n,
            },
            None => 0,
        },
    }
}

const SEMANA: [&str; 7] = ["Domingo", "Segunda-feira", "Terça-feira", "Quarta-feira", "Quinta-feira", "Sexta-feira", "Sábado"];
const PROXIMA: [&str; 7] = ["Próximo domingo", "Próxima segunda-feira", "Próxima terça-feira", "Próxima quarta-feira", "Próxima quinta-feira", "Próxima sexta-feira", "Próximo sábado"];
const SEMANA_CURTA: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

/// "Em 3 horas", "Em 90 minutos", "Em 2 dias" (texto do T3 atual, "In {count} hours", T3 #39494): a maior unidade que divide sem resto.
pub fn rotulo_duracao(minutos: u32) -> String {
    let (n, um, varios) = if minutos % (24 * 60) == 0 {
        (minutos / (24 * 60), "dia", "dias")
    } else if minutos % 60 == 0 {
        (minutos / 60, "hora", "horas")
    } else {
        (minutos, "minuto", "minutos")
    };
    format!("Em {n} {}", if n == 1 { um } else { varios })
}

/// `snoozePresetLabel`: o rótulo segue a distância real em dias (uma opção de segunda, num domingo, diz "Amanhã").
fn rotulo(o: &OpcaoAdiar, dias: u64) -> String {
    match o {
        OpcaoAdiar::Depois { minutes } => rotulo_duracao(*minutes),
        OpcaoAdiar::Em { day, time } => {
            if dias == 0 {
                let h = hora_valida(time).map(|(h, _)| h).unwrap_or(0);
                return if h < 12 { "Hoje de manhã" } else if h < 17 { "Hoje à tarde" } else { "Hoje à noite" }.to_owned();
            }
            if dias == 1 {
                return "Amanhã".to_owned();
            }
            if day == "monday" {
                return "Semana que vem".to_owned();
            }
            match indice_semana(day) {
                Some(i) => if dias == 7 { PROXIMA[i as usize] } else { SEMANA[i as usize] }.to_owned(),
                None => String::new(),
            }
        }
    }
}

/// `HH:MM` de um instante local.
pub fn hora_de(ms: u64) -> String {
    let m = (ms % DIA) / MIN;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Uma opção resolvida agora (`SnoozePreset`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolvida {
    pub id: String,
    pub rotulo: String,
    /// A hora de acordar; com o dia curto na frente quando o rótulo não diz o dia e ele não é hoje.
    pub quando: String,
    pub acorda_ms: u64,
}

/// `resolveSnoozePreset`: `None` para o "Hoje" cujo horário já passou.
pub fn resolver(o: &OpcaoAdiar, now_ms: u64) -> Option<Resolvida> {
    let (acorda, dias) = match o {
        OpcaoAdiar::Depois { minutes } => (now_ms + u64::from(*minutes) * MIN, 0),
        OpcaoAdiar::Em { day, time } => {
            let (h, m) = hora_valida(time)?;
            let dias = dias_a_frente(day, now_ms);
            let acorda = now_ms - now_ms % DIA + dias * DIA + h * HORA + m * MIN;
            if acorda <= now_ms {
                return None;
            }
            (acorda, dias)
        }
    };
    let rotulo_diz_o_dia = matches!(o, OpcaoAdiar::Em { day, .. } if !(dias > 1 && day == "monday"));
    let mesmo_dia = acorda / DIA == now_ms / DIA;
    let hora = hora_de(acorda);
    let quando = if rotulo_diz_o_dia || mesmo_dia {
        hora
    } else {
        format!("{} {hora}", SEMANA_CURTA[((acorda / DIA + 4) % 7) as usize])
    };
    Some(Resolvida { id: id(o), rotulo: rotulo(o, dias), quando, acorda_ms: acorda })
}

/// `resolveSnoozePresets`: o menu, a mais cedo primeiro, uma linha por minuto de acordar (empate fica com a que vem
/// antes nos ajustes).
pub fn menu(opcoes: &[OpcaoAdiar], now_ms: u64) -> Vec<Resolvida> {
    let mut lista: Vec<Resolvida> = opcoes.iter().filter_map(|o| resolver(o, now_ms)).collect();
    lista.sort_by_key(|r| r.acorda_ms / MIN);
    let mut vistos = std::collections::HashSet::new();
    lista.retain(|r| vistos.insert(r.acorda_ms / MIN));
    lista
}

/// `pickSnoozePreset`: uma duração conta a partir da escolha; uma hora marcada vale como foi mostrada, se ainda não
/// passou.
pub fn escolher(mostradas: &[Resolvida], id_escolhido: &str, now_ms: u64, opcoes: &[OpcaoAdiar]) -> Option<Resolvida> {
    let mostrada = mostradas.iter().find(|r| r.id == id_escolhido && r.acorda_ms > now_ms).cloned();
    let duracao = opcoes.iter().find(|o| matches!(o, OpcaoAdiar::Depois { .. }) && id(o) == id_escolhido);
    duracao.and_then(|o| resolver(o, now_ms)).or(mostrada)
}

/// O que a linha do editor mostra à direita (o "preview" do `SnoozePresetList`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Previa {
    Menu { rotulo: String, quando: String },
    Passou,
    Repetida,
    MesmaHora,
}

impl Previa {
    pub fn texto(&self) -> String {
        match self {
            Previa::Menu { rotulo, quando } => format!("{rotulo}  {quando}"),
            Previa::Passou => "Já passou hoje".into(),
            Previa::Repetida => "Igual a uma opção acima".into(),
            Previa::MesmaHora => "Mesma hora de uma opção acima".into(),
        }
    }
}

pub fn previas(opcoes: &[OpcaoAdiar], now_ms: u64) -> Vec<Previa> {
    let mut ids = std::collections::HashSet::new();
    let mut horas = std::collections::HashSet::new();
    opcoes
        .iter()
        .map(|o| match resolver(o, now_ms) {
            None => Previa::Passou,
            Some(r) if ids.contains(&r.id) => Previa::Repetida,
            Some(r) if horas.contains(&r.acorda_ms) => Previa::MesmaHora,
            Some(r) => {
                ids.insert(r.id.clone());
                horas.insert(r.acorda_ms);
                Previa::Menu { rotulo: r.rotulo, quando: r.quando }
            }
        })
        .collect()
}

/// "Menu agora: …" abaixo das linhas; rótulos repetidos ganham a hora.
pub fn resumo_do_menu(opcoes: &[OpcaoAdiar], now_ms: u64) -> String {
    let m = menu(opcoes, now_ms);
    if m.is_empty() {
        return "Os menus só oferecem Personalizado…".into();
    }
    let repetido = |r: &Resolvida| m.iter().filter(|x| x.rotulo == r.rotulo).count() > 1;
    let itens: Vec<String> = m.iter().map(|r| if repetido(r) { format!("{} {}", r.rotulo, r.quando) } else { r.rotulo.clone() }).collect();
    format!("Menu agora: {}", itens.join(" · "))
}

/// `ADD_CANDIDATES`/`nextCandidate`: as padrão, depois 30 minutos, sábado 09:00 e 1 dia; a primeira que não está na
/// lista (ou 1 hora).
pub fn proxima_candidata(opcoes: &[OpcaoAdiar]) -> OpcaoAdiar {
    let usados: Vec<String> = opcoes.iter().map(id).collect();
    let mut candidatas = padrao();
    candidatas.extend([OpcaoAdiar::Depois { minutes: 30 }, em("saturday", "09:00"), OpcaoAdiar::Depois { minutes: 24 * 60 }]);
    candidatas.into_iter().find(|c| !usados.contains(&id(c))).unwrap_or(OpcaoAdiar::Depois { minutes: 60 })
}

/// `sortSnoozeRows`: a ordem do menu (sem hora agora, como o "Hoje" que passou, vai para o fim); empates mantêm a ordem.
pub fn ordenar(opcoes: &[OpcaoAdiar], now_ms: u64) -> Vec<OpcaoAdiar> {
    let mut com_hora: Vec<(Option<u64>, usize)> = opcoes.iter().enumerate().map(|(i, o)| (resolver(o, now_ms).map(|r| r.acorda_ms), i)).collect();
    com_hora.sort_by(|a, b| match (a.0, b.0) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    com_hora.into_iter().map(|(_, i)| opcoes[i].clone()).collect()
}

/// A lista difere do padrão só pelo conjunto (a ordem é de exibição), como `sameSnoozePresets`.
pub fn igual_ao_padrao(opcoes: &[OpcaoAdiar]) -> bool {
    let ordenar_ids = |l: &[OpcaoAdiar]| {
        let mut v: Vec<String> = l.iter().map(id).collect();
        v.sort();
        v
    };
    ordenar_ids(opcoes) == ordenar_ids(&padrao())
}

/// Separa minutos na maior unidade inteira (`splitMinutes`): (quantidade, 1 | 60 | 1440).
pub fn dividir_minutos(minutos: u32) -> (u32, u32) {
    for unidade in [24 * 60, 60] {
        if minutos % unidade == 0 {
            return (minutos / unidade, unidade);
        }
    }
    (minutos, 1)
}

/// `withWhen`: trocar o "Quando" de uma opção, guardando o valor do outro tipo para desfazer um clique errado.
pub fn com_quando(o: &OpcaoAdiar, quando: &str, memoria_min: u32, memoria_hora: &str) -> Option<OpcaoAdiar> {
    if quando == "after" {
        return Some(match o {
            OpcaoAdiar::Depois { .. } => o.clone(),
            OpcaoAdiar::Em { .. } => OpcaoAdiar::Depois { minutes: memoria_min },
        });
    }
    if !DIAS.contains(&quando) {
        return None;
    }
    let time = match o {
        OpcaoAdiar::Em { time, .. } => time.clone(),
        OpcaoAdiar::Depois { .. } => memoria_hora.to_owned(),
    };
    Some(OpcaoAdiar::Em { day: quando.to_owned(), time })
}

/// O nome de cada valor do seletor "Quando".
pub fn nome_quando(v: &str) -> &'static str {
    match v {
        "after" => "Daqui a",
        "today" => "Hoje",
        "tomorrow" => "Amanhã",
        d => indice_semana(d).map(|i| SEMANA[i as usize]).unwrap_or(""),
    }
}

/// Lê a lista do arquivo sem derrubar os outros ajustes: uma opção que não se lê (tipo desconhecido, campo faltando)
/// fica de fora, e uma lista que não é lista vira o padrão.
pub fn ler_tolerante<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<OpcaoAdiar>, D::Error> {
    let valor = serde_json::Value::deserialize(d)?;
    Ok(match valor {
        serde_json::Value::Array(itens) => normalizar(&itens.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect::<Vec<_>>()),
        _ => padrao(),
    })
}
