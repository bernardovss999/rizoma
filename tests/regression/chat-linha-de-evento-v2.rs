// Linha de evento v2: nascimento de subagente, passagem de contexto e variantes do divisor.
use super::{Icone, Tom, classificar_nota, handoff_pendente, linhas_do_turno};

#[test]
fn nascimento_troca_de_modelo_e_falha() {
    let linhas = linhas_do_turno("haiku", "opus", true, &[("e".into(), "Explore".into(), "vivo".into()), ("s".into(), "Shell".into(), "fim".into())]);
    assert!(linhas.iter().any(|l| l.rotulo == "Troca de modelo" && l.detalhe == "haiku → opus" && l.icone == Icone::Modelo));
    assert!(linhas.iter().any(|l| l.rotulo == "Falhou" && l.tom == Tom::Falha && l.icone == Icone::Falha));
    assert!(linhas.iter().any(|l| l.rotulo == "2 subagentes" && l.icone == Icone::Subagente));
    let nascimentos: Vec<_> = linhas.iter().filter(|l| l.rotulo == "Subagente iniciado").collect();
    assert_eq!(nascimentos.len(), 2);
    assert_eq!(nascimentos[0].acao, "Abrir conversa do subagente");
    assert_eq!(nascimentos[0].destino, "sub:e");
}

#[test]
fn notas_viram_divisor_de_handoff_modelo_conta_e_falha() {
    let handoff = classificar_nota("Conversa passada de Claude Code para Codex. A próxima mensagem leva o histórico.");
    assert_eq!(handoff.rotulo, "Passagem de contexto");
    assert_eq!(handoff.detalhe, "Claude Code → Codex");
    assert_eq!(handoff.icone, Icone::Handoff);
    let falha = classificar_nota("Conversa passada de Claude Code para Codex falhou.");
    assert_eq!(falha.tom, Tom::Falha);
    assert_eq!(classificar_nota("Modelo trocado para Opus").icone, Icone::Modelo);
    assert_eq!(classificar_nota("Conta do Claude trocada para Trabalho. A próxima mensagem abre uma sessão nova nessa conta.").icone, Icone::Conta);
    assert_eq!(classificar_nota("Conta do Claude trocada para Trabalho. A próxima mensagem abre uma sessão nova nessa conta.").detalhe, "Trabalho");
    assert_eq!(classificar_nota("O setup falhou no meio.").tom, Tom::Falha);
    let aviso = "Esta conversa começou em Claude Code e agora continua com você (Codex). Abaixo vai uma seleção.";
    let pendente = handoff_pendente(aviso).unwrap();
    assert_eq!(pendente.rotulo, "Passagem de contexto pendente");
    assert_eq!(pendente.detalhe, "Claude Code → Codex");
    assert!(handoff_pendente("sem passagem").is_none());
}
