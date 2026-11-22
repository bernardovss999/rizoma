//! Textos de interface do T3 em pt-BR:
//! - `packages/shared/src/speechCopy.ts` (aviso de envio do áudio ao provedor de voz na nuvem);
//! - `packages/shared/src/paletteSearchCopy.ts` (rótulo do campo que casou na busca da paleta).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvedorVozNuvem {
    OpenAi,
    Xai,
    OpenRouter,
}

impl ProvedorVozNuvem {
    pub fn nome(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Xai => "xAI",
            Self::OpenRouter => "OpenRouter",
        }
    }
}

pub fn cloud_speech_disclosure(provedor: ProvedorVozNuvem, ambiente: &str) -> String {
    match provedor {
        ProvedorVozNuvem::OpenRouter => format!(
            "Quando você para, {ambiente} envia a gravação ao OpenRouter. O OpenRouter escolhe quem roda o seu modelo. \
             O Rizoma pede retenção zero de dados; a sua conta no OpenRouter pode permitir retenção de segurança."
        ),
        p => format!(
            "Quando você para, {ambiente} envia a gravação e as dicas de vocabulário, inclusive nomes de projeto, à {}.",
            p.nome()
        ),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampoDaBusca {
    PullRequest,
    Branch,
    Project,
    Environment,
    Reference,
}

pub fn search_match_hint_label(campo: CampoDaBusca) -> &'static str {
    match campo {
        CampoDaBusca::PullRequest => "PR",
        CampoDaBusca::Branch => "Branch",
        CampoDaBusca::Project => "Projeto",
        CampoDaBusca::Environment => "Ambiente",
        CampoDaBusca::Reference => "ID ou link",
    }
}
