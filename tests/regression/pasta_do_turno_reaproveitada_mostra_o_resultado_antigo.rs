// Bug: a pasta do turno se chamava <thread>-<nº de mensagens>; reenviar a última mensagem reaproveitava a pasta e o app reproduzia o `Done` antigo.
use super::*;
use crate::sessions::Event;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-pasta-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn o_mesmo_tamanho_de_conversa_em_instantes_diferentes_nao_repete_a_pasta() {
    assert_ne!(nome_da_pasta("t1", 4, 1000), nome_da_pasta("t1", 4, 1001));
    assert!(nome_da_pasta("t1", 4, 1000).starts_with("t1-4-"));
}

#[test]
fn preparar_a_pasta_apaga_o_log_e_o_estado_do_turno_anterior() {
    let dir = temp("antiga");
    let antigo = serde_json::to_string(&Event::Done { ok: true, summary: "resposta velha".into() }).unwrap();
    fs::write(dir.join("eventos.jsonl"), format!("{antigo}\n")).unwrap();
    fs::write(dir.join("estado.json"), r#"{"approval":null,"can_steer":false,"done":true}"#).unwrap();
    fs::write(dir.join("vivo"), "1").unwrap();
    fs::write(dir.join("controle.jsonl"), "{\"cmd\":\"cancel\"}\n").unwrap();
    assert!(finished(&dir), "pré-condição: a pasta velha parece terminada");
    preparar_pasta(&dir).unwrap();
    assert!(!finished(&dir), "o `Done` velho continuou na pasta do turno novo");
    assert!(!dir.join("eventos.jsonl").exists() && !dir.join("estado.json").exists() && !dir.join("controle.jsonl").exists());
    assert!(dir.is_dir());
    let _ = fs::remove_dir_all(&dir);
}
