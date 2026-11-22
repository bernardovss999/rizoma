//! Modelos locais de transcrição para o ditado: catálogo, onde estão instalados, download com progresso e cancelar.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem da ideia (lista de modelos com
//! tamanho, qualidade por idioma e velocidade, baixar com progresso, cancelar, escolher o ativo):
//! `apps/mobile/src/features/settings/VoiceModelSection.tsx` e `SettingsVoiceModelsRouteScreen.tsx`.
//!
//! Caminho técnico (justificado no diário da rodada 4): os arquivos CTranslate2 de cada repositório do Hugging Face
//! são baixados com o `curl.exe` que vem no Windows 10/11, um arquivo por vez, para `<pasta do Rizoma>/voz/modelos/<id>`.
//! O progresso é o tamanho do arquivo parcial no disco (os tamanhos vêm do catálogo, conferidos na API do Hugging Face
//! em 19/11/2026), cancelar mata o `curl` e apaga o parcial, e o `faster-whisper` abre a pasta direto
//! (`WhisperModel(<pasta>)`), sem depender do cache do Hugging Face. Nada é baixado sem o clique em "Baixar".

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modelo {
    /// Id curto, o mesmo nome que o `faster-whisper` aceita (`small`, `large-v3-turbo`…).
    pub id: &'static str,
    pub nome: &'static str,
    /// Repositório do Hugging Face com os arquivos CTranslate2.
    pub repo: &'static str,
    /// Outros nomes do mesmo repositório no cache do Hugging Face (o `faster-whisper` 1.2 ainda usa o antigo).
    pub repos_no_cache: &'static [&'static str],
    /// Arquivos e tamanhos em bytes, como a API do Hugging Face lista.
    pub arquivos: &'static [(&'static str, u64)],
    /// Qualidade em português, de 0 (não transcreve) a 5.
    pub nota_pt: u8,
    pub qualidade_pt: &'static str,
    /// Velocidade relativa ao Whisper large (tabela do README do openai/whisper; distil: cartão do modelo).
    pub velocidade: &'static str,
    pub nota: &'static str,
    pub recomendado: bool,
    pub so_ingles: bool,
}

const TOKENIZER_V2: u64 = 2_203_239;
const VOCAB_TXT: u64 = 459_861;

