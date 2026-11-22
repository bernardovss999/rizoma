//! Captura do microfone dentro do próprio Rizoma, pelo WinMM do Windows (`waveIn*`, carregado com `libloading`), no
//! lugar do `getUserMedia` + `AudioWorklet` do T3: lista os microfones com o id estável do ponto de áudio, abre o
//! escolhido (ou o Padrão do sistema, `WAVE_MAPPER`), grava em 48 kHz e passa pelo mesmo caminho do worklet
//! (`audio::Processador`: mono, nível, reamostragem para 16 kHz, teto de 5 minutos).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem do comportamento:
//! `apps/web/src/speech/browserPcmCapture.ts` (preparar, gravar, parar com o resto do filtro, microfone desconectado,
//! falha de processamento), `requestMicrophone.ts` (id que sumiu cai no padrão) e `components/settings/MicrophoneTest.tsx`
//! (gravar dez segundos e tocar de volta, sem sair do computador).
//!
//! Fonte de arquivo: um WAV tocado em tempo real pelo mesmo caminho, para testar o ditado inteiro sem microfone.

use super::audio::{self, Processador};
use super::controle::{CodigoErro, Falha, mensagens};
use super::microfones::Dispositivo;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// De onde vem o áudio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fonte {
    /// Id do ponto de áudio do Windows; vazio = Padrão do sistema.
    Microfone(String),
    /// Um WAV tocado em tempo real (`tempo_real`) ou de uma vez, pelo mesmo caminho do microfone.
    Arquivo { caminho: PathBuf, tempo_real: bool },
}

/// Algo que a captura avisa à janela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sinal {
    /// Chegou aos 5 minutos: parar e transcrever.
    Teto,
    /// A captura caiu: descartar sem transcrever.
    Falha(Falha),
}

/// Silêncio digital absoluto por este tempo = o Windows está entregando zeros (privacidade do microfone desligada).
const SILENCIO_BLOQUEADO: Duration = Duration::from_millis(1_800);
/// Nenhum buffer devolvido por este tempo = o microfone saiu.
const SEM_AUDIO: Duration = Duration::from_millis(2_500);

/// Uma captura em andamento. Parar devolve todo o áudio em 16 kHz mono.
pub struct Captura {
    parar: Arc<AtomicBool>,
    fio: Option<JoinHandle<()>>,
    /// O áudio já reamostrado (16 kHz mono), para a transcrição ao vivo ler durante a gravação.
    pub audio: Arc<Mutex<Vec<f32>>>,
    nivel: Arc<AtomicU32>,
    sinal: Arc<Mutex<Option<Sinal>>>,
    pub desde: Instant,
    /// O nome do microfone aberto (para a tela).
    pub nome: String,
}

impl Captura {
    /// Nível de 0 a 1 para a onda da pílula.
    pub fn nivel(&self) -> f32 {
        f32::from_bits(self.nivel.load(Ordering::Relaxed))
    }

    /// Um sinal novo (teto ou falha), uma vez.
    pub fn sinal(&self) -> Option<Sinal> {
        self.sinal.lock().unwrap().take()
    }

    /// Para, espera o resto do filtro e devolve uma cópia do áudio inteiro. O buffer compartilhado continua cheio: a
    /// transcrição ao vivo ainda faz a passada final sobre ele depois que o microfone para.
    pub fn parar(mut self) -> Vec<f32> {
        self.encerrar();
        self.audio.lock().unwrap().clone()
    }

    fn encerrar(&mut self) {
        self.parar.store(true, Ordering::SeqCst);
        if let Some(f) = self.fio.take() {
            let _ = f.join();
        }
    }
}

impl Drop for Captura {
    fn drop(&mut self) {
        self.encerrar();
    }
}

