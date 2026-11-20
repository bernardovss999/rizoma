//! Ditado por voz sem IA paga e sem nuvem, como o `voice-input` do T3 Code (`docs/user/voice-input.md`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem do fluxo (começar, gravar, transcrever,
//! inserir no rascunho): `apps/web/src/components/chat/ComposerSpeechButton.tsx` e `packages/client-runtime/voice-input`.
//!
//! Aqui tudo roda neste computador: o `ffmpeg` grava o microfone (DirectShow) em WAV e o `faster-whisper` (Python,
//! `local_files_only`) transcreve com o modelo escolhido em Configurações › Voz, baixado pelo Rizoma (`modelos`) ou
//! já presente no cache do Hugging Face. Nada é enviado a servidor algum; o modelo só é baixado quando a pessoa clica.
//! O Rizoma não instala Python, pacotes nem ffmpeg: se faltar uma peça, `diagnosticar` e `preparar` dizem qual. O reconhecimento do Windows (`System.Speech`)
//! não serve: sem pacote de idioma de fala instalado ele não tem reconhecedor, e o ditado do Windows 10/11 é na nuvem.

pub mod modelos;

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// Modelos do faster-whisper, do mais leve ao mais pesado: usa o primeiro que já está no cache.
pub const MODELOS: [&str; 4] = ["base", "small", "medium", "tiny"];

/// Lê o WAV com o ffmpeg (o decodificador embutido do faster-whisper depende da versão do PyAV), transcreve e imprime.
pub const PY_TRANSCREVER: &str = r#"
import os, subprocess, sys
import numpy as np
from faster_whisper import WhisperModel
sys.stdout.reconfigure(encoding="utf-8")
wav, modelo, idioma = sys.argv[1], sys.argv[2], sys.argv[3]
bruto = subprocess.run([os.environ.get("RIZOMA_FFMPEG", "ffmpeg"), "-v", "error", "-i", wav, "-f", "f32le", "-ac", "1", "-ar", "16000", "-"], capture_output=True, check=True).stdout
audio = np.frombuffer(bruto, dtype=np.float32)
if audio.size == 0:
    sys.exit(0)
m = WhisperModel(modelo, device="cpu", compute_type="int8", local_files_only=True)
trechos, _ = m.transcribe(audio, language=idioma or None, beam_size=1, vad_filter=False)
print(" ".join(t.text.strip() for t in trechos))
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub python: PathBuf,
    pub ffmpeg: PathBuf,
    pub microfone: String,
    pub modelo: String,
}

pub(crate) fn sem_janela(comando: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        comando.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = comando;
}

/// Os microfones que o ffmpeg lista (`"nome" (audio)`), sem repetir.
pub fn interpretar_dispositivos(saida: &str) -> Vec<String> {
    let mut lista: Vec<String> = Vec::new();
    for linha in saida.lines() {
        let Some(fim) = linha.rfind("\" (audio)") else { continue };
        let Some(inicio) = linha[..fim].find('"') else { continue };
        let nome = linha[inicio + 1..fim].trim();
        if !nome.is_empty() && !lista.iter().any(|n| n == nome) {
            lista.push(nome.to_owned());
        }
    }
    lista
}

/// O argumento `-i` do DirectShow para um microfone.
pub fn entrada_dshow(microfone: &str) -> String {
    format!("audio={microfone}")
}

/// Espaços e quebras de linha do texto transcrito viram espaços simples.
pub fn texto_limpo(bruto: &str) -> String {
    bruto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Junta o ditado ao fim do rascunho com um espaço (ou quebra de linha, se o rascunho terminar em uma).
pub fn inserir_no_rascunho(rascunho: &str, ditado: &str) -> String {
    let ditado = texto_limpo(ditado);
    if ditado.is_empty() {
        return rascunho.to_owned();
    }
    if rascunho.trim().is_empty() {
        return ditado;
    }
    if rascunho.ends_with(char::is_whitespace) {
        format!("{rascunho}{ditado}")
    } else {
        format!("{rascunho} {ditado}")
    }
}

/// O primeiro modelo da lista que já está no cache local do Hugging Face.
pub fn modelo_no_cache(cache: &Path) -> Option<String> {
    MODELOS.iter().find(|m| cache.join(format!("models--Systran--faster-whisper-{m}")).join("snapshots").is_dir()).map(|m| (*m).to_owned())
}

pub fn cache_hf() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HF_HUB_CACHE") {
        return Some(PathBuf::from(p));
    }
    if let Some(p) = std::env::var_os("HF_HOME") {
        return Some(PathBuf::from(p).join("hub"));
    }
    let casa = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(casa).join(".cache").join("huggingface").join("hub"))
}

