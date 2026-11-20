//! A captura de tela de uma página do app (`RIZOMA_PREVIEW=arquivo.png`, build com `--features preview`), usada nas
//! imagens da documentação e para conferir o escuro.
//!
//! Na v0.1.2 a captura fechava a janela sem salvar nada em algumas abas (Bots e Uso): ela esperava para sempre uma
//! leitura em segundo plano que não terminava, e qualquer falha ao gravar o arquivo era um `expect` que derrubava o
//! app. Aqui a decisão de quando pedir o quadro e a gravação ficam em funções puras e testáveis: há um prazo máximo
//! depois do qual a captura sai mesmo com leituras pendentes, o pedido é repetido se o quadro não chega, a pasta do
//! arquivo é criada e qualquer erro vira mensagem no stderr e código de saída, nunca pânico.

#![cfg_attr(not(feature = "preview"), allow(dead_code))]

use std::path::{Path, PathBuf};

/// Quanto esperar o quadro depois de pedido antes de pedir de novo, em segundos.
pub const REPETIR_APOS: f64 = 5.0;
/// Quantos pedidos no máximo antes de desistir.
pub const PEDIDOS_MAX: u32 = 4;
/// Prazo máximo (segundos desde a abertura) para capturar mesmo que haja leituras pendentes.
pub const PRAZO_PADRAO: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Passo {
    /// Ainda não é hora: peça outro quadro e espere.
    Esperar,
    /// Peça o quadro da tela agora.
    Pedir,
    /// Passou de todos os prazos sem receber o quadro.
    Desistir,
}

/// Estado da captura: arquivo de saída, quantos pedidos foram feitos e quando foi o último.
pub struct Captura {
    pub destino: PathBuf,
    pedidos: u32,
    ultimo_pedido: f64,
}

impl Captura {
    pub fn new(destino: PathBuf) -> Self {
        Self { destino, pedidos: 0, ultimo_pedido: 0.0 }
    }

    /// `pronto`: as leituras da página terminaram. `espera`: segundos mínimos de acomodação (animações).
    /// `prazo`: segundos depois dos quais captura de qualquer jeito.
    pub fn decidir(&mut self, agora: f64, pronto: bool, espera: f64, prazo: f64) -> Passo {
        if self.pedidos == 0 {
            if (pronto && agora >= espera) || agora >= prazo {
                return self.pedir(agora);
            }
            return Passo::Esperar;
        }
        if agora - self.ultimo_pedido < REPETIR_APOS {
            return Passo::Esperar;
        }
        if self.pedidos >= PEDIDOS_MAX { Passo::Desistir } else { self.pedir(agora) }
    }

    fn pedir(&mut self, agora: f64) -> Passo {
        self.pedidos += 1;
        self.ultimo_pedido = agora;
        Passo::Pedir
    }
}

/// Grava o quadro (RGBA) como PNG, criando a pasta se faltar.
pub fn salvar(destino: &Path, largura: u32, altura: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(pasta) = destino.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(pasta).map_err(|e| format!("não consegui criar {}: {e}", pasta.display()))?;
    }
    image::save_buffer(destino, rgba, largura, altura, image::ColorType::Rgba8)
        .map_err(|e| format!("não consegui gravar {}: {e}", destino.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug da v0.1.2: com uma leitura que nunca termina (Bots, Uso) a captura esperava para sempre e o app fechava sem arquivo.
    #[test]
    fn captura_sai_no_prazo_mesmo_com_leitura_pendente() {
        let mut c = Captura::new("x.png".into());
        assert_eq!(c.decidir(2.0, false, 1.8, 20.0), Passo::Esperar);
        assert_eq!(c.decidir(19.9, false, 1.8, 20.0), Passo::Esperar);
        assert_eq!(c.decidir(20.0, false, 1.8, 20.0), Passo::Pedir);
    }

    #[test]
    fn captura_pronta_espera_so_a_acomodacao() {
        let mut c = Captura::new("x.png".into());
        assert_eq!(c.decidir(1.0, true, 1.8, 20.0), Passo::Esperar);
        assert_eq!(c.decidir(1.8, true, 1.8, 20.0), Passo::Pedir);
        assert_eq!(c.decidir(2.0, true, 1.8, 20.0), Passo::Esperar, "já pediu: não pede de novo antes do tempo");
    }

    /// Bug da v0.1.2: se o quadro pedido nunca chegava, nada mais era pedido nem avisado.
    #[test]
    fn captura_repete_o_pedido_e_depois_desiste() {
        let mut c = Captura::new("x.png".into());
        assert_eq!(c.decidir(2.0, true, 1.8, 20.0), Passo::Pedir);
        let mut t = 2.0;
        for _ in 1..PEDIDOS_MAX {
            t += REPETIR_APOS;
            assert_eq!(c.decidir(t, true, 1.8, 20.0), Passo::Pedir);
        }
        assert_eq!(c.decidir(t + 1.0, true, 1.8, 20.0), Passo::Esperar);
        assert_eq!(c.decidir(t + REPETIR_APOS, true, 1.8, 20.0), Passo::Desistir);
    }

    /// Bug da v0.1.2: gravar numa pasta que não existe derrubava o app com `expect`.
    #[test]
    fn salvar_cria_a_pasta_e_devolve_erro_em_vez_de_panico() {
        let base = std::env::temp_dir().join(format!("rizoma-captura-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let arquivo = base.join("a/b/uso.png");
        salvar(&arquivo, 2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]).expect("grava e cria as pastas");
        assert!(std::fs::metadata(&arquivo).unwrap().len() > 0);
        // Um arquivo no lugar da pasta: erro de texto, sem pânico.
        let ruim = arquivo.join("dentro.png");
        assert!(salvar(&ruim, 1, 1, &[0, 0, 0, 255]).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
