// Turno que parou só por limite de uso mantém os passos agrupados, sem abrir como falha (T3 #40905).
use crate::t3::atividade::ToolCalls;

#[test]
fn limite_de_uso_nao_abre_os_passos_como_falha() {
    let ok = ToolCalls::resultado_para_grupo(Some(false), true);
    assert!(!ToolCalls::FailuresOnly.shows_group(3, false, ok), "pausa por limite fica agrupada");
    let ok = ToolCalls::resultado_para_grupo(Some(false), false);
    assert!(ToolCalls::FailuresOnly.shows_group(3, false, ok), "falha de verdade continua aberta");
    assert_eq!(ToolCalls::resultado_para_grupo(None, true), None, "rodando não muda");
    assert!(crate::t3::timeline::is_usage_limit("You've hit your usage limit. Try again at 5pm."), "o texto do limite do Claude é reconhecido");
}
