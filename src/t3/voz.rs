//! Ditado por voz sem IA paga e sem nuvem, como o `voice-input` do T3 Code (`docs/user/voice-input.md`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem do fluxo (começar, gravar, transcrever,
//! inserir no rascunho): `apps/web/src/speech/**`, `packages/client-runtime/src/voice-input/**` e
//! `apps/server/src/speech/**`.
//!
//! Tudo roda neste computador: a captura é do próprio Rizoma pelo WinMM do Windows (`captura`), o caminho do áudio é o
//! do worklet do T3 (`audio`), o controlador segue o `VoiceInputController` (`controle`, `insercao`), e o
//! `faster-whisper` (Python, `local_files_only`) transcreve com o modelo escolhido em Configurações › Voz (`motor`,
//! `modelos`), com limpeza local do texto (`limpeza`). Nada é enviado a servidor algum; o modelo só é baixado quando a
//! pessoa clica. O Rizoma não instala Python nem pacotes: se faltar uma peça, `diagnosticar` diz qual. O
//! reconhecimento do Windows (`System.Speech`) não serve: sem pacote de idioma de fala instalado ele não tem
//! reconhecedor, e o ditado do Windows 10/11 é na nuvem.

pub mod ao_vivo;
pub mod audio;
pub mod captura;
pub mod controle;
pub mod insercao;
pub mod limpeza;
pub mod microfones;
pub mod modelos;
pub mod motor;
pub mod preferencias;

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Modelos do faster-whisper, do mais leve ao mais pesado: usa o primeiro que já está no cache.
pub const MODELOS: [&str; 4] = ["base", "small", "medium", "tiny"];

/// O motor pronto para abrir: o Python com o faster-whisper e a pasta do modelo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub python: PathBuf,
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

/// O erro de quando não há modelo baixado: a janela reconhece e leva a pessoa para Configurações › Voz.
pub const SEM_MODELO: &str = "Nenhum modelo de voz baixado. Baixe um em Configurações › Voz.";


/// Confere o Python com o faster-whisper e o modelo, e devolve a configuração do motor (ou o que falta, em
/// português). `modelo` é a pasta do modelo ativo (`modelos::ativo`). Roda o Python: chamar fora da thread da janela.
pub fn preparar(python: &Path, modelo: Option<PathBuf>) -> Result<Config, String> {
    let mut teste = Command::new(python);
    teste.args(["-c", "import faster_whisper, numpy"]).stdin(Stdio::null());
    sem_janela(&mut teste);
    if !teste.output().is_ok_and(|o| o.status.success()) {
        return Err("O ditado precisa do Python com o pacote faster-whisper (pip install faster-whisper).".into());
    }
    let modelo = modelo.ok_or(SEM_MODELO)?.display().to_string();
    Ok(Config { python: python.to_path_buf(), modelo })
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
    pub curl: Option<PathBuf>,
    /// Os microfones que o Windows lista (nomes).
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
        if self.microfones.is_empty() {
            lista.push(Falta { peca: "Microfone", instrucao: "O Windows não listou microfone. Conecte um e confira em Configurações do Windows › Privacidade › Microfone.".into() });
        }
        if self.curl.is_none() {
            lista.push(Falta { peca: "curl", instrucao: "Baixa os modelos. O curl.exe vem com o Windows 10 (1803) ou mais novo; atualize o Windows ou instale com winget install cURL.cURL.".into() });
        }
        lista
    }
}

/// Confere os Pythons candidatos (o do Rizoma, depois o do PATH), microfones e curl. O Python do Rizoma pode ser um
/// runtime sem o faster-whisper enquanto o do sistema tem: vale o primeiro que importa o pacote.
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

