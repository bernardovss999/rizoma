//! O motor de transcrição: um processo Python do faster-whisper que carrega o modelo uma vez e fica vivo entre os
//! ditados (o próximo começa na hora), até ficar parado pelo tempo escolhido em Configurações › Voz.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `apps/server/src/speech/SpeechService.ts`
//! (modelo carregado e descarregado depois de ocioso, aceleração automática com volta para a CPU se a GPU falhar,
//! opções por gravação: idioma, traduzir para o inglês, filtro de silêncio, vocabulário) e `nativeLanguage.ts`. O T3
//! roda o transcribe.cpp; aqui o motor local e gratuito é o faster-whisper, que já filtra o silêncio com o Silero VAD.
//!
//! Protocolo (uma linha JSON por mensagem): o Python abre com `{"pronto": true, "dispositivo": "cpu"}` (ou
//! `{"erro": …}`); o Rizoma pede `{"id", "pcm", "idioma", "tarefa", "vad", "prompt", "hotwords", "palavras"}` e ele
//! responde `{"id", "texto", "palavras": [[início, fim, " palavra"]…], "idioma"}`. `{"fim": true}` encerra.

use super::{sem_janela, texto_limpo};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    time::Instant,
};

pub const PY_MOTOR: &str = r#"
import json, sys
import numpy as np
from faster_whisper import WhisperModel
sys.stdout.reconfigure(encoding="utf-8")
sys.stdin.reconfigure(encoding="utf-8")
def responder(o):
    sys.stdout.write(json.dumps(o) + "\n")
    sys.stdout.flush()
modelo, aceleracao = sys.argv[1], sys.argv[2]
def carregar(d):
    return WhisperModel(modelo, device=d, compute_type="float16" if d == "cuda" else "int8", local_files_only=True)
m, usado, erro = None, "cpu", None
for d in (["cuda", "cpu"] if aceleracao in ("auto", "gpu") else ["cpu"]):
    try:
        if d == "cuda":
            import ctranslate2
            if ctranslate2.get_cuda_device_count() == 0:
                continue
        m, usado = carregar(d), d
        break
    except Exception as e:
        erro = type(e).__name__ + ": " + str(e)
if m is None:
    responder({"erro": erro or "nenhum dispositivo"})
    sys.exit(1)
responder({"pronto": True, "dispositivo": usado})
def transcrever(audio, p):
    kw = dict(language=p.get("idioma") or None, task=p.get("tarefa") or "transcribe", beam_size=int(p.get("beam") or 1),
              vad_filter=bool(p.get("vad", True)), word_timestamps=bool(p.get("palavras")),
              condition_on_previous_text=False, initial_prompt=p.get("prompt") or None)
    if p.get("hotwords"):
        try:
            return m.transcribe(audio, hotwords=p["hotwords"], **kw)
        except TypeError:
            pass
    return m.transcribe(audio, **kw)
for linha in sys.stdin:
    linha = linha.strip()
    if not linha:
        continue
    p = json.loads(linha)
    if p.get("fim"):
        break
    try:
        audio = np.fromfile(p["pcm"], dtype="<i2").astype(np.float32) / 32768.0
        textos, palavras, idioma = [], [], p.get("idioma") or ""
        if audio.size >= 3200:
            for tentativa in (0, 1):
                try:
                    trechos, info = transcrever(audio, p)
                    textos, palavras = [], []
                    for t in trechos:
                        textos.append(t.text.strip())
                        for w in (t.words or []):
                            palavras.append([round(w.start, 3), round(w.end, 3), w.word])
                    idioma = getattr(info, "language", "") or idioma
                    break
                except Exception:
                    if usado != "cuda" or tentativa:
                        raise
                    m, usado = carregar("cpu"), "cpu"
        responder({"id": p["id"], "texto": " ".join(x for x in textos if x), "palavras": palavras, "idioma": idioma, "dispositivo": usado})
    except Exception as e:
        responder({"id": p.get("id"), "erro": type(e).__name__ + ": " + str(e)})
"#;

/// Uma palavra com o tempo relativo ao começo do áudio enviado.
#[derive(Clone, Debug, PartialEq)]
pub struct Palavra {
    pub inicio: f32,
    pub fim: f32,
    pub texto: String,
}

/// As opções de uma transcrição (`SpeechTranscriptionOptions`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opcoes {
    /// Código do Whisper; vazio = detectar.
    pub idioma: String,
    pub traduzir: bool,
    pub filtrar_silencio: bool,
    /// Fim do texto já confirmado (mantém o fio entre janelas) e o vocabulário.
    pub prompt: String,
    pub hotwords: String,
    pub palavras: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resultado {
    pub texto: String,
    pub palavras: Vec<Palavra>,
    pub idioma: String,
}

