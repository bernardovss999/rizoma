// Recurso: o ditado segue o `VoiceInputController` do T3 (controller.test.ts portado): fases, erros e a gravação guardada.
use super::*;

fn rascunho(dono: &str, texto: &str, selecao: (usize, usize)) -> Rascunho {
    Rascunho { dono: dono.into(), texto: texto.into(), selecao }
}

fn padrao() -> Rascunho {
    rascunho("ambiente:thread", "hello world", (6, 11))
}

/// Começa, prepara e abre o microfone (gravando em `voz.wav`).
fn gravando(c: &mut Controle) {
    let e = c.comecar(Some(padrao()));
    assert_eq!(e, vec![Efeito::Preparar { op: c.op() }]);
    assert_eq!(c.preparado(c.op(), Ok("en-US".into())), vec![Efeito::AbrirMicrofone { op: c.op() }]);
    assert!(c.microfone_aberto(c.op(), Ok(Some("voz.wav".into())), Some(padrao())).is_empty());
    assert_eq!(c.estado().fase, Fase::Gravando);
}

fn inseridos(efeitos: &[Efeito]) -> Vec<(String, (usize, usize))> {
    efeitos.iter().filter_map(|e| match e { Efeito::Inserir { texto, selecao, .. } => Some((texto.clone(), *selecao)), _ => None }).collect()
}

#[test]
fn tenta_de_novo_a_gravacao_que_falhou_sem_gravar_outra_vez_e_depois_apaga() {
    let mut c = Controle::default();
    gravando(&mut c);
    assert_eq!(c.parar(), vec![Efeito::Transcrever { op: c.op(), gravacao: None }]);
    let e = c.transcrito(c.op(), Err(Falha::nova("a inferência falhou", CodigoErro::TranscricaoFalhou)), false, Some(padrao()));
    assert_eq!(c.estado().fase, Fase::Erro);
    assert!(!e.iter().any(|e| matches!(e, Efeito::Apagar(_))), "a gravação fica guardada: {e:?}");
    assert!(c.tem_retida());
    // O rascunho mudou; tentar de novo transcreve o mesmo arquivo, sem abrir o microfone.
    let novo = rascunho("ambiente:thread", "updated ", (8, 8));
    assert_eq!(c.comecar(Some(novo.clone())), vec![Efeito::Transcrever { op: c.op(), gravacao: Some("voz.wav".into()) }]);
    let e = c.transcrito(c.op(), Ok("recovered text".into()), false, Some(novo));
    assert_eq!(inseridos(&e), vec![("updated recovered text".to_owned(), (22, 22))]);
    assert!(e.contains(&Efeito::Apagar("voz.wav".into())), "depois de inserir, a gravação é apagada: {e:?}");
}

#[test]
fn cancelar_em_vez_de_tentar_apaga_a_gravacao_guardada() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    c.transcrito(c.op(), Err(Falha::nova("falhou", CodigoErro::TranscricaoFalhou)), false, Some(padrao()));
    assert_eq!(c.cancelar(), vec![Efeito::Apagar("voz.wav".into())]);
    assert_eq!(c.estado(), &Estado::default());
}

#[test]
fn resultado_atrasado_depois_de_cancelar_nao_entra() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    let op = c.op();
    assert!(c.cancelar().contains(&Efeito::Liberar));
    assert!(c.transcrito(op, Ok("late result".into()), false, Some(padrao())).is_empty());
    assert_eq!(c.estado().fase, Fase::Parado);
}

#[test]
fn microfone_que_nao_abre_libera_o_motor_e_mostra_erro() {
    let mut c = Controle::default();
    c.comecar(Some(padrao()));
    c.preparado(c.op(), Ok("pt".into()));
    let e = c.microfone_aberto(c.op(), Err(Falha::nova(mensagens::NAO_COMECOU, CodigoErro::NaoComecou)), Some(padrao()));
    assert_eq!(e, vec![Efeito::Liberar]);
    assert_eq!(c.estado().fase, Fase::Erro);
    assert_eq!(c.estado().codigo, Some(CodigoErro::NaoComecou));
}

