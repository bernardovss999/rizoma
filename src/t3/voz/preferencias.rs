//! As preferências do ditado, gravadas em `voz.json` na pasta do Rizoma: a escolha de ligar o ditado (o consentimento
//! lembrado), a ordem dos microfones, o modo do atalho, as opções de transcrição, o dicionário e a limpeza.
//! O modelo e o idioma continuam em `padroes.json` (`voice_model`, `voice_language`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `ClientSettings` de
//! `packages/contracts/src/settings.ts` (`voiceMicrophones`, `voiceShortcutMode` = auto, `speechTranslateToEnglish`,
//! `speechSilenceFiltering` = ligado, `speechStreaming` = ligado, `speechRemoveFillerWords` = ligado,
//! `speechCustomWords`, `speechCorrectionWord`, `speechAcceleration` = auto, `speechModelUnloadTimeout` = 15 min),
//! `apps/web/src/speech/voiceConsent.ts` (a escolha do destino do áudio, com um id por ato de consentimento que a
//! gravação guarda: trocar a escolha no meio abandona a gravação), `useDictationShortcut.ts` (300 ms) e
//! `preferredSpeechLanguages.ts`.

use super::limpeza::Termo;
use super::microfones::Entrada;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Para onde o áudio vai. No Rizoma só existe "este computador"; nada sai da máquina.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Escolha {
    /// Nunca escolheu: o primeiro clique no microfone abre o assistente.
    #[default]
    Nenhuma,
    /// Desligou o ditado nas Configurações.
    Desligado,
    /// Ligou o ditado local; `id` muda a cada nova escolha (`bindAudioGrant`).
    Local { id: String },
}

impl Escolha {
    pub fn id(&self) -> Option<&str> {
        match self {
            Escolha::Local { id } => Some(id),
            _ => None,
        }
    }
}

/// Modo do atalho de ditado (`VoiceShortcutMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModoAtalho {
    /// Toque liga e desliga; segurar fala enquanto segura.
    #[default]
    Auto,
    /// Grava enquanto segura.
    Hold,
    /// Toque para começar, toque para parar.
    Toggle,
}

impl ModoAtalho {
    pub const TODOS: [ModoAtalho; 3] = [ModoAtalho::Auto, ModoAtalho::Hold, ModoAtalho::Toggle];

    pub fn rotulo(self) -> &'static str {
        match self {
            ModoAtalho::Auto => "Automático",
            ModoAtalho::Hold => "Segurar",
            ModoAtalho::Toggle => "Alternar",
        }
    }

    pub fn dica(self) -> &'static str {
        match self {
            ModoAtalho::Auto => "Toque para ligar e desligar; segure para falar",
            ModoAtalho::Hold => "Grava enquanto a tecla estiver pressionada",
            ModoAtalho::Toggle => "Toque para começar, toque para parar",
        }
    }
}

/// Segurar por mais que isto, no modo automático, faz soltar a tecla terminar o ditado.
pub const LIMIAR_SEGURAR_MS: u64 = 300;

/// `shouldFinishDictationOnRelease`.
pub fn termina_ao_soltar(modo: ModoAtalho, segurou_ms: u64) -> bool {
    modo == ModoAtalho::Hold || (modo == ModoAtalho::Auto && segurou_ms >= LIMIAR_SEGURAR_MS)
}

/// Quando o modelo sai da memória depois de ficar parado (`SpeechModelUnloadTimeout`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Descarregar {
    Never,
    Immediately,
    Min2,
    Min5,
    Min10,
    #[default]
    Min15,
}

impl Descarregar {
    pub const TODOS: [Descarregar; 6] = [Descarregar::Never, Descarregar::Immediately, Descarregar::Min2, Descarregar::Min5, Descarregar::Min10, Descarregar::Min15];

    pub fn rotulo(self) -> &'static str {
        match self {
            Descarregar::Never => "Nunca",
            Descarregar::Immediately => "Logo depois de cada ditado",
            Descarregar::Min2 => "Depois de 2 minutos",
            Descarregar::Min5 => "Depois de 5 minutos",
            Descarregar::Min10 => "Depois de 10 minutos",
            Descarregar::Min15 => "Depois de 15 minutos",
        }
    }

    /// Segundos parado até descarregar; `None` = nunca.
    pub fn segundos(self) -> Option<u64> {
        match self {
            Descarregar::Never => None,
            Descarregar::Immediately => Some(0),
            Descarregar::Min2 => Some(120),
            Descarregar::Min5 => Some(300),
            Descarregar::Min10 => Some(600),
            Descarregar::Min15 => Some(900),
        }
    }
}

/// Hardware da transcrição (`SpeechAcceleration`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aceleracao {
    /// Usa a placa de vídeo (CUDA) quando houver, senão o processador.
    #[default]
    Auto,
    Cpu,
    Gpu,
}

impl Aceleracao {
    pub const TODAS: [Aceleracao; 3] = [Aceleracao::Auto, Aceleracao::Cpu, Aceleracao::Gpu];

