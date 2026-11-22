//! Chaves fracionárias da seção fixada (`pinOrderKey.ts`).

const DIGITS: &str = "abcdefghijklmnopqrstuvwxyz";

fn digit_at(index: usize) -> char {
    DIGITS.chars().nth(index).unwrap_or('a')
}

fn valid(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| DIGITS.contains(c)) && !key.ends_with('a')
}

fn midpoint(a: &str, b: &str) -> String {
    if !b.is_empty() && a >= b {
        return String::new();
    }
    if !b.is_empty() {
        let mut n = 0;
        let a_chars: Vec<char> = a.chars().collect();
        let b_chars: Vec<char> = b.chars().collect();
        while n < b_chars.len() && a_chars.get(n).copied().unwrap_or('a') == b_chars[n] {
            n += 1;
        }
        if n > 0 {
            return format!("{}{}", &b[..n], midpoint(&a.get(n..).unwrap_or(""), &b[n..]));
        }
    }
    let digit_a = if a.is_empty() { 0 } else { DIGITS.find(a.chars().next().unwrap_or('a')).unwrap_or(0) };
    let digit_b = if b.is_empty() { DIGITS.len() } else { DIGITS.find(b.chars().next().unwrap_or('a')).unwrap_or(0) };
    if digit_b - digit_a > 1 {
        return digit_at(digit_a + (digit_b - digit_a) / 2 + ((digit_a + digit_b) % 2)).to_string();
    }
    // `Math.round((digitA + digitB) / 2)` para positivos é metade para cima.
    if b.chars().count() > 1 {
        return b.chars().next().unwrap_or('a').to_string();
    }
    format!("{}{}", digit_at(digit_a), midpoint(a.get(1..).unwrap_or(""), ""))
}

pub fn pin_order_key_between(before: Option<&str>, after: Option<&str>) -> Option<String> {
    let a = before.unwrap_or("");
    let b = after.unwrap_or("");
    if !a.is_empty() && !valid(a) {
        return None;
    }
    if !b.is_empty() && !valid(b) {
        return None;
    }
    if !b.is_empty() && a >= b {
        return None;
    }
    let key = midpoint(a, b);
    if key.is_empty() { None } else { Some(key) }
}

pub fn top_of_pinned_run_order_key<'a>(keys: impl IntoIterator<Item = Option<&'a str>>) -> Option<String> {
    let mut first: Option<&str> = None;
    for key in keys {
        let Some(key) = key else { continue };
        if first.is_none_or(|current| key < current) {
            first = Some(key);
        }
    }
    pin_order_key_between(None, first)
}

pub fn generate_spread_pin_order_keys(count: usize) -> Vec<String> {
    let base = DIGITS.len() as f64;
    let mut width = 2usize;
    let mut space = base.powi(width as i32);
    while space <= ((count + 1) * 2) as f64 {
        width += 1;
        space *= base;
    }
    let step = space / (count + 1) as f64;
    let mut keys = Vec::with_capacity(count);
    for i in 0..count {
        let mut value = (step * (i + 1) as f64).round() as i64;
        if value.rem_euclid(DIGITS.len() as i64) == 0 {
            value += 1;
        }
        let mut key = String::new();
        for _ in 0..width {
            let index = value.rem_euclid(DIGITS.len() as i64) as usize;
            key.insert(0, digit_at(index));
            value /= DIGITS.len() as i64;
        }
        keys.push(key);
    }
    keys
}