pub const CATALOGO: [Modelo; 7] = [
    Modelo {
        id: "tiny",
        nome: "Whisper tiny",
        repo: "Systran/faster-whisper-tiny",
        repos_no_cache: &[],
        arquivos: &[("config.json", 2_249), ("model.bin", 75_538_270), ("tokenizer.json", TOKENIZER_V2), ("vocabulary.txt", VOCAB_TXT)],
        nota_pt: 1,
        qualidade_pt: "Fraca",
        velocidade: "≈10× o large",
        nota: "Para testar o ditado ou máquinas bem fracas; erra bastante em português.",
        recomendado: false,
        so_ingles: false,
    },
    Modelo {
        id: "base",
        nome: "Whisper base",
        repo: "Systran/faster-whisper-base",
        repos_no_cache: &[],
        arquivos: &[("config.json", 2_309), ("model.bin", 145_217_532), ("tokenizer.json", TOKENIZER_V2), ("vocabulary.txt", VOCAB_TXT)],
        nota_pt: 2,
        qualidade_pt: "Razoável",
        velocidade: "≈7× o large",
        nota: "Rápido; frases curtas e claras saem bem.",
        recomendado: false,
        so_ingles: false,
    },
    Modelo {
        id: "small",
        nome: "Whisper small",
        repo: "Systran/faster-whisper-small",
        repos_no_cache: &[],
        arquivos: &[("config.json", 2_370), ("model.bin", 483_546_902), ("tokenizer.json", TOKENIZER_V2), ("vocabulary.txt", VOCAB_TXT)],
        nota_pt: 3,
        qualidade_pt: "Boa",
        velocidade: "≈4× o large",
        nota: "O melhor equilíbrio para ditar em português no processador.",
        recomendado: true,
        so_ingles: false,
    },
    Modelo {
        id: "medium",
        nome: "Whisper medium",
        repo: "Systran/faster-whisper-medium",
        repos_no_cache: &[],
        arquivos: &[("config.json", 2_257), ("model.bin", 1_527_906_378), ("tokenizer.json", TOKENIZER_V2), ("vocabulary.txt", VOCAB_TXT)],
        nota_pt: 4,
        qualidade_pt: "Muito boa",
        velocidade: "≈2× o large",
        nota: "Mais preciso que o small, mais lento no processador.",
        recomendado: false,
        so_ingles: false,
    },
    Modelo {
        id: "large-v3-turbo",
        nome: "Whisper large-v3 turbo",
        repo: "dropbox-dash/faster-whisper-large-v3-turbo",
        repos_no_cache: &["mobiuslabsgmbh/faster-whisper-large-v3-turbo"],
        arquivos: &[("config.json", 2_263), ("model.bin", 1_617_884_929), ("preprocessor_config.json", 340), ("tokenizer.json", 2_710_337), ("vocabulary.json", 1_068_114)],
        nota_pt: 5,
        qualidade_pt: "Excelente",
        velocidade: "≈8× o large",
        nota: "Quase a precisão do large-v3 com bem menos espera; pede uns 2 GB de memória.",
        recomendado: false,
        so_ingles: false,
    },
    Modelo {
        id: "large-v3",
        nome: "Whisper large-v3",
        repo: "Systran/faster-whisper-large-v3",
        repos_no_cache: &[],
        arquivos: &[("config.json", 2_394), ("model.bin", 3_087_284_237), ("preprocessor_config.json", 340), ("tokenizer.json", 2_480_617), ("vocabulary.json", 1_068_114)],
        nota_pt: 5,
        qualidade_pt: "Excelente",
        velocidade: "1× (referência)",
        nota: "O mais preciso e o mais lento; vale com placa de vídeo ou muita paciência.",
        recomendado: false,
        so_ingles: false,
    },
    Modelo {
        id: "distil-large-v3",
        nome: "Distil-Whisper large-v3",
        repo: "Systran/faster-distil-whisper-large-v3",
        repos_no_cache: &[],
        arquivos: &[("config.json", 2_690), ("model.bin", 1_512_927_867), ("preprocessor_config.json", 340), ("tokenizer.json", 2_480_617), ("vocabulary.json", 1_068_114)],
        nota_pt: 0,
        qualidade_pt: "Só inglês",
        velocidade: "≈6× o large-v3",
        nota: "Treinado só em inglês: não serve para ditar em português.",
        recomendado: false,
        so_ingles: true,
    },
];

/// Ordem de preferência quando nenhum modelo foi escolhido: o recomendado primeiro, depois os melhores em português.
const PREFERENCIA: [&str; 6] = ["small", "large-v3-turbo", "medium", "base", "large-v3", "tiny"];

pub fn por_id(id: &str) -> Option<&'static Modelo> {
    CATALOGO.iter().find(|m| m.id == id)
}

impl Modelo {
    pub fn tamanho(&self) -> u64 {
        self.arquivos.iter().map(|(_, t)| t).sum()
    }

    pub fn url(&self, arquivo: &str) -> String {
        format!("https://huggingface.co/{}/resolve/main/{}", self.repo, arquivo)
    }
}

/// `75 MB`, `1,6 GB` (decimal, como o Hugging Face mostra).
pub fn formatar_bytes(n: u64) -> String {
    const MB: f64 = 1_000_000.0;
    const GB: f64 = 1_000_000_000.0;
    let n = n as f64;
    if n >= GB {
        format!("{:.1} GB", n / GB).replace('.', ",")
    } else if n >= MB {
        format!("{:.0} MB", n / MB)
    } else {
        format!("{:.0} kB", (n / 1000.0).max(1.0))
    }
}

pub fn percentual(feito: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    ((feito.min(total) as f64 / total as f64) * 100.0).floor() as u8
}

/// Onde um modelo está instalado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Onde {
    /// Baixado pelo Rizoma (pode apagar pela tela).
    Rizoma(PathBuf),
    /// Já estava no cache do Hugging Face (o Rizoma usa, mas não apaga).
    CacheHf(PathBuf),
}

impl Onde {
    pub fn pasta(&self) -> &Path {
        match self {
            Onde::Rizoma(p) | Onde::CacheHf(p) => p,
        }
    }
}

pub fn pasta_do_modelo(pasta_modelos: &Path, m: &Modelo) -> PathBuf {
    pasta_modelos.join(m.id)
}

