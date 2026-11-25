//! Lógica das telas de pull requests e issues (a "forja"): que repositório do GitHub cada pasta tem, o que fazer quando
//! a `gh` falha, a leitura da lista de issues e os pedidos que abrem uma conversa a partir de um item.
//! Origem: `_chat.pull-requests.tsx`, `_chat.issues.tsx`, PullRequestsUnavailableState e IssuesPage do T3.
use serde_json::Value;

/// O repositório do GitHub de uma pasta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    /// `dono/repositório`.
    pub nome: String,
    pub pasta: String,
}

/// `dono/repo` de um endereço de remoto do GitHub (https, ssh ou `git@`, com ou sem `.git`).
pub fn repo_da_url(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let (host, caminho) = match url.split_once("://") {
        Some((_, resto)) => resto.split_once('/')?,
        // `git@github.com:dono/repo`; `C:/pasta` não tem `@` antes dos dois-pontos.
        None => {
            let (antes, caminho) = url.split_once(':')?;
            if !antes.contains('@') {
                return None;
            }
            (antes, caminho)
        }
    };
    let host = host.rsplit('@').next()?.split(':').next()?;
    if !["github.com", "www.github.com", "ssh.github.com"].iter().any(|h| host.eq_ignore_ascii_case(h)) {
        return None;
    }
    let mut partes = caminho.split('/').filter(|p| !p.is_empty());
    let (dono, repo) = (partes.next()?, partes.next()?);
    partes.next().is_none().then(|| format!("{dono}/{repo}"))
}

/// O repositório do GitHub entre os remotos (`git remote -v`), na ordem de preferência da própria `gh`: o escolhido com
/// `gh repo set-default` (`resolvido`), depois `upstream`, `github`, `origin` e o primeiro que houver.
pub fn repo_dos_remotos(remotos: &str, resolvido: Option<&str>) -> Option<String> {
    let achados: Vec<(&str, String)> = remotos
        .lines()
        .filter_map(|linha| {
            let mut partes = linha.split_whitespace();
            let (nome, url) = (partes.next()?, linha.split_once(char::is_whitespace)?.1);
            let url = url.trim().strip_suffix("(fetch)").or_else(|| (!url.trim().ends_with("(push)")).then(|| url.trim()))?;
            Some((nome, repo_da_url(url)?))
        })
        .collect();
    resolvido
        .into_iter()
        .chain(["upstream", "github", "origin"])
        .find_map(|preferido| achados.iter().find(|(nome, _)| *nome == preferido))
        .or_else(|| achados.first())
        .map(|(_, repo)| repo.clone())
}

/// O repositório do GitHub da pasta, lido com o `git` (chame fora da thread da janela).
pub fn repo_da_pasta(pasta: &std::path::Path) -> Option<String> {
    let remotos = crate::gitops::git_output(pasta, &["remote", "-v"]).ok()?;
    let resolvido = crate::gitops::git_output(pasta, &["config", "--get-regexp", r"^remote\..*\.gh-resolved$"])
        .ok()
        .and_then(|s| s.lines().next().and_then(|l| l.strip_prefix("remote.")).and_then(|l| l.split_once(".gh-resolved")).map(|(nome, _)| nome.to_owned()));
    repo_dos_remotos(&remotos, resolvido.as_deref())
}

/// As pastas viram repositórios, sem repetir (a primeira pasta de cada um fica).
pub fn repos_das_pastas(pastas: &[String], ler: impl Fn(&str) -> Option<String>) -> Vec<Repo> {
    let mut repos: Vec<Repo> = Vec::new();
    for pasta in pastas {
        if let Some(nome) = ler(pasta)
            && !repos.iter().any(|r| r.nome.eq_ignore_ascii_case(&nome))
        {
            repos.push(Repo { nome, pasta: pasta.clone() });
        }
    }
    repos
}

/// O que resolve uma falha da `gh`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Instalar,
    Entrar,
    EscolherPasta,
    TentarDeNovo,
}

impl Acao {
    pub fn rotulo(self) -> &'static str {
        match self {
            Acao::Instalar => "Instalar o gh",
            Acao::Entrar => "Entrar no GitHub",
            Acao::EscolherPasta => "Adicionar pasta",
            Acao::TentarDeNovo => "Tentar de novo",
        }
    }
}

