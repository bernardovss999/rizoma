//! Ditado com a transcrição aparecendo enquanto a pessoa fala, ainda sem nuvem.
//!
//! O `ffmpeg` grava o microfone em duas saídas ao mesmo tempo: o WAV completo (a reserva) e o áudio cru em PCM 16 kHz
//! pelo stdout, que uma thread junta na memória. Um processo Python do `faster-whisper` fica vivo durante a gravação
//! (o modelo carrega uma vez só): a cada ~1 s de áudio novo ele transcreve a janela desde o último ponto confirmado.
//! As palavras que terminam bem antes do fim de uma janela longa viram texto confirmado e a janela anda; o resto é o
//! texto provisório, que o compositor mostra em cinza. Ao parar, só a cauda é transcrita de novo e tudo vira texto
//! confirmado. Se o Python cair, a gravação continua e o WAV inteiro é transcrito no fim, como antes.
//!
//! Protocolo com o Python (uma linha JSON por mensagem): ele abre com `{"pronto": true}` (ou `{"erro": …}`); o Rizoma
//! pede `{"id": n, "pcm": "<arquivo s16le>", "prompt": "<fim do texto confirmado>"}` e ele responde
//! `{"id": n, "palavras": [[inicio, fim, " palavra"], …]}` (segundos a partir do começo da janela). `{"fim": true}` encerra.

use super::{Config, Gravacao, inserir_no_rascunho, sem_janela, texto_limpo, transcrever};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// Amostras por segundo do áudio cru (mono, 16 bits).
pub const TAXA: usize = 16_000;
/// Áudio novo que dispara uma nova transcrição parcial.
pub const PASSO: usize = TAXA;
/// Janela a partir da qual as palavras antigas viram texto confirmado (a janela não cresce sem fim).
pub const JANELA_PARA_CONFIRMAR: f32 = 10.0;
/// O fim da janela fica provisório: a última palavra pode estar cortada ou mudar com o áudio seguinte.
pub const MARGEM: f32 = 2.5;

