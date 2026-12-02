//! Issues › leitura do GitHub e do Linear em segundo plano, escrita e o merge das vindas na lista.

use super::*;

pub(super) fn now_ms() -> i64 {
    crate::threads::now_ms() as i64
}

/// Lê as issues do GitHub do repositório da pasta, pela `gh`.
pub(super) fn ler_github(cwd: std::path::PathBuf) -> Vindas {
    let gh = |args: &[&str]| crate::gitops::run_program("gh", &cwd, args, None);
    let mut lidas = ler_github_com(&cwd, &gh)?;
    lidas.eu = gh(&["api", "user", "--jq", ".login"]).unwrap_or_default().trim().to_owned();
    Ok(lidas)
}

/// `ler_github` com a `gh` injetada (os testes respondem no lugar dela). O repositório sai dos remotos da pasta, na
/// mesma ordem de preferência da `gh`, e vai explícito em cada consulta.
pub(super) fn ler_github_com(cwd: &std::path::Path, gh: &dyn Fn(&[&str]) -> std::result::Result<String, String>) -> Vindas {
    let repo = forja::repo_da_pasta(cwd).ok_or("A pasta não tem remoto do GitHub.")?;
    let mut vindas: Vec<IssueGh> = Vec::new();
    let mut completas = false;
    for (estado, limite) in forja::PEDIDOS_DE_ISSUES {
        let saida = gh(&["issue", "list", "--repo", &repo, "--state", estado, "--limit", limite, "--json", forja::CAMPOS_ISSUE])?;
        let lote = forja::ler_issues_gh(&saida)?;
        if estado == "open" {
            completas = limite.parse().is_ok_and(|l: usize| lote.len() < l);
        }
        vindas.extend(lote);
    }
    Ok(Lidas { repo, eu: String::new(), issues: vindas, completas })
}

/// Junta o que veio do GitHub ao quadro: o GitHub manda no título, no texto, no estado, nas etiquetas e nos
/// responsáveis. Devolve o repositório, quantas estão abertas e quantas são novas.
pub(super) fn aplicar_vindas(list: &mut Vec<Issue>, extras: &mut extras_mod::Mapa, lidas: Lidas, now: i64) -> (String, usize, usize) {
    let Lidas { repo, issues: vindas, completas, .. } = lidas;
    let (mut abertas, mut novas) = (0, 0);
    let mut vistas = std::collections::HashSet::new();
    for g in vindas {
        let key = servico::github_key(&repo, g.numero);
        let pos = list.iter().position(|i| i.key.eq_ignore_ascii_case(&key)).unwrap_or_else(|| {
            novas += 1;
            list.push(Issue { key: key.clone(), title: String::new(), body: String::new(), state: String::new(), category: Category::Open, url: String::new(), tracker: "github".into(), scope: repo.clone(), workspace: String::new(), thread: String::new(), project: String::new(), created_ms: now, updated_ms: now, comments: Vec::new() });
            list.len() - 1
        });
        let issue = &mut list[pos];
        abertas += usize::from(g.aberta);
        issue.title = g.titulo;
        issue.body = g.corpo;
        issue.url = g.url;
        issue.category = if g.aberta { Category::Open } else { Category::Closed };
        issue.state = if g.aberta { "Aberta" } else if g.nao_planejada { "Não planejada" } else { "Fechada" }.into();
        if g.criada_ms > 0 {
            issue.created_ms = g.criada_ms;
        }
        if g.atualizada_ms > 0 {
            issue.updated_ms = g.atualizada_ms;
        }
        if g.rotulos.is_empty() && g.responsaveis.is_empty() {
            extras.remove(&issue.key);
        } else {
            extras.insert(issue.key.clone(), extras_mod::Extras { labels: g.rotulos, assignees: g.responsaveis });
        }
        vistas.insert(issue.key.clone());
    }
    // Aberta aqui e fora da lista completa de abertas: foi fechada (ou apagada) no GitHub há tempo.
    if completas {
        for issue in list.iter_mut().filter(|i| i.tracker == "github" && i.scope.eq_ignore_ascii_case(&repo) && i.category == Category::Open && !vistas.contains(&i.key)) {
            issue.category = Category::Closed;
            issue.state = "Fechada".into();
        }
    }
    (repo, abertas, novas)
}