#[test]
fn pular_a_limpeza_insere_o_texto_original_uma_vez() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    let op = c.op();
    assert_eq!(c.transcrito(op, Ok("new text".into()), true, Some(padrao())), vec![Efeito::Limpar { op, texto: "new text".into() }]);
    assert_eq!(c.estado().fase, Fase::Limpando);
    let e = c.pular_limpeza(Some(padrao()));
    assert_eq!(inseridos(&e), vec![("hello new text".to_owned(), (14, 14))]);
    assert!(c.limpo(op, Ok("late text".into()), Some(padrao())).is_empty(), "a limpeza que chega depois é ignorada");
}

#[test]
fn limpeza_que_falha_insere_o_original_e_avisa() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    c.transcrito(c.op(), Ok("new text".into()), true, Some(padrao()));
    let e = c.limpo(c.op(), Err("o provedor falhou".into()), Some(padrao()));
    assert!(e.contains(&Efeito::AvisarLimpezaFalhou));
    assert_eq!(inseridos(&e), vec![("hello new text".to_owned(), (14, 14))]);
}

#[test]
fn confere_suporte_e_permissao_antes_de_gravar() {
    let mut c = Controle::default();
    c.comecar(Some(padrao()));
    let e = c.preparado(c.op(), Err(Falha::sem_acao("Este computador não tem modelo de voz.", CodigoErro::Indisponivel)));
    assert_eq!(e, vec![Efeito::Liberar], "sem transcritor, o microfone nem abre");
    assert_eq!(c.estado().erro.as_deref(), Some("Este computador não tem modelo de voz."));
    assert_eq!(c.estado().acao, None);
    let mut negado = Controle::default();
    negado.comecar(Some(padrao()));
    negado.preparado(negado.op(), Ok("pt".into()));
    negado.microfone_aberto(negado.op(), Err(Falha::de_configuracao(mensagens::PERMISSAO, CodigoErro::MicrofoneBloqueado)), Some(padrao()));
    assert_eq!(negado.estado().acao, Some(AcaoErro::Configuracoes), "microfone bloqueado leva às Configurações");
    assert_eq!(negado.estado().codigo.map(CodigoErro::rotulo), Some("Microfone bloqueado"));
}

#[test]
fn trocar_de_rascunho_limpa_o_erro() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    c.transcrito(c.op(), Err(Falha::nova("Transcription failed", CodigoErro::TranscricaoFalhou)), false, Some(padrao()));
    assert_eq!(c.estado().acao, Some(AcaoErro::TentarDeNovo));
    c.dono_mudou();
    assert_eq!(c.estado(), &Estado::default());
}

#[test]
fn teto_de_cinco_minutos_e_um_texto_final() {
    assert_eq!(LIMITE_GRAVACAO_S, 300);
    let mut c = Controle::default();
    gravando(&mut c);
    let e = c.parar();
    assert_eq!(e, vec![Efeito::Transcrever { op: c.op(), gravacao: None }]);
    assert!(c.parar().is_empty(), "parar duas vezes não transcreve duas vezes");
    let e = c.transcrito(c.op(), Ok("new text".into()), false, Some(padrao()));
    assert_eq!(inseridos(&e), vec![("hello new text".to_owned(), (14, 14))]);
    assert!(e.contains(&Efeito::Apagar("voz.wav".into())));
}

#[test]
fn transcricao_atrasada_depois_de_trocar_de_dono_nao_entra() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    let e = c.transcrito(c.op(), Ok("late text".into()), false, Some(rascunho("ambiente:outra", "x", (1, 1))));
    assert!(inseridos(&e).is_empty());
    assert_eq!(c.estado().codigo, Some(CodigoErro::RascunhoMudou));
    assert!(c.estado().erro.as_deref().unwrap().contains("O rascunho mudou"));
}

#[test]
fn dono_que_mudou_durante_a_preparacao_nao_abre_o_microfone() {
    let mut c = Controle::default();
    c.comecar(Some(padrao()));
    c.preparado(c.op(), Ok("pt".into()));
    let e = c.microfone_aberto(c.op(), Ok(Some("voz.wav".into())), Some(rascunho("ambiente:outra", "outro rascunho", (0, 0))));
    assert_eq!(e, vec![Efeito::Liberar, Efeito::Apagar("voz.wav".into())]);
    assert!(c.estado().erro.as_deref().unwrap().contains("não está mais disponível"));
}