/// Uma linha do Python.
#[derive(Clone, Debug, PartialEq)]
pub enum Resposta {
    Pronto { dispositivo: String },
    Resultado { id: u64, resultado: Resultado },
    Erro(String),
}

/// Lê uma linha do Python. Linhas que não são JSON (avisos de bibliotecas) viram `None`.
pub fn interpretar(linha: &str) -> Option<Resposta> {
    let v: serde_json::Value = serde_json::from_str(linha.trim()).ok()?;
    if let Some(e) = v.get("erro").and_then(|e| e.as_str()) {
        return Some(Resposta::Erro(e.to_owned()));
    }
    if v.get("pronto").and_then(|p| p.as_bool()) == Some(true) {
        return Some(Resposta::Pronto { dispositivo: v.get("dispositivo").and_then(|d| d.as_str()).unwrap_or("cpu").to_owned() });
    }
    let id = v.get("id")?.as_u64()?;
    let palavras = v
        .get("palavras")
        .and_then(|p| p.as_array())
        .map(|lista| {
            lista
                .iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some(Palavra { inicio: p.first()?.as_f64()? as f32, fim: p.get(1)?.as_f64()? as f32, texto: p.get(2)?.as_str()?.to_owned() })
                })
                .collect()
        })
        .unwrap_or_default();
    let texto = texto_limpo(v.get("texto").and_then(|t| t.as_str()).unwrap_or(""));
    let idioma = v.get("idioma").and_then(|i| i.as_str()).unwrap_or("").to_owned();
    Some(Resposta::Resultado { id, resultado: Resultado { texto, palavras, idioma } })
}

/// O pedido de uma transcrição, numa linha.
pub fn pedido(id: u64, pcm: &Path, o: &Opcoes) -> String {
    // O prompt leva só o fim (o Whisper aceita ~224 tokens de contexto).
    let inicio = o.prompt.char_indices().rev().nth(239).map(|(i, _)| i).unwrap_or(0);
    serde_json::json!({
        "id": id,
        "pcm": pcm.display().to_string(),
        "idioma": o.idioma,
        "tarefa": if o.traduzir { "translate" } else { "transcribe" },
        "vad": o.filtrar_silencio,
        "prompt": &o.prompt[inicio..],
        "hotwords": o.hotwords,
        "palavras": o.palavras,
    })
    .to_string()
}

/// O processo vivo, com o modelo carregado.
pub struct Motor {
    filho: Child,
    entrada: ChildStdin,
    linhas: std::io::Lines<BufReader<std::process::ChildStdout>>,
    /// Pasta do modelo e aceleração pedida (mudou = abrir outro).
    pub modelo: String,
    pub aceleracao: String,
    /// `cpu` ou `cuda`, o que o Python conseguiu usar.
    pub dispositivo: String,
    pub usado: Instant,
    pasta: PathBuf,
    id: u64,
}

