//! Contrato da revisão de diff (T3 `packages/contracts/src/review.ts`): pedido e resultado da prévia,
//! commits do ramo, estatística por arquivo e conteúdo dos dois lados de um arquivo.

use serde_json::Value;

pub const REVIEW_SOURCE_KINDS: [&str; 3] = ["working-tree", "branch-range", "commit"];
pub const REVIEW_CHANGE_TYPES: [&str; 5] = ["change", "rename-pure", "rename-changed", "new", "deleted"];

fn aparado(v: &Value, k: &str) -> Result<String, String> {
    v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| format!("{k} inválido"))
}

fn aparado_opcional(v: &Value, k: &str) -> Result<Option<String>, String> {
    match v.get(k) {
        None => Ok(None),
        Some(_) => aparado(v, k).map(Some),
    }
}

/// `Schema.NullOr(TrimmedNonEmptyString)`: obrigatório, nulo ou texto.
fn nulo_ou_aparado(v: &Value, k: &str) -> Result<Option<String>, String> {
    match v.get(k) {
        Some(Value::Null) => Ok(None),
        Some(_) => aparado(v, k).map(Some),
        None => Err(format!("{k} ausente")),
    }
}

fn nao_vazio(v: &Value, k: &str) -> Result<String, String> {
    v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| format!("{k} inválido"))
}

fn bool_opcional(v: &Value, k: &str) -> Result<Option<bool>, String> {
    match v.get(k) {
        None => Ok(None),
        Some(b) => b.as_bool().map(Some).ok_or_else(|| format!("{k} inválido")),
    }
}