/// O processo Python que fica vivo durante a gravação.
pub const PY_AO_VIVO: &str = r#"
import json, sys
import numpy as np
from faster_whisper import WhisperModel
sys.stdout.reconfigure(encoding="utf-8")
sys.stdin.reconfigure(encoding="utf-8")
def responder(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()
modelo, idioma = sys.argv[1], sys.argv[2]
try:
    m = WhisperModel(modelo, device="cpu", compute_type="int8", local_files_only=True)
except Exception as e:
    responder({"erro": type(e).__name__ + ": " + str(e)})
    sys.exit(1)
responder({"pronto": True})
for linha in sys.stdin:
    linha = linha.strip()
    if not linha:
        continue
    pedido = json.loads(linha)
    if pedido.get("fim"):
        break
    try:
        audio = np.fromfile(pedido["pcm"], dtype="<i2").astype(np.float32) / 32768.0
        palavras = []
        if audio.size >= 3200:
            trechos, _ = m.transcribe(audio, language=idioma or None, beam_size=1, vad_filter=True, word_timestamps=True,
                                      condition_on_previous_text=False, initial_prompt=pedido.get("prompt") or None)
            for t in trechos:
                for w in (t.words or []):
                    palavras.append([round(w.start, 3), round(w.end, 3), w.word])
        responder({"id": pedido["id"], "palavras": palavras})
    except Exception as e:
        responder({"id": pedido.get("id"), "erro": type(e).__name__ + ": " + str(e)})
"#;

/// Uma palavra transcrita, com o tempo relativo ao começo da janela.
#[derive(Clone, Debug, PartialEq)]
pub struct Palavra {
    pub inicio: f32,
    pub fim: f32,
    pub texto: String,
}

/// Uma linha que o Python mandou.
#[derive(Clone, Debug, PartialEq)]
pub enum Resposta {
    Pronto,
    Palavras { id: u64, palavras: Vec<Palavra> },
    Erro(String),
}

/// Lê uma linha do Python. Linhas que não são JSON (avisos soltos de bibliotecas) viram `None` e são ignoradas.
pub fn interpretar_resposta(linha: &str) -> Option<Resposta> {
    let valor: serde_json::Value = serde_json::from_str(linha.trim()).ok()?;
    if let Some(erro) = valor.get("erro").and_then(|e| e.as_str()) {
        return Some(Resposta::Erro(erro.to_owned()));
    }
    if valor.get("pronto").and_then(|p| p.as_bool()) == Some(true) {
        return Some(Resposta::Pronto);
    }
    let id = valor.get("id")?.as_u64()?;
    let palavras = valor
        .get("palavras")?
        .as_array()?
        .iter()
        .filter_map(|p| {
            let p = p.as_array()?;
            Some(Palavra { inicio: p.first()?.as_f64()? as f32, fim: p.get(1)?.as_f64()? as f32, texto: p.get(2)?.as_str()?.to_owned() })
        })
        .collect();
    Some(Resposta::Palavras { id, palavras })
}

/// O pedido de uma janela, em uma linha. O `prompt` leva o fim do texto confirmado, para o modelo manter o fio.
pub fn pedido(id: u64, pcm: &Path, confirmado: &str) -> String {
    let inicio = confirmado.char_indices().rev().nth(199).map(|(i, _)| i).unwrap_or(0);
    serde_json::json!({ "id": id, "pcm": pcm.display().to_string(), "prompt": &confirmado[inicio..] }).to_string()
}

/// Bytes crus do ffmpeg (s16le) viram amostras; um byte que sobrou espera o próximo pedaço.
pub fn amostras_de_bytes(sobra: &mut Option<u8>, bytes: &[u8], saida: &mut Vec<i16>) {
    let mut i = 0;
    if let Some(baixo) = sobra.take() {
        match bytes.first() {
            Some(alto) => {
                saida.push(i16::from_le_bytes([baixo, *alto]));
                i = 1;
            }
            None => {
                *sobra = Some(baixo);
                return;
            }
        }
    }
    let resto = &bytes[i..];
    let pares = resto.chunks_exact(2);
    if let [ultimo] = pares.remainder() {
        *sobra = Some(*ultimo);
    }
    saida.extend(pares.map(|p| i16::from_le_bytes([p[0], p[1]])));
}

fn juntar(palavras: &[Palavra]) -> String {
    texto_limpo(&palavras.iter().map(|p| p.texto.as_str()).collect::<String>())
}

/// O texto montado aos poucos: o confirmado não muda mais; o provisório é refeito a cada janela.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Montagem {
    pub confirmado: String,
    pub provisorio: String,
    /// A amostra onde começa a janela que ainda está provisória.
    pub base: usize,
}

impl Montagem {
    /// Aplica a transcrição da janela `[base, base + amostras)`. Em `final_` tudo vira confirmado.
    pub fn aplicar(&mut self, palavras: &[Palavra], amostras: usize, final_: bool) {
        let duracao = amostras as f32 / TAXA as f32;
        let longa = duracao >= JANELA_PARA_CONFIRMAR;
        let n = if final_ {
            palavras.len()
        } else if longa {
            // Só o que terminou antes da margem, e nunca a última palavra (pode estar cortada).
            palavras.iter().take_while(|p| p.fim <= duracao - MARGEM).count().min(palavras.len().saturating_sub(1))
        } else {
            0
        };
        if n > 0 {
            self.confirmado = inserir_no_rascunho(&self.confirmado, &juntar(&palavras[..n]));
            if !final_ {
                self.base += ((palavras[n - 1].fim.max(0.0) * TAXA as f32) as usize).min(amostras);
            }
        } else if longa && !final_ && palavras.is_empty() {
            // Silêncio longo: a janela anda sem confirmar nada, guardando a margem.
            self.base += amostras - (MARGEM * TAXA as f32) as usize;
        }
        self.provisorio = if final_ { String::new() } else { juntar(&palavras[n..]) };
    }

    pub fn texto(&self) -> String {
        inserir_no_rascunho(&self.confirmado, &self.provisorio)
    }
}

/// O que a janela do app mostra enquanto grava.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parcial {
    pub confirmado: String,
    pub provisorio: String,
    /// O modelo já carregou e as transcrições parciais estão chegando.
    pub pronto: bool,
    /// Quantas transcrições parciais chegaram.
    pub atualizacoes: u32,
    /// O modo ao vivo caiu; o WAV inteiro será transcrito ao parar.
    pub erro: Option<String>,
}

