// Bug: `agenda::load` lia lista vazia com BOM ou JSON ruim e a próxima gravação apagava a agenda; `take_pending` perdia disparos.
use super::*;

fn pasta(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-agenda-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn exemplo() -> String {
    let mut a = serde_json::to_value(Agendado::default()).unwrap();
    a["id"] = "a1".into();
    a["name"] = "Bom dia".into();
    serde_json::to_string(&vec![a]).unwrap()
}

#[test]
fn arquivo_com_bom_carrega_a_lista() {
    let dir = pasta("bom");
    let arquivo = dir.join("agenda.json");
    std::fs::write(&arquivo, format!("\u{feff}{}", exemplo())).unwrap();
    assert_eq!(load(&arquivo).len(), 1, "o BOM zerou a agenda");
    assert!(!std::fs::read(&arquivo).unwrap().starts_with(&[0xEF, 0xBB, 0xBF]), "a tela lê o arquivo cru: o BOM sai");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_corrompido_e_guardado_como_corrompido_antes_de_gravar_por_cima() {
    let dir = pasta("ruim");
    let arquivo = dir.join("agenda.json");
    let ruim = "[{\"id\":\"a1\",\"name\":\"Bom dia\"";
    std::fs::write(&arquivo, ruim).unwrap();
    assert!(load(&arquivo).is_empty());
    assert!(arquivo.exists(), "só ler não move o arquivo: a tela precisa vê-lo para avisar");
    update(&arquivo, |lista| lista.push(Agendado::default())).unwrap();
    let guardado: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("corrompido")).collect();
    assert_eq!(guardado.len(), 1, "o arquivo ilegível foi sobrescrito sem cópia");
    assert_eq!(std::fs::read_to_string(guardado[0].path()).unwrap(), ruim);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pendentes_de_uma_leitura_interrompida_nao_se_perdem() {
    let dir = pasta("pend");
    // Uma leitura anterior morreu depois de renomear e antes de apagar: o `.lendo` ainda tem os ids.
    std::fs::write(dir.join(format!("{PENDING}.lendo")), "a1\n").unwrap();
    mark_pending(&dir, "b2").unwrap();
    assert_eq!(take_pending(&dir), vec!["a1".to_string(), "b2".to_string()]);
    assert!(take_pending(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
