//! Testes de interface com cliques de verdade: Git, prévia e pasta do projeto (inclusive leituras lentas).

use super::*;

#[test]
fn clique_em_commit_e_pr_faz_o_commit_de_verdade() {
    let repo = temp_repo();
    std::fs::write(repo.join("nota.txt"), "nova\n").unwrap();
    let cwd = repo.to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa de teste"));
        app.open_thread("t-ui");
    });
    h.get_by_label("Commit e PR").click();
    until(&mut h, "a lista de alterações", |h| h.query_by_label_contains("Alterações (1)").is_some());
    assert!(h.query_by_label("nota.txt").is_some(), "o arquivo novo aparece na lista");
    h.state_mut().test_git_subject("Adiciona nota de teste");
    h.run_steps(2);
    h.get_by_label("Commit").click();
    until(&mut h, "o commit feito", |h| h.state().test_git_note().contains("feito"));
    assert_eq!(git(&repo, &["log", "-1", "--format=%s"]), "Adiciona nota de teste");
    assert!(git(&repo, &["status", "--porcelain"]).is_empty(), "nada ficou para trás");
    let thread = &h.state().threads[0];
    assert!(thread.messages.last().is_some_and(|m| m.role == crate::threads::Role::Note && m.text.contains("Commit")), "a conversa registra o commit");
    // O app lê o Git da pasta em segundo plano: fecha o app e espera essas leituras soltarem os arquivos.
    drop(h);
    let removed = crate::gitops::remove_tree(&repo, Duration::from_secs(5));
    assert!(!repo.exists(), "a pasta do teste ficou no temp: {removed:?}");
}

#[test]
fn configurar_o_projeto_por_clique_vale_para_a_conversa_nova() {
    let mut h = app(|app| {
        app.project = "rizoma".into();
    });
    h.state_mut().open_project_settings(&egui::Context::default(), "rizoma");
    h.run_steps(4);
    assert!(h.query_by_label("Configurar o projeto").is_some());
    wheel_until_visible(&mut h, "Carregar os MCP do usuário");
    h.get_by_label("Carregar os MCP do usuário").click();
    h.run_steps(2);
    wheel_until_visible(&mut h, "Salvar");
    h.get_by_label("Salvar").click();
    h.run_steps(6);
    // v0.1.4: os MCP vêm ligados; o clique desliga no projeto (antes ligava a partir do modo enxuto).
    assert_eq!(h.state().project_config("rizoma").mcp, Some(false));
    assert!(!h.state().t3.mcp, "a conversa nova já nasce com a configuração do projeto");
}

#[test]
fn previa_sem_index_html_explica_o_que_configurar() {
    let cwd = std::env::temp_dir().join(format!("rizoma-ui-previa-{}", std::process::id()));
    std::fs::create_dir_all(&cwd).unwrap();
    let dir = cwd.to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&dir, "Site sem index"));
        app.open_thread("t-ui");
    });
    // Desde 19/11 a Prévia fica no menu "…" do cabeçalho, como no T3.
    h.get_by_label("Mais ações").click();
    h.run_steps(4);
    h.get_by_label("Prévia").click();
    until(&mut h, "o aviso da prévia", |h| h.query_by_label_contains("Não achei index.html").is_some());
    drop(h);
    let _ = std::fs::remove_dir_all(&cwd);
}

