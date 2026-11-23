//! Arquivos vistos no diff/PR: marcar, desmarcar e invalidar quando o arquivo muda.
//! Origem: filesViewedStore.ts, pullRequestFilesViewed.logic.ts (estado local, sem servidor).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vistos {
    /// caminho -> revisão (hash do conteúdo do diff) em que foi marcado.
    arquivos: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    NaoVisto,
    Visto,
    /// Foi visto, mas o arquivo mudou depois (`dismissed` no T3).
    Obsoleto,
}

impl Vistos {
    pub fn marcar(&mut self, caminho: &str, revisao: &str) {
        self.arquivos.insert(caminho.to_owned(), revisao.to_owned());
    }
    pub fn desmarcar(&mut self, caminho: &str) {
        self.arquivos.remove(caminho);
    }
    /// Alterna e devolve o novo valor (verdadeiro = visto).
    pub fn alternar(&mut self, caminho: &str, revisao: &str) -> bool {
        if self.arquivos.contains_key(caminho) {
            self.desmarcar(caminho);
            false
        } else {
            self.marcar(caminho, revisao);
            true
        }
    }
    pub fn estado(&self, caminho: &str, revisao_atual: &str) -> Estado {
        match self.arquivos.get(caminho) {
            None => Estado::NaoVisto,
            Some(r) if r == revisao_atual => Estado::Visto,
            Some(_) => Estado::Obsoleto,
        }
    }
    /// Quantos dos `caminhos` (com a revisão atual) estão vistos.
    pub fn contar(&self, itens: &[(String, String)]) -> usize {
        itens.iter().filter(|(c, r)| self.estado(c, r) == Estado::Visto).count()
    }
    pub fn marcar_todos(&mut self, itens: &[(String, String)]) {
        for (c, r) in itens {
            self.marcar(c, r);
        }
    }
    pub fn limpar(&mut self) {
        self.arquivos.clear();
    }
    pub fn para_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    pub fn de_json(texto: &str) -> Self {
        serde_json::from_str(texto).unwrap_or_default()
    }
}

/// Revisão simples do conteúdo (FNV-1a de 64 bits), para detectar que o arquivo mudou.
pub fn revisao(conteudo: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in conteudo.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marcar_alternar_e_obsoleto() {
        let mut v = Vistos::default();
        let r1 = revisao("a\n+b");
        assert_eq!(v.estado("x.rs", &r1), Estado::NaoVisto);
        assert!(v.alternar("x.rs", &r1));
        assert_eq!(v.estado("x.rs", &r1), Estado::Visto);
        assert_eq!(v.estado("x.rs", &revisao("a\n+c")), Estado::Obsoleto, "arquivo mudou depois de visto");
        assert!(!v.alternar("x.rs", &r1));
        assert_eq!(v.estado("x.rs", &r1), Estado::NaoVisto);
    }

    #[test]
    fn contagem_marcar_todos_e_json() {
        let itens = vec![("a".to_owned(), "1".to_owned()), ("b".to_owned(), "2".to_owned())];
        let mut v = Vistos::default();
        v.marcar("a", "1");
        assert_eq!(v.contar(&itens), 1);
        v.marcar_todos(&itens);
        assert_eq!(v.contar(&itens), 2);
        let volta = Vistos::de_json(&v.para_json());
        assert_eq!(volta, v);
        assert_eq!(Vistos::de_json("{lixo"), Vistos::default());
        v.limpar();
        assert_eq!(v.contar(&itens), 0);
    }
}
