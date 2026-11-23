//! Horas e janelas de uso por fuso (T3 `packages/shared/src/usageFormat.ts`: `formatHourShort`,
//! `formatDateTimeShort`, `formatRelativeHourShort`, `makeWindow`) e textos de
//! `usageFormatCopy.ts` (`formatUsageContractMismatch`, "hoje/ontem").
//!
//! Sem `Intl` nem base IANA (Cargo.lock travado): os fusos são uma tabela com as regras de horário
//! de verão dos EUA e da Europa e os deslocamentos fixos mais comuns. Fuso desconhecido é erro,
//! como o `RangeError` do `Intl`; `make_window` cai para UTC, como o T3.

use crate::contratos::formato_uso::{civil_from_days, days_from_civil, instant_iso, parse_day, parse_instant};

const MINUTO: i64 = 60_000;
const HORA: i64 = 60 * MINUTO;
const DIA: i64 = 24 * HORA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Regra {
    Fixo,
    /// Horário de verão dos EUA: 2.º domingo de março às 2h locais até o 1.º domingo de novembro às 2h.
    Eua,
    /// Horário de verão europeu: último domingo de março à 01h UTC até o último domingo de outubro.
    Europa,
}

/// Um fuso da tabela: deslocamento padrão em minutos, regra de verão e as siglas en-US.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fuso {
    pub nome: String,
    padrao_min: i64,
    regra: Regra,
    sigla_padrao: Option<&'static str>,
    sigla_verao: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusoDesconhecido(pub String);

const TABELA: &[(&str, i64, Regra, Option<&str>, Option<&str>)] = &[
    ("UTC", 0, Regra::Fixo, Some("UTC"), None),
    ("Etc/UTC", 0, Regra::Fixo, Some("UTC"), None),
    ("GMT", 0, Regra::Fixo, Some("GMT"), None),
    ("America/New_York", -300, Regra::Eua, Some("EST"), Some("EDT")),
    ("America/Detroit", -300, Regra::Eua, Some("EST"), Some("EDT")),
    ("America/Toronto", -300, Regra::Eua, Some("EST"), Some("EDT")),
    ("America/Chicago", -360, Regra::Eua, Some("CST"), Some("CDT")),
    ("America/Denver", -420, Regra::Eua, Some("MST"), Some("MDT")),
    ("America/Phoenix", -420, Regra::Fixo, Some("MST"), None),
    ("America/Los_Angeles", -480, Regra::Eua, Some("PST"), Some("PDT")),
    ("America/Anchorage", -540, Regra::Eua, Some("AKST"), Some("AKDT")),
    ("Pacific/Honolulu", -600, Regra::Fixo, Some("HST"), None),
    ("America/Sao_Paulo", -180, Regra::Fixo, None, None),
    ("America/Argentina/Buenos_Aires", -180, Regra::Fixo, None, None),
    ("America/Bogota", -300, Regra::Fixo, None, None),
    ("America/Mexico_City", -360, Regra::Fixo, None, None),
    ("Europe/London", 0, Regra::Europa, None, None),
    ("Europe/Lisbon", 0, Regra::Europa, None, None),
    ("Europe/Paris", 60, Regra::Europa, None, None),
    ("Europe/Berlin", 60, Regra::Europa, None, None),
    ("Europe/Madrid", 60, Regra::Europa, None, None),
    ("Europe/Rome", 60, Regra::Europa, None, None),
    ("Europe/Amsterdam", 60, Regra::Europa, None, None),
    ("Europe/Athens", 120, Regra::Europa, None, None),
    ("Europe/Moscow", 180, Regra::Fixo, None, None),
    ("Asia/Dubai", 240, Regra::Fixo, None, None),
    ("Asia/Kolkata", 330, Regra::Fixo, None, None),
    ("Asia/Kathmandu", 345, Regra::Fixo, None, None),
    ("Asia/Shanghai", 480, Regra::Fixo, None, None),
    ("Asia/Singapore", 480, Regra::Fixo, None, None),
    ("Asia/Tokyo", 540, Regra::Fixo, None, None),
    ("Asia/Seoul", 540, Regra::Fixo, None, None),
    ("Australia/Brisbane", 600, Regra::Fixo, None, None),
];

impl Fuso {
    pub fn utc() -> Self {
        Fuso::por_nome("UTC").expect("UTC está na tabela")
    }

    /// O fuso pelo nome IANA; desconhecido é erro, como o `RangeError` do `Intl`.
    pub fn por_nome(nome: &str) -> Result<Self, FusoDesconhecido> {
        TABELA
            .iter()
            .find(|(n, ..)| n.eq_ignore_ascii_case(nome))
            .map(|(n, min, regra, sp, sv)| Fuso { nome: (*n).to_string(), padrao_min: *min, regra: *regra, sigla_padrao: *sp, sigla_verao: *sv })
            .ok_or_else(|| FusoDesconhecido(nome.to_string()))
    }

