//! Presets do menu "Adiar" (`resolveSnoozePreset(s)` e `pickSnoozePreset` de `threadSettled.ts`, padrões de
//! `DEFAULT_SNOOZE_PRESETS`). T3 #39494: o rótulo e o dia da semana do horário seguem o idioma do app, não o do
//! sistema; no Rizoma o idioma é o pt-BR, com relógio de 24 horas ("seg. 09:00").
//!
//! Os instantes são ms no relógio local (a mesma base de `stamp_ms`): meia-noite local é múltiplo de um dia, então
//! somar dias de calendário não sofre com horário de verão.

const MIN: u64 = 60_000;
const HORA: u64 = 60 * MIN;
const DIA: u64 = 24 * HORA;

/// Dia de um preset com hora marcada. `Semana` usa a numeração do `Date.getDay()`: domingo = 0 … sábado = 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dia {
    Hoje,
    Amanha,
    Semana(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// "Em 1 hora", "Em 3 horas", "Em 2 dias".
    Depois { minutos: u64 },
    /// Um dia e uma hora fixos ("Amanhã" 09:00).
    Em { dia: Dia, hora: u8, minuto: u8 },
}

/// `DEFAULT_SNOOZE_PRESETS`: 1 hora, 3 horas, hoje às 18:00, amanhã às 09:00 e segunda às 09:00.
pub const PADRAO: [Preset; 5] = [
    Preset::Depois { minutos: 60 },
    Preset::Depois { minutos: 180 },
    Preset::Em { dia: Dia::Hoje, hora: 18, minuto: 0 },
    Preset::Em { dia: Dia::Amanha, hora: 9, minuto: 0 },
    Preset::Em { dia: Dia::Semana(1), hora: 9, minuto: 0 },
];

/// Uma linha do menu: rótulo à esquerda, `quando` (hora, ou dia abreviado e hora) à direita.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adiamento {
    pub id: String,
    pub rotulo: String,
    pub quando: String,
    pub acorda_ms: u64,
}

const NOMES_DIA: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
const DIAS: [&str; 7] = ["Domingo", "Segunda-feira", "Terça-feira", "Quarta-feira", "Quinta-feira", "Sexta-feira", "Sábado"];
const PROXIMOS: [&str; 7] = [
    "No próximo domingo",
    "Na próxima segunda",
    "Na próxima terça",
    "Na próxima quarta",
    "Na próxima quinta",
    "Na próxima sexta",
    "No próximo sábado",
];
/// `toLocaleDateString("pt-BR", { weekday: "short" })`.
const CURTOS: [&str; 7] = ["dom.", "seg.", "ter.", "qua.", "qui.", "sex.", "sáb."];

/// Domingo = 0, como o `Date.getDay()` (1970-01-01 foi quinta-feira).
pub fn dia_da_semana(ms: u64) -> u8 {
    ((ms / DIA + 4) % 7) as u8
}

/// `snoozePresetId`: `after:60`, `at:today:18:00`, `at:monday:09:00`.
pub fn id_do_preset(p: &Preset) -> String {
    match p {
        Preset::Depois { minutos } => format!("after:{minutos}"),
        Preset::Em { dia, hora, minuto } => {
            let d = match dia {
                Dia::Hoje => "today",
                Dia::Amanha => "tomorrow",
                Dia::Semana(n) => NOMES_DIA[usize::from(*n % 7)],
            };
            format!("at:{d}:{hora:02}:{minuto:02}")
        }
    }
}

/// `formatShortTimestamp` em pt-BR: 24 horas, "18:05".
pub fn hora_curta(ms: u64) -> String {
    let no_dia = ms % DIA;
    format!("{:02}:{:02}", no_dia / HORA, (no_dia % HORA) / MIN)
}

fn plural(n: u64, um: &str, varios: &str) -> String {
    format!("Em {n} {}", if n == 1 { um } else { varios })
}

