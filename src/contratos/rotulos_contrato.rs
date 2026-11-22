//! Rótulos traduzidos dos contratos (`packages/client-runtime/src/contractLabels.ts`): os mesmos ids e
//! regras dos helpers de `packages/contracts`, com o texto em pt-BR para a interface.

use super::politica_gerida::{is_runtime_mode_above, managed_capability_denial as negacao_contrato, managed_updates_denial as atualizacoes_contrato, Capability, PolicySummary, RuntimeMode};

pub fn worktree_setup_stage_label(id: &str) -> Option<&'static str> {
    Some(match id {
        "fetch" => "Buscar a branch base",
        "checkout" => "Extrair os arquivos",
        "submodules" => "Iniciar submódulos",
        "setup-script" => "Rodar o script de preparo",
        "agent" => "Iniciar o agente",
        _ => return None,
    })
}

pub fn project_clone_stage_label(etapa: &str) -> Option<&'static str> {
    Some(match etapa {
        "connecting" => "Conectando",
        "counting" => "Contando objetos",
        "receiving" => "Recebendo objetos",
        "resolving" => "Resolvendo deltas",
        "checkout" => "Extraindo arquivos",
        _ => return None,
    })
}

/// "Recebendo objetos · 42% · detalhe" (ou "Parado" no lugar do detalhe).
pub fn project_clone_progress_summary(etapa: &str, percentual: Option<u8>, detalhe: Option<&str>, parado: bool) -> String {
    let mut partes = vec![project_clone_stage_label(etapa).unwrap_or(etapa).to_string()];
    if let Some(p) = percentual {
        partes.push(format!("{p}%"));
    }
    if parado {
        partes.push("Parado".into());
    } else if let Some(d) = detalhe.filter(|d| !d.is_empty()) {
        partes.push(d.into());
    }
    partes.join(" · ")
}

pub fn managed_updates_message(org: &str) -> String {
    format!("{org} gerencia as atualizações do Rizoma.")
}

pub fn managed_nightly_denied_message(org: &str) -> String {
    format!("{org} gerencia as atualizações do Rizoma. Só versões estáveis podem ser instaladas.")
}

pub fn managed_updates_denial(p: Option<&PolicySummary>) -> Option<String> {
    let p = p?;
    atualizacoes_contrato(Some(p)).map(|_| managed_updates_message(&p.organization))
}

pub fn managed_runtime_mode_ceiling_message(org: &str, teto: RuntimeMode) -> String {
    let modo = match teto {
        RuntimeMode::ApprovalRequired => "Supervisionado",
        RuntimeMode::AutoAcceptEdits => "Aceitar edições",
        RuntimeMode::Auto => "Automático",
        RuntimeMode::FullAccess => "Acesso total",
    };
    format!("{org} limita as conversas a {modo}.")
}

pub fn managed_runtime_mode_denial(p: Option<&PolicySummary>, modo: RuntimeMode) -> Option<String> {
    let p = p?;
    let teto = p.max_runtime_mode?;
    is_runtime_mode_above(modo, Some(teto)).then(|| managed_runtime_mode_ceiling_message(&p.organization, teto))
}

pub fn managed_capability_denial(p: Option<&PolicySummary>, c: Capability) -> Option<String> {
    let p = p?;
    negacao_contrato(Some(p), c)?;
    let org = &p.organization;
    Some(match c {
        Capability::RemoteClients => format!("A política de {org} não permite conectar de outros aparelhos."),
        Capability::Connect => format!("A política de {org} não permite o T3 Connect."),
        Capability::WebhookTasks => format!("A política de {org} não permite tarefas por webhook."),
        Capability::BrowserCookieImport => format!("A política de {org} não permite importar cookies do navegador."),
        Capability::PreviewTunnel => format!("A política de {org} não permite abrir os servidores locais desta máquina em outros aparelhos."),
    })
}

pub fn idle_compaction_mode_label(modo: &str) -> Option<&'static str> {
    Some(match modo {
        "default" => "Usar o padrão",
        "onReturn" => "Quando você voltar",
        "beforeCacheExpires" => "Antes do cache expirar (beta)",
        "off" => "Nunca",
        _ => return None,
    })
}

pub fn browser_import_failure_message(motivo: &str) -> Option<&'static str> {
    Some(match motivo {
        "notInstalled" => "Não está instalado nesta máquina.",
        "needsKeychainApproval" => "Precisa de acesso ao Keychain para ler os cookies.",
        "keychainItemMissing" => "Sem chave de criptografia no Keychain. Entre nesse navegador uma vez e tente de novo.",
        "needsFullDiskAccess" => "Dê ao Rizoma acesso total ao disco nos ajustes do sistema e tente de novo.",
        "browserRunning" => "Feche o navegador antes, para o banco de cookies poder ser lido.",
        "unsupportedPlatform" => "Importar deste navegador não é possível nesta plataforma.",
        "keychainUnavailable" => "Não deu para acessar o chaveiro do sistema. Verifique se ele está rodando e desbloqueado e tente de novo.",
        "unknownSource" => "Esse navegador não está mais disponível para importar.",
        "unknownSourceProfile" => "Esse perfil do navegador não existe mais.",
        "sessionUnavailable" => "O perfil de destino não pôde ser aberto.",
        "profileNotSaved" => "Os cookies foram importados, mas o perfil novo não foi salvo. Tente de novo.",
        "profileLimitReached" => "Você chegou ao limite de perfis. Apague um ou importe para um que já existe.",
        "readFailed" => "O banco de cookies do navegador não pôde ser lido.",
        _ => return None,
    })
}

/// Dica de instalação da ferramenta de controle de código que faltou.
pub fn source_control_install_hint(ferramenta: &str) -> Option<&'static str> {
    Some(match ferramenta {
        "git" => "Instale o Git de https://git-scm.com/downloads ou pelo gerenciador de pacotes.",
        "jj" => "Instale o Jujutsu com `brew install jj` ou de https://github.com/jj-vcs/jj.",
        "gh" => "Instale a ferramenta de linha de comando do GitHub (`gh`) por https://cli.github.com/ ou pelo gerenciador de pacotes.",
        "glab" => "Instale a ferramenta de linha de comando do GitLab (`glab`) de https://gitlab.com/gitlab-org/cli ou pelo gerenciador de pacotes.",
        "az" => "Instale as ferramentas do Azure (`az`) e ative o Azure DevOps com `az extension add --name azure-devops`.",
        "bitbucket" => "Adicione um token do Bitbucket em Ajustes → Controle de código e issues.",
        _ => return None,
    })
}
