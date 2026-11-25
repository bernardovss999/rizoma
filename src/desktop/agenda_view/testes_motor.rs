// O motor de rotinas ligado à janela: o pedido vira turno numa thread, o desfecho volta ao histórico e cancelar para.
use super::*;
use crate::rotinas::{Agente, Destino, EstadoExecucao, Gatilho as Quando, Opcoes, Rotina};
use crate::threads::Message;
use egui_kittest::Harness;

const SEM_CLI: &str = "CLI de teste inexistente";

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-motor-ui-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn janela(dir: &std::path::Path, setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    {
        let app = h.state_mut();
        app.agenda.dir_override = Some(dir.to_path_buf());
        setup(app);
    }
    h.run_steps(3);
    h
}

/// Um CLI que não existe: o turno é montado como o de verdade e falha sem abrir processo nenhum.
fn rotina(pasta: &std::path::Path, destino: Destino) -> Rotina {
    Rotina {
        id: "r1".into(),
        nome: "Revisar".into(),
        ativa: true,
        agente: Agente { cli: SEM_CLI.to_lowercase(), modelo: Some("modelo-x".into()), esforco: Some("high".into()) },
        projeto: Some(pasta.to_string_lossy().into_owned()),
        instrucoes: "revise o projeto".into(),
        gatilho: Quando::Manual,
        destino,
        opcoes: Opcoes { cli_rotulo: SEM_CLI.into(), ..Default::default() },
        ..Default::default()
    }
}

#[test]
fn rodar_agora_vira_thread_no_inicio_e_o_desfecho_volta_ao_motor() {
    let (dir, pasta) = (temp_dir("agora"), temp_dir("agora-pasta"));
    let mut h = janela(&dir, |_| {});
    let motor = h.state_mut().motor_de_rotinas().unwrap();
    motor.salvar(rotina(&pasta, Destino::ThreadNova)).unwrap();
    let execucao = motor.rodar_agora("r1").unwrap();
    h.run_steps(4);
    // O ponto de restauração antes do turno roda em segundo plano: espera o turno terminar.
    for _ in 0..500 {
        if h.state().agenda.active.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
    let app = h.state_mut();
    assert_eq!(app.threads.len(), 1, "o pedido virou uma thread");
    let t = &app.threads[0];
    assert_eq!((t.title.as_str(), t.cwd.as_str(), t.target.label(), t.model.as_str(), t.effort.as_str(), t.archived), ("Revisar", pasta.to_string_lossy().as_ref(), SEM_CLI, "modelo-x", "high", false));
    assert!(t.messages.iter().any(|m| m.role == Role::User && m.scheduled_task == "r1"));
    let id = t.id.clone();
    let motor = app.motor_de_rotinas().unwrap();
    motor.tick(now_ms() + 5_000);
    let e = &motor.execucoes(Some("r1"), 5)[0];
    assert_eq!((e.id.as_str(), e.thread_id.as_deref(), e.estado), (execucao.as_str(), Some(id.as_str()), EstadoExecucao::Falhou), "sem o CLI, a execução fecha como falha");
    assert_eq!(motor.execucoes(Some("r1"), 5).len(), 1, "a execução criada pelo motor é a mesma preenchida pela janela");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn destino_memoria_roda_em_thread_arquivada() {
    let (dir, pasta) = (temp_dir("memoria"), temp_dir("memoria-pasta"));
    let mut h = janela(&dir, |_| {});
    let motor = h.state_mut().motor_de_rotinas().unwrap();
    motor.salvar(rotina(&pasta, Destino::Memoria)).unwrap();
    motor.rodar_agora("r1").unwrap();
    h.run_steps(4);
    assert!(h.state().threads[0].archived, "a thread da memória não ocupa a lista");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn cancelar_tira_o_pedido_da_fila_da_thread() {
    let (dir, pasta) = (temp_dir("cancelar"), temp_dir("cancelar-pasta"));
    let mut h = janela(&dir, |app| {
        let mut t: Thread = serde_json::from_value(serde_json::json!({"id": "t1", "title": "Ocupada", "project": "rizoma", "target": {"kind": "cli", "label": SEM_CLI}, "cwd": ""})).unwrap();
        t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
        app.threads.push(t);
    });
    let motor = h.state_mut().motor_de_rotinas().unwrap();
    motor.salvar(rotina(&pasta, Destino::Thread("t1".into()))).unwrap();
    let execucao = motor.rodar_agora("r1").unwrap();
    h.run_steps(3);
    assert_eq!(h.state().threads[0].queue.len(), 1, "thread ocupada: o pedido espera na fila");
    h.state_mut().motor_de_rotinas().unwrap().cancelar(&execucao).unwrap();
    h.run_steps(3);
    assert!(h.state().threads[0].queue.is_empty(), "cancelado sai da fila");
    let motor = h.state_mut().motor_de_rotinas().unwrap();
    motor.tick(now_ms() + 5_000);
    assert_eq!(motor.execucoes(Some("r1"), 5)[0].estado, EstadoExecucao::Cancelada);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&pasta);
}