/// Completo na pasta do Rizoma: todos os arquivos, o `model.bin` com o tamanho do catálogo e nenhum parcial.
pub fn completo_no_rizoma(pasta_modelos: &Path, m: &Modelo) -> bool {
    let pasta = pasta_do_modelo(pasta_modelos, m);
    m.arquivos.iter().all(|(nome, tamanho)| match std::fs::metadata(pasta.join(nome)) {
        Ok(meta) if *nome == "model.bin" => meta.len() == *tamanho,
        Ok(meta) => meta.len() > 0,
        Err(_) => false,
    })
}

/// A pasta `snapshots/<hash>` com `model.bin` no cache do Hugging Face, se houver.
pub fn no_cache_hf(cache: &Path, m: &Modelo) -> Option<PathBuf> {
    std::iter::once(m.repo).chain(m.repos_no_cache.iter().copied()).find_map(|repo| {
        let snapshots = cache.join(format!("models--{}", repo.replace('/', "--"))).join("snapshots");
        std::fs::read_dir(snapshots).ok()?.flatten().map(|e| e.path()).find(|p| p.join("model.bin").is_file())
    })
}

pub fn instalado(m: &Modelo, pasta_modelos: Option<&Path>, cache: Option<&Path>) -> Option<Onde> {
    if let Some(pasta) = pasta_modelos
        && completo_no_rizoma(pasta, m)
    {
        return Some(Onde::Rizoma(pasta_do_modelo(pasta, m)));
    }
    cache.and_then(|c| no_cache_hf(c, m)).map(Onde::CacheHf)
}

/// O modelo que o ditado usa: o escolhido, se está instalado; senão o primeiro instalado na ordem de preferência.
/// Um modelo só de inglês só entra se foi escolhido de propósito.
pub fn ativo<'a>(escolhido: &str, esta_instalado: impl Fn(&Modelo) -> bool) -> Option<&'a Modelo> {
    if let Some(m) = por_id(escolhido).filter(|m| esta_instalado(m)) {
        return Some(m);
    }
    PREFERENCIA.iter().filter_map(|id| por_id(id)).find(|m| esta_instalado(m))
}

/// O `curl.exe` do Windows (System32), senão o primeiro do PATH.
pub fn achar_curl() -> Option<PathBuf> {
    let nome = if cfg!(windows) { "curl.exe" } else { "curl" };
    if let Some(raiz) = std::env::var_os("SystemRoot") {
        let p = PathBuf::from(raiz).join("System32").join(nome);
        if p.is_file() {
            return Some(p);
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|p| p.join(nome)).find(|p| p.is_file())
}

/// O estado de um download, lido pela janela a cada quadro (o trabalho roda em outra thread).
#[derive(Default, Debug)]
pub struct Progresso {
    pub feito: AtomicU64,
    pub cancelar: AtomicBool,
}

pub const CANCELADO: &str = "Download cancelado.";

/// Baixa os arquivos que faltam do modelo para `pasta_modelos/<id>` com o `curl`. Bloqueia: chamar fora da janela.
/// Arquivo já completo não é baixado de novo; cancelar apaga o parcial do arquivo em andamento.
pub fn baixar(m: &Modelo, pasta_modelos: &Path, curl: &Path, progresso: &Progresso) -> Result<PathBuf, String> {
    let pasta = pasta_do_modelo(pasta_modelos, m);
    std::fs::create_dir_all(&pasta).map_err(|e| format!("Não criei a pasta do modelo: {e}"))?;
    let mut antes = 0u64;
    for (nome, tamanho) in m.arquivos {
        if progresso.cancelar.load(Ordering::Relaxed) {
            return Err(CANCELADO.into());
        }
        let destino = pasta.join(nome);
        let pronto = std::fs::metadata(&destino).is_ok_and(|meta| if *nome == "model.bin" { meta.len() == *tamanho } else { meta.len() > 0 });
        if pronto {
            antes += tamanho;
            progresso.feito.store(antes, Ordering::Relaxed);
            continue;
        }
        let parcial = pasta.join(format!("{nome}.part"));
        let _ = std::fs::remove_file(&parcial);
        let mut comando = Command::new(curl);
        comando
            .args(["--location", "--fail", "--silent", "--show-error", "--retry", "2", "--connect-timeout", "20", "--output"])
            .arg(&parcial)
            .arg(m.url(nome))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        super::sem_janela(&mut comando);
        let mut filho = comando.spawn().map_err(|e| format!("Não consegui chamar o curl: {e}"))?;
        let status = loop {
            if progresso.cancelar.load(Ordering::Relaxed) {
                let _ = filho.kill();
                let _ = filho.wait();
                let _ = std::fs::remove_file(&parcial);
                return Err(CANCELADO.into());
            }
            let parte = std::fs::metadata(&parcial).map(|meta| meta.len()).unwrap_or(0);
            progresso.feito.store(antes + parte.min(*tamanho), Ordering::Relaxed);
            match filho.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(e) => return Err(format!("O curl parou: {e}")),
            }
        };
        if !status.success() {
            let mut erro = String::new();
            if let Some(mut saida) = filho.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut saida, &mut erro);
            }
            let _ = std::fs::remove_file(&parcial);
            let ultima = erro.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("sem detalhes").trim().to_owned();
            return Err(format!("O download de {nome} falhou: {ultima}"));
        }
        let baixado = std::fs::metadata(&parcial).map(|meta| meta.len()).unwrap_or(0);
        if *nome == "model.bin" && baixado != *tamanho {
            let _ = std::fs::remove_file(&parcial);
            return Err(format!("O {nome} chegou com {} em vez de {}; tente de novo.", formatar_bytes(baixado), formatar_bytes(*tamanho)));
        }
        std::fs::rename(&parcial, &destino).map_err(|e| format!("Não consegui guardar {nome}: {e}"))?;
        antes += tamanho;
        progresso.feito.store(antes, Ordering::Relaxed);
    }
    Ok(pasta)
}

