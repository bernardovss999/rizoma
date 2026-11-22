//! Diálogos do Windows para escolher um arquivo ou uma pasta, sem sair da tela do Início.
//!
//! O PowerShell abre o diálogo nativo. Cancelar devolve `None`. O texto de um arquivo só entra no
//! contexto se for texto de verdade e couber; um binário leva só o caminho.

use std::{fs::File, io::{self, Read}, path::Path, process::Command};

const TEXT_LIMIT: usize = 60_000;

fn dialog(script: &str) -> Option<String> {
    // Sem janela de console: o app é de interface e o diálogo do Windows abre por conta própria.
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-STA", "-Command", script]);
    let output = crate::local::hidden(&mut command).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() { None } else { Some(text) }
}

pub fn pick_file() -> Option<String> {
    dialog(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $f = New-Object System.Windows.Forms.OpenFileDialog; \
         $f.Title = 'Levar para o contexto'; \
         if ($f.ShowDialog() -eq 'OK') { Write-Output $f.FileName }",
    )
}

pub fn pick_folder() -> Option<String> {
    dialog(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $d.Description = 'Pasta de trabalho'; \
         if ($d.ShowDialog() -eq 'OK') { Write-Output $d.SelectedPath }",
    )
}

/// Uma imagem (png, jpg, gif ou webp) para ir com a mensagem.
pub fn pick_image() -> Option<String> {
    dialog(
        "Add-Type -AssemblyName System.Windows.Forms;          $f = New-Object System.Windows.Forms.OpenFileDialog;          $f.Title = 'Imagem para a mensagem';          $f.Filter = 'Imagens|*.png;*.jpg;*.jpeg;*.gif;*.webp';          if ($f.ShowDialog() -eq 'OK') { Write-Output $f.FileName }",
    )
}

/// Título e texto para o contexto. Binário ou arquivo grande: só o caminho, sem o conteúdo.
pub fn context_from_file(path: &str) -> (String, String) {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_owned());
    let snippet = File::open(path).and_then(|file| {
        if file.metadata()?.len() > TEXT_LIMIT as u64 {
            return Ok(None);
        }
        read_context(file)
    }).ok().flatten();
    (name, snippet.unwrap_or_else(|| format!("Arquivo do computador (conteúdo não incluído): {path}")))
}

pub(crate) fn read_context(reader: impl Read) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    // O arquivo pode crescer entre a leitura dos metadados e do conteúdo.
    reader.take(TEXT_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() > TEXT_LIMIT || bytes.contains(&0) {
        return Ok(None);
    }
    Ok(String::from_utf8(bytes).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arquivo_binario_nao_entra_no_contexto() {
        let dir = std::env::temp_dir().join(format!("rizoma-pick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("foto.bin");
        std::fs::write(&path, [0_u8, 1, 2, 3]).unwrap();
        let (title, text) = context_from_file(&path.display().to_string());
        assert_eq!(title, "foto.bin");
        assert!(text.contains("não incluído"), "{text}");
        assert!(!text.contains('\u{0}'));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