/// Confere Python, faster-whisper, microfones e curl. Roda programas: chamar fora da thread da janela.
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
    let microfones = captura::listar().into_iter().map(|d| d.nome).collect();
    let python_exe = python_versao.as_ref().map(|_| python.to_path_buf());
    Diagnostico { python_exe, python: python_versao, faster_whisper, curl: modelos::achar_curl(), microfones }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    // v0.1.7: a gravação passou a ser do próprio Rizoma (WinMM), então o ffmpeg saiu das peças exigidas; o teste
    // continua cobrindo a mensagem em português de quando falta o Python ou o faster-whisper.
    #[test]
    fn sem_python_o_ditado_diz_o_que_falta_em_portugues() {
        let erro = preparar(Path::new("python-que-nao-existe-xyz"), None).unwrap_err();
        assert!(erro.contains("faster-whisper"), "{erro}");
        let d = diagnosticar(Path::new("python-que-nao-existe-xyz"));
        assert_eq!((d.python.as_deref(), d.python_exe.as_deref()), (None, None));
        let faltas = d.faltas(Path::new("python-que-nao-existe-xyz"));
        assert_eq!(faltas[0].peca, "Python");
        assert!(faltas[0].instrucao.contains("winget install Python"), "instrução clara: {:?}", faltas[0]);
    }

    // v0.1.7: sem ffmpeg na lista (a captura é nativa); o microfone vem do Windows e falta quando a lista está vazia.
    #[test]
    fn diagnostico_lista_o_que_falta_com_instrucao() {
        let tudo = Diagnostico { python_exe: None, python: Some("Python 3.12".into()), faster_whisper: Some("1.2.1".into()), curl: Some("curl.exe".into()), microfones: vec!["Mic".into()] };
        assert!(tudo.faltas(Path::new("python")).is_empty());
        let sem_pacote = Diagnostico { faster_whisper: None, ..tudo.clone() };
        let f = sem_pacote.faltas(Path::new("C:/Py/python.exe"));
        assert_eq!(f.len(), 1);
        assert!(f[0].instrucao.contains("\"C:/Py/python.exe\" -m pip install faster-whisper"), "{f:?}");
        let sem_mic = Diagnostico { microfones: vec![], ..tudo.clone() };
        assert_eq!(sem_mic.faltas(Path::new("python"))[0].peca, "Microfone");
        let sem_nada = Diagnostico::default();
        let pecas: Vec<&str> = sem_nada.faltas(Path::new("python")).iter().map(|f| f.peca).collect();
        assert_eq!(pecas, ["Python", "Microfone", "curl"]);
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

    /// O modelo ativo deste computador (para os testes de verdade).
    #[cfg(windows)]
    fn config_real() -> Config {
        let cache = cache_hf();
        let pasta = modelos::ativo("base", |m| modelos::instalado(m, None, cache.as_deref()).is_some())
            .and_then(|m| modelos::instalado(m, None, cache.as_deref()))
            .map(|o| o.pasta().to_path_buf());
        preparar(Path::new("python"), pasta).expect("o ditado não está pronto neste computador")
    }

    /// De ponta a ponta, sem microfone: o Windows sintetiza a voz, o WAV passa pelo caminho da captura (reamostrado
    /// para 16 kHz) e o motor local transcreve. Lento (carrega o modelo):
    /// `cargo test --release --locked transcricao_real -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore = "transcreve de verdade com o modelo local (lento)"]
    fn transcricao_real_de_uma_fala_sintetizada() {
        let config = config_real();
        let dir = std::env::temp_dir().join(format!("rizoma-voz-real-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("fala.wav");
        ao_vivo::sintetizar("Abrir o arquivo de configuração do projeto", &wav);
        let c = captura::iniciar(captura::Fonte::Arquivo { caminho: wav, tempo_real: false }, false, || {}).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let audio = c.parar();
        let mut m = motor::Motor::abrir(&config.python, &config.modelo, "auto", &dir).unwrap();
        let o = motor::Opcoes { idioma: "pt".into(), filtrar_silencio: true, ..Default::default() };
        let texto = m.transcrever(&audio, &o).unwrap().texto.to_lowercase();
        m.fechar();
        assert!(texto.contains("arquivo") && texto.contains("projeto"), "transcrição inesperada: {texto}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Grava 3 s do microfone de verdade e transcreve (precisa de microfone: rode com `--ignored`).
    #[cfg(windows)]
    #[test]
    #[ignore = "grava o microfone de verdade"]
    fn gravacao_real_de_tres_segundos() {
        let config = config_real();
        let dir = std::env::temp_dir().join(format!("rizoma-voz-grava-{}-{}", std::process::id(), crate::threads::now_ms()));
        let c = captura::iniciar(captura::Fonte::Microfone(String::new()), false, || {}).expect("abrir o microfone");
        std::thread::sleep(std::time::Duration::from_secs(3));
        let audio = c.parar();
        assert!(audio.len() >= 2 * audio::TAXA as usize);
        let mut m = motor::Motor::abrir(&config.python, &config.modelo, "auto", &dir).unwrap();
        assert!(m.transcrever(&audio, &motor::Opcoes { idioma: "pt".into(), filtrar_silencio: true, ..Default::default() }).is_ok());
        m.fechar();
        let _ = std::fs::remove_dir_all(dir);
    }
}
