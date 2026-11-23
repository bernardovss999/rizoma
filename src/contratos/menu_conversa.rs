//! Os itens do menu de ações da conversa e do rascunho, na ordem e com os ícones Lucide do T3. Sem permissão de
//! operar, tudo que muda a conversa fica desligado (os dois sentidos: fixar e desafixar, encerrar e reabrir), mas
//! navegar, marcar como não lida e copiar continuam. A escolha feita depois do menu fechar confere a permissão de
//! novo (`permitido_apos_fechar`), porque ela pode ter caído enquanto o menu estava aberto.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/components/threadActionMenu.logic.ts`
//! e `apps/web/src/hooks/useThreadActionMenu.ts`.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub rotulo: String,
    pub icone: &'static str,
    pub desligado: bool,
    pub destrutivo: bool,
    pub separador_antes: bool,
    pub marcado: Option<bool>,
    pub detalhe: Option<String>,
    pub filhos: Vec<Item>,
}

fn item(id: &str, rotulo: impl Into<String>, icone: &'static str) -> Item {
    Item { id: id.into(), rotulo: rotulo.into(), icone, ..Default::default() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adiamento {
    pub id: String,
    pub rotulo: String,
    pub quando: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Suporte {
    pub encerramento: bool,
    pub auto_encerrar_opcional: bool,
    pub adiar: bool,
    pub fixar: bool,
    pub regenerar_titulo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoMenu {
    pub pode_operar: bool,
    pub pode_buscar: bool,
    pub pode_renomear: bool,
    pub ramo: Option<String>,
    /// (nome do projeto, filtro ativo).
    pub filtro_projeto: Option<(String, bool)>,
    pub fixada: bool,
    pub encerrada: bool,
    pub auto_encerrar: bool,
    pub adiada: bool,
    pub pode_adiar_agora: bool,
    pub regenerando_titulo: bool,
    pub rodando: bool,
    pub suporte: Suporte,
    pub adiamentos: Vec<Adiamento>,
    pub pode_compartilhar: bool,
    pub pode_virar_projeto: bool,
    /// `hasCompletedRun`: a última execução terminou (só assim dá para marcar como não lida).
    pub tem_execucao_concluida: bool,
}

impl Default for EstadoMenu {
    fn default() -> Self {
        EstadoMenu {
            pode_operar: true,
            pode_buscar: false,
            pode_renomear: true,
            ramo: None,
            filtro_projeto: None,
            fixada: false,
            encerrada: false,
            auto_encerrar: true,
            adiada: false,
            pode_adiar_agora: true,
            regenerando_titulo: false,
            rodando: false,
            suporte: Suporte::default(),
            adiamentos: Vec::new(),
            pode_compartilhar: false,
            pode_virar_projeto: false,
            tem_execucao_concluida: true,
        }
    }
}

/// `threadActionRequiresOperate`: navegar, ler e copiar ficam para quem só lê.
pub fn exige_operar(id: &str) -> bool {
    !["find", "new-thread-on-branch", "project-settings", "mark-unread", "share-guest", "copy", "copy-path", "copy-branch", "copy-thread", "copy-thread-id"].contains(&id)
}

/// `buildThreadActionMenuItems`.
pub fn itens(e: &EstadoMenu) -> Vec<Item> {
    let mut v = Vec::new();
    if e.pode_buscar {
        v.push(item("find", "Buscar na conversa", "text-search"));
    }
    if let Some(ramo) = &e.ramo {
        v.push(item("new-thread-on-branch", format!("Nova conversa em {ramo}"), "message-square-plus"));
    }
    if e.suporte.fixar {
        v.push(if e.fixada { item("unpin", "Desafixar conversa", "pin-off") } else { item("pin", "Fixar conversa", "pin") });
    }
    if e.suporte.encerramento {
        v.push(if e.encerrada { item("unsettle", "Reabrir conversa", "circle-check") } else { item("settle", "Encerrar conversa", "circle-check") });
    }
    if e.suporte.adiar {
        if e.adiada {
            v.push(item("unsnooze", "Acordar conversa", "clock"));
        } else {
            let mut adiar = item("snooze", "Adiar", "clock");
            adiar.desligado = !e.pode_adiar_agora;
            adiar.filhos = e.adiamentos.iter().map(|a| Item { detalhe: Some(a.quando.clone()), ..item(&format!("snooze:{}", a.id), a.rotulo.clone(), "") }).collect();
            adiar.filhos.push(Item { separador_antes: !e.adiamentos.is_empty(), ..item("snooze:custom", "Personalizado…", "") });
            v.push(adiar);
        }
    }
    v.push(Item { desligado: !e.pode_renomear, separador_antes: true, ..item("rename", "Renomear conversa", "pencil") });
    if e.suporte.regenerar_titulo {
        let rotulo = if e.regenerando_titulo { "Regenerando…" } else { "Regenerar título" };
        v.push(Item { desligado: e.regenerando_titulo, ..item("regenerate-title", rotulo, "refresh-cw") });
    }
    if e.tem_execucao_concluida && !e.rodando {
        v.push(item("mark-unread", "Marcar como não lida", "mail-open"));
    }
    if e.pode_compartilhar {
        v.push(item("share-guest", "Compartilhar com convidado", "user-plus"));
    }
    if let Some((nome, ativo)) = &e.filtro_projeto {
        let rotulo = if *ativo { "Mostrar todos os projetos".to_owned() } else { format!("Filtrar por {nome}") };
        v.push(item("filter-by-project", rotulo, "folder-tree"));
    }
    if e.pode_virar_projeto {
        v.push(Item { desligado: e.rodando, ..item("turn-into-project", "Transformar em projeto", "folder-plus") });
    }
    if e.suporte.auto_encerrar_opcional {
        let mut auto = item("auto-settle", "Encerrar sozinha", "timer");
        auto.filhos = vec![
            Item { marcado: Some(e.auto_encerrar), ..item("auto-settle:enabled", "Seguir os ajustes", "") },
            Item { marcado: Some(!e.auto_encerrar), ..item("auto-settle:disabled", "Nunca", "") },
        ];
        v.push(auto);
    }
    let mut copiar = Item { separador_antes: true, ..item("copy", "Copiar", "copy") };
    copiar.filhos.push(item("copy-path", "Caminho", "folder"));
    if e.ramo.is_some() {
        copiar.filhos.push(item("copy-branch", "Ramo", "git-branch"));
    }
    copiar.filhos.push(item("copy-thread", "Conversa", "message-square"));
    copiar.filhos.push(item("copy-thread-id", "ID da conversa", "hash"));
    v.push(copiar);
    v.push(item("project-settings", "Ajustes do projeto", "settings"));
    v.push(Item { desligado: e.rodando, separador_antes: true, ..item("archive", "Arquivar conversa", "archive") });
    v.push(Item { destrutivo: true, ..item("delete", "Excluir", "trash") });
    if !e.pode_operar {
        for it in v.iter_mut().filter(|i| exige_operar(&i.id)) {
            it.desligado = true;
            for f in &mut it.filhos {
                f.desligado = true;
            }
        }
    }
    v
}

/// `buildDraftActionMenuItems`.
pub fn itens_do_rascunho(tem_caminho: bool, tem_ramo: bool, tem_projeto: bool) -> Vec<Item> {
    let mut copiar = Item { desligado: !tem_caminho && !tem_ramo, ..item("copy", "Copiar", "copy") };
    if tem_caminho {
        copiar.filhos.push(item("copy-path", "Caminho", "folder"));
    }
    if tem_ramo {
        copiar.filhos.push(item("copy-branch", "Ramo", "git-branch"));
    }
    let mut v = vec![copiar];
    if tem_projeto {
        v.push(item("project-settings", "Ajustes do projeto", "settings"));
    }
    v.push(Item { destrutivo: true, separador_antes: true, ..item("discard", "Descartar rascunho", "trash") });
    v
}

/// `useThreadActionMenu`: a escolha só vale se a permissão continua depois que o menu fechou.
pub fn permitido_apos_fechar(id: &str, pode_operar_agora: bool) -> bool {
    pode_operar_agora || !exige_operar(id.split(':').next().unwrap_or(id))
}