    pub fn rotulo(self) -> &'static str {
        match self {
            Aceleracao::Auto => "Automático",
            Aceleracao::Cpu => "Processador",
            Aceleracao::Gpu => "Placa de vídeo (CUDA)",
        }
    }

    pub fn argumento(self) -> &'static str {
        match self {
            Aceleracao::Auto => "auto",
            Aceleracao::Cpu => "cpu",
            Aceleracao::Gpu => "gpu",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrefsVoz {
    pub escolha: Escolha,
    pub microfones: Vec<Entrada>,
    pub modo_atalho: ModoAtalho,
    pub traduzir: bool,
    pub filtrar_silencio: bool,
    pub ao_vivo: bool,
    pub remover_preenchimento: bool,
    pub dicionario: Vec<Termo>,
    /// O dicionário de cada projeto (id do projeto → termos), que vale sobre o pessoal (`speechProjectCustomWords`).
    pub dicionarios_de_projeto: std::collections::BTreeMap<String, Vec<Termo>>,
    /// Limpeza local do texto (pontuação, maiúscula no começo, frase de correção).
    pub limpar: bool,
    pub frase_correcao: String,
    pub aceleracao: Aceleracao,
    pub descarregar: Descarregar,
}

impl Default for PrefsVoz {
    fn default() -> Self {
        Self {
            escolha: Escolha::Nenhuma,
            microfones: Vec::new(),
            modo_atalho: ModoAtalho::Auto,
            traduzir: false,
            filtrar_silencio: true,
            ao_vivo: true,
            remover_preenchimento: true,
            dicionario: Vec::new(),
            dicionarios_de_projeto: Default::default(),
            limpar: false,
            frase_correcao: String::new(),
            aceleracao: Aceleracao::Auto,
            descarregar: Descarregar::Min15,
        }
    }
}

impl PrefsVoz {
    pub fn ler(caminho: &Path) -> Self {
        std::fs::read_to_string(caminho).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn gravar(&self, caminho: &Path) -> std::io::Result<()> {
        if let Some(pasta) = caminho.parent() {
            std::fs::create_dir_all(pasta)?;
        }
        let tmp = caminho.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, caminho)
    }

    /// Liga o ditado local com um id novo (um novo ato de consentimento).
    pub fn ligar(&mut self) {
        self.escolha = Escolha::Local { id: novo_id() };
    }

    pub fn ligado(&self) -> bool {
        matches!(self.escolha, Escolha::Local { .. })
    }
}

/// Um id curto e único o bastante para o consentimento.
pub fn novo_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:x}-{:x}", t, std::process::id())
}

/// A gravação continua valendo só enquanto a escolha que a autorizou for a mesma (`bindAudioGrant`).
pub fn concessao_vale(escolha: &Escolha, id_da_gravacao: &str) -> bool {
    escolha.id() == Some(id_da_gravacao)
}

/// Idiomas que o Whisper transcreve, com o nome em português (código, nome).
pub const IDIOMAS: [(&str, &str); 30] = [
    ("pt", "Português"),
    ("en", "Inglês"),
    ("es", "Espanhol"),
    ("fr", "Francês"),
    ("it", "Italiano"),
    ("de", "Alemão"),
    ("nl", "Holandês"),
    ("ca", "Catalão"),
    ("gl", "Galego"),
    ("ro", "Romeno"),
    ("pl", "Polonês"),
    ("cs", "Tcheco"),
    ("sv", "Sueco"),
    ("da", "Dinamarquês"),
    ("no", "Norueguês"),
    ("fi", "Finlandês"),
    ("el", "Grego"),
    ("tr", "Turco"),
    ("ru", "Russo"),
    ("uk", "Ucraniano"),
    ("ar", "Árabe"),
    ("he", "Hebraico"),
    ("hi", "Hindi"),
    ("ja", "Japonês"),
    ("ko", "Coreano"),
    ("zh", "Chinês"),
    ("vi", "Vietnamita"),
    ("th", "Tailandês"),
    ("id", "Indonésio"),
    ("ms", "Malaio"),
];

pub fn nome_do_idioma(codigo: &str) -> &'static str {
    if codigo.is_empty() || codigo == "auto" {
        return "Detectar automaticamente";
    }
    IDIOMAS.iter().find(|(c, _)| *c == codigo).map(|(_, n)| *n).unwrap_or("Outro")
}

