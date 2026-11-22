use crate::threads::{Message, Role, Thread};

// O turno cortado ao fechar o app só ganhava um aviso. O T3 coloca a continuação na fila, no máximo três vezes.
#[test]
fn continuacao_entra_na_fila_e_para_na_terceira() {
    let prompt = crate::servico::continuacao::PROMPT;
    let mut thread: Thread = serde_json::from_str(r#"{
        "id":"t1","title":"Sessão","target":{"kind":"cli","label":"Claude Code"},
        "messages":[{"role":"agent","text":"Resposta parcial"}]
    }"#).unwrap();
    thread.recover_interrupted();
    assert_eq!(thread.messages[0].ok, Some(false));
    assert!(thread.queue.iter().any(|item| item.text == prompt), "{:?}", thread.queue);
    assert!(thread.queue.last().unwrap().automatic);

    let mut estourada: Thread = serde_json::from_str(r#"{
        "id":"t2","title":"Sessão","target":{"kind":"cli","label":"Claude Code"},
        "messages":[{"role":"agent","text":"de novo"}]
    }"#).unwrap();
    for _ in 0..3 {
        estourada.messages.insert(0, Message { role: Role::User, text: prompt.to_owned(), ok: Some(true), ..Default::default() });
    }
    estourada.recover_interrupted();
    assert!(estourada.queue.iter().all(|item| item.text != prompt), "{:?}", estourada.queue);
}
