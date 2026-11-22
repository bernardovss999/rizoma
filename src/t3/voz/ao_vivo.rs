//! Ditado com a transcrição aparecendo enquanto a pessoa fala (o "Live preview" / `speechStreaming` do T3), sem nuvem.
//!
//! A captura (`captura`) junta o áudio de 16 kHz numa memória compartilhada; um fio lê a janela desde o último ponto
//! confirmado a cada ~1 s de áudio novo e pede ao motor persistente (`motor`) as palavras com tempo. As palavras que
//! terminam bem antes do fim de uma janela longa viram texto confirmado e a janela anda; o resto é o texto provisório,
//! que o compositor mostra em cinza (`committed` + `tentative` do T3). Ao parar, só a cauda é transcrita de novo e tudo
//! vira confirmado. Se o motor cair no meio, o texto final sai do áudio inteiro, como no modo sem prévia.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `SpeechStreamText` (`committed`,
//! `tentative`) de `packages/contracts/src/speech.ts`, `openSpeechStream` de
//! `packages/client-runtime/src/voice-input/stream.ts` e a prévia de `apps/web/src/components/chat/ChatComposer.tsx`.

use super::audio;
use super::motor::{Motor, Opcoes};
use super::{inserir_no_rascunho, texto_limpo};
pub use super::motor::Palavra;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

/// Amostras por segundo (16 kHz mono).
pub const TAXA: usize = audio::TAXA as usize;
/// Áudio novo que dispara uma nova transcrição parcial.
pub const PASSO: usize = TAXA;
/// Janela a partir da qual as palavras antigas viram texto confirmado (a janela não cresce sem fim).
pub const JANELA_PARA_CONFIRMAR: f32 = 10.0;
/// O fim da janela fica provisório: a última palavra pode estar cortada ou mudar com o áudio seguinte.
pub const MARGEM: f32 = 2.5;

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


/// O motor compartilhado: fica vivo entre ditados; durante a gravação, só o fio da prévia o usa.
pub type MotorCompartilhado = Arc<Mutex<Option<Motor>>>;

/// Uma transcrição ao vivo em andamento.
pub struct AoVivo {
    fim: Arc<AtomicBool>,
    fio: Option<JoinHandle<Result<String, String>>>,
    parcial: Arc<Mutex<Parcial>>,
}

/// Começa a transcrever ao vivo o `audio` que a captura vai juntando. `aviso` é chamado a cada texto novo.
pub fn iniciar(audio: Arc<Mutex<Vec<f32>>>, motor: MotorCompartilhado, opcoes: Opcoes, aviso: impl Fn() + Send + Sync + 'static) -> AoVivo {
    let fim = Arc::new(AtomicBool::new(false));
    let parcial: Arc<Mutex<Parcial>> = Arc::new(Mutex::new(Parcial { pronto: true, ..Default::default() }));
    let (f, p) = (fim.clone(), parcial.clone());
    let fio = std::thread::spawn(move || {
        let r = transcrever_ao_vivo(&audio, &motor, &opcoes, &f, &p, &aviso);
        if let Err(e) = &r {
            p.lock().unwrap().erro = Some(e.clone());
            aviso();
        }
        r
    });
    AoVivo { fim, fio: Some(fio), parcial }
}

fn transcrever_ao_vivo(audio: &Mutex<Vec<f32>>, motor: &MotorCompartilhado, opcoes: &Opcoes, fim: &AtomicBool, parcial: &Mutex<Parcial>, aviso: &dyn Fn()) -> Result<String, String> {
    let mut montagem = Montagem::default();
    let mut enviado_ate = 0usize;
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
                return Ok(montagem.texto());
            }
            continue;
        }
        let pedido = Opcoes { palavras: true, prompt: format!("{} {}", opcoes.prompt, montagem.confirmado).trim().to_owned(), ..opcoes.clone() };
        let resultado = {
            let mut m = motor.lock().unwrap();
            let m = m.as_mut().ok_or("O motor de voz fechou.")?;
            m.transcrever(&janela, &pedido)?
        };
        let palavras = if resultado.palavras.is_empty() && !resultado.texto.is_empty() {
            vec![Palavra { inicio: 0.0, fim: janela.len() as f32 / TAXA as f32, texto: resultado.texto.clone() }]
        } else {
            resultado.palavras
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
            return Ok(montagem.texto());
        }
    }
}