/// Apaga um modelo baixado pelo Rizoma (o cache do Hugging Face nunca é apagado daqui).
pub fn apagar(pasta_modelos: &Path, m: &Modelo) -> std::io::Result<()> {
    let pasta = pasta_do_modelo(pasta_modelos, m);
    if pasta.exists() { std::fs::remove_dir_all(pasta) } else { Ok(()) }
}

/// O selo do modelo no catálogo (`recommendSpeechModels` do T3: Recomendado, Mais rápido, Mais preciso), a partir da
/// tabela medida para o português: o small é o equilíbrio; o base, o mais rápido que ainda escreve bem; o turbo, o mais
/// preciso sem a espera do large-v3.
pub fn selo(m: &Modelo) -> Option<&'static str> {
    if m.recomendado {
        return Some("Recomendado");
    }
    match m.id {
        "base" => Some("Mais rápido"),
        "large-v3-turbo" => Some("Mais preciso"),
        _ => None,
    }
}

/// Velocidade relativa ao Whisper large (a mesma da coluna "velocidade" do catálogo), para ordenar.
pub fn rapidez(m: &Modelo) -> f32 {
    match m.id {
        "tiny" => 10.0,
        "base" => 7.0,
        "small" => 4.0,
        "medium" => 2.0,
        "large-v3-turbo" => 8.0,
        "large-v3" => 1.0,
        "distil-large-v3" => 6.0,
        _ => 1.0,
    }
}

/// A ordem da lista de modelos (`speechModelBrowser`: Recomendado, Menor, Mais preciso, Mais rápido).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ordem {
    #[default]
    Recomendado,
    Menor,
    MaisPreciso,
    MaisRapido,
}

impl Ordem {
    pub const TODAS: [Ordem; 4] = [Ordem::Recomendado, Ordem::Menor, Ordem::MaisPreciso, Ordem::MaisRapido];

    pub fn rotulo(self) -> &'static str {
        match self {
            Ordem::Recomendado => "Recomendado",
            Ordem::Menor => "Menor",
            Ordem::MaisPreciso => "Mais preciso",
            Ordem::MaisRapido => "Mais rápido",
        }
    }
}

/// Os modelos do catálogo que casam com a busca (nome ou id, sem diferenciar maiúsculas), só os baixados se pedido, na
/// ordem escolhida. Na ordem "Recomendado" o recomendado vem primeiro e o resto segue o catálogo.
pub fn navegar(busca: &str, so_baixados: bool, ordem: Ordem, baixado: impl Fn(&Modelo) -> bool) -> Vec<&'static Modelo> {
    let busca = busca.trim().to_lowercase();
    let mut lista: Vec<&'static Modelo> = CATALOGO
        .iter()
        .filter(|m| busca.is_empty() || m.nome.to_lowercase().contains(&busca) || m.id.contains(&busca))
        .filter(|m| !so_baixados || baixado(m))
        .collect();
    match ordem {
        Ordem::Recomendado => lista.sort_by_key(|m| !m.recomendado),
        Ordem::Menor => lista.sort_by_key(|m| m.tamanho()),
        Ordem::MaisPreciso => lista.sort_by(|a, b| b.nota_pt.cmp(&a.nota_pt).then(rapidez(b).total_cmp(&rapidez(a)))),
        Ordem::MaisRapido => lista.sort_by(|a, b| rapidez(b).total_cmp(&rapidez(a))),
    }
    lista
}

