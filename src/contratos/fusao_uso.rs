//! Fusão de uso de vários ambientes (T3 `packages/shared/src/usageMerge.ts`).
//!
//! No Rizoma os "ambientes" são as leituras locais (Windows nativo, WSL, instalação empacotada e de
//! desenvolvimento). A mesma pasta de transcrições lida por dois caminhos conta uma vez só: pela
//! chave antiga (host, provedor, pasta, volume) ou pela identidade física, unidas por união-busca.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::contratos::fuso_uso::DirecaoDescompasso;
use crate::contratos::uso_resumo::{UsageBucket, UsageSource, UsageSourceFingerprint, UsageSummary, UsageTokenTotals, USAGE_MERGE_COMPATIBLE_SINCE};

#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentUsage {
    pub environment_id: String,
    pub label: String,
    pub summary: UsageSummary,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderTotals {
    pub provider: String,
    pub cost_usd: f64,
    pub total_tokens: u64,
    pub records: u64,
    pub sessions: u64,
    pub cost_share: f64,
    pub token_share: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelTotals {
    pub model: String,
    pub provider: String,
    pub cost_usd: f64,
    pub total_tokens: u64,
    pub tokens: UsageTokenTotals,
    pub records: u64,
    pub unpriced_records: u64,
    pub unpriced_tokens: f64,
    pub cost_share: f64,
    pub token_share: f64,
}

/// `isModelCostUnknown`: sem preço em todos os registros, o custo é desconhecido (não "grátis").
pub fn is_model_cost_unknown(model: &ModelTotals) -> bool {
    model.records > 0 && model.unpriced_records >= model.records
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CustoTokens {
    pub cost_usd: f64,
    pub total_tokens: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DailyTotals {
    pub day: String,
    pub cost_usd: f64,
    pub total_tokens: u64,
    pub by_provider: BTreeMap<String, CustoTokens>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HourlyTotals {
    pub day: String,
    pub hour_start: String,
    pub cost_usd: f64,
    pub total_tokens: u64,
    pub by_provider: BTreeMap<String, CustoTokens>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CostQuality {
    pub provider_reported_share: f64,
    pub model_priced_share: f64,
    pub unpriced_share: f64,
    pub cache_savings_usd: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CategoryCost {
    pub input: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    pub output: f64,
    pub unsplit: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeedCost {
    pub standard: f64,
    pub fast: f64,
    pub ultrafast: f64,
    pub premium: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageContractMismatch {
    pub environment_id: String,
    pub direction: DirecaoDescompasso,
    pub contract_version: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MergedUsage {
    pub cost_usd: f64,
    pub uncached_input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_creation_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub total_tokens: u64,
    pub records: u64,
    pub sessions: u64,
    pub providers: Vec<ProviderTotals>,
    pub models: Vec<ModelTotals>,
    pub daily: Vec<DailyTotals>,
    pub hourly: Vec<HourlyTotals>,
    pub cost_quality: CostQuality,
    pub category_cost: CategoryCost,
    pub speed_cost: SpeedCost,
    pub duplicate_sources: Vec<String>,
    pub contributing_environments: Vec<String>,
    pub contract_mismatches: Vec<UsageContractMismatch>,
}

/// `isCompatibleUsageContractVersion`.
pub fn is_compatible_usage_contract_version(version: u32, expected: u32) -> bool {
    version >= USAGE_MERGE_COMPATIBLE_SINCE && version <= expected
}

// volumeId separa máquinas com o mesmo host e a mesma pasta.
fn fingerprint_key(f: &UsageSourceFingerprint) -> String {
    format!("{} {} {} {}", f.host_id, f.provider, f.resolved_home_path, f.volume_id)
}

struct Identidade {
    pai: HashMap<String, String>,
}

impl Identidade {
    fn achar(&mut self, chave: &str) -> String {
        match self.pai.get(chave).cloned() {
            None => chave.to_string(),
            Some(p) if p == chave => p,
            Some(p) => {
                let raiz = self.achar(&p);
                self.pai.insert(chave.to_string(), raiz.clone());
                raiz
            }
        }
    }

    fn nova(ambientes: &[&EnvironmentUsage]) -> Self {
        let mut id = Identidade { pai: HashMap::new() };
        for amb in ambientes {
            for fonte in &amb.summary.sources {
                let Some(fisico) = &fonte.fingerprint.physical_source_id else { continue };
                let antiga = id.achar(&fingerprint_key(&fonte.fingerprint));
                let fisica = id.achar(&format!("\u{0}{}\u{0}{fisico}", fonte.fingerprint.provider));
                if antiga != fisica {
                    id.pai.insert(antiga, fisica);
                }
            }
        }
        id
    }

    fn chave(&mut self, f: &UsageSourceFingerprint) -> String {
        self.achar(&fingerprint_key(f))
    }
}

fn buckets_da_fonte<'a>(summary: &'a UsageSummary, fonte: &UsageSource) -> Vec<&'a UsageBucket> {
    let mesmas = summary.sources.iter().filter(|e| e.fingerprint.provider == fonte.fingerprint.provider).count();
    summary
        .buckets
        .iter()
        .filter(|b| {
            b.provider == fonte.fingerprint.provider
                && (b.source_path.as_deref() == Some(fonte.fingerprint.resolved_home_path.as_str())
                    || (b.source_path.is_none() && mesmas == 1))
        })
        .collect()
}

fn bucket_key(b: &UsageBucket) -> (String, Option<String>, String, String) {
    (b.day.clone(), b.hour_start.clone(), b.provider.clone(), b.model.clone())
}

fn bucket_tokens(b: &UsageBucket) -> u64 {
    // reasoningTokens já está dentro de outputTokens.
    b.totals.uncached_input_tokens + b.totals.cached_input_tokens + b.totals.cache_creation_tokens + b.totals.output_tokens
}

fn instante(texto: &str) -> i64 {
    crate::contratos::formato_uso::parse_instant(texto).unwrap_or(0)
}

/// Ponteiro de identidade de um bucket (o T3 usa `Set<UsageBucket>` por referência).
type IdBucket = (usize, usize);

/// `mergeUsage`.
pub fn merge_usage(ambientes: &[EnvironmentUsage], expected_contract_version: u32) -> MergedUsage {
    if ambientes.is_empty() {
        return MergedUsage::default();
    }
    let mut atuais: Vec<(usize, &EnvironmentUsage)> = Vec::new();
    let mut contract_mismatches = Vec::new();
    for (i, amb) in ambientes.iter().enumerate() {
        let v = amb.summary.contract_version;
        if is_compatible_usage_contract_version(v, expected_contract_version) {
            atuais.push((i, amb));
        } else {
            contract_mismatches.push(UsageContractMismatch {
                environment_id: amb.environment_id.clone(),
                direction: if v < expected_contract_version { DirecaoDescompasso::ServerBehind } else { DirecaoDescompasso::ClientBehind },
                contract_version: v,
            });
        }
    }
    let refs: Vec<&EnvironmentUsage> = atuais.iter().map(|(_, a)| *a).collect();
    let mut ident = Identidade::nova(&refs);

    // claimSources: a leitura mais nova de cada pasta é a dona; ok > partial > failed.
    let mut ordenados = atuais.clone();
    ordenados.sort_by(|(_, a), (_, b)| {
        instante(&b.summary.read_at).cmp(&instante(&a.summary.read_at)).then_with(|| a.environment_id.cmp(&b.environment_id))
    });
    // dona: chave -> (índice do ambiente, índice da fonte)
    let mut dona: HashMap<String, (usize, usize)> = HashMap::new();
    let mut sessoes_por_chave: HashMap<String, u64> = HashMap::new();
    let mut duplicates = Vec::new();
    for status in ["ok", "partial", "failed"] {
        for (ia, amb) in &ordenados {
            for (if_, fonte) in amb.summary.sources.iter().enumerate() {
                if fonte.status != status {
                    continue;
                }
                let k = ident.chave(&fonte.fingerprint);
                if dona.contains_key(&k) {
                    duplicates.push(format!("{}: {}", amb.label, fonte.fingerprint.resolved_home_path));
                    continue;
                }
                dona.insert(k.clone(), (*ia, if_));
                sessoes_por_chave.insert(k, fonte.distinct_sessions);
            }
        }
    }

    // Células só da leitura parcial mais nova entram; as que se sobrepõem, não (contaria em dobro).
    let mut vistas: HashMap<String, HashSet<(String, Option<String>, String, String)>> = HashMap::new();
    let mut suplementares: HashMap<usize, HashSet<IdBucket>> = HashMap::new();
    for (ia, amb) in &ordenados {
        for fonte in &amb.summary.sources {
            if fonte.status != "partial" {
                continue;
            }
            let k = ident.chave(&fonte.fingerprint);
            let Some(&(da, df)) = dona.get(&k) else { continue };
            let dono_amb = &ambientes[da];
            let dono_fonte = &dono_amb.summary.sources[df];
            if dono_fonte.status != "ok"
                || instante(&amb.summary.read_at) <= instante(&dono_amb.summary.read_at)
                || amb.summary.model_filter != dono_amb.summary.model_filter
            {
                continue;
            }
            let vistas_k = vistas.entry(k.clone()).or_insert_with(|| buckets_da_fonte(&dono_amb.summary, dono_fonte).into_iter().map(bucket_key).collect());
            let mut adicionou = false;
            for b in buckets_da_fonte(&amb.summary, fonte) {
                let cel = bucket_key(b);
                if vistas_k.contains(&cel) {
                    continue;
                }
                vistas_k.insert(cel);
                let ib = amb.summary.buckets.iter().position(|x| std::ptr::eq(x, b)).unwrap_or(usize::MAX);
                suplementares.entry(*ia).or_default().insert((*ia, ib));
                adicionou = true;
            }
            if adicionou {
                let atual = sessoes_por_chave.get(&k).copied().unwrap_or(0);
                sessoes_por_chave.insert(k, atual.max(fonte.distinct_sessions));
            }
        }
    }

    let mut m = MergedUsage { contract_mismatches, duplicate_sources: duplicates, ..Default::default() };
    let mut cache_savings = 0.0;
    let mut provider_reported = 0u64;
    let mut unpriced = 0u64;
    let mut cat = CategoryCost::default();
    let mut vel = SpeedCost::default();
    let mut prov: Vec<(String, CustoTokens, u64, u64)> = Vec::new();
    let mut modelos: Vec<(String, ModelTotals)> = Vec::new();
    let mut dias: BTreeMap<String, DailyTotals> = BTreeMap::new();
    let mut horas: BTreeMap<String, HourlyTotals> = BTreeMap::new();

    fn prov_mut<'a>(prov: &'a mut Vec<(String, CustoTokens, u64, u64)>, p: &str) -> &'a mut (String, CustoTokens, u64, u64) {
        if let Some(i) = prov.iter().position(|e| e.0 == p) {
            &mut prov[i]
        } else {
            prov.push((p.to_string(), CustoTokens::default(), 0, 0));
            prov.last_mut().unwrap()
        }
    }

    for (ia, amb) in &atuais {
        // ownedContribution: por fonte, não por ambiente; só a leitura vencedora conta.
        let mut provs_donos: HashSet<String> = HashSet::new();
        let mut fontes_donas: HashSet<(String, String)> = HashSet::new();
        let mut sessoes_por_prov: Vec<(String, u64)> = Vec::new();
        for (if_, fonte) in amb.summary.sources.iter().enumerate() {
            if fonte.status == "missing" {
                continue;
            }
            let k = ident.chave(&fonte.fingerprint);
            if dona.get(&k) == Some(&(*ia, if_)) {
                let p = fonte.fingerprint.provider.clone();
                provs_donos.insert(p.clone());
                fontes_donas.insert((p.clone(), fonte.fingerprint.resolved_home_path.clone()));
                let s = sessoes_por_chave.get(&k).copied().unwrap_or(fonte.distinct_sessions);
                match sessoes_por_prov.iter_mut().find(|e| e.0 == p) {
                    Some(e) => e.1 += s,
                    None => sessoes_por_prov.push((p, s)),
                }
            }
        }
        let sup = suplementares.get(ia);
        let buckets: Vec<&UsageBucket> = amb
            .summary
            .buckets
            .iter()
            .enumerate()
            .filter(|(ib, b)| {
                sup.is_some_and(|s| s.contains(&(*ia, *ib)))
                    || match &b.source_path {
                        None => provs_donos.contains(&b.provider),
                        Some(sp) => fontes_donas.contains(&(b.provider.clone(), sp.clone())),
                    }
            })
            .map(|(_, b)| b)
            .collect();
        if !buckets.is_empty() {
            m.contributing_environments.push(amb.environment_id.clone());
        }
        for (p, s) in sessoes_por_prov {
            m.sessions += s;
            if s == 0 {
                continue;
            }
            prov_mut(&mut prov, &p).3 += s;
        }
        for b in buckets {
            let tokens = bucket_tokens(b);
            m.cost_usd += b.cost_usd;
            cache_savings += b.cache_savings_usd;
            m.uncached_input_tokens += b.totals.uncached_input_tokens;
            m.cached_input_tokens += b.totals.cached_input_tokens;
            m.cache_creation_tokens += b.totals.cache_creation_tokens;
            m.output_tokens += b.totals.output_tokens;
            m.reasoning_tokens += b.totals.reasoning_tokens;
            m.records += b.records;
            unpriced += b.unpriced_records;
            if b.cost_source == "providerReported" {
                provider_reported += b.records;
            }
            if let Some(c) = &b.category_cost_usd {
                cat.input += c.input;
                cat.cache_read += c.cache_read;
                cat.cache_write += c.cache_write;
                cat.output += c.output;
            }
            vel.fast += b.fast_cost_usd.unwrap_or(0.0);
            vel.ultrafast += b.ultrafast_cost_usd.unwrap_or(0.0);
            vel.premium += b.speed_premium_usd.unwrap_or(0.0);

            let e = prov_mut(&mut prov, &b.provider);
            e.1.cost_usd += b.cost_usd;
            e.1.total_tokens += tokens;
            e.2 += b.records;

            let chave_modelo = format!("{} {}", b.provider, b.model);
            let pos = match modelos.iter().position(|(k, _)| *k == chave_modelo) {
                Some(i) => i,
                None => {
                    modelos.push((
                        chave_modelo,
                        ModelTotals {
                            model: b.model.clone(),
                            provider: b.provider.clone(),
                            cost_usd: 0.0,
                            total_tokens: 0,
                            tokens: UsageTokenTotals { uncached_input_tokens: 0, cached_input_tokens: 0, cache_creation_tokens: 0, output_tokens: 0, reasoning_tokens: 0 },
                            records: 0,
                            unpriced_records: 0,
                            unpriced_tokens: 0.0,
                            cost_share: 0.0,
                            token_share: 0.0,
                        },
                    ));
                    modelos.len() - 1
                }
            };
            let mt = &mut modelos[pos].1;
            mt.cost_usd += b.cost_usd;
            mt.total_tokens += tokens;
            mt.tokens.uncached_input_tokens += b.totals.uncached_input_tokens;
            mt.tokens.cached_input_tokens += b.totals.cached_input_tokens;
            mt.tokens.cache_creation_tokens += b.totals.cache_creation_tokens;
            mt.tokens.output_tokens += b.totals.output_tokens;
            mt.tokens.reasoning_tokens += b.totals.reasoning_tokens;
            mt.records += b.records;
            mt.unpriced_records += b.unpriced_records;
            if let Some(t) = b.unpriced_tokens {
                mt.unpriced_tokens += t as f64;
            } else if b.records > 0 {
                mt.unpriced_tokens += tokens as f64 * b.unpriced_records as f64 / b.records as f64;
            }

            let d = dias.entry(b.day.clone()).or_insert_with(|| DailyTotals { day: b.day.clone(), cost_usd: 0.0, total_tokens: 0, by_provider: BTreeMap::new() });
            d.cost_usd += b.cost_usd;
            d.total_tokens += tokens;
            let dp = d.by_provider.entry(b.provider.clone()).or_default();
            dp.cost_usd += b.cost_usd;
            dp.total_tokens += tokens;

            if let Some(hs) = &b.hour_start {
                let h = horas.entry(hs.clone()).or_insert_with(|| HourlyTotals {
                    day: b.day.clone(),
                    hour_start: hs.clone(),
                    cost_usd: 0.0,
                    total_tokens: 0,
                    by_provider: BTreeMap::new(),
                });
                h.cost_usd += b.cost_usd;
                h.total_tokens += tokens;
                let hp = h.by_provider.entry(b.provider.clone()).or_default();
                hp.cost_usd += b.cost_usd;
                hp.total_tokens += tokens;
            }
        }
    }

    m.total_tokens = m.uncached_input_tokens + m.cached_input_tokens + m.cache_creation_tokens + m.output_tokens;
    let (custo, total) = (m.cost_usd, m.total_tokens);
    let parte = |v: f64, t: f64| if t == 0.0 { 0.0 } else { v / t };
    m.providers = prov
        .into_iter()
        .map(|(p, ct, records, sessions)| ProviderTotals {
            provider: p,
            cost_usd: ct.cost_usd,
            total_tokens: ct.total_tokens,
            records,
            sessions,
            cost_share: parte(ct.cost_usd, custo),
            token_share: parte(ct.total_tokens as f64, total as f64),
        })
        .collect();
    m.providers.sort_by(|a, b| b.cost_usd.total_cmp(&a.cost_usd));
    m.models = modelos
        .into_iter()
        .map(|(_, mut mt)| {
            mt.cost_share = parte(mt.cost_usd, custo);
            mt.token_share = parte(mt.total_tokens as f64, total as f64);
            mt
        })
        .collect();
    m.models.sort_by(|a, b| b.cost_usd.total_cmp(&a.cost_usd).then(b.total_tokens.cmp(&a.total_tokens)));
    m.daily = dias.into_values().collect();
    m.hourly = horas.into_values().collect();
    let r = m.records as f64;
    m.cost_quality = CostQuality {
        provider_reported_share: parte(provider_reported as f64, r),
        unpriced_share: parte(unpriced as f64, r),
        model_priced_share: parte(r - provider_reported as f64 - unpriced as f64, r),
        cache_savings_usd: cache_savings,
    };
    cat.unsplit = (custo - cat.input - cat.cache_read - cat.cache_write - cat.output).max(0.0);
    m.category_cost = cat;
    vel.standard = (custo - vel.fast - vel.ultrafast).max(0.0);
    m.speed_cost = vel;
    m
}
