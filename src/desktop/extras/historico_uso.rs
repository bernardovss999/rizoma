//! O histórico de uso em matriz (conta, modelo, máquina e entrada) e os preços.

use super::*;

impl Desktop {
    /// Põe os preços personalizados das Configurações por cima da tabela.
    pub(in crate::desktop) fn apply_custom_prices(&mut self) {
        for (model, [input, output]) in self.padroes().prices {
            self.ex.prices.set_custom(&model, input, output);
        }
    }

    pub(in crate::desktop) fn refresh_history(&mut self, ctx: &egui::Context, force: bool) {
        if self.ex.loading {
            return;
        }
        let now = ctx.input(|i| i.time);
        if !force && self.ex.loaded_at.is_some_and(|at| now - at < 120.0) {
            return;
        }
        let Some(local) = &self.local else { return };
        let data = local.data_path("");
        let accounts = self.ag.accounts.clone();
        self.ex.loading = true;
        let (tx, wake) = (self.ex.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let started = std::time::Instant::now();
            let share = ledger::share_dir(&data);
            let result = ledger::refresh(&data, &share, &accounts, &mut |_, _| {});
            let prices = ledger::prices(&data);
            let _ = tx.send(Job::History(result, prices, started.elapsed().as_secs_f64()));
            wake.request_repaint();
        });
    }

    pub(in crate::desktop) fn history_matrix(&self) -> ledger::Matrix {
        let days = PERIODS[self.ex.period.min(PERIODS.len() - 1)].0;
        let today = ledger::local_day(threads::now_ms() as i64, ledger::local_offset_secs());
        let key = (self.ex.period, self.ex.host.clone(), self.ex.data_gen, today.clone());
        if let Some((_, m)) = self.ex.matrices.borrow().iter().find(|(k, _)| *k == key) {
            return m.clone();
        }
        self.ex.matrix_runs.set(self.ex.matrix_runs.get() + 1);
        let m = ledger::matrix(&self.ex.rows, &ledger::day_minus(&today, days - 1), &self.ex.host, &self.ex.prices);
        let mut cache = self.ex.matrices.borrow_mut();
        if cache.len() >= 6 {
            cache.remove(0);
        }
        cache.push((key, m.clone()));
        m
    }

    /// O resumo curto no Uso do Início: custo, tokens, cache e a divisão headless × interativo dos últimos 7 dias.
    pub(in crate::desktop) fn history_compact(&mut self, ui: &mut Ui) {
        self.refresh_history(&ui.ctx().clone(), false);
        section_title(ui, "Histórico (7 dias, todas as contas)");
        if self.ex.rows.is_empty() {
            ui.horizontal(|ui| {
                if self.ex.loading {
                    ui.spinner();
                }
                ui.label(RichText::new(if self.ex.loading { "Lendo as transcrições…" } else { "Sem histórico lido ainda." }).size(tipo::CONTROLE).color(c_muted()));
            });
            return;
        }
        let saved = self.ex.period;
        self.ex.period = 1;
        let m = self.history_matrix();
        self.ex.period = saved;
        let (cost, _) = ledger::matrix_cost(&m, &self.ex.prices);
        ui.label(RichText::new(format!("{} equivalentes de API · {} tokens · {:.0}% da entrada no cache", fontes::money(cost), fontes::human_tokens(m.total.total()), m.total.cache_hit() * 100.0)).size(tipo::CORPO).color(c_ink()));
        for (surface, tokens) in &m.by_surface {
            let c = m.surface_cost.get(surface).copied().unwrap_or(0.0);
            ui.label(RichText::new(format!("{surface}: {} · {} pedidos", fontes::money(c), int_br(tokens.requests))).size(tipo::SECUNDARIO).color(c_muted()));
        }
        if ui.add(egui::Label::new(RichText::new("Ver a matriz completa").size(tipo::CONTROLE).color(c_destaque_texto()).underline()).sense(Sense::click())).clicked() {
            self.page = Page::Apps;
            self.close_overlay(&ui.ctx().clone());
        }
    }

}

/// Os três provedores que o histórico compara lado a lado, sempre nesta ordem.
pub(in crate::desktop) const PROVIDERS: [&str; 3] = ["Claude", "Codex", "Grok"];

/// Soma de um provedor no período: o mesmo conjunto de números para os três.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::desktop) struct ProviderSum {
    pub name: &'static str,
    pub cost: f64,
    pub tokens: u64,
    pub requests: u64,
    /// Fração da entrada lida do cache (0 a 1).
    pub cache: f64,
    pub has_data: bool,
}

/// Provedor de uma coluna `provedor · conta` da matriz.
pub(in crate::desktop) fn provider_of(column: &str) -> &'static str {
    let head = column.split(" · ").next().unwrap_or(column).to_lowercase();
    if head.contains("grok") || head.contains("xai") {
        "Grok"
    } else if head.contains("codex") || head.contains("openai") || head.contains("chatgpt") {
        "Codex"
    } else {
        "Claude"
    }
}