/// `snoozeDurationLabel`: a maior unidade que divide exato.
fn rotulo_duracao(minutos: u64) -> String {
    if minutos % (24 * 60) == 0 {
        plural(minutos / (24 * 60), "dia", "dias")
    } else if minutos % 60 == 0 {
        plural(minutos / 60, "hora", "horas")
    } else {
        plural(minutos, "minuto", "minutos")
    }
}

fn dias_ate(dia: Dia, agora_ms: u64) -> u64 {
    match dia {
        Dia::Hoje => 0,
        Dia::Amanha => 1,
        Dia::Semana(alvo) => match (u64::from(alvo % 7) + 7 - u64::from(dia_da_semana(agora_ms))) % 7 {
            0 => 7,
            n => n,
        },
    }
}

/// `snoozePresetLabel`: o rótulo segue a distância real em dias ("segunda" num domingo vira "Amanhã").
fn rotulo(p: &Preset, dias: u64) -> String {
    match p {
        Preset::Depois { minutos } => rotulo_duracao(*minutos),
        Preset::Em { hora, .. } if dias == 0 => {
            if *hora < 12 { "Hoje de manhã" } else if *hora < 17 { "Hoje à tarde" } else { "Hoje à noite" }.to_owned()
        }
        Preset::Em { .. } if dias == 1 => "Amanhã".to_owned(),
        Preset::Em { dia: Dia::Semana(1), .. } => "Na próxima semana".to_owned(),
        Preset::Em { dia: Dia::Semana(n), .. } => {
            let i = usize::from(*n % 7);
            if dias == 7 { PROXIMOS[i] } else { DIAS[i] }.to_owned()
        }
        Preset::Em { .. } => String::new(),
    }
}

/// `resolveSnoozePreset`: `None` para um horário de hoje que já passou.
pub fn resolver(p: &Preset, agora_ms: u64) -> Option<Adiamento> {
    let (acorda, dias) = match p {
        Preset::Depois { minutos } => (agora_ms + minutos * MIN, 0),
        Preset::Em { dia, hora, minuto } => {
            let dias = dias_ate(*dia, agora_ms);
            let acorda = agora_ms - agora_ms % DIA + dias * DIA + u64::from(*hora) * HORA + u64::from(*minuto) * MIN;
            if acorda <= agora_ms {
                return None;
            }
            (acorda, dias)
        }
    };
    // Duração e "Na próxima semana" não nomeiam o dia; se acordar em outro dia, o dia aparece.
    let nomeia_dia = matches!(p, Preset::Em { .. }) && !(dias > 1 && matches!(p, Preset::Em { dia: Dia::Semana(1), .. }));
    let mesmo_dia = acorda / DIA == agora_ms / DIA;
    let hora = hora_curta(acorda);
    Some(Adiamento {
        id: id_do_preset(p),
        rotulo: rotulo(p, dias),
        quando: if nomeia_dia || mesmo_dia { hora } else { format!("{} {hora}", CURTOS[usize::from(dia_da_semana(acorda))]) },
        acorda_ms: acorda,
    })
}

/// `resolveSnoozePresets`: do mais cedo ao mais tarde, uma linha por minuto de acordar (empate fica com o primeiro).
pub fn resolver_todos(agora_ms: u64, presets: &[Preset]) -> Vec<Adiamento> {
    let mut todos: Vec<Adiamento> = presets.iter().filter_map(|p| resolver(p, agora_ms)).collect();
    todos.sort_by_key(|a| a.acorda_ms / MIN);
    let mut vistos = std::collections::HashSet::new();
    todos.retain(|a| vistos.insert(a.acorda_ms / MIN));
    todos
}

/// `pickSnoozePreset`: a duração recomeça na hora da escolha; a hora marcada mantém o que o menu mostrou, se ainda
/// estiver no futuro.
pub fn escolher(mostrados: &[Adiamento], id: &str, agora_ms: u64, presets: &[Preset]) -> Option<Adiamento> {
    let duracao = presets.iter().find(|p| matches!(p, Preset::Depois { .. }) && id_do_preset(p) == id);
    if let Some(p) = duracao {
        return resolver(p, agora_ms);
    }
    mostrados.iter().find(|a| a.id == id && a.acorda_ms > agora_ms).cloned()
}
