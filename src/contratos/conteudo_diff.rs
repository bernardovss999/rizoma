//! Carregar o conteúdo inteiro de um arquivo do diff para expandir o contexto: pede o antes e o
//! depois (pelo caminho exato, com espaços nas pontas) e recusa quando o conteúdo mudou desde que o
//! diff foi calculado (as posições dos trechos já não batem), para não desenhar trechos corrompidos.
//!
//! Portions adapted from t3code (`apps/web/src/lib/diffFileContents.ts`), Copyright (c) 2026 T3
//! Tools Inc., MIT. Inclui um leitor mínimo de patch de um arquivo no formato que o Pierre entrega
//! (`FileDiffMetadata`: linhas de cada lado por trecho, com o índice do primeiro de cada trecho).

/// Um trecho (`hunk`) com as posições dos dois lados.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrechoDiff {
    pub deletion_start: usize,
    pub deletion_count: usize,
    pub deletion_line_index: usize,
    pub addition_start: usize,
    pub addition_count: usize,
    pub addition_line_index: usize,
}

/// `FileDiffMetadata` no recorte que o carregador lê.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetaDiffArquivo {
    pub name: String,
    pub prev_name: Option<String>,
    /// `change`, `new`, `deleted`, `rename-pure` ou `rename-changed`.
    pub tipo: String,
    pub hunks: Vec<TrechoDiff>,
    /// O lado antigo de cada trecho (contexto e removidas), em ordem.
    pub deletion_lines: Vec<String>,
    /// O lado novo de cada trecho (contexto e adicionadas), em ordem.
    pub addition_lines: Vec<String>,
}

fn nome_cabecalho(resto: &str, prefixo: &str) -> Option<String> {
    if resto == "/dev/null" {
        return None;
    }
    // O git acrescenta um TAB quando o nome termina em espaço.
    // Nome com espaço ou barra invertida vem entre aspas, com os escapes do C (os do JSON nos casos
    // que aparecem).
    let r = resto.strip_suffix('\t').unwrap_or(resto);
    let r = if r.starts_with('"') { serde_json::from_str::<String>(r).unwrap_or_else(|_| r.to_string()) } else { r.to_string() };
    Some(r.strip_prefix(prefixo).unwrap_or(&r).to_string())
}

fn faixa(s: &str) -> Option<(usize, usize)> {
    let (a, b) = match s.split_once(',') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    Some((a.parse().ok()?, match b {
        Some(b) => b.parse().ok()?,
        None => 1,
    }))
}

