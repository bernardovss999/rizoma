//! O caminho do áudio entre o microfone e o motor: mono, reamostrado para 16 kHz, medido para o indicador de nível,
//! em blocos de meio segundo, com teto de 5 minutos; e o WAV (ler qualquer PCM, gravar 16 kHz mono).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `apps/web/src/speech/pcmResampler.ts`
//! (passa-baixa FIR de 63 coeficientes com janela de Hamming, corte em 7,2 kHz, fase preservada entre blocos) e
//! `pcmWorklet.ts` (mistura dos canais, nível RMS×4 a cada 1/20 s com subida de 75 ms e descida de 200 ms, blocos de
//! 8000 amostras, teto de 16 000 × 300 amostras).

use std::path::Path;

/// Taxa do motor.
pub const TAXA: u32 = 16_000;
/// Amostras por bloco publicado (meio segundo).
pub const BLOCO: usize = 8_000;
/// Teto de amostras de uma gravação (5 minutos).
pub const TETO_AMOSTRAS: usize = TAXA as usize * super::controle::LIMITE_GRAVACAO_S as usize;

/// Passa-baixa antes de reduzir a taxa, preservando filtro e fase entre blocos (`PcmResampler`).
#[derive(Clone, Debug)]
pub struct Reamostrador {
    coeficientes: Vec<f64>,
    historico: Vec<f32>,
    posicao: usize,
    fase: f64,
    razao: f64,
}

impl Reamostrador {
    pub fn novo(taxa: u32) -> Result<Self, String> {
        if taxa < TAXA {
            return Err("A taxa do microfone precisa ser de pelo menos 16 kHz.".into());
        }
        let n = if taxa == TAXA { 1 } else { 63 };
        let meio = (n - 1) as f64 / 2.0;
        let corte = 7_200.0 / taxa as f64;
        let mut coeficientes: Vec<f64> = (0..n)
            .map(|i| {
                let x = i as f64 - meio;
                let sinc = if x == 0.0 { 2.0 * corte } else { (2.0 * std::f64::consts::PI * corte * x).sin() / (std::f64::consts::PI * x) };
                let janela = if meio == 0.0 { 1.0 } else { 0.54 - 0.46 * (std::f64::consts::PI * i as f64 / meio).cos() };
                sinc * janela
            })
            .collect();
        let soma: f64 = coeficientes.iter().sum();
        coeficientes.iter_mut().for_each(|c| *c /= soma);
        Ok(Self { historico: vec![0.0; n], coeficientes, posicao: 0, fase: 0.0, razao: taxa as f64 / TAXA as f64 })
    }

    pub fn empurrar(&mut self, amostras: &[f32]) -> Vec<f32> {
        let n = self.historico.len();
        let mut saida = Vec::with_capacity((amostras.len() as f64 / self.razao) as usize + 1);
        for &a in amostras {
            self.historico[self.posicao] = a;
            self.fase += 1.0;
            if self.fase >= self.razao {
                self.fase -= self.razao;
                let mut valor = 0.0f64;
                for (tap, c) in self.coeficientes.iter().enumerate() {
                    valor += self.historico[(self.posicao + n - tap) % n] as f64 * c;
                }
                saida.push(valor.clamp(-1.0, 1.0) as f32);
            }
            self.posicao = (self.posicao + 1) % n;
        }
        saida
    }

    /// O que ainda está no filtro, ao parar.
    pub fn esvaziar(&mut self) -> Vec<f32> {
        if self.coeficientes.len() == 1 { Vec::new() } else { self.empurrar(&vec![0.0; self.historico.len() - 1]) }
    }
}

/// O nível do microfone, de 0 a 1, atualizado a cada 1/20 s sem esperar os blocos de transcrição.
#[derive(Clone, Debug)]
pub struct Medidor {
    taxa: u32,
    energia: f64,
    amostras: u32,
    pub nivel: f32,
}

impl Medidor {
    pub fn novo(taxa: u32) -> Self {
        Self { taxa, energia: 0.0, amostras: 0, nivel: 0.0 }
    }

    /// Mede o bloco e chama `publicar` a cada nível novo.
    pub fn medir(&mut self, mono: &[f32], mut publicar: impl FnMut(f32)) {
        for &a in mono {
            self.energia += (a as f64) * (a as f64);
            self.amostras += 1;
            if self.amostras >= self.taxa / 20 {
                let alvo = ((self.energia / self.amostras as f64).sqrt() * 4.0).min(1.0) as f32;
                // Suaviza picos curtos sem atrasar o medidor nem a transcrição.
                let constante = if alvo > self.nivel { 0.075 } else { 0.2 };
                let decaimento = (-(self.amostras as f32) / self.taxa as f32 / constante).exp();
                self.nivel = alvo + (self.nivel - alvo) * decaimento;
                publicar(self.nivel);
                self.energia = 0.0;
                self.amostras = 0;
            }
        }
    }
}

