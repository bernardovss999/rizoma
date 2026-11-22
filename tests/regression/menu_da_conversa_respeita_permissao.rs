// Porte de threadActionMenu.logic.test.ts e useThreadActionMenu.test.ts do T3: sem permissão o menu da conversa desliga os dois sentidos de cada ação, arquivar desliga enquanto roda, e a escolha confere a permissão depois do menu fechar.
use crate::contratos::menu_conversa::*;

fn base() -> EstadoMenu {
    EstadoMenu {
        suporte: Suporte { encerramento: true, auto_encerrar_opcional: true, adiar: true, fixar: true, regenerar_titulo: true },
        adiamentos: vec![Adiamento { id: "hour".into(), rotulo: "Em 1 hora".into(), quando: "15:00".into() }],
        ..Default::default()
    }
}

fn desligados(itens: &[Item]) -> Vec<&str> {
    itens.iter().filter(|i| i.desligado).map(|i| i.id.as_str()).collect()
}

#[test]
fn sem_permissao_desliga_os_dois_sentidos() {
    for invertido in [false, true] {
        let itens = itens(&EstadoMenu { pode_operar: false, fixada: invertido, encerrada: invertido, adiada: invertido, ..base() });
        let esperado = if invertido {
            ["unpin", "unsettle", "unsnooze", "rename", "regenerate-title", "auto-settle", "archive", "delete"]
        } else {
            ["pin", "settle", "snooze", "rename", "regenerate-title", "auto-settle", "archive", "delete"]
        };
        assert_eq!(desligados(&itens), esperado);
        assert!(itens.iter().find(|i| i.id == "snooze").is_none_or(|s| s.filhos.iter().all(|f| f.desligado)));
    }
}

#[test]
fn rodando_desliga_arquivar_e_virar_projeto() {
    let itens = itens(&EstadoMenu { rodando: true, pode_virar_projeto: true, ..base() });
    assert!(itens.iter().find(|i| i.id == "archive").unwrap().desligado);
    assert!(itens.iter().find(|i| i.id == "turn-into-project").unwrap().desligado);
}

#[test]
fn sem_editor_de_titulo_so_renomear_desliga() {
    assert_eq!(desligados(&itens(&EstadoMenu { pode_renomear: false, ..base() })), ["rename"]);
}

#[test]
fn buscar_so_aparece_para_quem_abre_e_sem_permissao_de_tarefa() {
    assert!(!itens(&base()).iter().any(|i| i.id == "find"));
    let com = itens(&EstadoMenu { pode_buscar: true, pode_operar: false, ..base() });
    assert_eq!((com[0].id.as_str(), com[0].rotulo.as_str(), com[0].desligado), ("find", "Buscar na conversa", false));
}

#[test]
fn escolha_confere_permissao_depois_do_menu_fechar() {
    for acao in ["rename", "regenerate-title", "delete", "pin", "settle", "archive", "snooze:hour"] {
        assert!(!permitido_apos_fechar(acao, false), "{acao}");
        assert!(permitido_apos_fechar(acao, true));
    }
    assert!(permitido_apos_fechar("copy-thread-id", false));
    assert!(permitido_apos_fechar("find", false));
}

#[test]
fn menu_do_rascunho() {
    let r = itens_do_rascunho(false, false, false);
    assert!(r[0].desligado);
    assert_eq!(r.last().map(|i| (i.id.as_str(), i.destrutivo)), Some(("discard", true)));
    let r = itens_do_rascunho(true, true, true);
    assert_eq!(r[0].filhos.len(), 2);
    assert_eq!(r[1].id, "project-settings");
}