/// Os idiomas do Windows na ordem do usuário (`pt-BR`, `en-US` → `pt`, `en`), sem repetir.
pub fn idiomas_do_sistema() -> Vec<String> {
    #[cfg(windows)]
    {
        type FnIdiomas = unsafe extern "system" fn(u32, *mut u32, *mut u16, *mut u32) -> i32;
        const MUI_LANGUAGE_NAME: u32 = 0x8;
        // SAFETY: GetUserPreferredUILanguages com a contagem em caracteres; o buffer recebe uma lista dupla-nula.
        let lista = unsafe {
            let Ok(lib) = libloading::Library::new("kernel32.dll") else { return Vec::new() };
            let Ok(f) = lib.get::<FnIdiomas>(b"GetUserPreferredUILanguages\0") else { return Vec::new() };
            let (mut n, mut tamanho) = (0u32, 0u32);
            if f(MUI_LANGUAGE_NAME, &mut n, std::ptr::null_mut(), &mut tamanho) == 0 || tamanho == 0 {
                return Vec::new();
            }
            let mut buf = vec![0u16; tamanho as usize];
            if f(MUI_LANGUAGE_NAME, &mut n, buf.as_mut_ptr(), &mut tamanho) == 0 {
                return Vec::new();
            }
            String::from_utf16_lossy(&buf)
        };
        ordenar_idiomas(lista.split('\0').filter(|s| !s.is_empty()))
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// `preferredSpeechLanguages`: só a língua (`pt-BR` → `pt`), minúscula, sem repetir.
pub fn ordenar_idiomas<'a>(etiquetas: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut lista: Vec<String> = Vec::new();
    for e in etiquetas {
        let lingua = e.split(['-', '_']).next().unwrap_or("").to_lowercase();
        if !lingua.is_empty() && !lista.contains(&lingua) {
            lista.push(lingua);
        }
    }
    lista
}

/// A ordem do seletor de idioma: português primeiro, depois os do sistema, depois o resto; "detectar" no fim.
pub fn ordem_do_seletor(sistema: &[String]) -> Vec<&'static str> {
    let mut ordem: Vec<&'static str> = vec!["pt"];
    for s in sistema {
        if let Some((c, _)) = IDIOMAS.iter().find(|(c, _)| c == s)
            && !ordem.contains(c)
        {
            ordem.push(c);
        }
    }
    for (c, _) in IDIOMAS {
        if !ordem.contains(&c) {
            ordem.push(c);
        }
    }
    ordem.push("");
    ordem
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padroes_iguais_aos_do_t3_com_o_ditado_ainda_nao_escolhido() {
        let p = PrefsVoz::default();
        assert_eq!(p.escolha, Escolha::Nenhuma);
        assert_eq!(p.modo_atalho, ModoAtalho::Auto);
        assert!(p.filtrar_silencio && p.ao_vivo && p.remover_preenchimento && !p.traduzir && !p.limpar);
        assert_eq!((p.aceleracao, p.descarregar), (Aceleracao::Auto, Descarregar::Min15));
        let lido: PrefsVoz = serde_json::from_str(r#"{"modo_atalho":"hold"}"#).unwrap();
        assert_eq!(lido.modo_atalho, ModoAtalho::Hold);
        assert!(lido.ao_vivo, "campo ausente fica no padrão");
    }

    #[test]
    fn grava_e_le_o_arquivo() {
        let dir = std::env::temp_dir().join(format!("rizoma-prefs-voz-{}", std::process::id()));
        let caminho = dir.join("voz.json");
        let mut p = PrefsVoz::default();
        p.ligar();
        p.dicionario.push(Termo { termo: "Rizoma".into(), apelidos: vec!["risoma".into()] });
        p.dicionarios_de_projeto.insert("faro".into(), vec![Termo { termo: "Faro".into(), apelidos: vec![] }]);
        p.gravar(&caminho).unwrap();
        assert_eq!(PrefsVoz::ler(&caminho), p);
        assert_eq!(PrefsVoz::ler(&dir.join("nao-existe.json")), PrefsVoz::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn consentimento_vale_so_para_o_ato_que_autorizou() {
        let mut p = PrefsVoz::default();
        assert!(!p.ligado());
        p.ligar();
        let id = p.escolha.id().unwrap().to_owned();
        assert!(concessao_vale(&p.escolha, &id));
        p.escolha = Escolha::Desligado;
        assert!(!concessao_vale(&p.escolha, &id), "desligar no meio abandona a gravação");
        std::thread::sleep(std::time::Duration::from_millis(2));
        p.ligar();
        assert!(!concessao_vale(&p.escolha, &id), "ligar de novo é outro consentimento");
    }

    #[test]
    fn modos_do_atalho() {
        assert!(termina_ao_soltar(ModoAtalho::Hold, 10));
        assert!(!termina_ao_soltar(ModoAtalho::Auto, 299), "toque rápido liga e fica gravando");
        assert!(termina_ao_soltar(ModoAtalho::Auto, 300), "segurou: soltar termina");
        assert!(!termina_ao_soltar(ModoAtalho::Toggle, 5_000));
    }

    #[test]
    fn idiomas_preferidos_portugues_primeiro() {
        assert_eq!(ordenar_idiomas(["pt-BR", "en-US", "pt_PT", "EN"]), vec!["pt", "en"]);
        let ordem = ordem_do_seletor(&["en".into(), "ja".into(), "xx".into()]);
        assert_eq!(&ordem[..3], &["pt", "en", "ja"]);
        assert_eq!(ordem.last(), Some(&""), "detectar automaticamente no fim");
        assert_eq!(ordem.len(), IDIOMAS.len() + 1);
        assert_eq!(nome_do_idioma(""), "Detectar automaticamente");
        assert_eq!(nome_do_idioma("pt"), "Português");
        assert_eq!(Descarregar::Min15.segundos(), Some(900));
        assert_eq!(Descarregar::Never.segundos(), None);
    }
}