#[test]
fn erro_do_microfone_descarta_sem_transcrever() {
    let mut c = Controle::default();
    gravando(&mut c);
    let e = c.interromper(Some(Falha::nova(mensagens::DESCONECTADO, CodigoErro::MicrofoneDesconectado)));
    assert_eq!(e, vec![Efeito::Liberar, Efeito::Apagar("voz.wav".into())]);
    assert_eq!(c.estado().codigo, Some(CodigoErro::MicrofoneDesconectado));
    assert!(!e.iter().any(|e| matches!(e, Efeito::Transcrever { .. })));
}

#[test]
fn falha_enquanto_o_microfone_abre_nunca_comeca_a_captura() {
    let mut c = Controle::default();
    c.comecar(Some(padrao()));
    let op = c.op();
    c.preparado(op, Ok("pt".into()));
    c.interromper(Some(Falha::nova("O motor está ocupado", CodigoErro::NaoComecou)));
    // O microfone abre depois da falha: é liberado na hora e o estado continua o erro.
    assert_eq!(c.microfone_aberto(op, Ok(None), Some(padrao())), vec![Efeito::Liberar]);
    assert_eq!(c.estado().erro.as_deref(), Some("O motor está ocupado"));
}

#[test]
fn cancelar_e_recomecar_mantem_a_operacao_nova() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    let velha = c.op();
    c.cancelar();
    let e = c.comecar(Some(padrao()));
    assert_eq!(e, vec![Efeito::Preparar { op: velha + 2 }]);
    assert!(c.transcrito(velha, Ok("late text".into()), false, Some(padrao())).is_empty());
    c.preparado(c.op(), Ok("en".into()));
    c.microfone_aberto(c.op(), Ok(None), Some(padrao()));
    c.parar();
    let e = c.transcrito(c.op(), Ok("new text".into()), false, Some(padrao()));
    assert_eq!(inseridos(&e), vec![("hello new text".to_owned(), (14, 14))]);
    assert_eq!(c.estado().fase, Fase::Parado);
}

#[test]
fn sem_rascunho_o_comeco_vira_erro_e_nada_e_preparado() {
    let mut c = Controle::default();
    assert!(c.comecar(None).is_empty());
    assert_eq!(c.estado().codigo, Some(CodigoErro::RascunhoIndisponivel));
}

#[test]
fn fala_vazia_vira_erro_de_nenhuma_fala() {
    let mut c = Controle::default();
    gravando(&mut c);
    c.parar();
    c.transcrito(c.op(), Ok("   ".into()), true, Some(padrao()));
    assert_eq!(c.estado().codigo, Some(CodigoErro::SemFala), "texto vazio nem passa pela limpeza");
}

#[test]
fn envio_espera_enquanto_o_ditado_trabalha_e_cada_fase_tem_sua_frase() {
    let mut c = Controle::default();
    assert!(!bloqueia_envio(c.estado()));
    c.comecar(Some(padrao()));
    assert!(bloqueia_envio(c.estado()));
    assert_eq!(apresentacao(c.estado(), None).as_deref(), Some("Iniciando…"));
    assert_eq!(apresentacao(c.estado(), Some(0.425)).as_deref(), Some("Baixando o modelo 43%"));
    c.preparado(c.op(), Ok("pt".into()));
    c.microfone_aberto(c.op(), Ok(None), Some(padrao()));
    assert_eq!(apresentacao(c.estado(), None).as_deref(), Some("Gravando"));
    c.parar();
    assert_eq!(apresentacao(c.estado(), None).as_deref(), Some("Transcrevendo…"));
    c.transcrito(c.op(), Err(Falha::nova("x", CodigoErro::TranscricaoFalhou)), false, None);
    assert!(!bloqueia_envio(c.estado()), "erro não segura o envio");
    assert_eq!(apresentacao(&Estado::default(), None), None);
}
