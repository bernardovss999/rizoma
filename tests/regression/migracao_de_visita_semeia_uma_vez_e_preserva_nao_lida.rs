// Visita local migrava de novo a cada atualização, ou apagava "marcar como não lida" do servidor.
use crate::contratos::migracao_visita::{ThreadShellVisit, ThreadVisitedMigration};
use std::collections::HashMap;

const LOCAL: &str = "2026-10-27T10:00:00.000Z";

fn conversa(env: &str, id: &str, visita: Option<Option<&str>>) -> ThreadShellVisit {
    ThreadShellVisit {
        environment_id: env.into(),
        thread_id: id.into(),
        last_visited_at: visita.map(|v| v.map(String::from)),
    }
}

fn locais(chaves: &[&str], valor: &str) -> HashMap<String, String> {
    chaves.iter().map(|k| (k.to_string(), valor.to_string())).collect()
}

#[test]
fn marca_nao_lida_do_servidor_e_preservada() {
    let mut m = ThreadVisitedMigration::default();
    let t = conversa("e", "t", Some(Some("2026-10-27T09:59:59.999Z")));
    assert!(m.migrate(&[t], &locais(&["e:t"], LOCAL)).is_empty());
}

#[test]
fn semeia_visitas_sem_marca_uma_vez_por_ambiente_e_conversa() {
    let mut m = ThreadVisitedMigration::default();
    let ts = [conversa("e", "t", Some(None)), conversa("remoto", "t", Some(None))];
    let l = locais(&["e:t", "remoto:t"], LOCAL);
    let sementes = m.migrate(&ts, &l);
    assert_eq!(sementes.len(), 2);
    assert_eq!(sementes[1].environment_id, "remoto");
    assert_eq!(sementes[0].visited_at, LOCAL);
    assert!(m.migrate(&ts, &l).is_empty());
}

#[test]
fn espera_servidor_antigo_passar_a_rastrear_visitas() {
    let mut m = ThreadVisitedMigration::default();
    let l = locais(&["e:t"], LOCAL);
    assert!(m.migrate(&[conversa("e", "t", None)], &l).is_empty());
    assert_eq!(m.migrate(&[conversa("e", "t", Some(None))], &l).len(), 1);
}

#[test]
fn visita_local_invalida_ou_vazia_nao_semeia() {
    for ruim in ["", "not-a-date"] {
        let mut m = ThreadVisitedMigration::default();
        assert!(m.migrate(&[conversa("e", "t", Some(None))], &locais(&["e:t"], ruim)).is_empty());
    }
}
