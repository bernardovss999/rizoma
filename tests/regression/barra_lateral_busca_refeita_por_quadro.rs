// Filtro da barra lateral: `search` (normaliza o texto de TODAS as mensagens) e `snippet` rodavam várias vezes por quadro.
use crate::desktop::barra_logica::{busca_em_cache, groups_with_found};
use crate::threads::Thread;
use std::sync::Arc;

fn thread(id: &str, titulo: &str, textos: &[&str]) -> Thread {
    let mensagens: Vec<_> = textos.iter().map(|t| serde_json::json!({"role": "user", "text": t, "ok": true})).collect();
    serde_json::from_value(serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "", "messages": mensagens,
    }))
    .unwrap()
}

#[test]
fn a_busca_so_e_refeita_quando_a_consulta_ou_as_threads_mudam() {
    let mut threads = vec![thread("a", "Cabeçalho", &["oi"]), thread("b", "Outra", &["falamos do zebrafish-unico aqui"])];
    let q = "zebrafish-unico";
    let primeira = busca_em_cache(&threads, q);
    assert_eq!(primeira.found, Some(vec![1]));
    for _ in 0..100 {
        assert!(Arc::ptr_eq(&primeira, &busca_em_cache(&threads, q)), "100 quadros, uma busca");
    }
    // O trecho de cada thread também é calculado uma vez.
    let trecho = primeira.trecho(&threads[1]).expect("trecho da mensagem");
    assert!(trecho.contains("zebrafish-unico"));
    assert_eq!(primeira.trecho(&threads[1]), Some(trecho));
    // Uma consulta nova ou uma mensagem nova refaz.
    let outra = busca_em_cache(&threads, "cabecalho");
    assert!(!Arc::ptr_eq(&primeira, &outra));
    threads[0].messages.push(serde_json::from_value(serde_json::json!({"role": "user", "text": "zebrafish-unico de novo", "ok": true})).unwrap());
    let depois = busca_em_cache(&threads, q);
    assert!(!Arc::ptr_eq(&primeira, &depois));
    let mut achadas = depois.found.clone().unwrap(); achadas.sort(); assert_eq!(achadas, vec![0, 1]);
    // Os grupos usam o resultado pronto, sem buscar de novo.
    let grupos = groups_with_found(&threads, crate::desktop::barra_logica::Sort::Updated, depois.found.as_deref(), &Default::default(), 0);
    assert_eq!(grupos.iter().map(|(_, l)| l.len()).sum::<usize>(), 2);
}
