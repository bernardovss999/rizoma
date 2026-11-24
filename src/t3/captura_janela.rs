//! Captura de uma janela do Windows para anexar ao pedido, como o `snapShot` do T3 Code.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origem: `apps/desktop/src/snapShot/ActiveWindow.ts` (janela, título, processo dono) e `DesktopSnapShot.ts`.
//! Aqui tudo roda dentro do Rizoma: o PowerShell local lista as janelas (`Get-Process`) e desenha a escolhida em PNG
//! com `PrintWindow` (pega até janela parcialmente coberta). Nada sai do computador. Ficaram de fora o atalho global
//! e a captura de região.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Janela {
    pub handle: u64,
    pub processo: String,
    pub titulo: String,
}

/// Interpreta a lista do PowerShell (`handle<TAB>processo<TAB>título` por linha): sem título, sem handle válido,
/// repetidas e as do próprio Rizoma ficam de fora.
pub fn interpretar_lista(saida: &str) -> Vec<Janela> {
    let mut lista: Vec<Janela> = Vec::new();
    for linha in saida.lines() {
        let mut partes = linha.trim_end_matches('\r').splitn(3, '\t');
        let (Some(handle), Some(processo), Some(titulo)) = (partes.next(), partes.next(), partes.next()) else { continue };
        let Ok(handle) = handle.trim().parse::<u64>() else { continue };
        let (processo, titulo) = (processo.trim(), titulo.trim());
        if handle == 0 || titulo.is_empty() || processo.eq_ignore_ascii_case("rizoma") || lista.iter().any(|j| j.handle == handle) {
            continue;
        }
        lista.push(Janela { handle, processo: processo.to_owned(), titulo: titulo.to_owned() });
    }
    lista
}

/// O nome do PNG: `janela-<título sem símbolos>-<carimbo>.png`.
pub fn nome_arquivo(titulo: &str, carimbo: &str) -> String {
    let mut limpo: String = titulo.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    while limpo.contains("--") {
        limpo = limpo.replace("--", "-");
    }
    let limpo: String = limpo.trim_matches('-').chars().take(40).collect();
    let limpo = if limpo.is_empty() { "janela".to_owned() } else { limpo };
    let carimbo: String = carimbo.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("janela-{limpo}-{carimbo}.png")
}

fn aspas(texto: &str) -> String {
    format!("'{}'", texto.replace('\'', "''"))
}

pub const SCRIPT_LISTA: &str = r"$t = [char]9; Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle } | ForEach-Object { [string]$_.MainWindowHandle.ToInt64() + $t + $_.ProcessName + $t + ($_.MainWindowTitle -replace '[\t\r\n]', ' ') }";

/// O script que desenha a janela `handle` em `destino` (PNG) e imprime `OK largura altura`.
pub fn script_captura(handle: u64, destino: &Path) -> String {
    format!(
        r#"$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class RzJanela {{
  [StructLayout(LayoutKind.Sequential)] public struct Ret {{ public int E, C, D, B; }}
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Ret r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
}}
'@
$h = [IntPtr]{handle}
if (-not [RzJanela]::IsWindow($h)) {{ throw 'A janela não existe mais.' }}
if ([RzJanela]::IsIconic($h)) {{ throw 'A janela está minimizada.' }}
$r = New-Object RzJanela+Ret
[void][RzJanela]::GetWindowRect($h, [ref]$r)
$w = $r.D - $r.E; $a = $r.B - $r.C
if ($w -le 0 -or $a -le 0) {{ throw 'A janela não tem área visível.' }}
$bmp = New-Object System.Drawing.Bitmap($w, $a)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$dc = $g.GetHdc()
$ok = [RzJanela]::PrintWindow($h, $dc, 2)
$g.ReleaseHdc($dc)
if (-not $ok) {{ $g.CopyFromScreen($r.E, $r.C, 0, 0, (New-Object System.Drawing.Size($w, $a))) }}
$g.Dispose()
$bmp.Save({destino}, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"OK $w $a""#,
        handle = handle,
        destino = aspas(&destino.to_string_lossy())
    )
}