/// Tudo o que o fio de captura compartilha com a janela.
struct Partes {
    parar: Arc<AtomicBool>,
    audio: Arc<Mutex<Vec<f32>>>,
    nivel: Arc<AtomicU32>,
    sinal: Arc<Mutex<Option<Sinal>>>,
    aviso: Box<dyn Fn() + Send>,
}

impl Partes {
    fn publicar(&self, s: audio::Saida) {
        if let Some(n) = s.niveis.last() {
            self.nivel.store(n.to_bits(), Ordering::Relaxed);
        }
        if !s.blocos.is_empty() {
            let mut a = self.audio.lock().unwrap();
            for b in s.blocos {
                a.extend_from_slice(&b);
            }
        }
        if s.teto {
            *self.sinal.lock().unwrap() = Some(Sinal::Teto);
        }
        (self.aviso)();
    }

    fn falhar(&self, f: Falha) {
        *self.sinal.lock().unwrap() = Some(Sinal::Falha(f));
        (self.aviso)();
    }
}

/// Abre a fonte e começa a capturar. `so_medidor` = teste de microfone (mede sem guardar); `aviso` é chamado a cada
/// nível novo (para redesenhar). Bloqueia até o microfone abrir: chamar fora da thread da janela.
pub fn iniciar(fonte: Fonte, so_medidor: bool, aviso: impl Fn() + Send + 'static) -> Result<Captura, Falha> {
    let partes = Partes { parar: Arc::default(), audio: Arc::default(), nivel: Arc::default(), sinal: Arc::default(), aviso: Box::new(aviso) };
    let (parar, audio_c, nivel, sinal) = (partes.parar.clone(), partes.audio.clone(), partes.nivel.clone(), partes.sinal.clone());
    let (pronto_tx, pronto_rx) = std::sync::mpsc::channel::<Result<String, Falha>>();
    let fio = match fonte {
        Fonte::Arquivo { caminho, tempo_real } => std::thread::spawn(move || {
            let bytes = match std::fs::read(&caminho) {
                Ok(b) => b,
                Err(e) => {
                    let _ = pronto_tx.send(Err(Falha::nova(format!("Não li o áudio: {e}"), CodigoErro::NaoComecou)));
                    return;
                }
            };
            let wav = match audio::ler_wav(&bytes) {
                Ok(w) => w,
                Err(e) => {
                    let _ = pronto_tx.send(Err(Falha::nova(e, CodigoErro::NaoComecou)));
                    return;
                }
            };
            let mut p = match Processador::novo(wav.taxa, wav.canais, so_medidor) {
                Ok(p) => p,
                Err(e) => {
                    let _ = pronto_tx.send(Err(Falha::nova(e, CodigoErro::MicrofoneFalhou)));
                    return;
                }
            };
            let _ = pronto_tx.send(Ok(caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            let passo = (wav.taxa as usize / 20) * wav.canais;
            let inicio = Instant::now();
            for (i, pedaco) in wav.amostras.chunks(passo.max(1)).enumerate() {
                if partes.parar.load(Ordering::SeqCst) {
                    break;
                }
                partes.publicar(p.processar(pedaco));
                if tempo_real {
                    let alvo = inicio + Duration::from_millis(50 * (i as u64 + 1));
                    if let Some(espera) = alvo.checked_duration_since(Instant::now()) {
                        std::thread::sleep(espera);
                    }
                }
            }
            // Arquivo acabou: segura o fim até a janela parar (como um microfone em silêncio).
            while tempo_real && !partes.parar.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
            }
            partes.publicar(p.parar());
        }),
        Fonte::Microfone(id) => std::thread::spawn(move || {
            #[cfg(windows)]
            winmm::capturar(&id, so_medidor, partes, pronto_tx);
            #[cfg(not(windows))]
            {
                let _ = (&id, so_medidor, partes);
                let _ = pronto_tx.send(Err(Falha::sem_acao("O ditado grava pelo Windows.", CodigoErro::Indisponivel)));
            }
        }),
    };
    match pronto_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(nome)) => Ok(Captura { parar, fio: Some(fio), audio: audio_c, nivel, sinal, desde: Instant::now(), nome }),
        Ok(Err(f)) => {
            parar.store(true, Ordering::SeqCst);
            let _ = fio.join();
            Err(f)
        }
        Err(_) => {
            parar.store(true, Ordering::SeqCst);
            Err(Falha::nova(mensagens::NAO_COMECOU, CodigoErro::NaoComecou))
        }
    }
}

