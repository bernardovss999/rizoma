//! Arquivo grande na aba Arquivos (`fullFileText.ts`, `LargeTextViewer.tsx`, T3 #40631): a prévia cortada aparece na
//! hora e o arquivo inteiro é lido fora da janela e entra no lugar dela (no máximo uma troca por segundo, o
//! `SWAP_INTERVAL` do T3); só as linhas à vista são desenhadas, então um arquivo comprido não trava a janela. Acima do
//! teto, a prévia fica e um aviso diz que o arquivo é grande demais para mostrar inteiro.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Teto do arquivo inteiro na memória da janela (o mesmo do último "Carregar mais": 64 × 256 KiB).
pub const LIMITE_INTEIRO: usize = 16 * 1024 * 1024;
/// `RENDERED_MAX_LINES`.
pub const MAX_LINHAS: usize = 1_200_000;
/// `SWAP_INTERVAL`: o texto lido entra no lugar da prévia no máximo a cada segundo.
pub const TROCA_SEGUNDOS: f64 = 1.0;
pub const AVISO_GRANDE: &str = "Arquivo grande demais para mostrar inteiro aqui: abra no sistema para ler o resto.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inteiro {
    Lendo,
    Pronto(String),
    /// Passou do teto de bytes ou de linhas (`"too-large"`).
    Grande,
    Falhou(String),
}

/// Lê o arquivo inteiro até o teto; tira o BOM do começo, como a leitura da prévia (`downloadText`).
pub fn ler_inteiro(caminho: &Path) -> Inteiro {
    use std::io::Read;
    let Ok(arquivo) = std::fs::File::open(caminho) else { return Inteiro::Falhou("Não consegui abrir o arquivo.".into()) };
    let mut bytes = Vec::new();
    if let Err(e) = arquivo.take(LIMITE_INTEIRO as u64 + 1).read_to_end(&mut bytes) {
        return Inteiro::Falhou(e.to_string());
    }
    if bytes.len() > LIMITE_INTEIRO {
        return Inteiro::Grande;
    }
    if bytes.contains(&0) {
        return Inteiro::Falhou("Arquivo binário: abra no sistema.".into());
    }
    let corpo = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let texto = String::from_utf8_lossy(corpo).into_owned();
    if contar_linhas(&texto) > MAX_LINHAS {
        return Inteiro::Grande;
    }
    Inteiro::Pronto(texto)
}

/// Linhas como o visualizador as numera (`str::lines`).
pub fn contar_linhas(texto: &str) -> usize {
    texto.lines().count()
}

/// As linhas `[de, ate)` que cabem no recorte visível, com o conteúdo começando em `topo` e linhas de `altura` px.
pub fn faixa_visivel(total: usize, altura: f32, topo: f32, clip_topo: f32, clip_base: f32) -> (usize, usize) {
    if total == 0 || altura <= 0.0 {
        return (0, 0);
    }
    let de = (((clip_topo - topo) / altura).floor().max(0.0) as usize).min(total);
    let ate = ((((clip_base - topo) / altura).ceil().max(0.0) as usize) + 1).min(total);
    (de, ate.max(de))
}

/// A leitura do arquivo inteiro aberto na aba (guardada nos dados temporários do egui).
#[derive(Clone, Debug)]
pub struct Carga {
    pub caminho: PathBuf,
    desde: f64,
    estado: Arc<Mutex<Inteiro>>,
}

impl Carga {
    /// Começa a ler `caminho` numa thread; `acordar` pede um quadro quando terminar.
    pub fn iniciar(caminho: PathBuf, agora: f64, acordar: impl FnOnce() + Send + 'static) -> Self {
        let estado = Arc::new(Mutex::new(Inteiro::Lendo));
        let (e, c) = (estado.clone(), caminho.clone());
        std::thread::spawn(move || {
            let lido = ler_inteiro(&c);
            *e.lock().unwrap_or_else(|x| x.into_inner()) = lido;
            acordar();
        });
        Self { caminho, desde: agora, estado }
    }

    /// O texto inteiro, se já chegou e já passou o intervalo de troca (uma vez só).
    pub fn tomar(&self, agora: f64) -> Option<String> {
        if agora - self.desde < TROCA_SEGUNDOS {
            return None;
        }
        let mut e = self.estado.lock().unwrap_or_else(|x| x.into_inner());
        match &*e {
            Inteiro::Pronto(_) => match std::mem::replace(&mut *e, Inteiro::Lendo) {
                Inteiro::Pronto(t) => Some(t),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn lendo(&self) -> bool {
        matches!(&*self.estado.lock().unwrap_or_else(|x| x.into_inner()), Inteiro::Lendo | Inteiro::Pronto(_))
    }

    pub fn grande(&self) -> bool {
        matches!(&*self.estado.lock().unwrap_or_else(|x| x.into_inner()), Inteiro::Grande)
    }
}