/// Lê numa thread os comentários de uma issue do GitHub (`gh issue view --json comments`).
pub(super) fn ler_comentarios(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, repo: &str, key: &str) {
    let Some(numero) = key.rsplit_once('#').map(|(_, n)| n.to_owned()) else { return };
    st.comentarios_pedidos.insert(key.to_owned());
    let slot: Comentarios = Arc::default();
    let (saida, wake, cwd, repo, chave) = (slot.clone(), ctx.clone(), dir.to_path_buf(), repo.to_owned(), key.to_owned());
    let _ = std::thread::Builder::new().name("issues-comentarios".into()).spawn(move || {
        let lidos = crate::gitops::run_program("gh", &cwd, &["issue", "view", &numero, "--repo", &repo, "--json", "comments"], None).and_then(|raw| comentarios_do_json(&raw));
        if let Ok(mut s) = saida.lock() {
            *s = Some((chave, lidos));
        }
        wake.request_repaint();
    });
    st.lendo_comentarios = Some(slot);
}

pub(super) fn comentarios_do_json(raw: &str) -> std::result::Result<Vec<issues::Comment>, String> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("Resposta do gh ilegível: {e}"))?;
    let texto = |c: &serde_json::Value, k: &str| c.get(k).and_then(serde_json::Value::as_str).unwrap_or("").to_owned();
    Ok(v["comments"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| issues::Comment { id: texto(c, "id"), body: format!("{}: {}", c["author"]["login"].as_str().unwrap_or("?"), texto(c, "body")), at_ms: forja::ms_do_iso(&texto(c, "createdAt")).unwrap_or(0) })
                .collect()
        })
        .unwrap_or_default())
}

/// O pedido de uma conversa nova sobre a issue (o texto dela vai como dado).
pub(super) fn pedido_da_issue(issue: &Issue) -> String {
    if let Some((_, numero)) = issue.key.rsplit_once('#')
        && let Ok(number) = numero.parse()
    {
        return crate::gitops::issue_prompt(&crate::gitops::Issue { number, title: issue.title.clone(), url: issue.url.clone(), body: issue.body.clone() });
    }
    let texto = if issue.body.trim().is_empty() { "(sem descrição)" } else { issue.body.trim() };
    format!("Resolva a issue {} — {}\n{}\n\nTexto da issue:\n{texto}", issue.key, issue.title, issue.url)
}

/// Lê o GitHub do repositório da pasta numa thread própria.
pub(super) fn iniciar_leitura(st: &mut IssuesUi, ctx: &egui::Context, pasta: &str) {
    let slot: Arc<Mutex<Option<Vindas>>> = Arc::default();
    let (saida, wake, cwd) = (slot.clone(), ctx.clone(), std::path::PathBuf::from(pasta));
    let _ = std::thread::Builder::new().name("issues-github".into()).spawn(move || {
        let lido = ler_github(cwd);
        if let Ok(mut s) = saida.lock() {
            *s = Some(lido);
        }
        wake.request_repaint();
    });
    st.github = Some(slot);
}