/// Os microfones do Windows, com id estável e nome completo. Vazio fora do Windows ou sem microfone.
pub fn listar() -> Vec<Dispositivo> {
    #[cfg(windows)]
    {
        winmm::listar()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Toca 16 kHz mono pelo alto-falante padrão; `progresso` vai de 0 a 1000; `parar` interrompe. Bloqueia.
pub fn tocar(amostras: &[f32], parar: &AtomicBool, progresso: &AtomicU32) -> Result<(), String> {
    #[cfg(windows)]
    {
        winmm::tocar(amostras, parar, progresso)
    }
    #[cfg(not(windows))]
    {
        let _ = (amostras, parar, progresso);
        Err("Tocar o áudio só funciona no Windows.".into())
    }
}

/// Silêncio digital absoluto (o que o Windows entrega com o microfone bloqueado na privacidade).
pub fn silencio_absoluto(amostras: &[i16]) -> bool {
    amostras.iter().all(|&a| a == 0)
}

#[cfg(windows)]
mod winmm {
    use super::*;
    use libloading::{Library, Symbol};
    use std::ffi::c_void;

    #[repr(C, packed(1))]
    #[derive(Clone, Copy)]
    struct WaveFormatEx {
        format_tag: u16,
        canais: u16,
        taxa: u32,
        bytes_por_segundo: u32,
        alinhamento: u16,
        bits: u16,
        extra: u16,
    }

    #[repr(C, packed(1))]
    #[derive(Clone, Copy)]
    struct WaveHdr {
        dados: *mut u8,
        tamanho: u32,
        gravados: u32,
        usuario: usize,
        flags: u32,
        loops: u32,
        proximo: *mut WaveHdr,
        reservado: usize,
    }

    /// O cabeçalho alinhado em 8 (o `packed(1)` deixaria o `flags` desalinhado para a leitura volátil).
    #[repr(C, align(8))]
    struct Cabecalho(WaveHdr);

    #[repr(C, packed(1))]
    #[derive(Clone, Copy)]
    struct WaveInCaps {
        fabricante: u16,
        produto: u16,
        versao: u32,
        nome: [u16; 32],
        formatos: u32,
        canais: u16,
        reservado: u16,
    }

    const WAVE_MAPPER: u32 = u32::MAX;
    const WHDR_DONE: u32 = 1;
    const MMSYSERR_NOERROR: u32 = 0;
    const MMSYSERR_ALLOCATED: u32 = 4;
    const MMSYSERR_BADDEVICEID: u32 = 2;
    const MMSYSERR_NODRIVER: u32 = 6;
    const DRV_QUERYFUNCTIONINSTANCEID: u32 = 2065;
    const DRV_QUERYFUNCTIONINSTANCEIDSIZE: u32 = 2066;

    type Hwave = *mut c_void;
    type FnNum = unsafe extern "system" fn() -> u32;
    type FnCaps = unsafe extern "system" fn(usize, *mut WaveInCaps, u32) -> u32;
    type FnAbrir = unsafe extern "system" fn(*mut Hwave, u32, *const WaveFormatEx, usize, usize, u32) -> u32;
    type FnHdr = unsafe extern "system" fn(Hwave, *mut WaveHdr, u32) -> u32;
    type FnHandle = unsafe extern "system" fn(Hwave) -> u32;
    type FnMensagem = unsafe extern "system" fn(Hwave, u32, usize, usize) -> u32;

    fn biblioteca() -> Option<Library> {
        // SAFETY: winmm.dll é uma biblioteca do sistema sem código de inicialização com efeitos colaterais.
        unsafe { Library::new("winmm.dll").ok() }
    }

    fn texto(w: &[u16]) -> String {
        let fim = w.iter().position(|&c| c == 0).unwrap_or(w.len());
        String::from_utf16_lossy(&w[..fim]).trim().to_owned()
    }

    /// Id do ponto de áudio (`{0.0.1.00000000}.{guid}`) do dispositivo `i`.
    fn id_do_ponto(lib: &Library, i: u32) -> Option<String> {
        // SAFETY: assinaturas conferidas com o windows-sys (waveInMessage); o buffer tem o tamanho que o driver pediu.
        unsafe {
            let msg: Symbol<FnMensagem> = lib.get(b"waveInMessage\0").ok()?;
            let mut tamanho: u32 = 0;
            if msg(i as usize as Hwave, DRV_QUERYFUNCTIONINSTANCEIDSIZE, &mut tamanho as *mut u32 as usize, 0) != MMSYSERR_NOERROR || tamanho == 0 {
                return None;
            }
            let mut buf = vec![0u16; (tamanho as usize).div_ceil(2) + 1];
            if msg(i as usize as Hwave, DRV_QUERYFUNCTIONINSTANCEID, buf.as_mut_ptr() as usize, tamanho as usize) != MMSYSERR_NOERROR {
                return None;
            }
            Some(texto(&buf)).filter(|s| !s.is_empty())
        }
    }

    /// O nome completo no registro (o do WinMM corta em 31 letras): "Descrição (Nome da interface)".
    fn nome_completo(id: &str) -> Option<String> {
        let guid = id.rsplit('.').next()?.trim();
        if !guid.starts_with('{') {
            return None;
        }
        let chave = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture\{guid}\Properties");
        let desc = registro_texto(&chave, "{a45c254e-df1c-4efd-8020-67d146a850e0},2")?;
        match registro_texto(&chave, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6") {
            Some(iface) if !iface.is_empty() => Some(format!("{desc} ({iface})")),
            _ => Some(desc),
        }
    }

    fn registro_texto(chave: &str, valor: &str) -> Option<String> {
        type FnRegGet = unsafe extern "system" fn(isize, *const u16, *const u16, u32, *mut u32, *mut c_void, *mut u32) -> i32;
        const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
        const RRF_RT_REG_SZ: u32 = 0x2;
        let largo = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        // SAFETY: RegGetValueW com tamanho em bytes; o buffer cresce para o tamanho pedido.
        unsafe {
            let lib = Library::new("advapi32.dll").ok()?;
            let get: Symbol<FnRegGet> = lib.get(b"RegGetValueW\0").ok()?;
            let (k, v) = (largo(chave), largo(valor));
            let mut bytes: u32 = 0;
            if get(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut bytes) != 0 || bytes == 0 {
                return None;
            }
            let mut buf = vec![0u16; bytes as usize / 2 + 1];
            if get(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut c_void, &mut bytes) != 0 {
                return None;
            }
            Some(texto(&buf)).filter(|s| !s.is_empty())
        }
    }

    pub(super) fn listar() -> Vec<Dispositivo> {
        let Some(lib) = biblioteca() else { return Vec::new() };
        let mut lista = Vec::new();
        // SAFETY: assinaturas do waveInGetNumDevs/waveInGetDevCapsW conferidas com o windows-sys.
        unsafe {
            let (Ok(num), Ok(caps)) = (lib.get::<FnNum>(b"waveInGetNumDevs\0"), lib.get::<FnCaps>(b"waveInGetDevCapsW\0")) else { return lista };
            for i in 0..num() {
                let mut c: WaveInCaps = std::mem::zeroed();
                if caps(i as usize, &mut c, std::mem::size_of::<WaveInCaps>() as u32) != MMSYSERR_NOERROR {
                    continue;
                }
                let nome_curto = texto(&{ c.nome });
                let id = id_do_ponto(&lib, i).unwrap_or_else(|| nome_curto.clone());
                let nome = nome_completo(&id).unwrap_or(nome_curto);
                if !lista.iter().any(|d: &Dispositivo| d.id == id) {
                    lista.push(Dispositivo { id, nome });
                }
            }
        }
        lista
    }

    /// O índice WinMM de um id (os índices mudam quando um microfone entra ou sai).
    fn indice(lib: &Library, id: &str) -> Option<u32> {
        if id.is_empty() {
            return None;
        }
        // SAFETY: como em `listar`.
        unsafe {
            let num: Symbol<FnNum> = lib.get(b"waveInGetNumDevs\0").ok()?;
            (0..num()).find(|&i| id_do_ponto(lib, i).as_deref() == Some(id))
        }
    }

    fn formato(taxa: u32) -> WaveFormatEx {
        WaveFormatEx { format_tag: 1, canais: 1, taxa, bytes_por_segundo: taxa * 2, alinhamento: 2, bits: 16, extra: 0 }
    }

    fn falha_de_abertura(codigo: u32) -> Falha {
        match codigo {
            MMSYSERR_ALLOCATED => Falha::nova("O microfone está em uso por outro programa.", CodigoErro::MicrofoneFalhou),
            MMSYSERR_BADDEVICEID | MMSYSERR_NODRIVER => Falha::de_configuracao("Nenhum microfone encontrado. Conecte um e confira em Configurações › Voz.", CodigoErro::MicrofoneFalhou),
            _ => Falha::nova(format!("{} (WinMM {codigo})", mensagens::NAO_COMECOU), CodigoErro::NaoComecou),
        }
    }

    pub(super) fn capturar(id: &str, so_medidor: bool, partes: Partes, pronto: std::sync::mpsc::Sender<Result<String, Falha>>) {
        let Some(lib) = biblioteca() else {
            let _ = pronto.send(Err(Falha::sem_acao("O Windows não tem o winmm.dll.", CodigoErro::Indisponivel)));
            return;
        };
        // SAFETY: todas as chamadas seguem as assinaturas do windows-sys; os cabeçalhos e buffers ficam vivos (Box/Vec
        // fixos) até `waveInUnprepareHeader` e `waveInClose`; o `flags` é lido de forma volátil porque o driver o escreve
        // em outra thread.
        unsafe {
            let (Ok(abrir), Ok(preparar), Ok(desfazer), Ok(adicionar), Ok(comecar), Ok(zerar), Ok(fechar)) = (
                lib.get::<FnAbrir>(b"waveInOpen\0"),
                lib.get::<FnHdr>(b"waveInPrepareHeader\0"),
                lib.get::<FnHdr>(b"waveInUnprepareHeader\0"),
                lib.get::<FnHdr>(b"waveInAddBuffer\0"),
                lib.get::<FnHandle>(b"waveInStart\0"),
                lib.get::<FnHandle>(b"waveInReset\0"),
                lib.get::<FnHandle>(b"waveInClose\0"),
            ) else {
                let _ = pronto.send(Err(Falha::sem_acao("O winmm.dll deste Windows não tem a captura.", CodigoErro::Indisponivel)));
                return;
            };
            // Um id que sumiu cai no padrão do sistema, como o `requestMicrophone` do T3.
            let dispositivo = indice(&lib, id).unwrap_or(WAVE_MAPPER);
            let nome = if dispositivo == WAVE_MAPPER { "Padrão do sistema".to_owned() } else { listar().into_iter().find(|d| d.id == id).map(|d| d.nome).unwrap_or_default() };
            let mut handle: Hwave = std::ptr::null_mut();
            let mut taxa = 0;
            let mut ultimo = 0;
            for t in [48_000u32, 44_100, 16_000] {
                let f = formato(t);
                ultimo = abrir(&mut handle, dispositivo, &f, 0, 0, 0);
                if ultimo == MMSYSERR_NOERROR {
                    taxa = t;
                    break;
                }
            }
            if taxa == 0 {
                let _ = pronto.send(Err(falha_de_abertura(ultimo)));
                return;
            }
            let mut processador = match Processador::novo(taxa, 1, so_medidor) {
                Ok(p) => p,
                Err(e) => {
                    fechar(handle);
                    let _ = pronto.send(Err(Falha::nova(e, CodigoErro::MicrofoneFalhou)));
                    return;
                }
            };
            // Dez buffers de 50 ms.
            let quadros = (taxa / 20) as usize;
            let mut buffers: Vec<Vec<u8>> = (0..10).map(|_| vec![0u8; quadros * 2]).collect();
            let mut cabecalhos: Vec<Box<Cabecalho>> = buffers
                .iter_mut()
                .map(|b| Box::new(Cabecalho(WaveHdr { dados: b.as_mut_ptr(), tamanho: b.len() as u32, gravados: 0, usuario: 0, flags: 0, loops: 0, proximo: std::ptr::null_mut(), reservado: 0 })))
                .collect();
            let tam = std::mem::size_of::<WaveHdr>() as u32;
            for c in cabecalhos.iter_mut() {
                preparar(handle, &mut c.0, tam);
                adicionar(handle, &mut c.0, tam);
            }
            if comecar(handle) != MMSYSERR_NOERROR {
                zerar(handle);
                for c in cabecalhos.iter_mut() {
                    desfazer(handle, &mut c.0, tam);
                }
                fechar(handle);
                let _ = pronto.send(Err(Falha::nova(mensagens::NAO_COMECOU, CodigoErro::NaoComecou)));
                return;
            }
            let _ = pronto.send(Ok(nome));
            let flags = |c: &Cabecalho| std::ptr::read_volatile(std::ptr::addr_of!(c.0.flags));
            let gravados = |c: &Cabecalho| std::ptr::read_volatile(std::ptr::addr_of!(c.0.gravados));
            let mut proximo = 0usize;
            let mut ultimo_audio = Instant::now();
            let mut silencio_desde: Option<Instant> = Some(Instant::now());
            let mut caiu = false;
            let ler = |c: &Cabecalho, buf: &[u8]| -> (Vec<f32>, bool) {
                let n = (gravados(c) as usize).min(buf.len());
                let i16s: Vec<i16> = buf[..n].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                (i16s.iter().map(|&s| s as f32 / 32768.0).collect(), silencio_absoluto(&i16s) && !i16s.is_empty())
            };
            while !partes.parar.load(Ordering::SeqCst) {
                let c = &mut cabecalhos[proximo];
                if flags(c) & WHDR_DONE != 0 {
                    let (amostras, zero) = ler(c, &buffers[proximo]);
                    partes.publicar(processador.processar(&amostras));
                    match (zero, silencio_desde) {
                        (true, Some(desde)) if desde.elapsed() >= SILENCIO_BLOQUEADO => {
                            partes.falhar(Falha::de_configuracao(mensagens::PERMISSAO, CodigoErro::MicrofoneBloqueado));
                            caiu = true;
                            break;
                        }
                        (true, None) => silencio_desde = None,
                        (false, _) => silencio_desde = None,
                        _ => {}
                    }
                    if adicionar(handle, &mut c.0, tam) != MMSYSERR_NOERROR {
                        partes.falhar(Falha::nova(mensagens::DESCONECTADO, CodigoErro::MicrofoneDesconectado));
                        caiu = true;
                        break;
                    }
                    ultimo_audio = Instant::now();
                    proximo = (proximo + 1) % cabecalhos.len();
                } else {
                    if ultimo_audio.elapsed() > SEM_AUDIO {
                        partes.falhar(Falha::nova(mensagens::DESCONECTADO, CodigoErro::MicrofoneDesconectado));
                        caiu = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            // Para: o reset devolve todos os buffers marcados como prontos; o que já tinha som entra.
            zerar(handle);
            if !caiu {
                for k in 0..cabecalhos.len() {
                    let i = (proximo + k) % cabecalhos.len();
                    if flags(&cabecalhos[i]) & WHDR_DONE != 0 && gravados(&cabecalhos[i]) > 0 {
                        let (amostras, _) = ler(&cabecalhos[i], &buffers[i]);
                        partes.publicar(processador.processar(&amostras));
                    }
                }
                partes.publicar(processador.parar());
            }
            for c in cabecalhos.iter_mut() {
                desfazer(handle, &mut c.0, tam);
            }
            fechar(handle);
            partes.nivel.store(0f32.to_bits(), Ordering::Relaxed);
            drop(buffers);
        }
    }

    pub(super) fn tocar(amostras: &[f32], parar: &AtomicBool, progresso: &AtomicU32) -> Result<(), String> {
        type FnAbrirSaida = unsafe extern "system" fn(*mut Hwave, u32, *const WaveFormatEx, usize, usize, u32) -> u32;
        let lib = biblioteca().ok_or("O Windows não tem o winmm.dll.")?;
        // SAFETY: waveOut* com as mesmas estruturas; o buffer e o cabeçalho vivem até o unprepare e o close.
        unsafe {
            let abrir: Symbol<FnAbrirSaida> = lib.get(b"waveOutOpen\0").map_err(|e| e.to_string())?;
            let preparar: Symbol<FnHdr> = lib.get(b"waveOutPrepareHeader\0").map_err(|e| e.to_string())?;
            let desfazer: Symbol<FnHdr> = lib.get(b"waveOutUnprepareHeader\0").map_err(|e| e.to_string())?;
            let escrever: Symbol<FnHdr> = lib.get(b"waveOutWrite\0").map_err(|e| e.to_string())?;
            let zerar: Symbol<FnHandle> = lib.get(b"waveOutReset\0").map_err(|e| e.to_string())?;
            let fechar: Symbol<FnHandle> = lib.get(b"waveOutClose\0").map_err(|e| e.to_string())?;
            let f = formato(audio::TAXA);
            let mut handle: Hwave = std::ptr::null_mut();
            let r = abrir(&mut handle, WAVE_MAPPER, &f, 0, 0, 0);
            if r != MMSYSERR_NOERROR {
                return Err(format!("Não consegui abrir o alto-falante (WinMM {r})."));
            }
            let mut dados = audio::s16le(amostras);
            let mut c = Box::new(Cabecalho(WaveHdr { dados: dados.as_mut_ptr(), tamanho: dados.len() as u32, gravados: 0, usuario: 0, flags: 0, loops: 0, proximo: std::ptr::null_mut(), reservado: 0 }));
            let tam = std::mem::size_of::<WaveHdr>() as u32;
            preparar(handle, &mut c.0, tam);
            escrever(handle, &mut c.0, tam);
            let inicio = Instant::now();
            let duracao = amostras.len() as f32 / audio::TAXA as f32;
            while std::ptr::read_volatile(std::ptr::addr_of!(c.0.flags)) & WHDR_DONE == 0 {
                if parar.load(Ordering::SeqCst) {
                    break;
                }
                let p = (inicio.elapsed().as_secs_f32() / duracao.max(0.01)).min(1.0);
                progresso.store((p * 1000.0) as u32, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(30));
            }
            zerar(handle);
            desfazer(handle, &mut c.0, tam);
            fechar(handle);
            progresso.store(1000, Ordering::Relaxed);
            drop(dados);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_temporario(nome: &str, amostras: &[f32]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rizoma-captura-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("fala.wav");
        std::fs::write(&caminho, audio::wav_16k(amostras)).unwrap();
        caminho
    }

    #[test]
    fn arquivo_passa_pelo_mesmo_caminho_do_microfone() {
        let fala = audio::fala_sintetica(16_000, 1.2);
        let caminho = wav_temporario("arquivo", &fala);
        let avisos = Arc::new(AtomicU32::new(0));
        let a = avisos.clone();
        let c = iniciar(Fonte::Arquivo { caminho: caminho.clone(), tempo_real: false }, false, move || {
            a.fetch_add(1, Ordering::Relaxed);
        })
        .unwrap();
        assert_eq!(c.nome, "fala.wav");
        std::thread::sleep(Duration::from_millis(200));
        assert!(c.nivel() > 0.05, "a fala sintética mexe o nível: {}", c.nivel());
        let audio = c.parar();
        assert!((audio.len() as i64 - fala.len() as i64).abs() <= 1, "{} amostras de {}", audio.len(), fala.len());
        assert!(avisos.load(Ordering::Relaxed) > 5, "cada pedaço avisa a janela");
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    // Bug original: parar esvaziava o buffer compartilhado; a passada final da prévia ao vivo lia áudio vazio e o texto
    // final ficava só com o pedaço já transcrito ("abrindo aqui..." no lugar da frase inteira).
    #[test]
    fn parar_deixa_o_audio_para_a_passada_final_ao_vivo() {
        let fala = audio::fala_sintetica(16_000, 1.0);
        let caminho = wav_temporario("passada-final", &fala);
        let c = iniciar(Fonte::Arquivo { caminho: caminho.clone(), tempo_real: false }, false, || {}).unwrap();
        let compartilhado = c.audio.clone();
        std::thread::sleep(Duration::from_millis(150));
        let devolvido = c.parar();
        assert_eq!(devolvido.len(), fala.len());
        assert_eq!(compartilhado.lock().unwrap().len(), fala.len(), "o transcritor ao vivo ainda vê o áudio inteiro");
        let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    }

    #[test]
    fn arquivo_que_nao_e_wav_vira_erro_em_portugues() {
        let dir = std::env::temp_dir().join(format!("rizoma-captura-ruim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.wav"), b"isto nao e audio").unwrap();
        let erro = iniciar(Fonte::Arquivo { caminho: dir.join("x.wav"), tempo_real: false }, false, || {}).err().unwrap();
        assert!(erro.mensagem.contains("WAV"), "{erro:?}");
        let erro = iniciar(Fonte::Arquivo { caminho: dir.join("nao-existe.wav"), tempo_real: false }, false, || {}).err().unwrap();
        assert!(erro.mensagem.contains("Não li o áudio"), "{erro:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn so_zeros_e_o_silencio_do_microfone_bloqueado() {
        assert!(silencio_absoluto(&[0, 0, 0]));
        assert!(!silencio_absoluto(&[0, 1, 0]), "ruído de fundo, por menor que seja, é microfone de verdade");
    }

    /// Lista os microfones deste computador (não falha sem microfone; mostra o que achou).
    #[cfg(windows)]
    #[test]
    fn listar_microfones_do_windows_nao_trava() {
        let lista = listar();
        for d in &lista {
            assert!(!d.id.is_empty() && !d.nome.is_empty(), "{d:?}");
        }
        eprintln!("microfones: {lista:?}");
    }

    /// Grava 2 s do microfone padrão de verdade e confere que veio áudio. `cargo test --release --locked
    /// grava_do_microfone -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore = "grava o microfone de verdade"]
    fn grava_do_microfone_padrao_de_verdade() {
        let c = iniciar(Fonte::Microfone(String::new()), false, || {}).expect("abrir o microfone");
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(c.sinal(), None);
        let audio = c.parar();
        assert!(audio.len() > 16_000, "2 s a 16 kHz: {}", audio.len());
    }
}
