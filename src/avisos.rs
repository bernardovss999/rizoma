//! Avisos do Windows como as notificações do T3 Code (Settings → Notifications): ao terminar um turno, ao pedir
//! aprovação e ao falhar, cada um com chave liga/desliga e a opção "só com o app em segundo plano".
//! A decisão (`decide`) é pura e testada; o envio reaproveita o aviso do Windows do `runner` e roda fora da janela.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Terminou,
    Aprovacao,
    Falhou,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Avisos {
    pub terminou: bool,
    pub aprovacao: bool,
    pub falhou: bool,
    /// Só avisa quando a janela do Rizoma não está em primeiro plano.
    pub so_em_segundo_plano: bool,
}

impl Default for Avisos {
    fn default() -> Self {
        Self { terminou: true, aprovacao: true, falhou: true, so_em_segundo_plano: true }
    }
}

impl Avisos {
    /// Avisar agora? `janela_em_foco` é o foco da janela do Rizoma neste quadro.
    pub fn decide(&self, tipo: Tipo, janela_em_foco: bool) -> bool {
        let ligado = match tipo {
            Tipo::Terminou => self.terminou,
            Tipo::Aprovacao => self.aprovacao,
            Tipo::Falhou => self.falhou,
        };
        ligado && !(self.so_em_segundo_plano && janela_em_foco)
    }
}

/// O texto do aviso: o título da conversa entre aspas, cortado para caber na central de ações.
pub fn texto(tipo: Tipo, conversa: &str) -> String {
    let titulo: String = conversa.trim().chars().take(60).collect();
    let titulo = if titulo.is_empty() { "Conversa".to_owned() } else { titulo };
    match tipo {
        Tipo::Terminou => format!("“{titulo}” terminou."),
        Tipo::Aprovacao => format!("“{titulo}” espera a sua aprovação."),
        Tipo::Falhou => format!("“{titulo}” falhou."),
    }
}

#[cfg(test)]
pub static ENVIADOS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Manda o aviso do Windows numa thread própria (o PowerShell leva um segundo). Nos testes só registra o texto.
pub fn enviar(texto: String) {
    #[cfg(test)]
    {
        ENVIADOS.lock().unwrap_or_else(|e| e.into_inner()).push(texto);
    }
    #[cfg(not(test))]
    std::thread::spawn(move || crate::runner::notify(&texto));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_em_segundo_plano_cala_o_aviso_com_a_janela_em_foco() {
        let a = Avisos::default();
        assert!(!a.decide(Tipo::Terminou, true));
        assert!(a.decide(Tipo::Terminou, false));
        let sempre = Avisos { so_em_segundo_plano: false, ..Avisos::default() };
        assert!(sempre.decide(Tipo::Falhou, true));
    }

    #[test]
    fn cada_chave_desliga_so_o_seu_tipo() {
        let a = Avisos { terminou: false, ..Avisos::default() };
        assert!(!a.decide(Tipo::Terminou, false));
        assert!(a.decide(Tipo::Aprovacao, false) && a.decide(Tipo::Falhou, false));
        let b = Avisos { aprovacao: false, falhou: false, ..Avisos::default() };
        assert!(b.decide(Tipo::Terminou, false) && !b.decide(Tipo::Aprovacao, false) && !b.decide(Tipo::Falhou, false));
    }

    #[test]
    fn texto_traz_o_titulo_e_corta_titulo_enorme() {
        assert_eq!(texto(Tipo::Terminou, " Ajustar o menu "), "“Ajustar o menu” terminou.");
        assert_eq!(texto(Tipo::Aprovacao, ""), "“Conversa” espera a sua aprovação.");
        assert!(texto(Tipo::Falhou, &"x".repeat(500)).chars().count() < 80);
    }

    #[test]
    fn arquivo_antigo_sem_a_secao_usa_o_padrao() {
        let a: Avisos = serde_json::from_str(r#"{"terminou":false}"#).unwrap();
        assert!(!a.terminou && a.aprovacao && a.falhou && a.so_em_segundo_plano);
    }
}
