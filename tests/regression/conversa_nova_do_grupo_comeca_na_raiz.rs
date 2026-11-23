// Conversa nova num grupo de repositório começa no checkout da raiz, mesmo adicionado por último (T3 #37191).
use crate::contratos::grupo_projetos::{chave_logica, eh_raiz_do_repositorio, normalizar_pasta, padrao_entre_membros, projeto_padrao_do_grupo, Agrupamento, Projeto, Repositorio};

fn proj(id: &str, ambiente: &str, pasta: &str, raiz: &str) -> Projeto {
    Projeto { id: id.into(), ambiente: ambiente.into(), pasta: pasta.into(), repositorio: Some(Repositorio { chave: "github.com/t3/workspace".into(), raiz: raiz.into() }) }
}

fn ajustes(modo: &str) -> Agrupamento {
    Agrupamento { modo: modo.into(), ..Default::default() }
}

#[test]
fn raiz_representa_o_grupo_mesmo_adicionada_por_ultimo() {
    let antigo = proj("old-tool", "local", "/work/workspace/_archive/old-tool", "/work/workspace");
    let app = proj("app-a", "local", "/work/workspace/app-a", "/work/workspace");
    let remoto_app = proj("remote-app", "remoto", "/srv/workspace/app-a", "/srv/workspace");
    let remoto_raiz = proj("remote-root", "remoto", "/srv/workspace", "/srv/workspace");
    let raiz = proj("workspace", "local", "/work/workspace", "/work/workspace");
    let todos = vec![antigo.clone(), app.clone(), remoto_app.clone(), remoto_raiz.clone(), raiz.clone()];
    assert_eq!(projeto_padrao_do_grupo(&antigo, &todos, &ajustes("repository")).id, "workspace");
    assert_eq!(projeto_padrao_do_grupo(&remoto_app, &todos, &ajustes("repository")).id, "remote-root");
    assert_eq!(projeto_padrao_do_grupo(&antigo, &todos, &ajustes("separate")).id, "old-tool");
    // Uma raiz local não vale sair do ambiente atual.
    assert_eq!(projeto_padrao_do_grupo(&remoto_app, &[antigo.clone(), raiz.clone(), remoto_app.clone()], &ajustes("repository")).id, "remote-app");
    assert_eq!(padrao_entre_membros(&[antigo.clone(), app.clone(), raiz.clone()]).unwrap().id, "workspace");
    assert_eq!(padrao_entre_membros(&[antigo, app]).unwrap().id, "old-tool");
}

#[test]
fn raiz_e_chave_logica_no_windows() {
    let raiz = proj("w", "local", "C:/Work/Workspace/", r"c:\work\workspace");
    assert!(eh_raiz_do_repositorio(&raiz));
    assert_eq!(normalizar_pasta("C:/Work/Repo/"), r"c:\work\repo");
    let sub = proj("s", "local", r"C:\Work\Workspace\App", r"C:\Work\Workspace");
    assert!(!eh_raiz_do_repositorio(&sub));
    assert_eq!(chave_logica(&sub, &ajustes("repository_path")), "github.com/t3/workspace::app");
    assert_eq!(chave_logica(&sub, &ajustes("repository")), "github.com/t3/workspace");
    let mut excecao = ajustes("repository");
    excecao.excecoes.insert(r"local:c:\work\workspace\app".into(), "separate".into());
    assert_eq!(chave_logica(&sub, &excecao), r"local:c:\work\workspace\app");
}