/// O `ffmpeg`: no PATH, ou no pacote do winget.
pub fn achar_ffmpeg() -> Option<PathBuf> {
    let nome = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if let Some(path) = std::env::var_os("PATH") {
        for pasta in std::env::split_paths(&path) {
            let candidato = pasta.join(nome);
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    let local = std::env::var_os("LOCALAPPDATA")?;
    let pacotes = PathBuf::from(local).join("Microsoft").join("WinGet").join("Packages");
    for pacote in std::fs::read_dir(pacotes).ok()?.flatten() {
        if !pacote.file_name().to_string_lossy().starts_with("Gyan.FFmpeg") {
            continue;
        }
        for versao in std::fs::read_dir(pacote.path()).ok()?.flatten() {
            let candidato = versao.path().join("bin").join(nome);
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    None
}

/// O erro de quando não há modelo baixado: a janela reconhece e leva a pessoa para Configurações › Voz.
pub const SEM_MODELO: &str = "Nenhum modelo de voz baixado. Baixe um em Configurações › Voz.";

/// Confere tudo o que o ditado precisa e devolve a configuração, ou o que falta (em português). `modelo` é a pasta do
/// modelo ativo (`modelos::ativo`). Roda programas: chamar fora da thread da janela.
pub fn preparar(python: &Path, modelo: Option<PathBuf>) -> Result<Config, String> {
    let ffmpeg = achar_ffmpeg().ok_or("O ditado precisa do ffmpeg (winget install Gyan.FFmpeg).")?;
    let mut teste = Command::new(python);
    teste.args(["-c", "import faster_whisper, numpy"]);
    sem_janela(&mut teste);
    if !teste.output().is_ok_and(|o| o.status.success()) {
        return Err("O ditado precisa do pacote Python faster-whisper (pip install faster-whisper).".into());
    }
    let modelo = modelo.ok_or(SEM_MODELO)?.display().to_string();
    let mut lista = Command::new(&ffmpeg);
    lista.args(["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"]);
    sem_janela(&mut lista);
    let saida = lista.output().map_err(|e| format!("Não consegui chamar o ffmpeg: {e}"))?;
    let microfones = interpretar_dispositivos(&String::from_utf8_lossy(&saida.stderr));
    let microfone = microfones.into_iter().next().ok_or("Nenhum microfone encontrado.")?;
    Ok(Config { python: python.to_path_buf(), ffmpeg, microfone, modelo })
}

/// O que o ditado encontrou neste computador, para a seção Voz das Configurações.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diagnostico {
    /// O Python que o ditado usa: o primeiro candidato com o faster-whisper, senão o primeiro que roda.
    pub python_exe: Option<PathBuf>,
    /// Versão do Python (`Python 3.12.10`) ou `None` se não roda.
    pub python: Option<String>,
    /// Versão do faster-whisper, se o pacote importa.
    pub faster_whisper: Option<String>,
    pub ffmpeg: Option<PathBuf>,
    pub curl: Option<PathBuf>,
    pub microfones: Vec<String>,
}

/// Uma peça que falta e a instrução para resolver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Falta {
    pub peca: &'static str,
    pub instrucao: String,
}

impl Diagnostico {
    /// O que falta, na ordem em que vale resolver; vazio = o ditado está pronto (com um modelo baixado).
    pub fn faltas(&self, python: &Path) -> Vec<Falta> {
        let mut lista = Vec::new();
        if self.python.is_none() {
            lista.push(Falta { peca: "Python", instrucao: "Instale o Python 3.10 ou mais novo (winget install Python.Python.3.12) e reabra o Rizoma.".into() });
        } else if self.faster_whisper.is_none() {
            lista.push(Falta { peca: "faster-whisper", instrucao: format!("Rode no terminal: \"{}\" -m pip install faster-whisper", python.display()) });
        }
        if self.ffmpeg.is_none() {
            lista.push(Falta { peca: "ffmpeg", instrucao: "Grava o microfone. Rode no terminal: winget install Gyan.FFmpeg e reabra o Rizoma.".into() });
        } else if self.microfones.is_empty() {
            lista.push(Falta { peca: "Microfone", instrucao: "O ffmpeg não achou microfone. Conecte um e confira em Configurações do Windows › Privacidade › Microfone.".into() });
        }
        if self.curl.is_none() {
            lista.push(Falta { peca: "curl", instrucao: "Baixa os modelos. O curl.exe vem com o Windows 10 (1803) ou mais novo; atualize o Windows ou instale com winget install cURL.cURL.".into() });
        }
        lista
    }
}

/// Confere os Pythons candidatos (o do Rizoma, depois o do PATH), ffmpeg, microfones e curl. O Python do Rizoma pode
/// ser um runtime sem o faster-whisper enquanto o do sistema tem: vale o primeiro que importa o pacote.
/// Roda programas: chamar fora da thread da janela.
pub fn diagnosticar_candidatos(candidatos: &[PathBuf]) -> Diagnostico {
    let mut primeiro: Option<Diagnostico> = None;
    for python in candidatos {
        let d = diagnosticar(python);
        if d.faster_whisper.is_some() {
            return d;
        }
        if primeiro.is_none() && d.python.is_some() {
            primeiro = Some(d);
        }
    }
    primeiro.unwrap_or_else(|| diagnosticar(candidatos.first().map(PathBuf::as_path).unwrap_or(Path::new("python"))))
}

/// Confere Python, faster-whisper, ffmpeg, microfones e curl. Roda programas: chamar fora da thread da janela.
pub fn diagnosticar(python: &Path) -> Diagnostico {
    let rodar = |exe: &Path, args: &[&str]| {
        let mut c = Command::new(exe);
        c.args(args).stdin(Stdio::null());
        sem_janela(&mut c);
        c.output().ok()
    };
    let python_versao = rodar(python, &["--version"]).filter(|o| o.status.success()).map(|o| {
        let texto = if o.stdout.is_empty() { o.stderr } else { o.stdout };
        texto_limpo(&String::from_utf8_lossy(&texto))
    });
    let faster_whisper = python_versao.as_ref().and_then(|_| {
        rodar(python, &["-c", "import faster_whisper, numpy; print(faster_whisper.__version__)"]).filter(|o| o.status.success()).map(|o| texto_limpo(&String::from_utf8_lossy(&o.stdout)))
    });
    let ffmpeg = achar_ffmpeg();
    let microfones = ffmpeg
        .as_ref()
        .and_then(|f| rodar(f, &["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"]))
        .map(|o| interpretar_dispositivos(&String::from_utf8_lossy(&o.stderr)))
        .unwrap_or_default();
    let python_exe = python_versao.as_ref().map(|_| python.to_path_buf());
    Diagnostico { python_exe, python: python_versao, faster_whisper, ffmpeg, curl: modelos::achar_curl(), microfones }
}

pub struct Gravacao {
    child: Child,
    pub wav: PathBuf,
    pub desde: Instant,
}

/// Começa a gravar o microfone em `wav` (16 kHz, mono). A gravação segue até `parar`.
pub fn iniciar(config: &Config, wav: &Path) -> Result<Gravacao, String> {
    if let Some(pasta) = wav.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("Não criei a pasta do ditado: {e}"))?;
    }
    let mut comando = Command::new(&config.ffmpeg);
    comando
        .args(["-hide_banner", "-loglevel", "error", "-f", "dshow", "-i", &entrada_dshow(&config.microfone), "-ac", "1", "-ar", "16000", "-y"])
        .arg(wav)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    sem_janela(&mut comando);
    let child = comando.spawn().map_err(|e| format!("Não consegui gravar o microfone: {e}"))?;
    Ok(Gravacao { child, wav: wav.to_path_buf(), desde: Instant::now() })
}

