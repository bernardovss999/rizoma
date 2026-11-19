//! Janelas de limite das assinaturas e o medidor de contexto da thread, sem interface.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `packages/contracts/src/providerUsageLimits.ts` (a janela: id, rótulo, percentual usado, renovação, duração; as
//!   atualizações parciais se juntam pelo id);
//! - `apps/server/src/provider/claudeUsageLimits.ts` (`five_hour` é a sessão de 300 min, `seven_day` a semana de
//!   10.080 min; a utilização do `rate_limit_event` vem de 0 a 1);
//! - `packages/shared/src/usageLimits.ts` (`remainingPercent`, `elapsedShare`, `paceRemainingPercent`, `paceOf`: a
//!   barra do T3 mostra o que resta; o Rizoma segue o Claude e mostra o usado; o ritmo compara o usado com o tempo que passou, com folga de 5 pontos);
//! - `apps/web/src/lib/contextWindow.ts` (`formatContextWindowTokens`) e `chat/ThreadDetailsUsage.tsx` (contexto em
//!   aviso a partir de 80% e em erro a partir de 90%).

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// `five_hour`, `seven_day`, `seven_day_fable`, `primary`…
    pub id: String,
    pub label: String,
    /// De 0 a 100.
    pub used: f64,
    /// Segundos Unix.
    pub resets_at: Option<i64>,
    pub minutes: Option<u32>,
}