/// Mistura os canais intercalados em mono (média), como o worklet.
pub fn mono(intercalado: &[f32], canais: usize) -> Vec<f32> {
    if canais <= 1 {
        return intercalado.to_vec();
    }
    intercalado.chunks_exact(canais).map(|q| q.iter().sum::<f32>() / canais as f32).collect()
}

/// O que sai do processador a cada pedaço de áudio.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saida {
    pub niveis: Vec<f32>,
    pub blocos: Vec<Vec<f32>>,
    /// Chegou ao teto de 5 minutos: a gravação deve parar.
    pub teto: bool,
}

/// O worklet inteiro: mede, reamostra, junta em blocos de meio segundo e para no teto.
#[derive(Clone, Debug)]
pub struct Processador {
    reamostrador: Reamostrador,
    medidor: Medidor,
    bloco: Vec<f32>,
    total: usize,
    canais: usize,
    gravando: bool,
    so_medidor: bool,
}

impl Processador {
    /// `so_medidor` = o teste de microfone: mede sem guardar áudio.
    pub fn novo(taxa: u32, canais: usize, so_medidor: bool) -> Result<Self, String> {
        Ok(Self { reamostrador: Reamostrador::novo(taxa)?, medidor: Medidor::novo(taxa), bloco: Vec::with_capacity(BLOCO), total: 0, canais: canais.max(1), gravando: true, so_medidor })
    }

    pub fn processar(&mut self, intercalado: &[f32]) -> Saida {
        let mut s = Saida::default();
        if !self.gravando {
            return s;
        }
        let m = mono(intercalado, self.canais);
        self.medidor.medir(&m, |n| s.niveis.push(n));
        if !self.so_medidor {
            let r = self.reamostrador.empurrar(&m);
            self.anexar(&r, &mut s);
        }
        s
    }

    fn anexar(&mut self, pcm: &[f32], s: &mut Saida) {
        for &a in pcm {
            if self.total == TETO_AMOSTRAS {
                self.gravando = false;
                s.teto = true;
                break;
            }
            self.bloco.push(a);
            self.total += 1;
            if self.bloco.len() == BLOCO {
                s.blocos.push(std::mem::replace(&mut self.bloco, Vec::with_capacity(BLOCO)));
            }
        }
    }

    /// Para: esvazia o filtro e publica o resto.
    pub fn parar(&mut self) -> Saida {
        let mut s = Saida::default();
        if self.gravando && !self.so_medidor {
            let r = self.reamostrador.esvaziar();
            self.anexar(&r, &mut s);
        }
        self.gravando = false;
        if !self.bloco.is_empty() {
            s.blocos.push(std::mem::take(&mut self.bloco));
        }
        s
    }

    pub fn total(&self) -> usize {
        self.total
    }
}

/// Áudio decodificado de um WAV: amostras intercaladas em f32, taxa e canais.
#[derive(Clone, Debug, PartialEq)]
pub struct Wav {
    pub amostras: Vec<f32>,
    pub taxa: u32,
    pub canais: usize,
}

/// Lê um WAV PCM de 8/16/24/32 bits ou float de 32 bits (inclusive `WAVE_FORMAT_EXTENSIBLE`).
pub fn ler_wav(bytes: &[u8]) -> Result<Wav, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("O arquivo não é um WAV.".into());
    }
    let u16_em = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_em = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let mut i = 12;
    let mut formato: Option<(u16, usize, u32, u16)> = None;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let tamanho = u32_em(i + 4) as usize;
        let corpo = i + 8;
        let fim = (corpo + tamanho).min(bytes.len());
        if id == b"fmt " && tamanho >= 16 {
            let mut tag = u16_em(corpo);
            if tag == 0xFFFE && tamanho >= 26 {
                tag = u16_em(corpo + 24);
            }
            formato = Some((tag, u16_em(corpo + 2) as usize, u32_em(corpo + 4), u16_em(corpo + 14)));
        } else if id == b"data" {
            let (tag, canais, taxa, bits) = formato.ok_or("WAV sem o bloco de formato.")?;
            let dados = &bytes[corpo..fim];
            let amostras: Vec<f32> = match (tag, bits) {
                (1, 8) => dados.iter().map(|&b| (b as f32 - 128.0) / 128.0).collect(),
                (1, 16) => dados.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect(),
                (1, 24) => dados.chunks_exact(3).map(|b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0).collect(),
                (1, 32) => dados.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0).collect(),
                (3, 32) => dados.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
                _ => return Err(format!("Formato de WAV sem suporte ({tag}, {bits} bits).")),
            };
            return Ok(Wav { amostras, taxa, canais: canais.max(1) });
        }
        i = corpo + tamanho + (tamanho & 1);
    }
    Err("WAV sem áudio.".into())
}