impl Gravacao {
    /// Termina a gravação (o ffmpeg fecha o WAV ao receber `q`) e devolve o arquivo.
    pub fn parar(mut self) -> Result<PathBuf, String> {
        if let Some(stdin) = self.child.stdin.as_mut() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        let limite = Instant::now() + Duration::from_secs(15);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < limite => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
            }
        }
        match std::fs::metadata(&self.wav) {
            Ok(m) if m.len() > 44 => Ok(self.wav),
            _ => Err("A gravação saiu vazia: confira o microfone.".into()),
        }
    }
}

/// Transcreve o WAV (modelo local, idioma `pt` por padrão). Chamar fora da thread da janela.
pub fn transcrever(config: &Config, wav: &Path, idioma: &str) -> Result<String, String> {
    let mut comando = Command::new(&config.python);
    comando.args(["-c", PY_TRANSCREVER]).arg(wav).arg(&config.modelo).arg(idioma).env("RIZOMA_FFMPEG", &config.ffmpeg);
    sem_janela(&mut comando);
    let saida = comando.output().map_err(|e| format!("Não consegui chamar o Python: {e}"))?;
    if !saida.status.success() {
        let erro = String::from_utf8_lossy(&saida.stderr);
        let ultima = erro.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("o Python falhou");
        return Err(format!("A transcrição falhou: {}", ultima.trim()));
    }
    Ok(texto_limpo(&String::from_utf8_lossy(&saida.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispositivos_de_audio_do_ffmpeg() {
        let saida = "[in#0 @ 000] \"e2eSoft iVCam\" (video)\n[in#0 @ 000]   Alternative name \"@device_pnp_x\"\n[in#0 @ 000] \"Microphone (fifine Microphone)\" (audio)\n[in#0 @ 000]   Alternative name \"@device_cm_x\"\n[in#0 @ 000] \"Microfone (Iriun Webcam)\" (audio)\n[in#0 @ 000] \"Microphone (fifine Microphone)\" (audio)\nError opening input file dummy.\n";
        assert_eq!(interpretar_dispositivos(saida), vec!["Microphone (fifine Microphone)", "Microfone (Iriun Webcam)"]);
        assert!(interpretar_dispositivos("nada de audio").is_empty());
        assert_eq!(entrada_dshow("Microfone X"), "audio=Microfone X");
    }

    #[test]
    fn texto_transcrito_e_limpo_e_entra_no_fim_do_rascunho() {
        assert_eq!(texto_limpo("  abrir   o\narquivo \r\n"), "abrir o arquivo");
        assert_eq!(inserir_no_rascunho("", "olá"), "olá");
        assert_eq!(inserir_no_rascunho("   ", " olá "), "olá");
        assert_eq!(inserir_no_rascunho("Revise", "o menu"), "Revise o menu");
        assert_eq!(inserir_no_rascunho("Revise\n", "o menu"), "Revise\no menu");
        assert_eq!(inserir_no_rascunho("Revise", "  "), "Revise", "ditado vazio não mexe no rascunho");
    }

    #[test]
    fn modelo_vem_do_cache_local_na_ordem_do_mais_leve() {
        let dir = std::env::temp_dir().join(format!("rizoma-voz-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(modelo_no_cache(&dir), None);
        std::fs::create_dir_all(dir.join("models--Systran--faster-whisper-medium").join("snapshots")).unwrap();
        assert_eq!(modelo_no_cache(&dir).as_deref(), Some("medium"));
        std::fs::create_dir_all(dir.join("models--Systran--faster-whisper-small").join("snapshots")).unwrap();
        assert_eq!(modelo_no_cache(&dir).as_deref(), Some("small"));
        std::fs::create_dir_all(dir.join("models--Systran--faster-whisper-base").join("snapshots")).unwrap();
        assert_eq!(modelo_no_cache(&dir).as_deref(), Some("base"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sem_python_o_ditado_diz_o_que_falta_em_portugues() {
        let erro = preparar(Path::new("python-que-nao-existe-xyz"), None).unwrap_err();
        assert!(erro.contains("ffmpeg") || erro.contains("faster-whisper"), "{erro}");
        let d = diagnosticar(Path::new("python-que-nao-existe-xyz"));
        assert_eq!((d.python.as_deref(), d.python_exe.as_deref()), (None, None));
        let faltas = d.faltas(Path::new("python-que-nao-existe-xyz"));
        assert_eq!(faltas[0].peca, "Python");
        assert!(faltas[0].instrucao.contains("winget install Python"), "instrução clara: {:?}", faltas[0]);
    }

    #[test]
    fn diagnostico_lista_o_que_falta_com_instrucao() {
        let tudo = Diagnostico { python_exe: None, python: Some("Python 3.12".into()), faster_whisper: Some("1.2.1".into()), ffmpeg: Some("ffmpeg.exe".into()), curl: Some("curl.exe".into()), microfones: vec!["Mic".into()] };
        assert!(tudo.faltas(Path::new("python")).is_empty());
        let sem_pacote = Diagnostico { faster_whisper: None, ..tudo.clone() };
        let f = sem_pacote.faltas(Path::new("C:/Py/python.exe"));
        assert_eq!(f.len(), 1);
        assert!(f[0].instrucao.contains("\"C:/Py/python.exe\" -m pip install faster-whisper"), "{f:?}");
        let sem_mic = Diagnostico { microfones: vec![], ..tudo.clone() };
        assert_eq!(sem_mic.faltas(Path::new("python"))[0].peca, "Microfone");
        let sem_nada = Diagnostico::default();
        let pecas: Vec<&str> = sem_nada.faltas(Path::new("python")).iter().map(|f| f.peca).collect();
        assert_eq!(pecas, ["Python", "ffmpeg", "curl"]);
    }

    // Bug original: o ditado só tentava o Python do Rizoma (um runtime sem faster-whisper) mesmo com o do PATH pronto.
    #[test]
    fn candidatos_de_python_que_nao_rodam_nao_viram_escolha() {
        let d = diagnosticar_candidatos(&["python-falso-a-xyz".into(), "python-falso-b-xyz".into()]);
        assert_eq!((d.python_exe, d.python), (None, None));
        // Com um Python de verdade na lista, ele é o escolhido mesmo depois de um que não roda.
        if let Some(real) = diagnosticar(Path::new("python")).python_exe {
            let d = diagnosticar_candidatos(&["python-falso-a-xyz".into(), real.clone()]);
            assert_eq!(d.python_exe, Some(real));
        }
    }

    #[test]
    fn sem_modelo_o_preparo_pede_a_secao_voz() {
        assert!(SEM_MODELO.contains("Configurações › Voz"));
    }

    /// De ponta a ponta, sem microfone: o Windows sintetiza a voz (SAPI, Maria pt-BR), o modelo local transcreve.
    /// Lento (carrega o modelo): rode com `cargo test --release --locked voz -- --ignored`.
    #[cfg(windows)]
    #[test]
    #[ignore = "transcreve de verdade com o modelo local (lento)"]
    fn transcricao_real_de_uma_fala_sintetizada() {
        let python = Path::new("python");
        let cache = cache_hf();
        let pasta = modelos::ativo("", |m| modelos::instalado(m, None, cache.as_deref()).is_some())
            .and_then(|m| modelos::instalado(m, None, cache.as_deref()))
            .map(|o| o.pasta().to_path_buf());
        let config = match preparar(python, pasta.clone()) {
            Ok(c) => c,
            Err(erro) if erro.contains("Nenhum microfone") => Config { python: python.into(), ffmpeg: achar_ffmpeg().unwrap(), microfone: String::new(), modelo: pasta.unwrap().display().to_string() },
            Err(erro) => panic!("o ditado não está pronto neste computador: {erro}"),
        };
        let dir = std::env::temp_dir().join(format!("rizoma-voz-real-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("fala.wav");
        let script = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile('{}'); $s.Speak('Abrir o arquivo de configuração do projeto'); $s.Dispose()",
            wav.display()
        );
        let mut ps = Command::new("powershell.exe");
        ps.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        assert!(ps.output().unwrap().status.success(), "o PowerShell não sintetizou a fala");
        let texto = transcrever(&config, &wav, "pt").unwrap().to_lowercase();
        assert!(texto.contains("arquivo") && texto.contains("projeto"), "transcrição inesperada: {texto}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Grava 2 s do microfone de verdade e confere que o WAV saiu (precisa de microfone: rode com `--ignored`).
    #[test]
    #[ignore = "grava o microfone de verdade"]
    fn gravacao_real_de_dois_segundos() {
        let cache = cache_hf();
        let pasta = modelos::ativo("", |m| modelos::instalado(m, None, cache.as_deref()).is_some()).and_then(|m| modelos::instalado(m, None, cache.as_deref())).map(|o| o.pasta().to_path_buf());
        let config = preparar(Path::new("python"), pasta).expect("ditado pronto");
        let dir = std::env::temp_dir().join(format!("rizoma-voz-grava-{}-{}", std::process::id(), crate::threads::now_ms()));
        let gravacao = iniciar(&config, &dir.join("g.wav")).unwrap();
        std::thread::sleep(Duration::from_secs(3));
        let wav = gravacao.parar().unwrap();
        assert!(std::fs::metadata(&wav).unwrap().len() > 20_000, "WAV curto demais");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