fn powershell(script: &str) -> Result<String, String> {
    let mut comando = Command::new("powershell.exe");
    comando.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        comando.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let saida = comando.output().map_err(|e| format!("Não consegui chamar o PowerShell: {e}"))?;
    let texto = String::from_utf8_lossy(&saida.stdout).into_owned();
    if saida.status.success() {
        Ok(texto)
    } else {
        let erro = String::from_utf8_lossy(&saida.stderr);
        let primeira = erro.lines().find(|l| !l.trim().is_empty()).unwrap_or("o PowerShell falhou");
        Err(primeira.trim().to_owned())
    }
}

/// As janelas abertas que dá para capturar (roda o PowerShell: chamar fora da thread da janela).
pub fn listar() -> Result<Vec<Janela>, String> {
    powershell(SCRIPT_LISTA).map(|saida| interpretar_lista(&saida))
}

/// O PNG parece um PNG de verdade (assinatura) e não está vazio.
pub fn png_valido(caminho: &Path) -> bool {
    std::fs::read(caminho).is_ok_and(|b| b.len() > 100 && b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]))
}

/// Captura `janela` para `pasta` (criada se faltar) e devolve o caminho do PNG. Chamar fora da thread da janela.
pub fn capturar(janela: &Janela, pasta: &Path, carimbo: &str) -> Result<String, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("Não criei a pasta das capturas: {e}"))?;
    let destino: PathBuf = pasta.join(nome_arquivo(&janela.titulo, carimbo));
    powershell(&script_captura(janela.handle, &destino))?;
    if !png_valido(&destino) {
        let _ = std::fs::remove_file(&destino);
        return Err("A captura saiu vazia.".into());
    }
    Ok(destino.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_ignora_sem_titulo_repetidas_invalidas_e_o_proprio_rizoma() {
        let saida = "1234\tchrome\tGoogle - Chrome\r\n0\tx\tzero\n77\tnotepad\t\n88\tRizoma\tRizoma\n1234\tchrome\tRepetida\nabc\tx\ty\nsem-tab\n5\tcode\tmain.rs\tcom tab\n";
        let lista = interpretar_lista(saida);
        assert_eq!(lista, vec![
            Janela { handle: 1234, processo: "chrome".into(), titulo: "Google - Chrome".into() },
            Janela { handle: 5, processo: "code".into(), titulo: "main.rs\tcom tab".into() },
        ]);
    }

    #[test]
    fn nome_do_arquivo_nao_tem_simbolos_nem_passa_de_40() {
        assert_eq!(nome_arquivo("Google: <Chrome> / \"abas\"", "2026-11-19 17:30:05"), "janela-Google-Chrome-abas-20261119173005.png");
        assert_eq!(nome_arquivo("///", "2026-11-19 17:30:05"), "janela-janela-20261119173005.png");
        assert!(nome_arquivo(&"a".repeat(200), "1").len() < 70);
    }

    #[test]
    fn script_escapa_o_caminho_com_aspas() {
        let script = script_captura(42, Path::new("C:\\Users\\O'Brien\\janela.png"));
        assert!(script.contains("[IntPtr]42"));
        assert!(script.contains("'C:\\Users\\O''Brien\\janela.png'"));
        assert!(script.contains("PrintWindow"));
    }

    #[test]
    fn png_falso_ou_vazio_nao_vale() {
        let dir = std::env::temp_dir().join(format!("rizoma-captura-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruim = dir.join("ruim.png");
        std::fs::write(&ruim, "nada").unwrap();
        assert!(!png_valido(&ruim));
        assert!(!png_valido(&dir.join("nao-existe.png")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Roda o PowerShell de verdade: lista as janelas e captura uma que tenha título e área visível.
    #[cfg(windows)]
    #[test]
    #[ignore = "captura janela real do Windows (depende da sessão gráfica)"]
    fn captura_real_de_uma_janela_do_windows() {
        let janelas = match listar() {
            Ok(j) => j,
            Err(erro) => panic!("não listou as janelas: {erro}"),
        };
        if janelas.is_empty() {
            return; // sessão sem nenhuma janela com título (servidor sem área de trabalho)
        }
        let dir = std::env::temp_dir().join(format!("rizoma-captura-real-{}-{}", std::process::id(), crate::threads::now_ms()));
        let mut feita = None;
        for janela in janelas.iter().take(8) {
            if let Ok(caminho) = capturar(janela, &dir, "20261119173000") {
                feita = Some(caminho);
                break;
            }
        }
        let caminho = feita.expect("nenhuma das primeiras 8 janelas pôde ser capturada");
        assert!(png_valido(Path::new(&caminho)), "o arquivo não é um PNG: {caminho}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
