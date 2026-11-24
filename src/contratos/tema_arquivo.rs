//! Ler um arquivo de tema (`ThemeImportDialog.tsx`, T3 #40965): o tamanho é conferido antes de ler (limite de
//! 256 KB) e cada nova escolha de arquivo vence a leitura que ainda estava em andamento, mesmo quando a nova é recusada
//! por ser grande (`importRequestRef`): a leitura antiga, ao terminar, não pisa no aviso nem no JSON.

use crate::contratos::utilitarios_web::format_bytes;
use std::path::Path;

/// `MAX_THEME_FILE_BYTES`.
pub const LIMITE_BYTES: u64 = 256 * 1024;
pub const ROTULO_ESCOLHER: &str = "Escolher arquivo";
pub const ROTULO_LENDO: &str = "Lendo…";
pub const ERRO_LEITURA: &str = "Não foi possível ler esse arquivo. Cole o JSON abaixo.";

/// `describeOversizedThemeFile`.
pub fn aviso_grande(bytes: u64) -> Option<String> {
    (bytes > LIMITE_BYTES).then(|| {
        format!(
            "Esse arquivo tem {}. Arquivos de tema têm só alguns KB, então este não foi lido (limite {}).",
            format_bytes(bytes as f64),
            format_bytes(LIMITE_BYTES as f64)
        )
    })
}

/// O que a tela mostra quando uma leitura termina.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resultado {
    /// O texto do arquivo vai para a caixa do JSON.
    Texto { nome: String, json: String },
    /// Aviso em vermelho (grande demais ou não deu para ler).
    Erro(String),
}

/// As leituras pedidas pela tela; só a mais nova vale.
#[derive(Debug, Default)]
pub struct Leituras {
    atual: u64,
    lendo: bool,
    pronto: Option<Resultado>,
}

impl Leituras {
    /// Uma escolha nova: invalida a anterior. Grande demais vira o aviso na hora e não lê nada.
    pub fn comecar(&mut self, bytes: u64) -> Option<u64> {
        self.atual += 1;
        if let Some(aviso) = aviso_grande(bytes) {
            self.lendo = false;
            self.pronto = Some(Resultado::Erro(aviso));
            return None;
        }
        self.lendo = true;
        Some(self.atual)
    }

    /// O fim de uma leitura; a que foi superada é ignorada (devolve `false`).
    pub fn terminar(&mut self, pedido: u64, resultado: Resultado) -> bool {
        if pedido != self.atual {
            return false;
        }
        self.lendo = false;
        self.pronto = Some(resultado);
        true
    }

    /// "Lendo…" com o botão desligado enquanto a leitura mais nova não termina.
    pub fn lendo(&self) -> bool {
        self.lendo
    }

    /// O resultado ainda não mostrado (uma vez só).
    pub fn tomar(&mut self) -> Option<Resultado> {
        self.pronto.take()
    }
}

/// O tamanho primeiro, depois o texto: um arquivo grande nunca é lido para a memória.
pub fn ler(leituras: &std::sync::Mutex<Leituras>, caminho: &Path) {
    let bytes = std::fs::metadata(caminho).map(|m| m.len()).unwrap_or(0);
    let Some(pedido) = leituras.lock().unwrap_or_else(|e| e.into_inner()).comecar(bytes) else { return };
    let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let resultado = match std::fs::read_to_string(caminho) {
        Ok(json) => Resultado::Texto { nome, json },
        Err(_) => Resultado::Erro(ERRO_LEITURA.to_owned()),
    };
    leituras.lock().unwrap_or_else(|e| e.into_inner()).terminar(pedido, resultado);
}