/// Manda a escrita para a `gh` numa thread própria.
pub(super) fn iniciar_gh(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, key: &str, op: OperacaoGh) {
    if st.escrita.is_some() {
        st.nota = "Espere a escrita anterior no GitHub terminar.".into();
        return;
    }
    let Some((args, stdin)) = servico::gh_issue_args(key, &op) else {
        st.nota = format!("Chave de issue do GitHub inválida: {key}");
        return;
    };
    let slot: Arc<Mutex<Option<std::result::Result<String, String>>>> = Arc::default();
    let (saida, wake, cwd) = (slot.clone(), ctx.clone(), dir.to_path_buf());
    let _ = std::thread::Builder::new().name("issues-gh".into()).spawn(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let feito = crate::gitops::run_program("gh", &cwd, &refs, stdin.as_deref());
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.nota = "Enviando ao GitHub…".into();
    st.escrita = Some((key.to_owned(), op, slot));
}

/// Lê pela `gh` as etiquetas e os responsáveis possíveis do repositório.
pub(super) fn ler_candidatos(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, repo: &str) {
    let slot: Arc<Mutex<Option<Candidatos>>> = Arc::default();
    let (saida, wake, cwd, repo) = (slot.clone(), ctx.clone(), dir.to_path_buf(), repo.to_owned());
    let _ = std::thread::Builder::new().name("issues-candidatos".into()).spawn(move || {
        let etiquetas = crate::gitops::run_program("gh", &cwd, &["label", "list", "--repo", &repo, "--json", "name", "--limit", "100"], None);
        let pessoas = crate::gitops::run_program("gh", &cwd, &["api", &format!("repos/{repo}/assignees")], None);
        let feito = match (etiquetas, pessoas) {
            (Err(e), _) => Err(e),
            (Ok(l), p) => Ok((repo, extras_mod::ler_etiquetas_gh(&l), p.map(|p| extras_mod::ler_responsaveis_gh(&p)).unwrap_or_default())),
        };
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.lendo_candidatos = Some(slot);
}

/// Conecta (testa a chave lendo o `viewer` e guarda no cofre) ou traz as issues abertas da equipe, numa thread.
pub(super) fn iniciar_linear(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, chave_nova: Option<String>, equipe: String) {
    use crate::contratos::linear_api as linear;
    let slot: Arc<Mutex<Option<ResultadoLinear>>> = Arc::default();
    let (saida, wake, pasta) = (slot.clone(), ctx.clone(), dir.to_path_buf());
    let _ = std::thread::Builder::new().name("issues-linear".into()).spawn(move || {
        let feito = match chave_nova {
            Some(chave) => linear::testar_chave(&chave)
                .map_err(|e| e.to_string())
                .and_then(|(nome, org)| linear::guardar_chave(&pasta, &chave).map(|_| LinearFeito::Conectado(nome, org)).map_err(|e| format!("Não consegui guardar a chave no cofre: {e}"))),
            None => {
                let filtro = linear::filtro_lista(&equipe, linear::EstadoLista::Abertas, None, &[], None);
                let corpo = linear::corpo(&linear::doc_issues(), serde_json::json!({ "first": 50, "after": null, "filter": filtro, "orderBy": "updatedAt" }));
                linear::pedir(linear::ler_chave(&pasta).as_deref(), &corpo).map(|dados| LinearFeito::Trazidas(equipe, linear::pagina(&dados).0)).map_err(|e| e.to_string())
            }
        };
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.linear = Some(slot);
}

/// Escrita numa issue do Linear pela API, no mesmo trilho da `gh` (a cópia local só muda quando o Linear aceita).
pub(super) fn iniciar_escrita_linear(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, key: &str, op: OperacaoGh) {
    if st.escrita.is_some() {
        st.nota = "Espere a escrita anterior terminar.".into();
        return;
    }
    let slot: Arc<Mutex<Option<std::result::Result<String, String>>>> = Arc::default();
    let (saida, wake, pasta, chave_issue, operacao) = (slot.clone(), ctx.clone(), dir.to_path_buf(), key.to_owned(), op.clone());
    let _ = std::thread::Builder::new().name("issues-linear-escrita".into()).spawn(move || {
        let chave = crate::contratos::linear_api::ler_chave(&pasta);
        let feito = crate::contratos::linear_api::escrever(chave.as_deref(), &chave_issue, &operacao).map_err(|e| e.to_string());
        if let Ok(mut s) = saida.lock() {
            *s = Some(feito);
        }
        wake.request_repaint();
    });
    st.nota = "Enviando ao Linear…".into();
    st.escrita = Some((key.to_owned(), op, slot));
}

/// Manda a escrita para o rastreador da issue: Linear pela API, GitHub pela `gh`.
pub(super) fn iniciar_escrita(st: &mut IssuesUi, ctx: &egui::Context, dir: &std::path::Path, issue: &Issue, op: OperacaoGh) {
    if issue.tracker == "linear" {
        iniciar_escrita_linear(st, ctx, dir, &issue.key, op);
    } else {
        iniciar_gh(st, ctx, dir, &issue.key, op);
    }
}

pub(super) fn do_github(issue: &Issue) -> bool {
    issue.tracker == "github"
}