impl AoVivo {
    /// O texto que já chegou (confirmado e provisório).
    pub fn parcial(&self) -> Arc<Mutex<Parcial>> {
        self.parcial.clone()
    }

    /// Pede a passada final (a captura já parou e o áudio está completo) e devolve o texto. Bloqueia.
    pub fn terminar(mut self) -> Result<String, String> {
        self.fim.store(true, Ordering::SeqCst);
        self.fio.take().map(|f| f.join().unwrap_or_else(|_| Err("A prévia ao vivo caiu.".into()))).unwrap_or_else(|| Err("Sem prévia.".into()))
    }
}

impl Drop for AoVivo {
    /// Cancelar não espera: o fio vê o fim, faz no máximo mais uma passada e sai.
    fn drop(&mut self) {
        self.fim.store(true, Ordering::SeqCst);
    }
}

#[cfg(all(test, windows))]
pub(crate) fn sintetizar(frase: &str, wav: &std::path::Path) {
    let script = format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $v = $s.GetInstalledVoices() | Where-Object {{ $_.VoiceInfo.Culture.Name -eq 'pt-BR' }} | Select-Object -First 1; if ($v) {{ $s.SelectVoice($v.VoiceInfo.Name) }}; $s.SetOutputToWaveFile('{}'); $s.Speak('{}'); $s.Dispose()",
        wav.display(),
        frase
    );
    let mut ps = std::process::Command::new("powershell.exe");
    ps.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    assert!(ps.output().unwrap().status.success(), "o PowerShell não sintetizou a fala");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(inicio: f32, fim: f32, texto: &str) -> Palavra {
        Palavra { inicio, fim, texto: texto.into() }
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

    /// De ponta a ponta sem microfone: o Windows sintetiza ~15 s de fala em pt-BR, o WAV toca em tempo real pelo
    /// caminho da captura e o texto parcial tem de chegar antes de a fala acabar. Lento (carrega o modelo):
    /// `cargo test --release --locked parciais_chegam -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore = "transcreve de verdade com o modelo local (lento)"]
    fn parciais_chegam_antes_de_a_fala_acabar() {
        use super::super::{cache_hf, captura, modelos, preparar};
        use std::time::Instant;
        let cache = cache_hf();
        let pasta = modelos::ativo("base", |m| modelos::instalado(m, None, cache.as_deref()).is_some()).and_then(|m| modelos::instalado(m, None, cache.as_deref())).map(|o| o.pasta().to_path_buf());
        let config = preparar(std::path::Path::new("python"), pasta).expect("ditado pronto neste computador");
        let dir = std::env::temp_dir().join(format!("rizoma-voz-ao-vivo-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let fala = dir.join("fala.wav");
        sintetizar("Abrir o arquivo de configuração do projeto. Depois revisar o menu principal e corrigir os ícones da barra lateral. Por fim, rodar todos os testes antes de entregar.", &fala);
        let duracao = audio::carregar_16k(&fala).unwrap().len() as f32 / TAXA as f32;
        let motor: MotorCompartilhado = Arc::new(Mutex::new(Some(Motor::abrir(&config.python, &config.modelo, "auto", &dir).unwrap())));
        let c = captura::iniciar(captura::Fonte::Arquivo { caminho: fala, tempo_real: true }, false, || {}).unwrap();
        let ao_vivo = iniciar(c.audio.clone(), motor.clone(), Opcoes { idioma: "pt".into(), filtrar_silencio: true, ..Default::default() }, || {});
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
        let _ = c.parar();
        let final_ = ao_vivo.terminar().unwrap();
        eprintln!("fala de {duracao:.1} s; final: {final_}");
        assert!(vistos.iter().filter(|(t, _)| *t < duracao).count() >= 1, "parciais antes de a fala acabar: {vistos:?}");
        let f = final_.to_lowercase();
        assert!(f.contains("arquivo") && f.contains("projeto") && f.contains("testes"), "final inesperado: {final_}");
        if let Some(m) = motor.lock().unwrap().take() {
            m.fechar();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