/// Idiomas oferecidos nas Configurações (código do Whisper, nome); vazio = detectar.
pub const IDIOMAS: [(&str, &str); 6] = [("pt", "Português"), ("en", "Inglês"), ("es", "Espanhol"), ("fr", "Francês"), ("it", "Italiano"), ("", "Detectar sozinho")];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_tem_os_modelos_reais_com_tamanhos_do_hugging_face() {
        let ids: Vec<&str> = CATALOGO.iter().map(|m| m.id).collect();
        assert_eq!(ids, ["tiny", "base", "small", "medium", "large-v3-turbo", "large-v3", "distil-large-v3"]);
        assert_eq!(CATALOGO.iter().filter(|m| m.recomendado).count(), 1, "um só Recomendado");
        assert_eq!(por_id("small").unwrap().recomendado, true);
        // Tamanhos conferidos na API do Hugging Face (19/11/2026).
        assert_eq!(formatar_bytes(por_id("tiny").unwrap().tamanho()), "78 MB");
        assert_eq!(formatar_bytes(por_id("small").unwrap().tamanho()), "486 MB");
        assert_eq!(formatar_bytes(por_id("large-v3-turbo").unwrap().tamanho()), "1,6 GB");
        assert_eq!(formatar_bytes(por_id("large-v3").unwrap().tamanho()), "3,1 GB");
        for m in CATALOGO {
            assert!(m.arquivos.iter().any(|(n, _)| *n == "model.bin") && m.arquivos.iter().any(|(n, _)| *n == "config.json"), "{}", m.id);
            assert!(m.url("model.bin").starts_with("https://huggingface.co/") && m.url("model.bin").ends_with("/resolve/main/model.bin"));
            assert_eq!(m.so_ingles, m.nota_pt == 0, "{}", m.id);
        }
        assert_eq!(formatar_bytes(500), "1 kB");
    }

    #[test]
    fn selos_busca_e_ordem_dos_modelos() {
        let selos: Vec<(&str, Option<&str>)> = CATALOGO.iter().map(|m| (m.id, selo(m))).collect();
        assert!(selos.contains(&("small", Some("Recomendado"))));
        assert!(selos.contains(&("base", Some("Mais rápido"))));
        assert!(selos.contains(&("large-v3-turbo", Some("Mais preciso"))));
        assert_eq!(selos.iter().filter(|(_, s)| s.is_some()).count(), 3, "um selo de cada");
        let ids = |l: Vec<&Modelo>| l.iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(navegar("", false, Ordem::Recomendado, |_| false))[0], "small");
        assert_eq!(ids(navegar("LARGE", false, Ordem::Recomendado, |_| false)), ["large-v3-turbo", "large-v3", "distil-large-v3"]);
        assert_eq!(ids(navegar("", false, Ordem::Menor, |_| false))[0], "tiny");
        assert_eq!(ids(navegar("", false, Ordem::MaisPreciso, |_| false))[0], "large-v3-turbo", "nota 5 e mais rápido que o large-v3");
        assert_eq!(ids(navegar("", false, Ordem::MaisRapido, |_| false))[0], "tiny");
        assert_eq!(ids(navegar("", true, Ordem::Recomendado, |m| m.id == "base")), ["base"], "só os baixados");
        assert!(navegar("nada-disso", false, Ordem::Menor, |_| true).is_empty());
    }

    #[test]
    fn percentual_do_download() {
        assert_eq!(percentual(0, 0), 0);
        assert_eq!(percentual(50, 200), 25);
        assert_eq!(percentual(300, 200), 100);
        assert_eq!(percentual(199, 200), 99, "só chega a 100 quando termina");
    }

    fn pasta_temp(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rizoma-voz-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn instalar_falso(pasta: &Path, m: &Modelo, model_bin: u64) {
        let dir = pasta_do_modelo(pasta, m);
        std::fs::create_dir_all(&dir).unwrap();
        for (nome, _) in m.arquivos {
            let f = std::fs::File::create(dir.join(nome)).unwrap();
            f.set_len(if *nome == "model.bin" { model_bin } else { 3 }).unwrap();
        }
    }

    #[test]
    fn instalado_no_rizoma_so_quando_completo_e_cache_do_hf_tambem_vale() {
        let pasta = pasta_temp("instalado");
        let cache = pasta.join("cache");
        let tiny = por_id("tiny").unwrap();
        assert_eq!(instalado(tiny, Some(&pasta), Some(&cache)), None);
        instalar_falso(&pasta, tiny, 10);
        assert_eq!(instalado(tiny, Some(&pasta), Some(&cache)), None, "model.bin pela metade não conta");
        instalar_falso(&pasta, tiny, 75_538_270);
        assert_eq!(instalado(tiny, Some(&pasta), None), Some(Onde::Rizoma(pasta.join("tiny"))));
        apagar(&pasta, tiny).unwrap();
        assert_eq!(instalado(tiny, Some(&pasta), None), None);
        // O turbo no cache com o nome antigo do repositório (como o faster-whisper 1.2 grava).
        let turbo = por_id("large-v3-turbo").unwrap();
        let snap = cache.join("models--mobiuslabsgmbh--faster-whisper-large-v3-turbo").join("snapshots").join("abc");
        std::fs::create_dir_all(&snap).unwrap();
        assert_eq!(instalado(turbo, None, Some(&cache)), None, "snapshot sem model.bin não conta");
        std::fs::write(snap.join("model.bin"), "x").unwrap();
        assert_eq!(instalado(turbo, None, Some(&cache)), Some(Onde::CacheHf(snap)));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn modelo_ativo_e_o_escolhido_senao_o_melhor_instalado() {
        let tem = |ids: &'static [&'static str]| move |m: &Modelo| ids.contains(&m.id);
        assert_eq!(ativo("", tem(&[])), None);
        assert_eq!(ativo("", tem(&["tiny", "medium"])).unwrap().id, "medium");
        assert_eq!(ativo("tiny", tem(&["tiny", "medium"])).unwrap().id, "tiny", "a escolha vale");
        assert_eq!(ativo("large-v3", tem(&["base"])).unwrap().id, "base", "escolhido apagado cai no instalado");
        assert_eq!(ativo("", tem(&["distil-large-v3"])), None, "só inglês não entra sozinho");
        assert_eq!(ativo("distil-large-v3", tem(&["distil-large-v3"])).unwrap().id, "distil-large-v3");
    }

    #[test]
    fn cancelar_antes_de_comecar_nao_deixa_parcial() {
        let pasta = pasta_temp("cancelar");
        let progresso = Progresso::default();
        progresso.cancelar.store(true, Ordering::Relaxed);
        let curl = achar_curl().unwrap_or_else(|| PathBuf::from("curl"));
        let erro = baixar(por_id("tiny").unwrap(), &pasta, &curl, &progresso).unwrap_err();
        assert_eq!(erro, CANCELADO);
        let sobrou: Vec<_> = std::fs::read_dir(pasta.join("tiny")).unwrap().flatten().collect();
        assert!(sobrou.is_empty(), "sobrou arquivo: {sobrou:?}");
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn curl_que_nao_existe_vira_erro_em_portugues() {
        let pasta = pasta_temp("sem-curl");
        let erro = baixar(por_id("tiny").unwrap(), &pasta, Path::new("curl-que-nao-existe-xyz"), &Progresso::default()).unwrap_err();
        assert!(erro.contains("curl"), "{erro}");
        let _ = std::fs::remove_dir_all(pasta);
    }

    /// Baixa o tiny de verdade (78 MB) numa pasta temporária e apaga. Rede: `cargo test --release --locked baixa_o_tiny -- --ignored`.
    #[test]
    #[ignore = "baixa 78 MB do Hugging Face"]
    fn baixa_o_tiny_de_verdade_e_apaga() {
        let pasta = pasta_temp("baixar-real");
        let tiny = por_id("tiny").unwrap();
        let progresso = Progresso::default();
        let dir = baixar(tiny, &pasta, &achar_curl().expect("curl.exe"), &progresso).unwrap();
        assert_eq!(progresso.feito.load(Ordering::Relaxed), tiny.tamanho());
        assert!(completo_no_rizoma(&pasta, tiny), "{dir:?}");
        apagar(&pasta, tiny).unwrap();
        let _ = std::fs::remove_dir_all(pasta);
    }
}
