//! `Date.parse` para datas ISO 8601, que vários contratos do T3 usam para comparar instantes.
//! Aceita `AAAA-MM-DD`, `AAAA-MM-DDTHH:MM[:SS[.fff]]` com `Z`, `±HH:MM` ou sem fuso (lido como UTC).

fn dias_desde_epoca(ano: i64, mes: i64, dia: i64) -> i64 {
    // Algoritmo de Howard Hinnant (days_from_civil).
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (mes + 9) % 12;
    let doy = (153 * mp + 2) / 5 + dia - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn num(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Milissegundos desde a época, ou `None` (o `NaN` do JS) quando o texto não é uma data ISO válida.
pub fn parse_iso_ms(texto: &str) -> Option<i64> {
    let t = texto.trim();
    let (data, resto) = match t.find(['T', 't', ' ']) {
        Some(i) => (&t[..i], Some(&t[i + 1..])),
        None => (t, None),
    };
    let mut partes = data.split('-');
    let ano_txt = partes.next()?;
    if ano_txt.len() != 4 {
        return None;
    }
    let ano = num(ano_txt)?;
    let mes = partes.next().map(num).unwrap_or(Some(1))?;
    let dia = partes.next().map(num).unwrap_or(Some(1))?;
    if partes.next().is_some() || !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    let mut ms = dias_desde_epoca(ano, mes, dia) * 86_400_000;
    let Some(hora) = resto else { return Some(ms) };
    let (relogio, deslocamento) = if let Some(r) = hora.strip_suffix(['Z', 'z']) {
        (r, 0)
    } else if let Some(i) = hora.rfind(['+', '-']) {
        let (r, fuso) = hora.split_at(i);
        let sinal = if fuso.starts_with('-') { -1 } else { 1 };
        let f = fuso[1..].replace(':', "");
        if f.len() != 4 {
            return None;
        }
        let h = num(&f[..2])?;
        let m = num(&f[2..])?;
        (r, sinal * (h * 60 + m) * 60_000)
    } else {
        (hora, 0)
    };
    let mut campos = relogio.split(':');
    let h = num(campos.next()?)?;
    let m = num(campos.next()?)?;
    let (s, frac) = match campos.next() {
        Some(seg) => match seg.split_once('.') {
            Some((s, f)) => {
                let f3: String = f.chars().chain("000".chars()).take(3).collect();
                (num(s)?, num(&f3)?)
            }
            None => (num(seg)?, 0),
        },
        None => (0, 0),
    };
    if campos.next().is_some() || h > 24 || m > 59 || s > 59 {
        return None;
    }
    ms += ((h * 60 + m) * 60 + s) * 1000 + frac - deslocamento;
    Some(ms)
}