/// A falha da `git`/`gh` em uma linha, com a ação que a resolve. O texto cru vai para a dica do mouse.
pub fn explicar_falha(cru: &str) -> (String, Acao) {
    let t = cru.to_lowercase();
    let tem = |trechos: &[&str]| trechos.iter().any(|x| t.contains(x));
    let (frase, acao) = if t.starts_with("gh indisponível") || tem(&["gh: command not found", "'gh' is not recognized"]) {
        ("O GitHub CLI (gh) não está instalado.", Acao::Instalar)
    } else if tem(&["gh auth login", "http 401", "bad credentials", "authentication failed", "not logged in"]) {
        ("O gh não está conectado à sua conta do GitHub.", Acao::Entrar)
    } else if tem(&["no git remotes", "not a git repository", "none of the git remotes", "no such remote", "não tem remoto do github"]) {
        ("Esta pasta não tem repositório no GitHub.", Acao::EscolherPasta)
    } else if tem(&["could not resolve to a repository", "http 404"]) {
        ("O GitHub não achou o repositório, ou a sua conta não tem acesso.", Acao::TentarDeNovo)
    } else if tem(&["rate limit"]) {
        ("O GitHub limitou as consultas. Espere alguns minutos.", Acao::TentarDeNovo)
    } else if tem(&["has disabled issues"]) {
        ("Este repositório está com as issues desligadas.", Acao::TentarDeNovo)
    } else if tem(&["error connecting", "dial tcp", "no such host", "could not resolve host", "network is unreachable", "connection refused"]) {
        ("Sem conexão com o GitHub.", Acao::TentarDeNovo)
    } else if tem(&["demorou demais", "timeout", "http 502", "http 504"]) {
        ("O GitHub demorou demais para responder.", Acao::TentarDeNovo)
    } else {
        ("O gh não conseguiu ler o GitHub.", Acao::TentarDeNovo)
    };
    (frase.to_owned(), acao)
}

/// Uma issue como a `gh issue list --json <CAMPOS_ISSUE>` devolve.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IssueGh {
    pub numero: u64,
    pub titulo: String,
    pub url: String,
    pub corpo: String,
    pub aberta: bool,
    /// `NOT_PLANNED`: fechada sem concluir.
    pub nao_planejada: bool,
    pub autor: String,
    pub rotulos: Vec<String>,
    pub responsaveis: Vec<String>,
    pub criada_ms: i64,
    pub atualizada_ms: i64,
}

pub const CAMPOS_ISSUE: &str = "number,title,url,body,state,stateReason,author,labels,assignees,createdAt,updatedAt";

/// Todas as abertas (até 200) e as fechadas mais novas, em duas consultas: um corte único por quantidade esconderia as
/// abertas antigas atrás das fechadas.
pub const PEDIDOS_DE_ISSUES: [(&str, &str); 2] = [("open", "200"), ("closed", "50")];

pub fn ler_issues_gh(raw: &str) -> Result<Vec<IssueGh>, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("Resposta do gh ilegível: {e}"))?;
    let lista = v.as_array().ok_or("Resposta do gh sem lista de issues.")?;
    let texto = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let nomes = |x: &Value, k: &str, campo: &str| -> Vec<String> { x.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|i| i.get(campo).and_then(Value::as_str).map(str::to_owned)).collect()).unwrap_or_default() };
    Ok(lista
        .iter()
        .filter_map(|x| {
            Some(IssueGh {
                numero: x.get("number")?.as_u64()?,
                titulo: texto(x, "title"),
                url: texto(x, "url"),
                corpo: texto(x, "body").replace("\r\n", "\n"),
                aberta: !texto(x, "state").eq_ignore_ascii_case("CLOSED"),
                nao_planejada: texto(x, "stateReason") == "NOT_PLANNED",
                autor: x.get("author").map(|a| texto(a, "login")).unwrap_or_default(),
                rotulos: nomes(x, "labels", "name"),
                responsaveis: nomes(x, "assignees", "login"),
                criada_ms: ms_do_iso(&texto(x, "createdAt")).unwrap_or(0),
                atualizada_ms: ms_do_iso(&texto(x, "updatedAt")).unwrap_or(0),
            })
        })
        .collect())
}

/// `2026-11-23T23:32:08Z` (como o GitHub escreve, sempre em UTC) em milissegundos desde 1970.
pub fn ms_do_iso(iso: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| iso.get(r)?.parse::<i64>().ok();
    let (ano, mes, dia) = (n(0..4)?, n(5..7)?, n(8..10)?);
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    // Dias desde 1970 (algoritmo civil de Howard Hinnant).
    let a = if mes <= 2 { ano - 1 } else { ano };
    let doy = (153 * (if mes > 2 { mes - 3 } else { mes + 9 }) + 2) / 5 + dia - 1;
    let doe = a.rem_euclid(400) * 365 + a.rem_euclid(400) / 4 - a.rem_euclid(400) / 100 + doy;
    let dias = a.div_euclid(400) * 146_097 + doe - 719_468;
    Some((dias * 86_400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?) * 1000)
}

/// "Só minhas": a pessoa abriu a issue ou é uma das responsáveis.
pub fn e_minha(autor: &str, responsaveis: &[String], eu: &str) -> bool {
    !eu.is_empty() && (autor.eq_ignore_ascii_case(eu) || responsaveis.iter().any(|r| r.eq_ignore_ascii_case(eu)))
}

