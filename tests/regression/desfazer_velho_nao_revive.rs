// Porte de threadUndo.test.ts e showThreadUndoNotice.test.ts do T3: um Desfazer velho não revive depois de nova ação na conversa, o aviso agrupa ações iguais, expira em 5 s e o Ctrl+Z volta ao campo quando a pessoa digita.
use crate::contratos::desfazer_conversa::*;

#[test]
fn desfazer_velho_nao_revive_depois_de_fixar_e_desafixar_de_novo() {
    let mut posse = Posse::default();
    let primeiro = posse.comecar("pin", "env/thread");
    posse.invalidar("pin", "env/thread");
    let segundo = posse.comecar("pin", "env/thread");
    assert!(!posse.atual(&primeiro));
    assert!(posse.atual(&segundo));
    posse.terminar(&primeiro);
    assert!(posse.atual(&segundo));
    posse.terminar(&segundo);
    assert!(!posse.atual(&primeiro));
}

#[test]
fn expirar_nao_invalida_outro_ambiente_nem_outra_conversa() {
    let mut posse = Posse::default();
    let a = posse.comecar("pin", "one/thread");
    let b = posse.comecar("pin", "two/thread");
    let c = posse.comecar("pin", "one/other");
    posse.terminar(&a);
    assert!(!posse.atual(&a));
    assert!(posse.atual(&b) && posse.atual(&c));
}

#[test]
fn plano_de_desfazer_restaura_posicao_e_adiamento() {
    assert_eq!(planejar(AcaoDesfazivel::Adiar, None), vec![Passo::TirarAdiamento]);
    let fixada = EstadoConversa { fixada_em: Some("t".into()), chave_fixada: Some("a1".into()), adiada_ate_ms: Some(9_000), ..Default::default() };
    assert_eq!(planejar(AcaoDesfazivel::Desafixar, Some(&fixada)), vec![Passo::Fixar { chave_de_ordem: Some("a1".into()) }, Passo::Adiar { ate_ms: 9_000 }]);
    assert_eq!(
        planejar(AcaoDesfazivel::Encerrar, Some(&fixada))[..2],
        [Passo::Reabrir { restaurar_reaberta_em: Some(None) }, Passo::Fixar { chave_de_ordem: Some("a1".into()) }]
    );
    let ativa = EstadoConversa { chave_ativa: Some("k".into()), ..Default::default() };
    assert_eq!(planejar(AcaoDesfazivel::Encerrar, Some(&ativa))[1], Passo::ReordenarAtiva { chave_de_ordem: "k".into() });
    assert_eq!(planejar(AcaoDesfazivel::Encerrar, None), vec![Passo::Reabrir { restaurar_reaberta_em: None }]);
}

#[test]
fn executar_para_na_falha_e_pula_adiamento_vencido() {
    let plano = vec![Passo::Fixar { chave_de_ordem: None }, Passo::Adiar { ate_ms: 1_000 }];
    let mut feitos = Vec::new();
    assert!(executar(&plano, 5_000, |p| {
        feitos.push(p.clone());
        true
    }));
    assert_eq!(feitos.len(), 1, "adiamento vencido não é restaurado");
    let mut n = 0;
    assert!(!executar(&[Passo::TirarAdiamento, Passo::TirarAdiamento], 0, |_| {
        n += 1;
        false
    }));
    assert_eq!(n, 1);
}

#[test]
fn aviso_agrupa_iguais_descarta_invalidadas_e_desfaz_o_grupo() {
    let mut posse = Posse::default();
    let mut aviso = Aviso::default();
    for c in ["a", "b"] {
        let r = posse.comecar("archive", c);
        aviso.mostrar(&posse, Entrada { tipo: Tipo::Arquivou, conversa: c.into(), reivindicacao: r }, 0);
    }
    assert_eq!(aviso.texto().as_deref(), Some("Arquivou 2 conversas"));
    // Uma ação nova em "b" invalida o Desfazer dele na hora.
    posse.invalidar("archive", "b");
    aviso.atualizar(&posse);
    assert_eq!(aviso.texto().as_deref(), Some("Arquivou 1 conversa"));
    let desfeitas = aviso.desfazer(&mut posse);
    assert_eq!(desfeitas.iter().map(|e| e.conversa.as_str()).collect::<Vec<_>>(), ["a"]);
    assert_eq!(aviso.texto(), None);
    assert!(aviso.desfazer(&mut posse).is_empty(), "o grupo não volta duas vezes");
    assert_eq!(anuncio_desfeito(Tipo::Arquivou, 1).as_deref(), Some("Desfez o arquivamento de 1 conversa"));
    assert_eq!(anuncio_desfeito(Tipo::Arquivou, 0), None);
}

#[test]
fn ctrl_z_fica_com_o_aviso_ate_digitar_e_some_em_5_segundos() {
    let mut posse = Posse::default();
    let mut aviso = Aviso::default();
    let r = posse.comecar("settle", "a");
    aviso.mostrar(&posse, Entrada { tipo: Tipo::Encerrou, conversa: "a".into(), reivindicacao: r.clone() }, 1_000);
    assert!(aviso.toma_o_atalho());
    aviso.soltar_atalho();
    assert!(!aviso.toma_o_atalho());
    let r2 = posse.comecar("settle", "b");
    aviso.mostrar(&posse, Entrada { tipo: Tipo::Encerrou, conversa: "b".into(), reivindicacao: r2 }, 2_000);
    assert!(aviso.toma_o_atalho(), "aviso novo toma o atalho de novo");
    aviso.expirar(&mut posse, 6_999);
    assert!(aviso.texto().is_some());
    aviso.expirar(&mut posse, 7_000);
    assert_eq!(aviso.texto(), None);
    assert!(!aviso.toma_o_atalho());
    assert_eq!(aviso.confirmadas.len(), 2);
    assert!(!posse.atual(&r));
}
