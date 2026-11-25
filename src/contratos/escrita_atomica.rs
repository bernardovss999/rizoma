//! Escrita atômica de texto (`packages/shared/src/atomicWrite.ts`).
//! O arquivo temporário nasce na mesma pasta, o conteúdo é sincronizado antes do rename
//! e um atalho continua apontando para o destino.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};


const MAX_SYMLINK_HOPS: usize = 40;
const CHUNK_CHARS: usize = 1 << 20;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn write_file_string_atomically(file_path: &Path, contents: impl IntoIterator<Item = impl AsRef<str>>) -> io::Result<()> {
    let target = resolve_symlink_target(file_path)?;
    let parent = target.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let temp_dir = parent.join(format!(
        "t3-write-{}-{}",
        std::process::id(),
        TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&temp_dir)?;
    let temp_path = temp_dir.join("contents.tmp");
    let write_result = (|| {
        let mut file = OpenOptions::new().write(true).create(true).truncate(true).open(&temp_path)?;
        write_chunks(&mut file, contents)?;
        file.sync_all()?;
        drop(file);
        #[cfg(unix)]
        set_replaced_mode(&temp_path, &target)?;
        rename_onto(&temp_path, &target)?;
        sync_directory(parent)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temp_dir);
    write_result
}

/// Escrita atômica de bytes para os JSON do app (threads, contas, projetos, agenda, ledger…): arquivo temporário de
/// nome único ao lado do destino, `sync_all` antes do rename e duas retentativas no rename (no Windows o cliente do
/// Google Drive, o antivírus e o `--agendado` seguram o arquivo por instantes). O destino nunca fica pela metade, e
/// duas gravações ao mesmo tempo não usam o mesmo temporário.
pub fn escrever_atomico(destino: &Path, bytes: &[u8]) -> io::Result<()> {
    let alvo = resolve_symlink_target(destino).unwrap_or_else(|_| destino.to_path_buf());
    let pasta = alvo.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(pasta)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let nome = alvo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "arquivo".into());
    let temporario = pasta.join(format!(".{nome}.{}-{nanos}-{}.tmp", std::process::id(), TEMP_SEQ.fetch_add(1, Ordering::Relaxed)));
    let resultado = (|| {
        let mut arquivo = OpenOptions::new().write(true).create_new(true).open(&temporario)?;
        arquivo.write_all(bytes)?;
        arquivo.sync_all()?;
        drop(arquivo);
        let mut tentativa = 0u32;
        loop {
            match rename_onto(&temporario, &alvo) {
                Ok(()) => return Ok(()),
                Err(erro) if tentativa < 2 => {
                    tentativa += 1;
                    std::thread::sleep(std::time::Duration::from_millis(60 * u64::from(tentativa)));
                    let _ = erro;
                }
                Err(erro) => return Err(erro),
            }
        }
    })();
    if resultado.is_err() {
        let _ = fs::remove_file(&temporario);
    }
    resultado
}

pub fn resolve_symlink_target(file_path: &Path) -> io::Result<PathBuf> {
    let start = std::path::absolute(file_path)?;
    resolve_symlink_chain(
        start,
        |path| read_link_if_symlink(path),
        |parent| fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf()),
    )
}

/// O 41º salto falha. O destino relativo usa a pasta real do atalho, não o pai léxico.
pub fn resolve_symlink_chain(
    mut current: PathBuf,
    mut read_link: impl FnMut(&Path) -> io::Result<Option<PathBuf>>,
    mut real_parent: impl FnMut(&Path) -> PathBuf,
) -> io::Result<PathBuf> {
    for _hop in 0..=MAX_SYMLINK_HOPS {
        let Some(link) = read_link(&current)? else {
            return Ok(current);
        };
        let parent = current.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        let directory = real_parent(&parent);
        current = std::path::absolute(directory.join(link))?;
    }
    Err(io::Error::other("Too many levels of symbolic links"))
}

fn write_chunks(file: &mut File, contents: impl IntoIterator<Item = impl AsRef<str>>) -> io::Result<()> {
    let mut batch = String::new();
    for chunk in contents {
        let chunk = chunk.as_ref();
        batch.push_str(chunk);
        if batch.chars().count() >= CHUNK_CHARS {
            file.write_all(batch.as_bytes())?;
            batch.clear();
        }
    }
    if !batch.is_empty() {
        file.write_all(batch.as_bytes())?;
    }
    Ok(())
}

fn rename_onto(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(error) if is_windows_rename_lock(&error) => retry_locked_rename(from, to, &error),
        Err(error) => Err(error),
    }
}

fn retry_locked_rename(from: &Path, to: &Path, first: &io::Error) -> io::Result<()> {
    let before = target_version(to)?;
    if before.as_ref().is_some_and(|version| version.read_only) || before.is_none() {
        return Err(io::Error::new(first.kind(), first.to_string()));
    }
    let before = before.unwrap();
    for _retry in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let current = target_version(to)?;
        if current.as_ref().map(|version| version.id.as_str()) != Some(before.id.as_str()) {
            break;
        }
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if is_windows_rename_lock(&error) => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(first.kind(), first.to_string()))
}

struct TargetVersion {
    id: String,
    read_only: bool,
}

fn target_version(path: &Path) -> io::Result<Option<TargetVersion>> {
    match fs::metadata(path) {
        Ok(meta) => Ok(Some(TargetVersion {
            id: format!("{}:{:?}", meta.len(), meta.modified().ok()),
            read_only: meta.permissions().readonly(),
        })),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Some(TargetVersion { id: "missing".into(), read_only: false })),
        Err(error) => Err(error),
    }
}

fn read_link_if_symlink(path: &Path) -> io::Result<Option<PathBuf>> {
    match fs::read_link(path) {
        Ok(target) => Ok(Some(target)),
        Err(error) if error.kind() == io::ErrorKind::NotFound || error.kind() == io::ErrorKind::InvalidInput => Ok(None),
        Err(error) if is_not_a_symlink(&error) => Ok(None),
        Err(error) => {
            if fs::metadata(path).is_ok_and(|meta| meta.is_file()) {
                Ok(None)
            } else {
                Err(error)
            }
        }
    }
}

fn is_not_a_symlink(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(4390 | 22))
}

fn is_windows_rename_lock(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

fn sync_directory(directory: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let _ = directory;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        match OpenOptions::new().read(true).open(directory) {
            Ok(file) => match file.sync_all() {
                Ok(()) => Ok(()),
                Err(error) if is_unsupported_sync(&error) => Ok(()),
                Err(error) => Err(error),
            },
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied || is_unsupported_sync(&error) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

#[cfg(not(windows))]
fn is_unsupported_sync(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(95 | 45 | 40 | 524))
}

#[cfg(unix)]
fn set_replaced_mode(temp_path: &Path, target: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = match fs::metadata(target) {
        Ok(meta) => meta.permissions().mode() & 0o777,
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0o600,
        Err(error) => return Err(error),
    };
    fs::set_permissions(temp_path, fs::Permissions::from_mode(mode))
}


