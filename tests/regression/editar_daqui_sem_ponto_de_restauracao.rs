// Captura de ponto de restauração que falhou não tira o "Editar daqui": a conversa volta, só os arquivos ficam (T3 #40745).
use crate::t3::editar::{can_edit, rewind, Rewind};

#[test]
fn turno_sem_ponto_de_restauracao_ainda_pode_ser_editado() {
    // O segundo turno não tem `checkpoint`: a captura falhou (ou a pasta não é git).
    let raw = serde_json::json!({
        "id": "t", "title": "x", "project": "p", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "primeiro", "ok": true},
            {"role": "agent", "text": "resposta 1", "ok": true, "checkpoint": "c1"},
            {"role": "user", "text": "segundo", "ok": true},
            {"role": "agent", "text": "resposta 2", "ok": true},
        ],
    });
    let mut t: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    assert!(can_edit(&t, 2, false), "Editar daqui continua oferecido");
    let r = rewind(&mut t, 2, "agora").expect("a conversa volta");
    assert_eq!(r, Rewind { checkpoint: None, removed: 2 }, "sem ponto, nenhum arquivo é restaurado");
    assert_eq!(t.messages.len(), 3);
}
