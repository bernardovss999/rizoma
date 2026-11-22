// Porte de useSettings.test.ts do T3: ajuste pedido antes da leitura espera o salvo, leitura falha não grava padrões por cima, gravações saem em ordem, atualização só aparece gravada e outra janela não é revertida.
use crate::contratos::fila_ajustes::*;
use serde_json::{Value, json};

fn padrao() -> Value {
    json!({ "timestampFormat": "locale", "wordWrap": true, "favorites": [] })
}

fn salvo() -> Value {
    json!({ "timestampFormat": "12-hour", "wordWrap": true, "favorites": ["codex_work/gpt-5.6"] })
}

fn completar(v: &Value) -> Value {
    juntar(v, &json!({ "onboardingCompletedAt": "2026-09-05T12:00:00.000Z" }))
}

/// Faz todas as gravações e devolve o que foi gravado, em ordem.
fn gravar_tudo(f: &mut FilaAjustes) -> Vec<Value> {
    let mut gravados = Vec::new();
    while let Some(v) = f.proxima_gravacao() {
        gravados.push(v);
        f.gravacao_ok();
    }
    gravados
}

#[test]
fn ajuste_espera_a_leitura_do_salvo() {
    let mut f = FilaAjustes::new(padrao());
    f.hidratar();
    f.ajuste(json!({ "wordWrap": false }));
    assert_eq!(f.publicado(), padrao());
    assert_eq!(f.proxima_gravacao(), None);
    f.leitura_ok(salvo());
    assert_eq!(gravar_tudo(&mut f), vec![juntar(&salvo(), &json!({ "wordWrap": false }))]);
    assert_eq!(f.leituras, 1);
}

#[test]
fn leitura_que_falha_recusa_e_nao_grava_padroes() {
    let mut f = FilaAjustes::new(padrao());
    let id = f.atualizacao(completar);
    assert_eq!(f.leitura_falhou(), vec![id]);
    assert_eq!(f.proxima_gravacao(), None);
    assert_eq!(f.publicado(), padrao());
    f.atualizacao(completar);
    f.leitura_ok(salvo());
    assert_eq!(gravar_tudo(&mut f), vec![completar(&salvo())]);
    assert_eq!(f.leituras, 2);
    assert_eq!(f.publicado(), completar(&salvo()));
}

#[test]
fn ordem_dos_ajustes_atravessa_a_leitura_e_a_gravacao_presa() {
    let mut f = FilaAjustes::new(padrao());
    f.atualizacao(completar);
    f.ajuste(json!({ "wordWrap": false }));
    f.leitura_ok(salvo());
    let primeira = f.proxima_gravacao().unwrap();
    assert_eq!(primeira, completar(&salvo()));
    f.ajuste(json!({ "wordWrap": true }));
    f.atualizacao(|v| v.clone());
    f.gravacao_ok();
    let resto = gravar_tudo(&mut f);
    let esperado = juntar(&completar(&salvo()), &json!({ "wordWrap": true }));
    assert_eq!(resto.last(), Some(&esperado));
    assert_eq!(f.publicado(), esperado);
}

#[test]
fn gravacoes_na_ordem_pedida_e_ajuste_aparece_na_hora() {
    let mut f = FilaAjustes::new(padrao());
    f.leitura_ok(padrao());
    f.ajuste(json!({ "snapShotFlash": false }));
    let primeira = f.proxima_gravacao().unwrap();
    f.ajuste(json!({ "snapShotPlaySound": false }));
    assert_eq!(f.proxima_gravacao(), None, "uma gravação por vez");
    let segunda_esperada = juntar(&padrao(), &json!({ "snapShotFlash": false, "snapShotPlaySound": false }));
    assert_eq!(f.publicado(), segunda_esperada);
    f.gravacao_ok();
    assert_eq!(primeira, juntar(&padrao(), &json!({ "snapShotFlash": false })));
    assert_eq!(gravar_tudo(&mut f), vec![segunda_esperada]);
}

#[test]
fn outra_janela_gravou_depois_e_nao_e_revertida() {
    let mut f = FilaAjustes::new(padrao());
    f.leitura_ok(padrao());
    let outra = juntar(&padrao(), &json!({ "timestampFormat": "12-hour" }));
    f.outra_janela(outra.clone());
    f.ajuste(json!({ "wordWrap": false }));
    assert_eq!(gravar_tudo(&mut f).last(), Some(&juntar(&outra, &json!({ "wordWrap": false }))));
}

#[test]
fn atualizacao_aparece_so_gravada_e_o_otimista_do_meio_nao_se_perde() {
    let mut f = FilaAjustes::new(padrao());
    f.leitura_ok(padrao());
    f.atualizacao(|v| juntar(v, &json!({ "browserProfiles": ["profile-import"] })));
    let primeira = f.proxima_gravacao().unwrap();
    assert_eq!(f.publicado()["browserProfiles"], Value::Null, "não aparece antes de gravar");
    f.ajuste(json!({ "wordWrap": false }));
    assert_eq!(f.publicado()["wordWrap"], json!(false));
    f.gravacao_ok();
    assert_eq!(primeira["browserProfiles"], json!(["profile-import"]));
    let resto = gravar_tudo(&mut f);
    let ultimo = resto.last().unwrap();
    assert_eq!((ultimo["wordWrap"].clone(), ultimo["browserProfiles"].clone()), (json!(false), json!(["profile-import"])));
    assert_eq!(f.publicado()["browserProfiles"], json!(["profile-import"]));
    assert_eq!(f.publicado()["wordWrap"], json!(false));
}
