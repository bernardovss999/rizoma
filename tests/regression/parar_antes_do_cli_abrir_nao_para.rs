// Bug: Parar durante o git (ou a abertura do CLI) marcava "Parado por você", mas o turno começava assim mesmo, sem ninguém para pará-lo.
use super::*;
use crate::desktop::inicio::abrir_com_prazo;
use std::sync::mpsc;

fn sessao_remota(tag: &str) -> (crate::sessions::Session, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("rizoma-sessao-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_tx, rx) = mpsc::channel();
    let remoto = std::sync::Arc::new(crate::runner::Remote::for_test(dir.clone()));
    (crate::sessions::Session::remote(rx, remoto), dir)
}

fn pediu_para_parar(dir: &std::path::Path) -> bool {
    std::fs::read_to_string(dir.join("controle.jsonl")).unwrap_or_default().contains("cancel")
}

#[test]
fn parar_durante_o_git_nao_deixa_o_turno_comecar() {
    let marca = std::env::temp_dir().join(format!("rizoma-liberar-parar-{}-{}", std::process::id(), crate::threads::now_ms()));
    let repo = repo_com_filtro(&filtro_preso(&marca));
    let mut h = app(|app| {
        app.harnesses = vec![cli_falso("Claude Code")];
        app.threads.push(conversa_cli("t-parar", &repo));
    });
    despachar(&mut h, 0);
    h.run_steps(2);
    h.state_mut().stop_run(0);
    std::fs::write(&marca, "").unwrap();
    until(&mut h, "o ponto de restauração gravado no git", |_| {
        std::process::Command::new("git").current_dir(&repo).args(["rev-parse", "--verify", "-q", "refs/rizoma/checkpoints/t-parar/2"]).output().is_ok_and(|o| o.status.success())
    });
    for _ in 0..60 {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(30));
    }
    let ultima = h.state().threads[0].messages.last().unwrap().clone();
    assert!(h.state().runs.is_empty());
    drop(h);
    let _ = crate::gitops::remove_tree(&repo, Duration::from_secs(5));
    let _ = std::fs::remove_file(&marca);
    assert_eq!(ultima.text, "Parado por você.", "o turno parado voltou a andar");
    assert_eq!(ultima.ok, Some(false));
}

#[test]
fn sessao_que_abre_depois_do_parar_e_cancelada() {
    let mut h = app(|app| {
        let mut t = thread_in("", "Parada");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Parado por você.".into(), ok: Some(false), ..Default::default() });
        app.threads.push(t);
    });
    let (sessao, dir) = sessao_remota("parada");
    h.state_mut().turno_abriu("t-ui", 7, Ok((sessao, None)), 0.0);
    assert!(h.state().runs.is_empty(), "a sessão do turno parado entrou na conversa");
    assert!(pediu_para_parar(&dir), "o CLI aberto depois do Parar seguiu rodando");
    // A conversa apagada enquanto o CLI abria: a sessão também não fica sem dono.
    let (sessao, apagada) = sessao_remota("apagada");
    h.state_mut().turno_abriu("sumiu", 8, Ok((sessao, None)), 0.0);
    assert!(pediu_para_parar(&apagada), "a conversa apagada deixou o CLI órfão");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(apagada);
}

#[test]
fn processo_que_abre_depois_do_prazo_e_descartado() {
    let (descartado_tx, descartado) = mpsc::channel();
    let resultado = abrir_com_prazo(
        Duration::from_millis(50),
        || {
            std::thread::sleep(Duration::from_millis(500));
            Ok(41)
        },
        move |valor| {
            let _ = descartado_tx.send(valor);
        },
    );
    assert!(resultado.is_err());
    assert_eq!(descartado.recv_timeout(Duration::from_secs(10)), Ok(41), "o processo aberto fora do prazo ficou rodando");
}
