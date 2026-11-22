// Porte de useRightPanelSurfaceClose do T3: fechar aba do painel direito confirma navegador do agente e terminais, libera prévia/terminal/conversa lateral e fecha a ativa por último.
use crate::contratos::painel_direito::*;

fn paineis() -> Vec<Superficie> {
    vec![
        Superficie::Outra { id: "diff".into() },
        Superficie::Previa { recurso: Some("aba1".into()), agente_controla: true },
        Superficie::Terminal { id: "terminal:t".into(), terminais: vec!["t1".into(), "t2".into()], ativo: "t2".into() },
        Superficie::ConversaLateral { id: "side-chat:c".into(), conversa: "c".into() },
    ]
}

fn rotulo(id: &str) -> String {
    format!("Terminal {}", &id[1..])
}

#[test]
fn fechar_uma_aba_comum_nao_pergunta_e_a_vizinha_fica_ativa() {
    let plano = planejar(&paineis(), Some("diff"), Pedido::Uma("diff"), Permissoes::default(), rotulo);
    assert_eq!(plano.confirmar_navegador, None);
    assert_eq!(plano.confirmar_terminais, None);
    assert_eq!(plano.fechar, vec!["diff".to_string()]);
    assert!(plano.liberar.is_empty());
    assert_eq!(plano.ativa_depois.as_deref(), Some("browser:aba1"));
}

#[test]
fn terminal_sozinho_pergunta_pela_aba_ativa_primeiro() {
    let plano = planejar(&paineis(), Some("diff"), Pedido::Uma("terminal:t"), Permissoes::default(), rotulo);
    assert_eq!(plano.confirmar_terminais.as_deref(), Some("Fechar 2 terminais?\nIsso encerra os processos em execução e apaga os históricos: \"Terminal 2\", \"Terminal 1\"."));
    assert_eq!(plano.liberar, vec![Liberar::FecharTerminal("t1".into()), Liberar::FecharTerminal("t2".into())]);
    assert_eq!(plano.ativa_depois.as_deref(), Some("diff"));
}

#[test]
fn navegador_do_agente_pede_confirmacao_e_libera_a_sessao() {
    let plano = planejar(&paineis(), None, Pedido::Uma("browser:aba1"), Permissoes::default(), rotulo);
    assert!(plano.confirmar_navegador.unwrap().starts_with("Fechar o navegador enquanto o agente o usa?"));
    assert_eq!(plano.liberar, vec![Liberar::FecharPrevia("aba1".into())]);
}

#[test]
fn fechar_todas_deixa_a_ativa_por_ultimo_e_apaga_conversa_lateral_nao_usada() {
    let plano = planejar(&paineis(), Some("browser:aba1"), Pedido::Todas, Permissoes::default(), rotulo);
    assert_eq!(plano.fechar.last().map(String::as_str), Some("browser:aba1"));
    assert_eq!(plano.fechar.len(), 4);
    assert!(plano.liberar.contains(&Liberar::ApagarConversaSeNaoUsada("c".into())));
    assert!(plano.confirmar_navegador.is_some());
    assert!(plano.confirmar_terminais.unwrap().contains("\"Terminal 1\", \"Terminal 2\""));
    assert_eq!(plano.ativa_depois, None);
}

#[test]
fn a_direita_e_as_outras() {
    let direita = planejar(&paineis(), Some("diff"), Pedido::ADireita("terminal:t"), Permissoes::default(), rotulo);
    assert_eq!(direita.fechar, vec!["side-chat:c".to_string()]);
    assert_eq!(direita.confirmar_terminais, None);
    let outras = planejar(&paineis(), Some("diff"), Pedido::Outras("diff"), Permissoes::default(), rotulo);
    assert_eq!(outras.fechar.len(), 3);
    assert_eq!(outras.ativa_depois.as_deref(), Some("diff"));
    let nada = planejar(&paineis(), Some("diff"), Pedido::ADireita("inexistente"), Permissoes::default(), rotulo);
    assert!(nada.fechar.is_empty());
}

#[test]
fn sem_permissao_de_terminal_fecha_sem_perguntar_e_sem_matar_a_sessao() {
    let sem = Permissoes { terminal: false, ..Permissoes::default() };
    let plano = planejar(&paineis(), None, Pedido::Uma("terminal:t"), sem, rotulo);
    assert_eq!(plano.confirmar_terminais, None);
    assert!(plano.liberar.is_empty());
    assert_eq!(plano.fechar, vec!["terminal:t".to_string()]);
}
