// O escopo "Ramo" do diff compara o ramo com a base (automática ou escolhida no seletor), como o DiffPanel do T3.
use crate::contratos::colar_e_refs::{EscolhaBase, RefVcs};
use crate::desktop::diff_ramo::{self, base_automatica, ler, listar_refs, valor_da_escolha};
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// main com a.txt; ramo `feat` com um commit (b.txt), uma mudança sem commit (a.txt) e um arquivo novo (c.txt).
fn repo(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-ramo-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.txt"), "um\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    git(&dir, &["checkout", "-q", "-b", "feat"]);
    std::fs::write(dir.join("b.txt"), "do ramo\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "ramo"]);
    std::fs::write(dir.join("a.txt"), "um\ndois\n").unwrap();
    std::fs::write(dir.join("c.txt"), "novo\n").unwrap();
    dir
}

#[test]
fn ramo_automatico_usa_main_e_pega_commits_pasta_e_novos() {
    let dir = repo("auto");
    let (texto, leitura) = ler(&dir, None).expect("é repositório");
    assert_eq!(leitura.ramo.as_deref(), Some("feat"));
    assert_eq!(leitura.base.as_deref(), Some("main"));
    assert_eq!(leitura.erro, None);
    for arquivo in ["a.txt", "b.txt", "c.txt"] {
        assert!(texto.contains(&format!("b/{arquivo}")), "falta {arquivo} no diff do ramo:\n{texto}");
    }
    // A pasta contra o último commit não vê o commit do ramo.
    let pasta = crate::sessions::git_diff(&dir).unwrap();
    assert!(!pasta.contains("b/b.txt"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remota_ganha_da_local_e_o_ramo_padrao_do_remoto_vem_primeiro() {
    let dir = repo("remota");
    let base = git(&dir, &["rev-parse", "main"]);
    git(&dir, &["remote", "add", "origin", "https://exemplo.invalid/r.git"]);
    git(&dir, &["update-ref", "refs/remotes/origin/main", &base]);
    assert_eq!(base_automatica(&dir, Some("feat")).unwrap().nome, "origin/main");
    git(&dir, &["branch", "-q", "trunk", &base]);
    git(&dir, &["update-ref", "refs/remotes/origin/trunk", &base]);
    git(&dir, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"]);
    assert_eq!(base_automatica(&dir, Some("feat")).unwrap().nome, "origin/trunk", "o HEAD do remoto vem antes de main/master");
    // O seletor lista locais e remotas, sem o origin/HEAD.
    let (locais, remotas) = listar_refs(&dir);
    assert!(locais.iter().any(|r| r.name == "feat"));
    assert!(remotas.iter().all(|r| !r.name.ends_with("/HEAD")));
    assert!(remotas.iter().any(|r| r.name == "origin/trunk" && r.remote_name.as_deref() == Some("origin")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn base_escolhida_sem_commit_em_comum_vira_aviso() {
    let dir = repo("orfa");
    git(&dir, &["checkout", "-q", "--orphan", "solta"]);
    git(&dir, &["commit", "-q", "-m", "sozinha"]);
    git(&dir, &["checkout", "-q", "feat"]);
    let (texto, leitura) = ler(&dir, Some("solta")).unwrap();
    assert!(texto.is_empty());
    assert_eq!(leitura.erro.as_deref(), Some("Não há commit em comum entre 'solta' e HEAD."));
    // Escolher main à mão dá o mesmo que o automático.
    let (texto, leitura) = ler(&dir, Some("main")).unwrap();
    assert_eq!(leitura.base.as_deref(), Some("main"));
    assert!(texto.contains("b/b.txt"));
    assert!(ler(&std::env::temp_dir().join("rizoma-ramo-nao-existe"), None).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn valor_da_escolha_segue_a_chave_local_remota() {
    let escolha = EscolhaBase {
        id: "local:main".into(),
        label: "main".into(),
        local: Some(RefVcs { name: "main".into(), remote_name: None }),
        remote: Some(RefVcs { name: "origin/main".into(), remote_name: Some("origin".into()) }),
    };
    assert_eq!(valor_da_escolha(&escolha, None), "main");
    assert_eq!(valor_da_escolha(&escolha, Some("origin/main")), "origin/main");
    let so_remota = EscolhaBase { id: "remote:origin/x".into(), label: "origin/x".into(), local: None, remote: escolha.remote.clone() };
    assert_eq!(valor_da_escolha(&so_remota, Some("main")), "origin/main");
}

fn espera(h: &mut Harness<'static, Desktop>, rotulo: &str) -> bool {
    for _ in 0..150 {
        h.run_steps(2);
        if h.query_by_label_contains(rotulo).is_some() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    false
}

#[test]
fn chip_ramo_mostra_o_commit_do_ramo_e_troca_a_base_pelo_seletor() {
    let dir = repo("tela");
    let raw = serde_json::json!({
        "id": "t-ramo", "title": "Conversa do teste", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": dir.to_string_lossy(),
        "messages": [{"role": "user", "text": "Oi.", "ok": true}],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1400.0, 1400.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-ramo");
    h.state_mut().t3.diff_open = true;
    h.run_steps(3);
    h.get_by_label("Ramo").click();
    assert!(espera(&mut h, "0 de 3 arquivos vistos"), "o commit do ramo (b.txt) entra com a pasta (a.txt) e o novo (c.txt)");
    assert!(h.query_by_label("feat").is_some(), "o ramo de agora aparece antes da seta");
    h.get_by_label("Trocar o alvo da comparação. Agora: main").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Automático").is_some(), "o seletor abre com Automático");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "feat").click();
    // Contra o próprio ramo, só o que não tem commit: o b.txt sai.
    assert!(espera(&mut h, "0 de 2 arquivos vistos"), "contra feat o commit do ramo não entra");
    assert!(h.query_by_label_contains("Agora: feat").is_some());
    h.get_by_label("Pasta agora").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("Agora: feat").is_none(), "fora do Ramo a linha da base some");
    assert_eq!(diff_ramo::base_escolhida(&h.ctx, "t-ramo").as_deref(), Some("feat"));
    let _ = std::fs::remove_dir_all(&dir);
}
