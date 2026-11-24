// T3 #40767: sessão rodando que não aceita condução mostra "Fila" (porte de threadWorkflows.test.ts "gates composer steering").
use crate::contratos::despacho_compositor::*;

fn cap(ativa: bool, interromper: bool, reiniciar: bool) -> CapacidadesTurno {
    CapacidadesTurno { conducao_ativa: ativa, interromper, conduzir_reiniciando: reiniciar, conduz_durante_compactacao: false }
}

#[test]
fn conducao_depende_das_capacidades_da_sessao() {
    let casos: [(&str, Option<CapacidadesTurno>, bool, bool); 6] = [
        ("só fila", Some(cap(false, false, false)), false, false),
        ("sessão ainda ligando", None, false, true),
        ("condução nativa", Some(cap(true, false, false)), false, true),
        ("interromper e reiniciar", Some(cap(false, true, true)), false, true),
        ("reiniciar sem interromper", Some(cap(false, false, true)), false, false),
        ("compactação explícita", Some(cap(true, false, false)), true, false),
    ];
    for (nome, turnos, compact, esperado) in casos {
        assert_eq!(thread_can_steer(turnos.as_ref(), compact, false, None, &[]), esperado, "{nome}");
    }
}

#[test]
fn sem_conducao_o_despacho_vira_fila() {
    let pode = thread_can_steer(Some(&cap(false, false, true)), false, false, None, &[]);
    assert_eq!(resolve_composer_dispatch_mode(true, false, None, pode), ModoDespacho::Queue);
}