impl Parcial {
    pub fn texto(&self) -> String {
        inserir_no_rascunho(&self.confirmado, &self.provisorio)
    }
}

/// De onde vem o áudio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entrada {
    /// O microfone da configuração (DirectShow).
    Microfone,
    /// Um arquivo tocado em tempo real (`-re`): para testar o modo ao vivo sem microfone.
    Arquivo(PathBuf),
}

/// Os argumentos do ffmpeg: entrada, o WAV completo e o PCM cru no stdout.
pub fn argumentos_ffmpeg(config: &Config, entrada: &Entrada, wav: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["-hide_banner", "-loglevel", "error"].map(String::from).to_vec();
    match entrada {
        // Buffer curto do DirectShow: o padrão segura ~0,5 s de áudio antes de entregar.
        Entrada::Microfone => a.extend(["-f".into(), "dshow".into(), "-audio_buffer_size".into(), "100".into(), "-i".into(), super::entrada_dshow(&config.microfone)]),
        Entrada::Arquivo(p) => a.extend(["-re".into(), "-i".into(), p.display().to_string()]),
    }
    a.extend(["-ac", "1", "-ar", "16000", "-y"].map(String::from));
    a.push(wav.display().to_string());
    a.extend(["-ac", "1", "-ar", "16000", "-f", "s16le", "-flush_packets", "1", "pipe:1"].map(String::from));
    a
}

/// Uma gravação com transcrição ao vivo.
pub struct AoVivo {
    gravacao: Option<Gravacao>,
    leitor: Option<JoinHandle<()>>,
    resultado: Option<mpsc::Receiver<Result<String, String>>>,
    fim: Arc<AtomicBool>,
    python: Arc<Mutex<Option<Child>>>,
    parcial: Arc<Mutex<Parcial>>,
    config: Config,
    idioma: String,
    pasta: PathBuf,
    pub desde: Instant,
}