/// O cabeçalho e os dados de um WAV de 16 bits mono a 16 kHz.
pub fn wav_16k(amostras: &[f32]) -> Vec<u8> {
    let dados = amostras.len() * 2;
    let mut b = Vec::with_capacity(44 + dados);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&((36 + dados) as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&TAXA.to_le_bytes());
    b.extend_from_slice(&(TAXA * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(dados as u32).to_le_bytes());
    for &a in amostras {
        b.extend_from_slice(&((a.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    b
}

/// PCM s16le cru (o que o motor lê).
pub fn s16le(amostras: &[f32]) -> Vec<u8> {
    amostras.iter().flat_map(|a| ((a.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).collect()
}

/// Lê um WAV do disco e devolve 16 kHz mono.
pub fn carregar_16k(caminho: &Path) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(caminho).map_err(|e| format!("Não li o áudio: {e}"))?;
    let wav = ler_wav(&bytes)?;
    let m = mono(&wav.amostras, wav.canais);
    let mut r = Reamostrador::novo(wav.taxa)?;
    let mut saida = r.empurrar(&m);
    saida.extend(r.esvaziar());
    Ok(saida)
}

/// Uma fala sintética (vogais com formantes e pausas) para testar o caminho sem microfone.
pub fn fala_sintetica(taxa: u32, segundos: f32) -> Vec<f32> {
    let n = (taxa as f32 * segundos) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / taxa as f32;
            // Sílabas de 250 ms com 50 ms de silêncio entre elas.
            let fase_silaba = t % 0.3;
            if fase_silaba > 0.25 {
                return 0.0;
            }
            let envelope = (std::f32::consts::PI * fase_silaba / 0.25).sin();
            let f0 = 140.0 + 20.0 * (t * 3.0).sin();
            let voz = (2.0 * std::f32::consts::PI * f0 * t).sin() * 0.5 + (2.0 * std::f32::consts::PI * 700.0 * t).sin() * 0.25 + (2.0 * std::f32::consts::PI * 1200.0 * t).sin() * 0.12;
            voz * envelope * 0.6
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Porte de `pcmWorklet.test.ts`: o medidor do teste de microfone mede igual ao da transcrição, sem guardar PCM.
    #[test]
    fn medidor_do_teste_de_microfone_mede_como_a_transcricao_sem_guardar_audio() {
        let mut transcricao = Processador::novo(48_000, 1, false).unwrap();
        let mut microfone = Processador::novo(48_000, 1, true).unwrap();
        let mut niveis = (Vec::new(), Vec::new());
        let mut blocos = (0, 0);
        let mut alimentar = |a: &[f32], niveis: &mut (Vec<f32>, Vec<f32>)| {
            let (s1, s2) = (transcricao.processar(a), microfone.processar(a));
            niveis.0.extend(s1.niveis);
            niveis.1.extend(s2.niveis);
            blocos.0 += s1.blocos.len();
            blocos.1 += s2.blocos.len();
        };
        alimentar(&vec![0.1; 2_399], &mut niveis);
        assert_eq!(niveis.1.len(), 0);
        alimentar(&[0.1], &mut niveis);
        assert_eq!(niveis.1.len(), 1);
        alimentar(&vec![0.25; 48_000], &mut niveis);
        alimentar(&vec![0.0; 2_400], &mut niveis);
        assert_eq!(niveis.0, niveis.1);
        assert_eq!(niveis.1.len(), 22);
        assert!(niveis.1[0] > 0.0 && niveis.1[0] < 0.4);
        let n = niveis.1.len();
        assert!(niveis.1[n - 1] > 0.0 && niveis.1[n - 1] < niveis.1[n - 2], "o silêncio no fim faz o nível descer suave");
        assert!(blocos.0 > 0, "a transcrição publica blocos de PCM");
        assert_eq!(blocos.1, 0, "o teste de microfone só mede");
        assert!(microfone.parar().blocos.is_empty());
    }

    #[test]
    fn reamostrador_reduz_para_16k_e_corta_acima_de_7k() {
        let mut r = Reamostrador::novo(48_000).unwrap();
        let tom = |f: f32, n: usize| (0..n).map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / 48_000.0).sin()).collect::<Vec<f32>>();
        let baixo = r.empurrar(&tom(440.0, 48_000));
        assert_eq!(baixo.len(), 16_000, "um segundo a 48 kHz vira um segundo a 16 kHz");
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        assert!(rms(&baixo[200..]) > 0.6, "440 Hz passa ({})", rms(&baixo[200..]));
        let mut r = Reamostrador::novo(48_000).unwrap();
        let alto = r.empurrar(&tom(11_000.0, 48_000));
        assert!(rms(&alto[200..]) < 0.05, "11 kHz é cortado antes de reduzir ({})", rms(&alto[200..]));
        assert_eq!(Reamostrador::novo(16_000).unwrap().esvaziar(), Vec::<f32>::new(), "16 kHz passa direto");
        assert!(Reamostrador::novo(8_000).is_err());
        // A fase continua entre blocos: dois pedaços dão o mesmo que um.
        let sinal = tom(300.0, 4_801);
        let mut a = Reamostrador::novo(44_100).unwrap();
        let mut b = Reamostrador::novo(44_100).unwrap();
        let junto = a.empurrar(&sinal);
        let mut partes = b.empurrar(&sinal[..1_000]);
        partes.extend(b.empurrar(&sinal[1_000..]));
        assert_eq!(junto, partes);
    }

    #[test]
    fn blocos_de_meio_segundo_e_teto_de_cinco_minutos() {
        let mut p = Processador::novo(16_000, 2, false).unwrap();
        let estereo: Vec<f32> = (0..20_000).flat_map(|_| [0.2, 0.4]).collect();
        let s = p.processar(&estereo);
        assert_eq!(s.blocos.len(), 2);
        assert!(s.blocos.iter().all(|b| b.len() == BLOCO));
        assert!((s.blocos[0][100] - 0.3).abs() < 1e-6, "estéreo vira a média dos canais");
        let resto = p.parar();
        assert_eq!(resto.blocos.len(), 1);
        assert_eq!(resto.blocos[0].len(), 4_000);
        let mut longo = Processador::novo(16_000, 1, false).unwrap();
        let mut teto = false;
        for _ in 0..301 {
            teto |= longo.processar(&vec![0.01; 16_000]).teto;
        }
        assert!(teto, "passou de 5 minutos: avisa o teto");
        assert_eq!(longo.total(), TETO_AMOSTRAS);
    }

    #[test]
    fn wav_vai_e_volta_em_16k_mono() {
        let fala = fala_sintetica(16_000, 1.0);
        let bytes = wav_16k(&fala);
        assert_eq!(&bytes[0..4], b"RIFF");
        let wav = ler_wav(&bytes).unwrap();
        assert_eq!((wav.taxa, wav.canais, wav.amostras.len()), (16_000, 1, 16_000));
        assert!(wav.amostras.iter().zip(&fala).all(|(a, b)| (a - b).abs() < 1.0 / 16_000.0));
        assert_eq!(s16le(&[1.0, -1.0, 0.0]), vec![0xff, 0x7f, 0x01, 0x80, 0, 0]);
        assert!(ler_wav(b"nada").is_err());
        // Float de 32 bits, estéreo a 44,1 kHz, com bloco extra antes dos dados.
        let mut f = Vec::new();
        f.extend_from_slice(b"RIFF\0\0\0\0WAVEfmt ");
        f.extend_from_slice(&16u32.to_le_bytes());
        f.extend_from_slice(&3u16.to_le_bytes());
        f.extend_from_slice(&2u16.to_le_bytes());
        f.extend_from_slice(&44_100u32.to_le_bytes());
        f.extend_from_slice(&(44_100u32 * 8).to_le_bytes());
        f.extend_from_slice(&8u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(b"LIST");
        f.extend_from_slice(&3u32.to_le_bytes());
        f.extend_from_slice(b"abc\0");
        f.extend_from_slice(b"data");
        f.extend_from_slice(&16u32.to_le_bytes());
        for v in [0.5f32, -0.5, 0.25, 0.75] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        let wav = ler_wav(&f).unwrap();
        assert_eq!((wav.taxa, wav.canais), (44_100, 2));
        assert_eq!(mono(&wav.amostras, 2), vec![0.0, 0.5]);
    }
}
