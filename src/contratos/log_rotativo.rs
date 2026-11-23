//! Arquivo de log com rotação (T3 `packages/shared/src/logging.ts`, `RotatingFileSink`).
//!
//! Escreve anexando; quando o próximo pedaço passaria de `max_bytes` (e o arquivo não está vazio),
//! gira: `log.N` sai, `log.k` vira `log.k+1` e `log` vira `log.1`. Na criação, apaga sobras com
//! sufixo numérico canônico acima de `max_files`. Sem `throw_on_error`, falha de escrita ou de
//! rotação é engolida e o tamanho é relido do disco; com ele, vira erro.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum ErroLogRotativo {
    /// `maxBytes`/`maxFiles` abaixo do mínimo.
    Configuracao { option: &'static str, received: i64, minimum: i64 },
    /// Falha de E/S numa operação (`initialize`, `read`, `write`, `rotate`, `prune`).
    Operacao { operation: &'static str, file_path: PathBuf, cause: io::Error },
}

impl fmt::Display for ErroLogRotativo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuracao { option, received, minimum } => write!(f, "{option} must be >= {minimum} (received {received})"),
            Self::Operacao { operation, file_path, .. } => write!(f, "Failed to {operation} rotating log file {}", file_path.display()),
        }
    }
}

impl std::error::Error for ErroLogRotativo {}

pub struct RotatingFileSink {
    file_path: PathBuf,
    max_bytes: u64,
    max_files: u32,
    throw_on_error: bool,
    current_size: u64,
}

fn op<'a>(operation: &'static str, file_path: &'a Path) -> impl FnOnce(io::Error) -> ErroLogRotativo + 'a {
    move |cause| ErroLogRotativo::Operacao { operation, file_path: file_path.to_path_buf(), cause }
}

impl RotatingFileSink {
    pub fn new(file_path: impl Into<PathBuf>, max_bytes: i64, max_files: i64, throw_on_error: bool) -> Result<Self, ErroLogRotativo> {
        if max_bytes < 1 {
            return Err(ErroLogRotativo::Configuracao { option: "maxBytes", received: max_bytes, minimum: 1 });
        }
        if max_files < 1 {
            return Err(ErroLogRotativo::Configuracao { option: "maxFiles", received: max_files, minimum: 1 });
        }
        let file_path = file_path.into();
        if let Some(dir) = file_path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(op("initialize", &file_path))?;
        }
        let mut sink = Self { file_path, max_bytes: max_bytes as u64, max_files: max_files as u32, throw_on_error, current_size: 0 };
        sink.prune_overflow_backups()?;
        sink.current_size = sink.read_current_size()?;
        Ok(sink)
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn current_size(&self) -> u64 {
        self.current_size
    }

    pub fn write(&mut self, chunk: &[u8]) -> Result<(), ErroLogRotativo> {
        if chunk.is_empty() {
            return Ok(());
        }
        if self.current_size > 0 && self.current_size + chunk.len() as u64 > self.max_bytes {
            self.rotate()?;
        }
        let res = OpenOptions::new().create(true).append(true).open(&self.file_path).and_then(|mut f| f.write_all(chunk));
        match res {
            Ok(()) => {
                self.current_size += chunk.len() as u64;
                Ok(())
            }
            Err(cause) if self.throw_on_error => Err(op("write", &self.file_path)(cause)),
            Err(_) => {
                self.current_size = self.read_current_size()?;
                Ok(())
            }
        }
    }

    pub fn write_str(&mut self, chunk: &str) -> Result<(), ErroLogRotativo> {
        self.write(chunk.as_bytes())
    }

    fn with_suffix(&self, index: u32) -> PathBuf {
        let mut s = self.file_path.as_os_str().to_owned();
        s.push(format!(".{index}"));
        PathBuf::from(s)
    }

    fn try_rotate(&self) -> io::Result<()> {
        let oldest = self.with_suffix(self.max_files);
        if oldest.exists() {
            fs::remove_file(&oldest)?;
        }
        for index in (1..self.max_files).rev() {
            let source = self.with_suffix(index);
            if source.exists() {
                fs::rename(&source, self.with_suffix(index + 1))?;
            }
        }
        if self.file_path.exists() {
            fs::rename(&self.file_path, self.with_suffix(1))?;
        }
        Ok(())
    }

    fn rotate(&mut self) -> Result<(), ErroLogRotativo> {
        match self.try_rotate() {
            Ok(()) => {
                self.current_size = 0;
                Ok(())
            }
            Err(cause) if self.throw_on_error => Err(op("rotate", &self.file_path)(cause)),
            Err(_) => {
                self.current_size = self.read_current_size()?;
                Ok(())
            }
        }
    }

    fn prune_overflow_backups(&self) -> Result<(), ErroLogRotativo> {
        let dir = match self.file_path.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let base = self.file_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let res: io::Result<()> = (|| {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(suffix_text) = name.strip_prefix(&format!("{base}.")) else { continue };
                // `String(Number(x)) === x`: só o inteiro canônico (sem zeros à esquerda nem sinal).
                let Ok(suffix) = suffix_text.parse::<u64>() else { continue };
                if suffix.to_string() != suffix_text || suffix <= self.max_files as u64 {
                    continue;
                }
                let _ = fs::remove_file(entry.path());
            }
            Ok(())
        })();
        match res {
            Err(cause) if self.throw_on_error => Err(op("prune", &self.file_path)(cause)),
            _ => Ok(()),
        }
    }

    fn read_current_size(&self) -> Result<u64, ErroLogRotativo> {
        match fs::metadata(&self.file_path) {
            Ok(m) => Ok(m.len()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(cause) => Err(op("read", &self.file_path)(cause)),
        }
    }
}

/// A variante concorrente (`makeAsyncRotatingFileSink`): escritas serializadas por trava, erros
/// sempre devolvidos, e o tamanho relido do disco depois de qualquer falha.
#[derive(Clone)]
pub struct SinkCompartilhado {
    interno: std::sync::Arc<std::sync::Mutex<RotatingFileSink>>,
}

impl SinkCompartilhado {
    pub fn new(file_path: impl Into<PathBuf>, max_bytes: i64, max_files: i64) -> Result<Self, ErroLogRotativo> {
        let sink = RotatingFileSink::new(file_path, max_bytes, max_files, true)?;
        Ok(Self { interno: std::sync::Arc::new(std::sync::Mutex::new(sink)) })
    }

    pub fn write(&self, chunk: &[u8]) -> Result<(), ErroLogRotativo> {
        let mut sink = self.interno.lock().unwrap_or_else(|e| e.into_inner());
        let res = sink.write(chunk);
        if res.is_err() {
            if let Ok(size) = sink.read_current_size() {
                sink.current_size = size;
            }
        }
        res
    }
}
