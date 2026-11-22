//! Armazenamento local tolerante a falha. Espelha `useLocalStorage.ts`: leitura que falha ou não decodifica volta ao inicial,
//! escrita com função parte do inicial se o guardado estiver corrompido, e valor nulo remove a chave.

use serde::{Serialize, de::DeserializeOwned};

pub trait KeyValueStore {
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    fn set(&mut self, key: &str, value: &str) -> Result<(), String>;
    fn remove(&mut self, key: &str) -> Result<(), String>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum StorageOperation {
    Read,
    Decode,
    Encode,
    Update,
    Write,
    Remove,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LocalStorageError {
    pub operation: StorageOperation,
    pub key: String,
}

impl std::fmt::Display for LocalStorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let op = match self.operation {
            StorageOperation::Read => "read",
            StorageOperation::Decode => "decode",
            StorageOperation::Encode => "encode",
            StorageOperation::Update => "update",
            StorageOperation::Write => "write",
            StorageOperation::Remove => "remove",
        };
        write!(f, "Failed to {op} local storage item {}.", self.key)
    }
}

fn err(operation: StorageOperation, key: &str) -> LocalStorageError {
    LocalStorageError { operation, key: key.to_owned() }
}

pub fn get_item<T: DeserializeOwned>(store: &dyn KeyValueStore, key: &str) -> Result<Option<T>, LocalStorageError> {
    let Some(raw) = store.get(key).map_err(|_| err(StorageOperation::Read, key))? else { return Ok(None) };
    serde_json::from_str(&raw).map(Some).map_err(|_| err(StorageOperation::Decode, key))
}

pub fn set_item<T: Serialize>(store: &mut dyn KeyValueStore, key: &str, value: &T) -> Result<(), LocalStorageError> {
    let raw = serde_json::to_string(value).map_err(|_| err(StorageOperation::Encode, key))?;
    store.set(key, &raw).map_err(|_| err(StorageOperation::Write, key))
}

/// Leitura da tela: ausente, ilegível ou corrompido dá o valor inicial.
pub fn read_value<T: DeserializeOwned>(store: &dyn KeyValueStore, key: &str, initial: T) -> T {
    get_item(store, key).ok().flatten().unwrap_or(initial)
}

/// Escreve `update(atual)`; `None` remove a chave. Falhas são engolidas (a tela segue) e devolvidas.
pub fn write_value<T: Serialize + DeserializeOwned + Clone>(
    store: &mut dyn KeyValueStore,
    key: &str,
    initial: &T,
    update: impl FnOnce(T) -> Option<T>,
) -> Result<(), LocalStorageError> {
    let current = get_item::<T>(store, key).ok().flatten().unwrap_or_else(|| initial.clone());
    match update(current) {
        None => store.remove(key).map_err(|_| err(StorageOperation::Remove, key)),
        Some(next) => set_item(store, key, &next),
    }
}
