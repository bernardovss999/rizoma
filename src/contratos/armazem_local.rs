//! O "localStorage" do app: um arquivo JSON de chave → valor, lido e gravado a cada operação (nada de cache do
//! erro, então quando o arquivo volta a abrir a próxima leitura funciona). Cada falha diz a operação e a chave, como
//! o `LocalStorageOperationError` do T3; valor que não decodifica para o tipo pedido é erro de `decode`, não ausência.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useLocalStorage.ts`.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErroArmazem {
    pub operacao: &'static str,
    pub chave: String,
}

impl std::fmt::Display for ErroArmazem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let verbo = match self.operacao {
            "read" => "ler",
            "decode" => "decodificar",
            "encode" => "codificar",
            "write" => "gravar",
            _ => "apagar",
        };
        write!(f, "Não consegui {verbo} o item {} do armazenamento local.", self.chave)
    }
}

#[derive(Clone, Debug)]
pub struct ArmazemLocal {
    pub caminho: PathBuf,
}

impl ArmazemLocal {
    pub fn new(caminho: impl Into<PathBuf>) -> Self {
        ArmazemLocal { caminho: caminho.into() }
    }

    fn tudo(&self, chave: &str, operacao: &'static str) -> Result<Map<String, Value>, ErroArmazem> {
        let erro = || ErroArmazem { operacao, chave: chave.to_owned() };
        match std::fs::read_to_string(&self.caminho) {
            Ok(texto) if texto.trim().is_empty() => Ok(Map::new()),
            Ok(texto) => serde_json::from_str(texto.trim_start_matches('\u{feff}')).map_err(|_| erro()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
            Err(_) => Err(erro()),
        }
    }

    fn gravar_tudo(&self, chave: &str, operacao: &'static str, mapa: &Map<String, Value>) -> Result<(), ErroArmazem> {
        let erro = || ErroArmazem { operacao, chave: chave.to_owned() };
        let texto = serde_json::to_string_pretty(mapa).map_err(|_| erro())?;
        let tmp = self.caminho.with_extension("tmp");
        std::fs::write(&tmp, texto).map_err(|_| erro())?;
        std::fs::rename(&tmp, &self.caminho).map_err(|_| erro())
    }

    /// `getLocalStorageItem`: `Ok(None)` sem o item.
    pub fn ler<T: DeserializeOwned>(&self, chave: &str) -> Result<Option<T>, ErroArmazem> {
        match self.tudo(chave, "read")?.remove(chave) {
            None => Ok(None),
            Some(v) => serde_json::from_value(v).map(Some).map_err(|_| ErroArmazem { operacao: "decode", chave: chave.to_owned() }),
        }
    }

    /// `setLocalStorageItem`.
    pub fn gravar<T: Serialize>(&self, chave: &str, valor: &T) -> Result<(), ErroArmazem> {
        let v = serde_json::to_value(valor).map_err(|_| ErroArmazem { operacao: "encode", chave: chave.to_owned() })?;
        let mut mapa = self.tudo(chave, "write")?;
        mapa.insert(chave.to_owned(), v);
        self.gravar_tudo(chave, "write", &mapa)
    }

}

#[cfg(test)]
impl ArmazemLocal {
    /// `removeLocalStorageItem`.
    pub fn apagar(&self, chave: &str) -> Result<(), ErroArmazem> {
        let mut mapa = self.tudo(chave, "remove")?;
        if mapa.remove(chave).is_some() {
            self.gravar_tudo(chave, "remove", &mapa)?;
        }
        Ok(())
    }
}
