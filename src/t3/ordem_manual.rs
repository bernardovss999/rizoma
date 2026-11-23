//! Ordem manual das threads na barra lateral (reordenar por arraste).
//! Origem: `Sidebar.logic.ts` (`resolveSidebarReorderableThreadKeys`, `planSidebarThreadReorder`) do T3.
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrdemManual(pub Vec<String>);

impl OrdemManual {
    pub fn parse(raw: &str) -> Self {
        match serde_json::from_str::<Vec<String>>(raw.trim_start_matches('\u{feff}')) {
            Ok(v) => {
                let mut vistos = HashSet::new();
                Self(v.into_iter().filter(|id| !id.is_empty() && vistos.insert(id.clone())).collect())
            }
            Err(_) => Self::default(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_else(|_| "[]".into())
    }

    /// Solta `de` na posição de `para` dentro da lista que a pessoa vê (`visiveis`, na ordem da tela). Devolve `false`
    /// se nada mudou (mesma thread ou thread fora da lista).
    pub fn mover(&mut self, visiveis: &[String], de: &str, para: &str) -> bool {
        if de == para || !visiveis.iter().any(|v| v == de) || !visiveis.iter().any(|v| v == para) {
            return false;
        }
        let mut nova: Vec<String> = visiveis.to_vec();
        let origem = nova.iter().position(|v| v == de).unwrap_or(0);
        let item = nova.remove(origem);
        let destino = nova.iter().position(|v| v == para).unwrap_or(0);
        // Descer: cai depois do alvo; subir: cai antes dele.
        nova.insert(if origem < visiveis.iter().position(|v| v == para).unwrap_or(0) { destino + 1 } else { destino }, item);
        // Mantém o que a pessoa já tinha ordenado fora desta lista.
        let nesta: HashSet<&String> = visiveis.iter().collect();
        let mut resto: Vec<String> = self.0.iter().filter(|id| !nesta.contains(id)).cloned().collect();
        resto.extend(nova);
        let mudou = resto != self.0;
        self.0 = resto;
        mudou
    }

    /// Reordena `lista` pela ordem manual: só os ids que a pessoa ordenou trocam de lugar entre si, ocupando as
    /// posições que já ocupavam; os demais ficam onde estão.
    pub fn aplicar(&self, lista: &[String]) -> Vec<String> {
        let pos = |id: &String| self.0.iter().position(|o| o == id);
        let mut ordenados: Vec<&String> = lista.iter().filter(|id| pos(id).is_some()).collect();
        ordenados.sort_by_key(|id| pos(id));
        let mut it = ordenados.into_iter();
        lista.iter().map(|id| if pos(id).is_some() { it.next().cloned().unwrap_or_else(|| id.clone()) } else { id.clone() }).collect()
    }

    /// Esquece uma thread apagada.
    pub fn esquecer(&mut self, id: &str) {
        self.0.retain(|i| i != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn soltar_sobre_outra_sobe_ou_desce() {
        let tela = v(&["a", "b", "c", "d"]);
        let mut o = OrdemManual::default();
        assert!(o.mover(&tela, "d", "b"));
        assert_eq!(o.aplicar(&tela), v(&["a", "d", "b", "c"]));
        let mut o2 = OrdemManual::default();
        assert!(o2.mover(&tela, "a", "c"));
        assert_eq!(o2.aplicar(&tela), v(&["b", "c", "a", "d"]));
    }

    #[test]
    fn mesma_thread_ou_fora_da_lista_nao_muda_nada() {
        let tela = v(&["a", "b"]);
        let mut o = OrdemManual::default();
        assert!(!o.mover(&tela, "a", "a"));
        assert!(!o.mover(&tela, "x", "a"));
        assert!(o.0.is_empty());
    }

    #[test]
    fn so_os_ordenados_trocam_entre_si_e_o_resto_fica() {
        let mut o = OrdemManual(v(&["c", "a"]));
        assert_eq!(o.aplicar(&v(&["a", "x", "b", "c"])), v(&["c", "x", "b", "a"]));
        o.esquecer("c");
        assert_eq!(o.aplicar(&v(&["a", "c"])), v(&["a", "c"]));
    }

    #[test]
    fn json_ruim_ou_repetido_vira_lista_limpa() {
        assert_eq!(OrdemManual::parse("não é json"), OrdemManual::default());
        assert_eq!(OrdemManual::parse(r#"["a","a","","b"]"#).0, v(&["a", "b"]));
        assert_eq!(OrdemManual::parse(&OrdemManual(v(&["x", "y"])).to_json()).0, v(&["x", "y"]));
    }
}