fn literal(v: &Value, k: &str, lista: &[&str]) -> Result<String, String> {
    v.get(k).and_then(Value::as_str).filter(|s| lista.contains(s)).map(str::to_string).ok_or_else(|| format!("{k} inválido"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewFileTarget {
    pub path: String,
    pub previous_path: Option<String>,
    pub source_kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewDiffPreviewInput {
    pub cwd: String,
    pub base_ref: Option<String>,
    pub commit_sha: Option<String>,
    pub ignore_whitespace: Option<bool>,
    pub source_kind: Option<String>,
    pub tracked_only: Option<bool>,
    pub metadata_only: Option<bool>,
    pub file: Option<ReviewFileTarget>,
}

pub fn decode_review_diff_preview_input(v: &Value) -> Result<ReviewDiffPreviewInput, String> {
    let file = match v.get("file") {
        None => None,
        Some(f) => Some(ReviewFileTarget {
            path: nao_vazio(f, "path")?,
            previous_path: match f.get("previousPath") {
                Some(Value::Null) => None,
                Some(_) => Some(nao_vazio(f, "previousPath")?),
                None => return Err("previousPath ausente".into()),
            },
            source_kind: literal(f, "sourceKind", &REVIEW_SOURCE_KINDS)?,
        }),
    };
    let source_kind = match v.get("sourceKind") {
        None => None,
        Some(_) => Some(literal(v, "sourceKind", &["working-tree", "branch-range"])?),
    };
    Ok(ReviewDiffPreviewInput {
        cwd: aparado(v, "cwd")?,
        base_ref: aparado_opcional(v, "baseRef")?,
        commit_sha: aparado_opcional(v, "commitSha")?,
        ignore_whitespace: bool_opcional(v, "ignoreWhitespace")?,
        source_kind,
        tracked_only: bool_opcional(v, "trackedOnly")?,
        metadata_only: bool_opcional(v, "metadataOnly")?,
        file,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchCommit {
    pub sha: String,
    pub subject: String,
    pub committed_at: String,
}

pub fn decode_review_branch_commits_result(v: &Value) -> Result<(Vec<BranchCommit>, bool), String> {
    let texto = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{k} inválido"));
    let commits = v
        .get("commits")
        .and_then(Value::as_array)
        .ok_or("commits inválido")?
        .iter()
        .map(|c| Ok(BranchCommit { sha: texto(c, "sha")?, subject: texto(c, "subject")?, committed_at: texto(c, "committedAt")? }))
        .collect::<Result<Vec<_>, String>>()?;
    Ok((commits, v.get("truncated").and_then(Value::as_bool).ok_or("truncated inválido")?))
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReviewDiffFileStat {
    pub path: String,
    pub previous_path: Option<String>,
    /// Servidores antigos não mandam.
    pub change_type: Option<String>,
    pub additions: f64,
    pub deletions: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReviewDiffPreviewSource {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub commit_subject: Option<String>,
    pub base_ref: Option<String>,
    pub head_ref: Option<String>,
    pub diff: String,
    pub diff_hash: String,
    pub truncated: bool,
    pub patches_deferred: Option<bool>,
    pub files: Option<Vec<ReviewDiffFileStat>>,
}

fn decode_stat(f: &Value) -> Result<ReviewDiffFileStat, String> {
    Ok(ReviewDiffFileStat {
        path: f.get("path").and_then(Value::as_str).ok_or("path inválido")?.to_string(),
        previous_path: match f.get("previousPath") {
            Some(Value::Null) => None,
            Some(p) => Some(p.as_str().ok_or("previousPath inválido")?.to_string()),
            None => return Err("previousPath ausente".into()),
        },
        change_type: match f.get("changeType") {
            None => None,
            Some(_) => Some(literal(f, "changeType", &REVIEW_CHANGE_TYPES)?),
        },
        additions: f.get("additions").and_then(Value::as_f64).ok_or("additions inválido")?,
        deletions: f.get("deletions").and_then(Value::as_f64).ok_or("deletions inválido")?,
    })
}

pub fn decode_review_diff_preview_source(v: &Value) -> Result<ReviewDiffPreviewSource, String> {
    Ok(ReviewDiffPreviewSource {
        id: aparado(v, "id")?,
        kind: literal(v, "kind", &REVIEW_SOURCE_KINDS)?,
        title: aparado(v, "title")?,
        commit_subject: aparado_opcional(v, "commitSubject")?,
        base_ref: nulo_ou_aparado(v, "baseRef")?,
        head_ref: nulo_ou_aparado(v, "headRef")?,
        diff: v.get("diff").and_then(Value::as_str).ok_or("diff inválido")?.to_string(),
        diff_hash: aparado(v, "diffHash")?,
        truncated: v.get("truncated").and_then(Value::as_bool).ok_or("truncated inválido")?,
        patches_deferred: bool_opcional(v, "patchesDeferred")?,
        files: match v.get("files") {
            None => None,
            Some(l) => Some(l.as_array().ok_or("files inválido")?.iter().map(decode_stat).collect::<Result<Vec<_>, _>>()?),
        },
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReviewDiffPreviewResult {
    pub cwd: String,
    pub generated_at: String,
    pub sources: Vec<ReviewDiffPreviewSource>,
    pub incomplete: Option<bool>,
}

pub fn decode_review_diff_preview_result(v: &Value) -> Result<ReviewDiffPreviewResult, String> {
    Ok(ReviewDiffPreviewResult {
        cwd: aparado(v, "cwd")?,
        generated_at: aparado(v, "generatedAt")?,
        sources: v.get("sources").and_then(Value::as_array).ok_or("sources inválido")?.iter().map(decode_review_diff_preview_source).collect::<Result<Vec<_>, _>>()?,
        incomplete: bool_opcional(v, "incomplete")?,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewDiffFileContentsInput {
    pub cwd: String,
    pub source_kind: String,
    pub change_type: String,
    pub base_ref: Option<String>,
    pub head_ref: Option<String>,
    pub old_path: String,
    pub new_path: String,
}

pub fn decode_review_diff_file_contents_input(v: &Value) -> Result<ReviewDiffFileContentsInput, String> {
    Ok(ReviewDiffFileContentsInput {
        cwd: aparado(v, "cwd")?,
        source_kind: literal(v, "sourceKind", &REVIEW_SOURCE_KINDS)?,
        change_type: literal(v, "changeType", &REVIEW_CHANGE_TYPES)?,
        base_ref: nulo_ou_aparado(v, "baseRef")?,
        head_ref: nulo_ou_aparado(v, "headRef")?,
        old_path: nao_vazio(v, "oldPath")?,
        new_path: nao_vazio(v, "newPath")?,
    })
}

/// `ReviewDiffFileContentsResult`: (antigo, novo).
pub fn decode_review_diff_file_contents_result(v: &Value) -> Result<(String, String), String> {
    let t = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{k} inválido"));
    Ok((t("oldContents")?, t("newContents")?))
}