/// Junta a matriz em Claude, Codex e Grok. Provedor sem linha nenhuma volta com `has_data = false`.
pub(in crate::desktop) fn provider_sums(m: &ledger::Matrix, prices: &ledger::Prices) -> [ProviderSum; 3] {
    let mut out = PROVIDERS.map(|name| ProviderSum { name, ..Default::default() });
    let mut tokens: [ledger::Tokens; 3] = Default::default();
    for ((model, column), t) in &m.cells {
        let i = PROVIDERS.iter().position(|p| *p == provider_of(column)).unwrap_or(0);
        out[i].cost += prices.cost(model, t).unwrap_or(0.0);
        out[i].has_data = true;
        tokens[i].add(t);
    }
    for (sum, t) in out.iter_mut().zip(tokens.iter()) {
        sum.tokens = t.total();
        sum.requests = t.requests;
        sum.cache = t.cache_hit();
    }
    out
}

/// Nome curto da coluna: `Claude · Padrão` vira `Claude`, `Codex · Codex` vira `Codex`; contas nomeadas ficam.
pub(in crate::desktop) fn account_short(column: &str) -> String {
    match column.split_once(" · ") {
        Some((provider, account)) if account.eq_ignore_ascii_case(provider) || account == "Padrão" || account.is_empty() || account.eq_ignore_ascii_case("padrao") => provider.to_owned(),
        Some((provider, account)) => format!("{provider} {account}"),
        None => column.to_owned(),
    }
}

/// Nome amigável do modelo: `claude-opus-5-5` vira `Opus 5.5`, `gpt-6.2-astra` vira `GPT-6.2 Astra`.
pub(in crate::desktop) fn model_name(id: &str) -> String {
    if id.contains("claude") {
        crate::t3::models::versioned_label(id, "")
    } else {
        crate::ecosystem::pretty(id)
    }
}

/// Inteiro com separador de milhar do pt-BR: `24507` vira `24.507`.
pub(in crate::desktop) fn int_br(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Fração como porcentagem do pt-BR: `0.978` vira `97,8%`.
pub(in crate::desktop) fn pct_br(fraction: f64) -> String {
    format!("{:.1}%", fraction * 100.0).replace('.', ",")
}

#[cfg(test)]
mod testes_historico {
    use super::*;

    fn tokens(n: u64, requests: u64) -> ledger::Tokens {
        ledger::Tokens { uncached: n, requests, ..Default::default() }
    }

    // Bug original: o histórico misturava tudo e repetia "Codex · Codex" e "Claude · Padrão" nas colunas.
    #[test]
    fn colunas_sem_nome_redundante() {
        assert_eq!(account_short("Codex · Codex"), "Codex");
        assert_eq!(account_short("Claude · Padrão"), "Claude");
        assert_eq!(account_short("Claude · Trabalho"), "Claude Trabalho");
    }

    // Bug original: pedidos e porcentagens saíam sem formatação pt-BR ("24507", "97.8%").
    #[test]
    fn numeros_em_pt_br() {
        assert_eq!(int_br(24_507), "24.507");
        assert_eq!(int_br(7), "7");
        assert_eq!(int_br(1_234_567), "1.234.567");
        assert_eq!(pct_br(0.978), "97,8%");
        assert_eq!(fontes::money(2597.0), "US$ 2.597,00");
    }

    // Bug original: não havia blocos equivalentes por provedor; o Grok sem dado nem aparecia.
    #[test]
    fn tres_blocos_equivalentes_com_grok_sem_dados() {
        let mut m = ledger::Matrix::default();
        m.cells.insert(("claude-opus-5-5".into(), "Claude · Padrão".into()), tokens(1000, 3));
        m.cells.insert(("gpt-6.2-sol".into(), "Codex · Codex".into()), tokens(500, 2));
        let sums = provider_sums(&m, &ledger::Prices::default());
        assert_eq!(sums.iter().map(|s| s.name).collect::<Vec<_>>(), PROVIDERS);
        assert!(sums[0].has_data && sums[1].has_data && !sums[2].has_data);
        assert_eq!((sums[0].tokens, sums[0].requests), (1000, 3));
        assert_eq!((sums[1].tokens, sums[1].requests), (500, 2));
        assert_eq!(sums[2].tokens, 0);
    }

    #[test]
    fn modelos_com_nome_amigavel() {
        assert_eq!(model_name("claude-opus-5-5"), "Opus 5.5");
        assert!(model_name("gpt-6.2-astra").starts_with("GPT-6.2"));
    }

    // Bug original (image-7): Claude Desktop com "Semana 0% usado" e a barra preenchida. A animação da barra era
    // chaveada só por `seven_day`, igual à do Claude no cartão vizinho, e as duas brigavam pelo mesmo valor.
    #[test]
    fn barra_de_limite_nao_herda_o_valor_do_cartao_vizinho() {
        let claude = Window { id: "seven_day".into(), label: "Semana".into(), used: 39.0, resets_at: None, minutes: Some(10_080) };
        let desktop = Window { used: 0.0, ..claude.clone() };
        assert_ne!(super::super::limit_anim_salt(&claude), super::super::limit_anim_salt(&desktop));
        assert_eq!(super::super::bar_shown(0.13, 0), 0.0);
        assert_eq!(super::super::bar_shown(0.39, 39), 0.39);
    }
}