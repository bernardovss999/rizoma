//! Turnos antigos ocupavam a timeline inteira, e "voltar até esta mensagem" cortava a conversa sem confirmação nem escolha de arquivos.
use super::{dobra_de_turnos, pode_desfazer_arquivos, rewind_unificado, TURNOS_ABERTOS};
use crate::threads::{Role, Thread};

fn conversa() -> Thread {
    serde_json::from_value(serde_json::json!({
        "id": "t", "title": "x", "project": "p", "target": {"kind": "cli", "label": "Claude Code"},
        "messages": [
            {"role": "user", "text": "a", "ok": true},
            {"role": "agent", "text": "ra", "ok": true, "checkpoint": "c1"},
            {"role": "user", "text": "b", "ok": true},
            {"role": "agent", "text": "rb", "ok": true, "checkpoint": "c2"},
        ],
    })).unwrap()
}

#[test]
fn dobra_o_que_passa_dos_turnos_recentes_e_o_rewind_respeita_os_arquivos() {
    let papeis = [Role::User, Role::Agent, Role::User, Role::Agent, Role::User, Role::Agent];
    assert!(dobra_de_turnos(&papeis[..2], TURNOS_ABERTOS).is_none());
    let dobra = dobra_de_turnos(&papeis, TURNOS_ABERTOS).unwrap();
    assert_eq!(dobra.turnos, 1);
    assert_eq!(dobra.rotulo, "1 turno antigo");
    assert_eq!(dobra.ate, 2, "os dois pedidos novos ficam à mostra");
    let mut thread = conversa();
    assert!(pode_desfazer_arquivos(&thread, 2));
    let so_conversa = rewind_unificado(&mut thread.clone(), 2, "agora", false).unwrap();
    assert!(so_conversa.checkpoint.is_none(), "manter as alterações não devolve o ponto de restauração");
    assert_eq!(thread.messages.len(), 4, "a conversa original fica até a confirmação");
    let com_arquivos = rewind_unificado(&mut thread, 2, "agora", true).unwrap();
    assert_eq!(com_arquivos.checkpoint.as_deref(), Some("c2"));
    assert!(thread.messages.len() < 4);
}