#[test]
fn previa_interativa_sem_index_html_explica_o_que_configurar() {
    let cwd = std::env::temp_dir().join(format!("rizoma-ui-previa-interativa-{}", std::process::id()));
    std::fs::create_dir_all(&cwd).unwrap();
    let dir = cwd.to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&dir, "Site sem index"));
        app.open_thread("t-ui");
    });
    // Desde 19/11 a Abrir interativa fica no menu "…" do cabeçalho, como no T3.
    h.get_by_label("Mais ações").click();
    h.run_steps(4);
    h.get_by_label("Abrir interativa").click();
    until(&mut h, "mensagem da prévia interativa", |h| h.query_by_label_contains("Não achei index.html").is_some());
    drop(h);
    // Limpeza: no Windows um vigia em segundo plano ainda pode segurar a pasta ("arquivo em uso", código 32); tenta de novo
    // por até 5 s e, se ainda assim não soltar, deixa a pasta temporária para o sistema (a asserção do teste já passou).
    for _ in 0..50 {
        if std::fs::remove_dir_all(&cwd).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A nota do Google Drive era lida na thread da janela ao clicar (AppHang de 19/11/2026 08:40): agora a leitura lenta
/// não segura o clique nem os quadros, e o contexto chega depois.
#[test]
fn nota_lenta_do_drive_nao_trava_a_janela() {
    let mut h = app(|_| {});
    let ctx = h.ctx.clone();
    let found = crate::busca::Found { origin: crate::busca::Origin::Memory, rel: "lenta.md".into(), path: "G:/lenta.md".into(), title: "Lenta".into(), score: 1.0, matched: 1 };
    // A leitura só termina quando o teste libera; sem medir tempo de parede (oscila sob carga). Se o clique ou os
    // quadros esperassem o disco, a espera de 20 s estouraria e o contexto já existiria no `assert` abaixo.
    let (liberar, espera) = std::sync::mpsc::channel::<()>();
    h.state_mut().attach_note_with(&ctx, found, "", move |found| {
        let _ = espera.recv_timeout(Duration::from_secs(20));
        Some(Context { title: found.title.clone(), source: "AI Memory / lenta.md".into(), text: "texto".into() })
    });
    h.run_steps(3);
    assert!(h.state().contexts.is_empty(), "a nota ainda não foi lida (o clique e os quadros não esperam o disco)");
    liberar.send(()).unwrap();
    until(&mut h, "a nota lenta virar contexto", |h| !h.state().contexts.is_empty());
}

/// Pasta num caminho de rede que não responde: conferir `is_dir` na thread da janela segurava cada quadro por segundos.
#[test]
fn pasta_de_rede_que_nao_responde_nao_trava_os_quadros() {
    let slow = String::from("\\\\10.255.255.1\\pasta-que-nao-responde");
    let mut h = app(|app| {
        let mut configs = crate::projetos::Configs::new();
        configs.insert("rizoma".into(), crate::projetos::Config { cwd: slow.clone(), ..Default::default() });
        app.of.configs = Some(configs);
        app.project = "rizoma".into();
    });
    h.state_mut().new_thread();
    // Com o bug, TODO quadro esperava segundos pelo disco; sob carga um quadro isolado pode demorar por outro motivo,
    // então vale a mediana dos quadros (o defeito a derruba tanto quanto o máximo).
    let mut tempos = Vec::new();
    for _ in 0..10 {
        let started = std::time::Instant::now();
        h.run_steps(1);
        tempos.push(started.elapsed());
    }
    tempos.sort();
    let mediana = tempos[tempos.len() / 2];
    assert!(mediana < Duration::from_millis(700), "os quadros esperaram o disco: mediana {mediana:?}, todos {tempos:?}");
}

/// A pasta do projeto, conferida em segundo plano, vira a pasta da conversa nova assim que a checagem volta.
#[test]
fn pasta_do_projeto_vale_para_a_conversa_nova_depois_da_checagem() {
    let dir = std::env::temp_dir().join(format!("rizoma-ui-pasta-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut configs = crate::projetos::Configs::new();
        configs.insert("rizoma".into(), crate::projetos::Config { cwd: path.clone(), ..Default::default() });
        app.of.configs = Some(configs);
        app.project = "rizoma".into();
    });
    h.state_mut().new_thread();
    until(&mut h, "a pasta do projeto virar a da conversa", |h| h.state().cwd == path);
    let _ = std::fs::remove_dir_all(&dir);
}
