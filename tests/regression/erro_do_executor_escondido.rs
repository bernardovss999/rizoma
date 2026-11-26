// Bug: quando o executor do turno falhava (pedido ilegível, disco preso), ele saía calado e a conversa não dizia a causa.
use super::*;

#[test]
fn falha_do_executor_chega_a_conversa_com_a_causa() {
    let dir = std::env::temp_dir().join(format!("rizoma-executor-erro-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("pedido.json"), "isto não é um pedido").unwrap();
    let saiu = serve_with(&dir, |_| Err("não deve chegar aqui".into()), |_| {});
    assert!(saiu.is_err());
    let eventos = fs::read_to_string(dir.join("eventos.jsonl")).unwrap_or_default();
    let causa = fs::read_to_string(dir.join("erro.txt")).unwrap_or_default();
    let terminou = finished(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert!(terminou, "a conversa fica sem o fim do turno: {eventos}");
    assert!(eventos.contains("O executor do turno falhou"), "{eventos}");
    assert!(!causa.is_empty(), "a causa não ficou gravada na pasta do turno");
}