    fn em_verao(&self, ms: i64) -> bool {
        match self.regra {
            Regra::Fixo => false,
            Regra::Eua => {
                let (ano, ..) = civil_from_days(ms.div_euclid(DIA));
                let inicio = dia_domingo(ano, 3, 2) * DIA + 2 * HORA - self.padrao_min * MINUTO;
                let fim = dia_domingo(ano, 11, 1) * DIA + 2 * HORA - (self.padrao_min + 60) * MINUTO;
                ms >= inicio && ms < fim
            }
            Regra::Europa => {
                let (ano, ..) = civil_from_days(ms.div_euclid(DIA));
                let inicio = ultimo_domingo(ano, 3) * DIA + HORA;
                let fim = ultimo_domingo(ano, 10) * DIA + HORA;
                ms >= inicio && ms < fim
            }
        }
    }

    /// Deslocamento em minutos no instante `ms`.
    pub fn deslocamento_min(&self, ms: i64) -> i64 {
        self.padrao_min + if self.em_verao(ms) { 60 } else { 0 }
    }

    /// Sigla curta en-US (`timeZoneName: "short"`): EDT/EST..., senão `GMT±h[:mm]`.
    pub fn sigla(&self, ms: i64) -> String {
        let verao = self.em_verao(ms);
        let sigla = if verao { self.sigla_verao } else { self.sigla_padrao };
        if let Some(s) = sigla {
            return s.to_string();
        }
        let min = self.deslocamento_min(ms);
        if min == 0 {
            return "GMT".into();
        }
        let sinal = if min < 0 { '-' } else { '+' };
        let (h, m) = (min.abs() / 60, min.abs() % 60);
        if m == 0 { format!("GMT{sinal}{h}") } else { format!("GMT{sinal}{h}:{m:02}") }
    }

    fn parede(&self, ms: i64) -> Parede {
        Parede::de(ms + self.deslocamento_min(ms) * MINUTO)
    }
}

fn dia_semana(dias: i64) -> i64 {
    (dias + 4).rem_euclid(7)
}

/// Dia (desde a época) do `n`-ésimo domingo do mês.
fn dia_domingo(ano: i64, mes: i64, n: i64) -> i64 {
    let primeiro = days_from_civil(ano, mes, 1);
    primeiro + (7 - dia_semana(primeiro)) % 7 + (n - 1) * 7
}

fn ultimo_domingo(ano: i64, mes: i64) -> i64 {
    let (a, m) = if mes == 12 { (ano + 1, 1) } else { (ano, mes + 1) };
    let ultimo = days_from_civil(a, m, 1) - 1;
    ultimo - dia_semana(ultimo)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parede {
    ano: i64,
    mes: i64,
    dia: i64,
    hora: i64,
}

impl Parede {
    fn de(ms_local: i64) -> Self {
        let (ano, mes, dia) = civil_from_days(ms_local.div_euclid(DIA));
        Parede { ano, mes, dia, hora: ms_local.rem_euclid(DIA) / HORA }
    }
    fn dia_iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.ano, self.mes, self.dia)
    }
}

/// O idioma do `Intl`: en (ou nenhum) vira en-US; pt-BR tem formato próprio.
fn pt_br(locale: Option<&str>) -> bool {
    matches!(locale, Some(l) if l.eq_ignore_ascii_case("pt-BR") || l.eq_ignore_ascii_case("pt"))
}

fn rotulo_hora(hora: i64, hour12: bool, locale: Option<&str>) -> String {
    if hour12 && !pt_br(locale) {
        let h = if hora % 12 == 0 { 12 } else { hora % 12 };
        let ampm = if hora < 12 { "AM" } else { "PM" };
        format!("{h} {ampm}")
    } else {
        // Hora de 24 h sempre nomeia a hora cheia (os baldes podem começar no meio da hora).
        format!("{hora:02}:00")
    }
}

const MESES_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MESES_PT: [&str; 12] = ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."];

fn fuso_ou_utc(fuso: Option<&Fuso>) -> Fuso {
    fuso.cloned().unwrap_or_else(Fuso::utc)
}

/// `formatHourShort`: hora curta; a hora repetida na volta do horário de verão leva a sigla do fuso.
/// Instante inválido volta como veio.
pub fn format_hour_short(hour_start: &str, fuso: Option<&Fuso>, hour12: bool, locale: Option<&str>) -> String {
    let Some(ms) = parse_instant(hour_start) else { return hour_start.to_string() };
    let fuso = fuso_ou_utc(fuso);
    let parede = fuso.parede(ms);
    let repetida = [-HORA, HORA].iter().any(|d| fuso.parede(ms + d) == parede);
    let rotulo = rotulo_hora(parede.hora, hour12, locale);
    if repetida { format!("{rotulo} {}", fuso.sigla(ms)) } else { rotulo }
}

