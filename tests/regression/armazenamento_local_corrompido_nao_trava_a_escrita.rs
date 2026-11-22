// Valor corrompido ou armazenamento indisponível travava leitura e escritas seguintes.
use crate::contratos::armazenamento_local::{KeyValueStore, LocalStorageError, StorageOperation, get_item, read_value, write_value};
use std::collections::HashMap;

#[derive(Default)]
struct Mem {
    dados: HashMap<String, String>,
    bloqueado: bool,
}

impl KeyValueStore for Mem {
    fn get(&self, k: &str) -> Result<Option<String>, String> {
        if self.bloqueado { return Err("indisponível".into()); }
        Ok(self.dados.get(k).cloned())
    }
    fn set(&mut self, k: &str, v: &str) -> Result<(), String> {
        if self.bloqueado { return Err("indisponível".into()); }
        self.dados.insert(k.into(), v.into());
        Ok(())
    }
    fn remove(&mut self, k: &str) -> Result<(), String> {
        self.dados.remove(k);
        Ok(())
    }
}

#[test]
fn leitura_volta_a_funcionar_quando_o_acesso_reabre() {
    let mut m = Mem::default();
    m.dados.insert("k".into(), "\"salvo\"".into());
    m.bloqueado = true;
    assert_eq!(get_item::<String>(&m, "k"), Err(LocalStorageError { operation: StorageOperation::Read, key: "k".into() }));
    m.bloqueado = false;
    assert_eq!(get_item::<String>(&m, "k"), Ok(Some("salvo".to_string())));
}

#[test]
fn valor_corrompido_vira_o_inicial_na_tela() {
    let mut m = Mem::default();
    m.dados.insert("k".into(), "{quebrado".into());
    assert_eq!(read_value(&m, "k", 7_i32), 7);
    assert_eq!(get_item::<i32>(&m, "k").unwrap_err().operation, StorageOperation::Decode);
}

#[test]
fn escrita_com_funcao_parte_do_inicial_se_o_guardado_esta_corrompido() {
    let mut m = Mem::default();
    m.dados.insert("k".into(), "lixo".into());
    write_value(&mut m, "k", &10_i32, |atual| Some(atual + 1)).unwrap();
    assert_eq!(m.dados["k"], "11");
}

#[test]
fn valor_nulo_remove_a_chave() {
    let mut m = Mem::default();
    m.dados.insert("k".into(), "1".into());
    write_value(&mut m, "k", &0_i32, |_| None).unwrap();
    assert!(!m.dados.contains_key("k"));
}

#[test]
fn escrita_em_armazenamento_bloqueado_devolve_erro_sem_derrubar() {
    let mut m = Mem { bloqueado: true, ..Default::default() };
    let e = write_value(&mut m, "k", &0_i32, |a| Some(a + 1)).unwrap_err();
    assert_eq!(e.operation, StorageOperation::Write);
    assert_eq!(e.to_string(), "Failed to write local storage item k.");
}
