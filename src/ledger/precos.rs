//! Preços por modelo (LiteLLM e personalizados) e a matriz de uso cruzando modelo, conta, máquina e entrada.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rate {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Prices {
    rates: HashMap<String, Rate>,
}

impl Prices {
    /// Lê o JSON do LiteLLM (o mesmo que o t3code usa). Taxas de cache ausentes caem na de entrada.
    pub fn from_litellm(raw: &str) -> Self {
        let mut rates = HashMap::new();
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) {
            for (name, entry) in map {
                let (Some(input), Some(output)) = (entry["input_cost_per_token"].as_f64(), entry["output_cost_per_token"].as_f64()) else { continue };
                let rate = Rate {
                    input,
                    output,
                    cache_read: entry["cache_read_input_token_cost"].as_f64().unwrap_or(input),
                    cache_write: entry["cache_creation_input_token_cost"].as_f64().unwrap_or(input),
                };
                let short = name.rsplit('/').next().unwrap_or(&name).to_owned();
                rates.entry(short).or_insert(rate);
                rates.insert(name, rate);
            }
        }
        Self { rates }
    }

    pub fn is_empty(&self) -> bool {
        self.rates.is_empty()
    }

    /// Preço personalizado (US$ por milhão de tokens, como o T3 Code) que vale sobre a tabela; o cache cai na entrada.
    pub fn set_custom(&mut self, model: &str, input_per_million: f64, output_per_million: f64) {
        let (input, output) = (input_per_million / 1e6, output_per_million / 1e6);
        self.rates.insert(model.trim().to_owned(), Rate { input, output, cache_read: input, cache_write: input });
    }

    /// O preço do modelo: nome exato, sem o sufixo de data, ou com `.` no lugar de `-` na versão.
    pub fn rate(&self, model: &str) -> Option<Rate> {
        let model = model.trim();
        if let Some(r) = self.rates.get(model) {
            return Some(*r);
        }
        let without_date = model.rsplit_once('-').filter(|(_, d)| d.len() == 8 && d.chars().all(|c| c.is_ascii_digit())).map(|(m, _)| m);
        if let Some(r) = without_date.and_then(|m| self.rates.get(m)) {
            return Some(*r);
        }
        None
    }

    /// Custo equivalente de API. `None` quando o modelo não tem preço conhecido.
    pub fn cost(&self, model: &str, t: &Tokens) -> Option<f64> {
        let r = self.rate(model)?;
        Some(t.uncached as f64 * r.input + t.cache_read as f64 * r.cache_read + t.cache_write as f64 * r.cache_write + t.output as f64 * r.output)
    }

    /// Quanto o cache poupou: o que a leitura custaria como entrada comum menos o que custou.
    pub fn cache_savings(&self, model: &str, t: &Tokens) -> Option<f64> {
        let r = self.rate(model)?;
        Some(t.cache_read as f64 * (r.input - r.cache_read))
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Matriz
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Matrix {
    /// Linhas: modelos, do maior gasto para o menor.
    pub models: Vec<String>,
    /// Colunas: contas (`provedor · conta`).
    pub accounts: Vec<String>,
    pub hosts: Vec<String>,
    pub cells: HashMap<(String, String), Tokens>,
    pub by_model: HashMap<String, Tokens>,
    pub by_account: HashMap<String, Tokens>,
    pub by_surface: BTreeMap<String, Tokens>,
    pub by_day: BTreeMap<String, Tokens>,
    pub by_model_day: HashMap<String, BTreeMap<String, Tokens>>,
    pub total: Tokens,
    /// Custo equivalente de API (modelos com preço conhecido) por entrada, conta e dia.
    pub surface_cost: BTreeMap<String, f64>,
    pub account_cost: HashMap<String, f64>,
    pub day_cost: BTreeMap<String, f64>,
}

pub fn account_column(row: &Row) -> String {
    let provider = match row.provider.as_str() {
        "claude" => "Claude",
        "codex" => "Codex",
        other => other,
    };
    format!("{provider} · {}", row.account)
}

/// Agrega a partir de `since_day` (inclusive). `host` vazio = todas as máquinas.
pub fn matrix(rows: &[Row], since_day: &str, host: &str, prices: &Prices) -> Matrix {
    let mut m = Matrix::default();
    let mut hosts = std::collections::BTreeSet::new();
    for row in rows {
        hosts.insert(row.host.clone());
        if row.day.as_str() < since_day || (!host.is_empty() && row.host != host) {
            continue;
        }
        let column = account_column(row);
        let cost = prices.cost(&row.model, &row.tokens).unwrap_or(0.0);
        *m.surface_cost.entry(surface_label(&row.surface).to_owned()).or_default() += cost;
        *m.account_cost.entry(column.clone()).or_default() += cost;
        *m.day_cost.entry(row.day.clone()).or_default() += cost;
        m.cells.entry((row.model.clone(), column.clone())).or_default().add(&row.tokens);
        m.by_model.entry(row.model.clone()).or_default().add(&row.tokens);
        m.by_account.entry(column).or_default().add(&row.tokens);
        m.by_surface.entry(surface_label(&row.surface).to_owned()).or_default().add(&row.tokens);
        m.by_day.entry(row.day.clone()).or_default().add(&row.tokens);
        m.by_model_day.entry(row.model.clone()).or_default().entry(row.day.clone()).or_default().add(&row.tokens);
        m.total.add(&row.tokens);
    }
    let weight = |model: &str, t: &Tokens| prices.cost(model, t).unwrap_or(0.0) * 1e6 + t.total() as f64 * 1e-6;
    let mut models: Vec<_> = m.by_model.iter().map(|(k, t)| (k.clone(), weight(k, t))).collect();
    models.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    m.models = models.into_iter().map(|(k, _)| k).collect();
    let mut accounts: Vec<_> = m.by_account.iter().map(|(k, t)| (k.clone(), t.total())).collect();
    accounts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    m.accounts = accounts.into_iter().map(|(k, _)| k).collect();
    m.hosts = hosts.into_iter().collect();
    m
}

/// Custo total da matriz com os preços; modelos sem preço ficam de fora e são contados.
pub fn matrix_cost(m: &Matrix, prices: &Prices) -> (f64, Vec<String>) {
    let mut total = 0.0;
    let mut unpriced = Vec::new();
    for (model, t) in &m.by_model {
        match prices.cost(model, t) {
            Some(c) => total += c,
            None => unpriced.push(model.clone()),
        }
    }
    unpriced.sort();
    (total, unpriced)
}

pub fn surface_label(surface: &str) -> &str {
    match surface {
        "sdk-cli" | "sdk-ts" | "sdk-py" => "Headless (claude -p / SDK)",
        "cli" => "Interativo (TUI)",
        "claude-desktop" => "Interativo (Desktop)",
        "claude-vscode" | "vscode" => "Interativo (VS Code)",
        "texto" => "Títulos e commits do Rizoma",
        "codex_exec" | "codex_cli_rs" | "codex" | "exec" => "Codex CLI",
        other if other.starts_with("codex") => "Codex CLI",
        "desconhecida" => "Sem entrada registrada",
        other => other,
    }
}