/// O pedido de uma conversa nova sobre um pull request (o título e o endereço vão como dado).
pub fn pedido_do_pr(numero: u64, titulo: &str, url: &str, ramo: &str, base: &str) -> String {
    let ramos = if ramo.is_empty() { String::new() } else { format!("\nRamo: {ramo} → {base}") };
    format!("Revise o pull request #{numero}: {titulo}\n{url}{ramos}\n\nLeia o diff com `gh pr diff {numero}` e diga o que precisa mudar antes de mesclar.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endereco_do_github_em_todos_os_formatos() {
        for url in ["https://github.com/dono/repo.git", "https://github.com/dono/repo/", "https://usuario@github.com/dono/repo", "git@github.com:dono/repo.git", "ssh://git@github.com/dono/repo", "ssh://git@ssh.github.com:443/dono/repo.git"] {
            assert_eq!(repo_da_url(url).as_deref(), Some("dono/repo"), "{url}");
        }
        for url in ["C:/pasta/local", "G:\\Meu Drive\\repo", "https://gitlab.com/dono/repo", "https://github.com/so-dono", "../outro"] {
            assert_eq!(repo_da_url(url), None, "{url}");
        }
    }

    #[test]
    fn escolhe_o_remoto_como_a_gh() {
        let remotos = "github\thttps://github.com/a/github.git (fetch)\ngithub\thttps://github.com/a/github.git (push)\norigin\tG:/Meu Drive/copia local (fetch)\nupstream\tgit@github.com:b/upstream.git (fetch)\n";
        assert_eq!(repo_dos_remotos(remotos, None).as_deref(), Some("b/upstream"));
        assert_eq!(repo_dos_remotos(remotos, Some("github")).as_deref(), Some("a/github"));
        assert_eq!(repo_dos_remotos("origin\tG:/Meu Drive/copia (fetch)\n", None), None);
        assert_eq!(repo_dos_remotos("", None), None);
        assert_eq!(repo_dos_remotos("fork\thttps://github.com/c/fork (fetch)", None).as_deref(), Some("c/fork"));
    }

    #[test]
    fn pastas_do_mesmo_repositorio_aparecem_uma_vez() {
        let pastas = ["a".to_owned(), "sem".into(), "b".into(), "c".into()];
        let repos = repos_das_pastas(&pastas, |p| match p {
            "a" | "b" => Some(if p == "a" { "Dono/Repo" } else { "dono/repo" }.into()),
            "c" => Some("o/c".into()),
            _ => None,
        });
        assert_eq!(repos, [Repo { nome: "Dono/Repo".into(), pasta: "a".into() }, Repo { nome: "o/c".into(), pasta: "c".into() }]);
    }

    #[test]
    fn falhas_da_gh_viram_uma_frase_com_acao() {
        for (cru, acao) in [
            ("gh indisponível: program not found", Acao::Instalar),
            ("To get started with GitHub CLI, please run:  gh auth login", Acao::Entrar),
            ("HTTP 401: Bad credentials", Acao::Entrar),
            ("no git remotes found", Acao::EscolherPasta),
            ("failed to run git: fatal: not a git repository (or any of the parent directories): .git", Acao::EscolherPasta),
            ("GraphQL: Could not resolve to a Repository with the name 'o/r'. (repository)", Acao::TentarDeNovo),
            ("error connecting to api.github.com", Acao::TentarDeNovo),
            ("qualquer outra coisa", Acao::TentarDeNovo),
        ] {
            let (frase, a) = explicar_falha(cru);
            assert_eq!(a, acao, "{cru}");
            assert!(!frase.contains('\n') && frase.ends_with('.'), "{frase}");
        }
    }

    #[test]
    fn le_as_issues_da_fixture() {
        let l = ler_issues_gh(include_str!("../../../tests/fixtures/gh-issue-list.json")).unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].aberta && !l[1].aberta && l[1].nao_planejada);
        assert_eq!(l[0].responsaveis, ["bia"]);
        assert_eq!(l[0].rotulos, ["bug"]);
        assert!(e_minha(&l[1].autor, &l[1].responsaveis, "EU"));
        assert!(e_minha(&l[0].autor, &l[0].responsaveis, "bia"));
        assert!(!e_minha(&l[0].autor, &l[0].responsaveis, "eu"));
        assert!(ler_issues_gh("{}").is_err());
    }

    #[test]
    fn data_do_github_em_milissegundos() {
        assert_eq!(ms_do_iso("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(ms_do_iso("2000-03-01T00:00:00Z"), Some(951_868_800_000));
        assert_eq!(ms_do_iso("2026-11-23T23:32:08Z"), Some(1_795_476_728_000));
        assert_eq!(ms_do_iso("ontem"), None);
    }
}
