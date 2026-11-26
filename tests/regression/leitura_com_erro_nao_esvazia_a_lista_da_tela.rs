// Bug: a tela guardava a lista vazia de uma leitura que falhou e só relia quando o `rotinas.json` mudasse de novo.
use super::*;
use crate::rotinas::armazem::falha_simulada;

#[test]
fn a_lista_da_tela_sobrevive_a_uma_falha_de_leitura() {
    let dir = std::env::temp_dir().join(format!("rizoma-lista-tela-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let arquivo = dir.join(agenda::FILE);
    let tarefa = |id: &str| Agendado { id: id.into(), prompt: "p".into(), ..Default::default() };
    agenda::save(&arquivo, &[tarefa("a1")]).unwrap();
    let mut tela = AgendaUi::default();
    assert_eq!(tela.list(&arquivo).len(), 1);

    agenda::save(&arquivo, &[tarefa("a1"), tarefa("a2")]).unwrap();
    // A data do arquivo é o que a tela compara: empurrada para a frente para não depender da resolução do relógio.
    let depois = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&arquivo).unwrap().set_modified(depois).unwrap();
    let falha = falha_simulada::nas_proximas(&arquivo, u32::MAX);
    assert_eq!(tela.list(&arquivo).len(), 1, "a falha de leitura esvaziou a lista da tela");
    drop(falha);
    assert_eq!(tela.list(&arquivo).len(), 2, "a leitura é tentada de novo, sem esperar o arquivo mudar");
    let _ = std::fs::remove_dir_all(&dir);
}