/// `formatDateTimeShort`: "Aug 11, 12 PM" (en-US) ou "11 de ago., 12:00" (pt-BR).
pub fn format_date_time_short(instant: &str, fuso: Option<&Fuso>, hour12: bool, locale: Option<&str>) -> String {
    let Some(ms) = parse_instant(instant) else { return instant.to_string() };
    let p = fuso_ou_utc(fuso).parede(ms);
    let hora = rotulo_hora(p.hora, hour12, locale);
    if pt_br(locale) {
        format!("{} de {}, {hora}", p.dia, MESES_PT[(p.mes - 1) as usize])
    } else {
        format!("{} {}, {hora}", MESES_EN[(p.mes - 1) as usize], p.dia)
    }
}

/// Textos de "hoje/ontem" (`usageFormatCopy.ts`), en-US e pt-BR.
pub fn relative_day_text(hour: &str, days_ago: u8, locale: Option<&str>) -> String {
    match (pt_br(locale), days_ago) {
        (false, 0) => format!("{hour} today"),
        (false, _) => format!("{hour} yesterday"),
        (true, 0) => format!("{hour} hoje"),
        (true, _) => format!("{hour} ontem"),
    }
}

/// `formatRelativeHourShort`: hoje/ontem pelo dia de calendário no fuso; além disso, data e hora.
pub fn format_relative_hour_short(hour_start: &str, relative_to: &str, fuso: Option<&Fuso>, hour12: bool, locale: Option<&str>) -> String {
    let (Some(ms), Some(referencia)) = (parse_instant(hour_start), parse_instant(relative_to)) else {
        return format_date_time_short(hour_start, fuso, hour12, locale);
    };
    let f = fuso_ou_utc(fuso);
    let dia = |x: i64| parse_day(&f.parede(x).dia_iso()).unwrap_or(0);
    let dias_atras = dia(referencia) - dia(ms);
    let hora = format_hour_short(hour_start, Some(&f), hour12, locale);
    match dias_atras {
        0 | 1 => relative_day_text(&hora, dias_atras as u8, locale),
        _ => format_date_time_short(hour_start, Some(&f), hour12, locale),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageResolution {
    Day,
    Hour,
}

/// `UsageSummaryInput` montado por `makeWindow`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JanelaUso {
    pub since_day: String,
    pub until_day: String,
    pub time_zone: String,
    pub resolution: UsageResolution,
    pub since_time: Option<String>,
    pub until_time: Option<String>,
}

impl JanelaUso {
    pub fn to_json(&self) -> serde_json::Value {
        let mut v = serde_json::json!({
            "sinceDay": self.since_day,
            "untilDay": self.until_day,
            "timeZone": self.time_zone,
            "resolution": if self.resolution == UsageResolution::Hour { "hour" } else { "day" },
        });
        if let (Some(s), Some(u)) = (&self.since_time, &self.until_time) {
            v["sinceTime"] = s.clone().into();
            v["untilTime"] = u.clone().into();
        }
        v
    }
}

/// `makeWindow`: `days` dias de calendário no fuso até hoje, ou as 24 h exatas alinhadas ao minuto.
/// Fuso desconhecido cai para UTC em vez de quebrar.
pub fn make_window(days: i64, now_ms: i64, resolution: UsageResolution, fuso_resolvido: &str) -> JanelaUso {
    let fuso = Fuso::por_nome(fuso_resolvido).unwrap_or_else(|_| Fuso::utc());
    let until_day = fuso.parede(now_ms).dia_iso();
    if resolution == UsageResolution::Hour {
        let until = now_ms.div_euclid(MINUTO) * MINUTO;
        let since = until - 24 * HORA;
        return JanelaUso {
            since_day: fuso.parede(since).dia_iso(),
            until_day: fuso.parede(until).dia_iso(),
            time_zone: fuso.nome.clone(),
            resolution,
            since_time: Some(instant_iso(since)),
            until_time: Some(instant_iso(until)),
        };
    }
    let fim = parse_day(&until_day).unwrap_or(0);
    let (a, m, d) = civil_from_days(fim - (days - 1));
    JanelaUso {
        since_day: format!("{a:04}-{m:02}-{d:02}"),
        until_day,
        time_zone: fuso.nome.clone(),
        resolution,
        since_time: None,
        until_time: None,
    }
}

/// Direção do descompasso de contrato de uso (`UsageContractMismatch.direction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirecaoDescompasso {
    ServerBehind,
    ClientBehind,
}

/// `formatUsageContractMismatch`.
pub fn format_usage_contract_mismatch(environment: &str, direction: DirecaoDescompasso) -> String {
    match direction {
        DirecaoDescompasso::ServerBehind => format!("{environment} runs an older server version and is excluded from totals."),
        DirecaoDescompasso::ClientBehind => {
            format!("This client is older than the server on {environment}; its usage is excluded from totals.")
        }
    }
}