/// O nome e a duração de cada janela do Claude.
pub fn claude_window(id: &str) -> (String, Option<u32>) {
    match id {
        "five_hour" | "session" => ("5 horas".into(), Some(300)),
        "seven_day" | "week" => ("Semana".into(), Some(10_080)),
        other => match other.strip_prefix("seven_day_") {
            Some(model) => (format!("Semana · {}", capitalize(model)), Some(10_080)),
            None => (capitalize(&other.replace('_', " ")), None),
        },
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Junta uma atualização às janelas que já se conhece, pelo id; a ordem fica: 5 horas, semana, o resto.
pub fn merge(list: &mut Vec<Window>, update: Window) {
    match list.iter_mut().find(|w| w.id == update.id) {
        Some(w) => *w = update,
        None => list.push(update),
    }
    let rank = |w: &Window| match w.id.as_str() {
        "five_hour" | "session" | "primary" => 0,
        "seven_day" | "week" | "secondary" => 1,
        _ => 2,
    };
    list.sort_by_key(|w| rank(w));
}

/// O que resta, de 0 a 100, arredondado.
pub fn remaining(window: &Window) -> u32 {
    (100.0 - window.used.clamp(0.0, 100.0)).round() as u32
}

/// O quanto foi usado, de 0 a 100, arredondado: é o que a interface mostra (padrão do Claude), nunca o que resta.
pub fn used_percent(window: &Window) -> u32 {
    window.used.clamp(0.0, 100.0).round() as u32
}

/// `81% usado`.
pub fn used_label(window: &Window) -> String {
    format!("{}% usado", used_percent(window))
}

/// `81% usado · semana` (resumos curtos: barra lateral, cartões do Início).
pub fn used_in(pct: f64, what: &str) -> String {
    format!("{}% usado · {what}", pct.clamp(0.0, 100.0).round() as u32)
}

/// Tom da barra de uso: 0 normal, 1 aviso a partir de 75%, 2 crítico a partir de 90%.
pub fn used_tone(window: &Window) -> u8 {
    match used_percent(window) {
        90.. => 2,
        75.. => 1,
        _ => 0,
    }
}

/// Quanto da janela já passou, de 0 a 1.
pub fn elapsed_share(window: &Window, now: i64) -> Option<f64> {
    let resets = window.resets_at?;
    let length = window.minutes? as f64 * 60.0;
    if length <= 0.0 {
        return None;
    }
    Some(((length - (resets - now) as f64) / length).clamp(0.0, 1.0))
}

/// Onde fica a marca de ritmo na barra de uso (o tempo que já passou da janela, em %).
pub fn pace_mark(window: &Window, now: i64) -> Option<u32> {
    elapsed_share(window, now).map(|e| (e * 100.0).round() as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Gastando mais rápido que o tempo passa.
    Ahead,
    On,
    Under,
}

pub fn pace(window: &Window, now: i64) -> Option<Pace> {
    let gap = window.used - elapsed_share(window, now)? * 100.0;
    Some(if gap > 5.0 {
        Pace::Ahead
    } else if gap < -5.0 {
        Pace::Under
    } else {
        Pace::On
    })
}

pub fn pace_label(pace: Pace) -> &'static str {
    match pace {
        Pace::Ahead => "acima do ritmo",
        Pace::On => "no ritmo",
        Pace::Under => "abaixo do ritmo",
    }
}

/// `Redefine em 2d 4h`, `Redefine em 3h 20min`, `Redefine em 12min`.
pub fn resets_in(window: &Window, now: i64) -> Option<String> {
    let secs = (window.resets_at? - now).max(0);
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    Some(if d > 0 {
        format!("Redefine em {d}d {h}h")
    } else if h > 0 {
        format!("Redefine em {h}h {m}min")
    } else {
        format!("Redefine em {}min", m.max(1))
    })
}

/// `formatContextWindowTokens`: 950, 1.2k, 38k, 1.2m (com vírgula, em português).
pub fn tokens_short(value: u64) -> String {
    let v = value as f64;
    let trim = |s: String| s.trim_end_matches(",0").to_string();
    if value < 1_000 {
        value.to_string()
    } else if value < 10_000 {
        trim(format!("{:.1}", v / 1_000.0).replace('.', ",")) + " mil"
    } else if value < 999_500 {
        format!("{} mil", (v / 1_000.0).round() as u64)
    } else {
        trim(format!("{:.1}", v / 1_000_000.0).replace('.', ",")) + " mi"
    }
}

/// O contexto em uso: percentual e tom (0 normal, 1 aviso a partir de 80%, 2 erro a partir de 90%).
pub fn context_level(used: u64, window: u64) -> Option<(f64, u8)> {
    if window == 0 {
        return None;
    }
    let pct = (used as f64 / window as f64 * 100.0).clamp(0.0, 100.0);
    let tone = if pct >= 90.0 {
        2
    } else if pct >= 80.0 {
        1
    } else {
        0
    };
    Some((pct, tone))
}

/// Janela padrão de contexto quando o CLI ainda não disse (o `model-manifest.json` do t3code: Opus 5.5, Sonnet 5.5 e
/// Fable 5.2 com 1 milhão; os demais Claude com 200 mil). O `modelUsage` do fim do turno sempre ganha desta tabela.
pub fn default_context_window(model: &str) -> Option<u64> {
    let m = model.to_ascii_lowercase();
    if m.contains("[1m]") {
        return Some(1_000_000);
    }
    if m.contains("haiku") {
        return Some(200_000);
    }
    if m.starts_with("claude-") || ["opus", "sonnet", "fable"].contains(&m.as_str()) {
        return Some(200_000);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn semana(used: f64, resets_at: i64) -> Window {
        Window { id: "seven_day".into(), label: "Semana".into(), used, resets_at: Some(resets_at), minutes: Some(10_080) }
    }

    // usageLimits.test.ts: a barra mostra o que resta.
    #[test]
    fn barra_mostra_o_que_resta() {
        assert_eq!(remaining(&semana(11.0, 0)), 89);
        assert_eq!(remaining(&semana(130.0, 0)), 0);
        assert_eq!(remaining(&semana(-3.0, 0)), 100);
    }

    // Padrão do Claude: a interface mostra o quanto foi usado e a barra enche conforme o uso.
    #[test]
    fn limite_mostra_o_usado_e_nao_o_que_resta() {
        assert_eq!(used_label(&semana(81.0, 0)), "81% usado");
        assert_eq!(used_label(&semana(80.6, 0)), "81% usado");
        assert_eq!(used_label(&semana(130.0, 0)), "100% usado");
        assert_eq!(used_label(&semana(-3.0, 0)), "0% usado");
        assert_eq!(used_percent(&semana(19.0, 0)), 19, "19% usado, não 81% restante");
        assert_eq!([10.0, 75.0, 90.0].map(|u| used_tone(&semana(u, 0))), [0, 1, 2]);
    }

    #[test]
    fn resumo_curto_do_usado() {
        assert_eq!(used_in(20.4, "semana"), "20% usado · semana");
    }

    #[test]
    fn ritmo_compara_o_usado_com_o_tempo_que_passou() {
        let now = 1_000_000;
        // metade da semana passou
        let half = now + 10_080 * 60 / 2;
        assert_eq!(pace(&semana(50.0, half), now), Some(Pace::On));
        assert_eq!(pace(&semana(70.0, half), now), Some(Pace::Ahead));
        assert_eq!(pace(&semana(20.0, half), now), Some(Pace::Under));
        assert_eq!(pace_mark(&semana(20.0, half), now), Some(50));
        let sem_data = Window { resets_at: None, ..semana(1.0, 0) };
        assert_eq!(pace(&sem_data, now), None);
    }

    #[test]
    fn renovacao_em_dias_horas_e_minutos() {
        let now = 0;
        assert_eq!(resets_in(&semana(0.0, 2 * 86_400 + 4 * 3600 + 59), now).unwrap(), "Redefine em 2d 4h");
        assert_eq!(resets_in(&semana(0.0, 3 * 3600 + 20 * 60), now).unwrap(), "Redefine em 3h 20min");
        assert_eq!(resets_in(&semana(0.0, 5), now).unwrap(), "Redefine em 1min");
        assert_eq!(resets_in(&semana(0.0, -50), now).unwrap(), "Redefine em 1min");
    }

    // contextWindow.test.ts: formatContextWindowTokens
    #[test]
    fn tokens_curtos_como_no_t3code() {
        assert_eq!(tokens_short(950), "950");
        assert_eq!(tokens_short(1_200), "1,2 mil");
        assert_eq!(tokens_short(5_000), "5 mil");
        assert_eq!(tokens_short(38_412), "38 mil");
        assert_eq!(tokens_short(1_000_000), "1 mi");
        assert_eq!(tokens_short(1_250_000), "1,2 mi");
    }

    #[test]
    fn contexto_avisa_em_80_e_alerta_em_90() {
        assert_eq!(context_level(50_000, 200_000), Some((25.0, 0)));
        assert_eq!(context_level(160_000, 200_000).map(|c| c.1), Some(1));
        assert_eq!(context_level(190_000, 200_000).map(|c| c.1), Some(2));
        assert_eq!(context_level(1, 0), None);
    }

    #[test]
    fn janelas_se_juntam_pelo_id_na_ordem_5h_semana_resto() {
        let mut list = Vec::new();
        merge(&mut list, Window { id: "seven_day_fable".into(), ..semana(14.0, 9) });
        merge(&mut list, semana(10.0, 9));
        merge(&mut list, Window { id: "five_hour".into(), label: "5 horas".into(), used: 3.0, resets_at: None, minutes: Some(300) });
        merge(&mut list, semana(12.0, 9));
        assert_eq!(list.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), vec!["five_hour", "seven_day", "seven_day_fable"]);
        assert_eq!(list[1].used, 12.0, "a atualização troca a anterior");
        assert_eq!(claude_window("seven_day_fable"), ("Semana · Fable".into(), Some(10_080)));
        assert_eq!(claude_window("five_hour").1, Some(300));
    }

    #[test]
    fn janela_de_contexto_padrao() {
        assert_eq!(default_context_window("claude-fable-5-2[1m]"), Some(1_000_000));
        assert_eq!(default_context_window("claude-sonnet-5-5"), Some(200_000));
        assert_eq!(default_context_window("gpt-6.1-sol"), None);
    }
}