/// Começa a gravar e a transcrever. `aviso` é chamado a cada texto parcial novo (para redesenhar a janela).
pub fn iniciar(config: &Config, entrada: Entrada, pasta: &Path, idioma: &str, aviso: impl Fn() + Send + Sync + 'static) -> Result<AoVivo, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("Não criei a pasta do ditado: {e}"))?;
    let wav = pasta.join("ditado.wav");
    let mut comando = Command::new(&config.ffmpeg);
    comando.args(argumentos_ffmpeg(config, &entrada, &wav)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    sem_janela(&mut comando);
    let mut child = comando.spawn().map_err(|e| format!("Não consegui gravar o microfone: {e}"))?;
    let mut saida = child.stdout.take().ok_or("O ffmpeg não abriu a saída de áudio.")?;
    let audio: Arc<Mutex<Vec<i16>>> = Arc::default();
    let leitor = {
        let audio = audio.clone();
        std::thread::spawn(move || {
            let mut sobra = None;
            let mut buf = [0u8; 4096];
            let mut novas = Vec::with_capacity(2048);
            while let Ok(n) = saida.read(&mut buf) {
                if n == 0 {
                    break;
                }
                novas.clear();
                amostras_de_bytes(&mut sobra, &buf[..n], &mut novas);
                audio.lock().unwrap().extend_from_slice(&novas);
            }
        })
    };
    let fim = Arc::new(AtomicBool::new(false));
    let python: Arc<Mutex<Option<Child>>> = Arc::default();
    let parcial: Arc<Mutex<Parcial>> = Arc::default();
    let (enviar, resultado) = mpsc::channel();
    {
        let (config, idioma, pasta, fim, python, parcial) = (config.clone(), idioma.to_owned(), pasta.to_path_buf(), fim.clone(), python.clone(), parcial.clone());
        std::thread::spawn(move || {
            let r = transcrever_ao_vivo(&config, &idioma, &pasta, &audio, &fim, &python, &parcial, &aviso);
            if let Err(erro) = &r {
                parcial.lock().unwrap().erro = Some(erro.clone());
                aviso();
            }
            if let Some(mut c) = python.lock().unwrap().take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            let _ = enviar.send(r);
        });
    }
    Ok(AoVivo {
        gravacao: Some(Gravacao { child, wav, desde: Instant::now() }),
        leitor: Some(leitor),
        resultado: Some(resultado),
        fim,
        python,
        parcial,
        config: config.clone(),
        idioma: idioma.to_owned(),
        pasta: pasta.to_path_buf(),
        desde: Instant::now(),
    })
}

#[allow(clippy::too_many_arguments)]
fn transcrever_ao_vivo(
    config: &Config,
    idioma: &str,
    pasta: &Path,
    audio: &Mutex<Vec<i16>>,
    fim: &AtomicBool,
    python: &Mutex<Option<Child>>,
    parcial: &Mutex<Parcial>,
    aviso: &dyn Fn(),
) -> Result<String, String> {
    let mut comando = Command::new(&config.python);
    comando.args(["-c", PY_AO_VIVO]).arg(&config.modelo).arg(idioma).env("PYTHONUNBUFFERED", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    sem_janela(&mut comando);
    let mut child = comando.spawn().map_err(|e| format!("Não consegui chamar o Python: {e}"))?;
    let mut entrada = child.stdin.take().ok_or("sem stdin do Python")?;
    let mut linhas = BufReader::new(child.stdout.take().ok_or("sem stdout do Python")?).lines();
    *python.lock().unwrap() = Some(child);
    let mut proxima = || -> Result<Resposta, String> {
        loop {
            match linhas.next() {
                Some(Ok(l)) => {
                    if let Some(r) = interpretar_resposta(&l) {
                        return Ok(r);
                    }
                }
                _ => return Err("O Python do ditado ao vivo fechou.".into()),
            }
        }
    };
    match proxima()? {
        Resposta::Pronto => {}
        Resposta::Erro(e) => return Err(format!("A transcrição ao vivo falhou: {e}")),
        Resposta::Palavras { .. } => return Err("Resposta inesperada do Python do ditado.".into()),
    }
    parcial.lock().unwrap().pronto = true;
    aviso();
    let pcm = pasta.join("janela.pcm");
    let mut montagem = Montagem::default();
    let mut enviado_ate = 0usize;
    let mut id = 0u64;
    loop {
        let acabou = fim.load(Ordering::SeqCst);
        let janela = {
            let a = audio.lock().unwrap();
            let total = a.len();
            if acabou || (total >= enviado_ate + PASSO && total > montagem.base + TAXA / 2) {
                enviado_ate = total;
                Some(a[montagem.base.min(total)..].to_vec())
            } else {
                None
            }
        };
        let Some(janela) = janela else {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        };
        if janela.is_empty() {
            if acabou {
                let _ = writeln!(entrada, "{}", serde_json::json!({ "fim": true }));
                return Ok(montagem.texto());
            }
            continue;
        }
        let bytes: Vec<u8> = janela.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(&pcm, bytes).map_err(|e| format!("Não gravei a janela do ditado: {e}"))?;
        id += 1;
        writeln!(entrada, "{}", pedido(id, &pcm, &montagem.confirmado)).and_then(|_| entrada.flush()).map_err(|_| "O Python do ditado ao vivo fechou.".to_owned())?;
        let palavras = loop {
            match proxima()? {
                Resposta::Palavras { id: r, palavras } if r == id => break palavras,
                Resposta::Palavras { .. } | Resposta::Pronto => continue,
                Resposta::Erro(e) => return Err(format!("A transcrição ao vivo falhou: {e}")),
            }
        };
        montagem.aplicar(&palavras, janela.len(), acabou);
        {
            let mut p = parcial.lock().unwrap();
            p.confirmado = montagem.confirmado.clone();
            p.provisorio = montagem.provisorio.clone();
            p.atualizacoes += 1;
        }
        aviso();
        if acabou {
            let _ = writeln!(entrada, "{}", serde_json::json!({ "fim": true }));
            let _ = std::fs::remove_file(&pcm);
            return Ok(montagem.texto());
        }
    }
}

impl AoVivo {
    /// O texto que já chegou (confirmado e provisório), para a janela mostrar em cinza.
    pub fn parcial(&self) -> Arc<Mutex<Parcial>> {
        self.parcial.clone()
    }

    /// Para de gravar e devolve o texto final. Se o modo ao vivo caiu, transcreve o WAV inteiro (o jeito antigo).
    /// Bloqueia: chamar fora da thread da janela.
    pub fn parar(mut self) -> Result<String, String> {
        let wav = self.gravacao.take().map(Gravacao::parar).unwrap_or_else(|| Err("Sem gravação.".into()));
        if let Some(l) = self.leitor.take() {
            let _ = l.join();
        }
        self.fim.store(true, Ordering::SeqCst);
        let ao_vivo = match self.resultado.take().map(|r| r.recv_timeout(Duration::from_secs(120))) {
            Some(Ok(r)) => r,
            _ => {
                self.matar_python();
                Err("A transcrição ao vivo não terminou a tempo.".into())
            }
        };
        let texto = match (ao_vivo, wav) {
            (Ok(texto), _) if !texto.is_empty() => Ok(texto),
            (Ok(texto), Ok(_)) => Ok(texto),
            (_, Ok(wav)) => transcrever(&self.config, &wav, &self.idioma),
            (_, Err(e)) => Err(e),
        };
        let _ = std::fs::remove_dir_all(&self.pasta);
        texto
    }

    fn matar_python(&self) {
        if let Some(mut c) = self.python.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for AoVivo {
    /// Fechar o app no meio de uma gravação não deixa ffmpeg nem Python rodando.
    fn drop(&mut self) {
        self.fim.store(true, Ordering::SeqCst);
        if let Some(mut g) = self.gravacao.take() {
            let _ = g.child.kill();
            let _ = g.child.wait();
        }
        self.matar_python();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(inicio: f32, fim: f32, texto: &str) -> Palavra {
        Palavra { inicio, fim, texto: texto.into() }
    }

    #[test]
    fn protocolo_do_python_ao_vivo() {
        assert_eq!(interpretar_resposta(r#"{"pronto": true}"#), Some(Resposta::Pronto));
        assert_eq!(interpretar_resposta(r#"{"erro": "RuntimeError: sem modelo"}"#), Some(Resposta::Erro("RuntimeError: sem modelo".into())));
        assert_eq!(
            interpretar_resposta(r#"{"id": 3, "palavras": [[0.0, 0.42, " Abrir"], [0.42, 0.6, " o"], [0.6, 1.1, " arquivo"]]}"#),
            Some(Resposta::Palavras { id: 3, palavras: vec![p(0.0, 0.42, " Abrir"), p(0.42, 0.6, " o"), p(0.6, 1.1, " arquivo")] })
        );
        assert_eq!(interpretar_resposta(r#"{"id": 4, "palavras": []}"#), Some(Resposta::Palavras { id: 4, palavras: vec![] }));
        assert_eq!(interpretar_resposta("UserWarning: algo do onnxruntime"), None, "aviso solto não quebra o protocolo");
        let linha = pedido(7, Path::new("C:/t/janela.pcm"), "Abrir o arquivo");
        let v: serde_json::Value = serde_json::from_str(&linha).unwrap();
        assert_eq!((v["id"].as_u64(), v["pcm"].as_str(), v["prompt"].as_str()), (Some(7), Some("C:/t/janela.pcm"), Some("Abrir o arquivo")));
        assert!(!linha.contains('\n'), "um pedido por linha");
        let longo = "ação ".repeat(100);
        let v: serde_json::Value = serde_json::from_str(&pedido(1, Path::new("x"), &longo)).unwrap();
        assert_eq!(v["prompt"].as_str().unwrap().chars().count(), 200, "o prompt leva só o fim do confirmado (com acento, sem cortar caractere)");
    }

    #[test]
    fn bytes_crus_viram_amostras_mesmo_cortados_no_meio() {
        let mut sobra = None;
        let mut saida = Vec::new();
        let todas: Vec<u8> = [1i16, -2, 300, -32768].iter().flat_map(|s| s.to_le_bytes()).collect();
        amostras_de_bytes(&mut sobra, &todas[..3], &mut saida);
        assert_eq!((saida.as_slice(), sobra.is_some()), (&[1i16][..], true));
        amostras_de_bytes(&mut sobra, &[], &mut saida);
        assert!(sobra.is_some(), "pedaço vazio não perde o byte que sobrou");
        amostras_de_bytes(&mut sobra, &todas[3..], &mut saida);
        assert_eq!(saida, vec![1, -2, 300, -32768]);
        assert_eq!(sobra, None);
    }

    #[test]
    fn janela_curta_fica_toda_provisoria() {
        let mut m = Montagem::default();
        m.aplicar(&[p(0.1, 0.5, " Abrir"), p(0.5, 0.7, " o")], 2 * TAXA, false);
        assert_eq!((m.confirmado.as_str(), m.provisorio.as_str(), m.base), ("", "Abrir o", 0));
        // A janela seguinte refaz o provisório (o modelo pode corrigir o que disse).
        m.aplicar(&[p(0.1, 0.5, " Abrir"), p(0.5, 0.7, " o"), p(0.7, 1.4, " arquivo")], 3 * TAXA, false);
        assert_eq!((m.confirmado.as_str(), m.provisorio.as_str()), ("", "Abrir o arquivo"));
        assert_eq!(m.texto(), "Abrir o arquivo");
    }

    #[test]
    fn janela_longa_confirma_o_comeco_e_anda() {
        let mut m = Montagem::default();
        let palavras = [p(0.5, 3.0, " Abrir"), p(3.0, 6.0, " o arquivo"), p(6.0, 9.8, " de"), p(9.8, 11.5, " configuração")];
        m.aplicar(&palavras, 12 * TAXA, false);
        assert_eq!(m.confirmado, "Abrir o arquivo", "só o que terminou antes da margem de {MARGEM} s");
        assert_eq!(m.provisorio, "de configuração");
        assert_eq!(m.base, 6 * TAXA, "a janela começa no fim da última palavra confirmada");
        // Próxima janela (relativa à nova base): o confirmado não muda mais.
        m.aplicar(&[p(0.0, 2.9, " de"), p(3.0, 5.5, " configuração"), p(5.6, 6.2, " do")], 7 * TAXA, false);
        assert_eq!((m.confirmado.as_str(), m.provisorio.as_str()), ("Abrir o arquivo", "de configuração do"));
        // Ao parar, tudo vira confirmado.
        m.aplicar(&[p(0.0, 2.9, " de"), p(3.0, 5.5, " configuração"), p(5.6, 6.2, " do"), p(6.2, 7.0, " projeto.")], 8 * TAXA, true);
        assert_eq!((m.confirmado.as_str(), m.provisorio.as_str()), ("Abrir o arquivo de configuração do projeto.", ""));
    }

    #[test]
    fn nunca_confirma_a_ultima_palavra_nem_trava_no_silencio() {
        let mut m = Montagem::default();
        m.aplicar(&[p(0.0, 1.0, " Oi")], 12 * TAXA, false);
        assert_eq!((m.confirmado.as_str(), m.provisorio.as_str()), ("", "Oi"), "a única palavra pode estar cortada");
        let mut m = Montagem::default();
        m.aplicar(&[], 12 * TAXA, false);
        assert_eq!(m.base, 12 * TAXA - (MARGEM * TAXA as f32) as usize, "silêncio longo: a janela anda e guarda a margem");
        assert_eq!(m.texto(), "");
    }

    #[test]
    fn ffmpeg_grava_o_wav_e_solta_o_pcm_no_stdout() {
        let config = Config { python: "python".into(), ffmpeg: "ffmpeg".into(), microfone: "Microfone (USB)".into(), modelo: "m".into() };
        let a = argumentos_ffmpeg(&config, &Entrada::Microfone, Path::new("d.wav"));
        let junto = a.join(" ");
        assert!(junto.contains("-f dshow -audio_buffer_size 100 -i audio=Microfone (USB)"), "{junto}");
        assert!(junto.contains("-y d.wav -ac 1 -ar 16000 -f s16le -flush_packets 1 pipe:1"), "{junto}");
        let a = argumentos_ffmpeg(&config, &Entrada::Arquivo("fala.wav".into()), Path::new("d.wav"));
        assert!(a.join(" ").contains("-re -i fala.wav"), "arquivo tocado em tempo real");
    }

    /// De ponta a ponta sem microfone: o Windows sintetiza ~15 s de fala em pt-BR, o ffmpeg toca o WAV em tempo real
    /// e o texto parcial tem de chegar antes de a fala acabar. Lento (carrega o modelo):
    /// `cargo test --release --locked ao_vivo -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore = "transcreve de verdade com o modelo local (lento)"]
    fn parciais_chegam_antes_de_a_fala_acabar() {
        use super::super::{achar_ffmpeg, cache_hf, modelos};
        let cache = cache_hf();
        // O base (o mais leve que escreve bem em português) quando existe: o teste mede a chegada dos parciais.
        let modelo = modelos::ativo("base", |m| modelos::instalado(m, None, cache.as_deref()).is_some())
            .and_then(|m| modelos::instalado(m, None, cache.as_deref()))
            .map(|o| o.pasta().display().to_string())
            .expect("um modelo do faster-whisper no cache");
        let config = Config { python: "python".into(), ffmpeg: achar_ffmpeg().expect("ffmpeg"), microfone: String::new(), modelo };
        let dir = std::env::temp_dir().join(format!("rizoma-voz-ao-vivo-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let fala = dir.join("fala.wav");
        let frase = "Abrir o arquivo de configuração do projeto. Depois revisar o menu principal e corrigir os ícones da barra lateral. Por fim, rodar todos os testes antes de entregar.";
        let script = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $v = $s.GetInstalledVoices() | Where-Object {{ $_.VoiceInfo.Culture.Name -eq 'pt-BR' }} | Select-Object -First 1; if ($v) {{ $s.SelectVoice($v.VoiceInfo.Name) }}; $s.SetOutputToWaveFile('{}'); $s.Speak('{}'); $s.Dispose()",
            fala.display(),
            frase
        );
        let mut ps = Command::new("powershell.exe");
        ps.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        assert!(ps.output().unwrap().status.success(), "o PowerShell não sintetizou a fala");
        let bytes = std::fs::metadata(&fala).unwrap().len();
        // SAPI grava 16 bits mono; a taxa vem no cabeçalho (bytes 24..28).
        let cab = std::fs::read(&fala).unwrap();
        let taxa = u32::from_le_bytes([cab[24], cab[25], cab[26], cab[27]]) as f32;
        let duracao = (bytes - 44) as f32 / (taxa * 2.0);
        let ao_vivo = iniciar(&config, Entrada::Arquivo(fala.clone()), &dir.join("sessao"), "pt", || {}).unwrap();
        let parcial = ao_vivo.parcial();
        let comeco = Instant::now();
        let mut vistos: Vec<(f32, String)> = Vec::new();
        while comeco.elapsed().as_secs_f32() < duracao + 0.5 {
            let p = parcial.lock().unwrap().clone();
            assert!(p.erro.is_none(), "o modo ao vivo caiu: {:?}", p.erro);
            let texto = p.texto();
            if !texto.is_empty() && vistos.last().is_none_or(|(_, t)| *t != texto) {
                eprintln!("[{:5.2} s] {} ‖ {}", comeco.elapsed().as_secs_f32(), p.confirmado, p.provisorio);
                vistos.push((comeco.elapsed().as_secs_f32(), texto));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let parar = Instant::now();
        let final_ = ao_vivo.parar().unwrap();
        eprintln!("fala de {duracao:.1} s; final em {:.2} s depois de parar: {final_}", parar.elapsed().as_secs_f32());
        // Cada janela custa uma passada inteira do codificador do Whisper (30 s): com a máquina livre chegam vários
        // parciais; sob carga (outras compilações), ao menos um tem de chegar antes de a fala acabar.
        let antes_do_fim = vistos.iter().filter(|(t, _)| *t < duracao).count();
        assert!(antes_do_fim >= 1, "parciais antes de a fala acabar: {antes_do_fim} ({vistos:?})");
        let f = final_.to_lowercase();
        assert!(f.contains("arquivo") && f.contains("projeto") && f.contains("testes"), "final inesperado: {final_}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