impl Motor {
    /// Abre o Python e espera o modelo carregar. Bloqueia (segundos): chamar fora da thread da janela.
    pub fn abrir(python: &Path, modelo: &str, aceleracao: &str, pasta: &Path) -> Result<Motor, String> {
        std::fs::create_dir_all(pasta).map_err(|e| format!("Não criei a pasta do ditado: {e}"))?;
        let mut c = Command::new(python);
        c.args(["-c", PY_MOTOR]).arg(modelo).arg(aceleracao).env("PYTHONUNBUFFERED", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        sem_janela(&mut c);
        let mut filho = c.spawn().map_err(|e| format!("Não consegui chamar o Python: {e}"))?;
        let entrada = filho.stdin.take().ok_or("sem stdin do Python")?;
        let linhas = BufReader::new(filho.stdout.take().ok_or("sem stdout do Python")?).lines();
        let mut motor = Motor { filho, entrada, linhas, modelo: modelo.into(), aceleracao: aceleracao.into(), dispositivo: String::new(), usado: Instant::now(), pasta: pasta.into(), id: 0 };
        match motor.proxima()? {
            Resposta::Pronto { dispositivo } => {
                motor.dispositivo = dispositivo;
                Ok(motor)
            }
            Resposta::Erro(e) => {
                motor.matar();
                Err(format!("O modelo de voz não carregou: {e}"))
            }
            Resposta::Resultado { .. } => {
                motor.matar();
                Err("Resposta inesperada do motor de voz.".into())
            }
        }
    }

    fn proxima(&mut self) -> Result<Resposta, String> {
        loop {
            match self.linhas.next() {
                Some(Ok(l)) => {
                    if let Some(r) = interpretar(&l) {
                        return Ok(r);
                    }
                }
                _ => return Err("O motor de voz fechou.".into()),
            }
        }
    }

    /// Transcreve 16 kHz mono. Bloqueia: chamar fora da thread da janela.
    pub fn transcrever(&mut self, audio: &[f32], opcoes: &Opcoes) -> Result<Resultado, String> {
        self.id += 1;
        let pcm = self.pasta.join(format!("janela-{}.pcm", self.id));
        std::fs::write(&pcm, super::audio::s16le(audio)).map_err(|e| format!("Não gravei o áudio do ditado: {e}"))?;
        let r = (|| {
            writeln!(self.entrada, "{}", pedido(self.id, &pcm, opcoes)).and_then(|_| self.entrada.flush()).map_err(|_| "O motor de voz fechou.".to_owned())?;
            loop {
                match self.proxima()? {
                    Resposta::Resultado { id, resultado } if id == self.id => return Ok(resultado),
                    Resposta::Erro(e) => return Err(format!("A transcrição falhou: {e}")),
                    _ => continue,
                }
            }
        })();
        let _ = std::fs::remove_file(&pcm);
        self.usado = Instant::now();
        r
    }

    /// O processo ainda está vivo.
    pub fn vivo(&mut self) -> bool {
        matches!(self.filho.try_wait(), Ok(None))
    }

    fn matar(&mut self) {
        let _ = self.filho.kill();
        let _ = self.filho.wait();
    }

    /// Fecha com educação (`{"fim": true}`) e espera um pouco antes de matar.
    pub fn fechar(mut self) {
        let _ = writeln!(self.entrada, "{}", serde_json::json!({ "fim": true }));
        let _ = self.entrada.flush();
        let limite = Instant::now() + std::time::Duration::from_secs(3);
        while Instant::now() < limite {
            if !self.vivo() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        self.matar();
    }
}

impl Drop for Motor {
    /// Fechar o app não deixa Python rodando.
    fn drop(&mut self) {
        if self.vivo() {
            self.matar();
        }
    }
}

/// Já passou do tempo parado para descarregar? (`segundos` = `None` nunca descarrega.)
pub fn hora_de_descarregar(usado_ha_s: u64, segundos: Option<u64>) -> bool {
    segundos.is_some_and(|limite| usado_ha_s >= limite)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocolo_do_motor() {
        assert_eq!(interpretar(r#"{"pronto": true, "dispositivo": "cuda"}"#), Some(Resposta::Pronto { dispositivo: "cuda".into() }));
        assert_eq!(interpretar(r#"{"erro": "RuntimeError: sem modelo"}"#), Some(Resposta::Erro("RuntimeError: sem modelo".into())));
        assert_eq!(
            interpretar(r#"{"id": 3, "texto": " Abrir  o arquivo ", "palavras": [[0.0, 0.42, " Abrir"]], "idioma": "pt"}"#),
            Some(Resposta::Resultado { id: 3, resultado: Resultado { texto: "Abrir o arquivo".into(), palavras: vec![Palavra { inicio: 0.0, fim: 0.42, texto: " Abrir".into() }], idioma: "pt".into() } })
        );
        assert_eq!(interpretar("UserWarning: algo do onnxruntime"), None, "aviso solto não quebra o protocolo");
        let o = Opcoes { idioma: "pt".into(), traduzir: true, filtrar_silencio: false, prompt: "ação ".repeat(100), hotwords: "Rizoma, Sett".into(), palavras: true };
        let v: serde_json::Value = serde_json::from_str(&pedido(7, Path::new("C:/t/j.pcm"), &o)).unwrap();
        assert_eq!((v["id"].as_u64(), v["tarefa"].as_str(), v["vad"].as_bool(), v["idioma"].as_str()), (Some(7), Some("translate"), Some(false), Some("pt")));
        assert_eq!(v["prompt"].as_str().unwrap().chars().count(), 240, "só o fim do contexto, sem cortar caractere");
        assert_eq!(v["hotwords"].as_str(), Some("Rizoma, Sett"));
        assert!(!pedido(1, Path::new("x"), &Opcoes::default()).contains('\n'), "um pedido por linha");
    }

    #[test]
    fn descarregar_depois_de_parado() {
        assert!(!hora_de_descarregar(10_000, None), "nunca");
        assert!(hora_de_descarregar(0, Some(0)), "logo depois de cada ditado");
        assert!(!hora_de_descarregar(899, Some(900)));
        assert!(hora_de_descarregar(900, Some(900)));
    }

    #[test]
    fn python_que_nao_existe_vira_erro_em_portugues() {
        let dir = std::env::temp_dir().join(format!("rizoma-motor-{}", std::process::id()));
        let erro = Motor::abrir(Path::new("python-que-nao-existe-xyz"), "m", "cpu", &dir).err().unwrap();
        assert!(erro.contains("Python"), "{erro}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