/// Lê o patch de um arquivo (`diff --git`, `rename from/to`, `---`/`+++`, trechos `@@`).
pub fn ler_patch_arquivo(patch: &str) -> Option<MetaDiffArquivo> {
    let mut m = MetaDiffArquivo { tipo: "change".into(), ..Default::default() };
    let (mut de, mut para, mut renome) = (None::<String>, None::<String>, false);
    let mut novo = false;
    let mut apagado = false;
    let mut atual: Option<TrechoDiff> = None;
    let linhas: Vec<&str> = patch.split_inclusive('\n').collect();
    let mut i = 0;
    let fecha = |t: Option<TrechoDiff>, m: &mut MetaDiffArquivo| {
        if let Some(t) = t {
            m.hunks.push(t);
        }
    };
    while i < linhas.len() {
        let bruta = linhas[i];
        let l = bruta.strip_suffix('\n').unwrap_or(bruta);
        i += 1;
        if let Some(h) = l.strip_prefix("@@ -") {
            let (velho, resto) = h.split_once(" +")?;
            let novo_lado = resto.split_once(" @@").map(|(a, _)| a).unwrap_or(resto.trim_end_matches(" @@"));
            let (ds, dc) = faixa(velho)?;
            let (as_, ac) = faixa(novo_lado)?;
            let t = TrechoDiff {
                deletion_start: ds,
                deletion_count: dc,
                deletion_line_index: m.deletion_lines.len(),
                addition_start: as_,
                addition_count: ac,
                addition_line_index: m.addition_lines.len(),
            };
            let anterior = atual.replace(t);
            fecha(anterior, &mut m);
            continue;
        }
        if atual.is_some() {
            match l.chars().next() {
                Some(' ') => {
                    m.deletion_lines.push(bruta[1..].to_string());
                    m.addition_lines.push(bruta[1..].to_string());
                }
                Some('-') => m.deletion_lines.push(bruta[1..].to_string()),
                Some('+') => m.addition_lines.push(bruta[1..].to_string()),
                Some('\\') => {
                    // "\ No newline at end of file": a linha anterior fica sem quebra.
                    let anterior = linhas.get(i.wrapping_sub(2)).copied().unwrap_or("");
                    let lado = if anterior.starts_with('+') { &mut m.addition_lines } else { &mut m.deletion_lines };
                    if let Some(u) = lado.last_mut() {
                        if u.ends_with('\n') {
                            u.pop();
                        }
                    }
                    if anterior.starts_with(' ') {
                        if let Some(u) = m.addition_lines.last_mut() {
                            if u.ends_with('\n') {
                                u.pop();
                            }
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if let Some(r) = l.strip_prefix("rename from ") {
            de = Some(r.to_string());
            renome = true;
        } else if let Some(r) = l.strip_prefix("rename to ") {
            para = Some(r.to_string());
            renome = true;
        } else if l.starts_with("new file mode") {
            novo = true;
        } else if l.starts_with("deleted file mode") {
            apagado = true;
        } else if let Some(r) = l.strip_prefix("--- ") {
            if de.is_none() {
                de = nome_cabecalho(r, "a/");
            }
        } else if let Some(r) = l.strip_prefix("+++ ") {
            if para.is_none() {
                para = nome_cabecalho(r, "b/");
            }
        }
    }
    fecha(atual, &mut m);
    m.name = para.clone().or_else(|| de.clone())?;
    if renome {
        m.prev_name = de;
        m.tipo = if m.hunks.is_empty() { "rename-pure".into() } else { "rename-changed".into() };
    } else if novo {
        m.tipo = "new".into();
    } else if apagado {
        m.tipo = "deleted".into();
    }
    Some(m)
}

/// Lê um patch de vários arquivos: um por `diff --git` (ou o patch inteiro, quando não tem).
pub fn ler_patch(patch: &str) -> Vec<MetaDiffArquivo> {
    let mut partes: Vec<String> = Vec::new();
    for l in patch.split_inclusive('\n') {
        if l.starts_with("diff --git ") || partes.is_empty() {
            partes.push(String::new());
        }
        partes.last_mut().unwrap().push_str(l);
    }
    partes.iter().filter_map(|p| ler_patch_arquivo(p)).collect()
}

/// `resolveFileDiffPath`.
pub fn resolve_file_diff_path(m: &MetaDiffArquivo) -> String {
    if m.name.is_empty() {
        m.prev_name.clone().unwrap_or_default()
    } else {
        m.name.clone()
    }
}

/// `splitFileContents` do Pierre: linhas com a quebra; vazio = nenhuma.
fn dividir(conteudo: &str) -> Vec<&str> {
    if conteudo.is_empty() {
        Vec::new()
    } else {
        conteudo.split_inclusive('\n').collect()
    }
}

/// Sem espaços: `git diff -w` mostra o contexto de um lado só.
fn mesma_linha(a: Option<&String>, b: Option<&&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.chars().filter(|c| !c.is_whitespace()).eq(b.chars().filter(|c| !c.is_whitespace())),
        _ => false,
    }
}

fn fim_lado(inicio: usize, n: usize) -> usize {
    (inicio + n).saturating_sub(if n == 0 { 0 } else { 1 })
}

fn lado_bate(patch: &[String], indice: usize, arquivo: &[&str], inicio: usize, n: usize) -> bool {
    // Trecho malformado (início 0 com linhas): o índice -1 do JS não acha linha.
    let Some(base) = fim_lado(inicio, n).checked_sub(n).filter(|_| n == 0 || inicio > 0) else { return false };
    (0..n).all(|k| mesma_linha(patch.get(indice + k), arquivo.get(base + k)))
}

/// `reproducesPatch`: cada trecho bate com os dois conteúdos e o resto depois do último trecho
/// tem o mesmo tamanho dos dois lados.
pub fn reproduz_patch(m: &MetaDiffArquivo, antigo: &str, novo: &str) -> bool {
    let Some(ultimo) = m.hunks.last() else { return true };
    let a = dividir(antigo);
    let n = dividir(novo);
    let trechos = m.hunks.iter().all(|h| {
        lado_bate(&m.deletion_lines, h.deletion_line_index, &a, h.deletion_start, h.deletion_count)
            && lado_bate(&m.addition_lines, h.addition_line_index, &n, h.addition_start, h.addition_count)
    });
    trechos && a.len() as i64 - fim_lado(ultimo.deletion_start, ultimo.deletion_count) as i64 == n.len() as i64 - fim_lado(ultimo.addition_start, ultimo.addition_count) as i64
}

/// Um lado carregado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArquivoCarregado {
    pub name: String,
    pub contents: String,
    pub cache_key: String,
}

/// O resultado do carregador.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConteudoCarregado {
    pub old_file: Option<ArquivoCarregado>,
    pub new_file: ArquivoCarregado,
}

pub const ERRO_MUDOU_DESDE_O_DIFF: &str = "Este arquivo mudou desde que o diff foi carregado. Atualize o diff para expandir.";

/// `createDiffFileContentsLoader`: `carregar(tipo, caminho antigo, caminho novo)` devolve o antes e o
/// depois (ou o erro do comando).
pub fn carregar_conteudo_diff(
    m: &MetaDiffArquivo,
    cache_key: &str,
    carregar: impl FnOnce(&str, &str, &str) -> Result<(String, String), String>,
) -> Result<ConteudoCarregado, String> {
    let novo_caminho = m.name.clone();
    let antigo_caminho = m.prev_name.clone().unwrap_or_else(|| novo_caminho.clone());
    let (antigo, novo) = carregar(&m.tipo, &antigo_caminho, &novo_caminho)?;
    let new_file = ArquivoCarregado { name: novo_caminho.clone(), contents: novo.clone(), cache_key: format!("{cache_key}:new:{novo_caminho}") };
    if m.tipo == "rename-pure" {
        return Ok(ConteudoCarregado { old_file: None, new_file });
    }
    if !reproduz_patch(m, &antigo, &novo) {
        return Err(ERRO_MUDOU_DESDE_O_DIFF.into());
    }
    Ok(ConteudoCarregado {
        old_file: Some(ArquivoCarregado { name: antigo_caminho.clone(), contents: antigo, cache_key: format!("{cache_key}:old:{antigo_caminho}") }),
        new_file,
    })
}
