//! Foco entre as áreas do workspace (F6 / Shift+F6): o ciclo pelas áreas visíveis na ordem, a
//! área "conteúdo" (compositor, senão Pull requests/principal, senão conversa, senão painel), a
//! memória do último controle focado em cada área (até 64), o bloqueio por modal ou popup com
//! foco, o pedido de foco que espera a área aparecer (desiste em 2 s ou quando o usuário mexe), a
//! volta pela paleta e os gatilhos (painel que o usuário abre, entrada na página de PRs).
//!
//! Portions adapted from t3code (`apps/web/src/lib/workspaceFocus.ts`), Copyright (c) 2026 T3 Tools
//! Inc., MIT. O DOM vira uma lista de áreas que a tela informa a cada quadro.

use std::collections::VecDeque;

/// Uma área do ciclo (`workspaceAreaProps`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaFoco {
    pub name: String,
    pub order: i32,
    pub visible: bool,
    /// `data-workspace-focus-key`: separa a memória de abas diferentes da mesma área.
    pub focus_key: Option<String>,
    /// `main` (a página principal).
    pub principal: bool,
    /// Os controles focáveis da área, em ordem (o primeiro é o padrão).
    pub controles: Vec<String>,
}

impl AreaFoco {
    pub fn nova(name: &str, order: i32) -> Self {
        Self { name: name.into(), order, visible: true, focus_key: None, principal: false, controles: Vec::new() }
    }
    fn chave(&self) -> String {
        self.focus_key.clone().unwrap_or_else(|| self.name.clone())
    }
}

/// O que bloqueia o F6: um modal (sempre) ou um popup que está com o foco.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bloqueio {
    pub modal_aberto: bool,
    pub popup_com_foco: bool,
    /// A paleta de comandos fechando: não bloqueia.
    pub so_a_paleta: bool,
}

/// Onde o foco foi parar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foco {
    pub area: String,
    /// O controle lembrado ou o padrão; `None` = a própria área.
    pub controle: Option<String>,
}

/// `WorkspaceFocusTarget`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedidoFoco {
    pub area: String,
    pub selector: Option<String>,
    pub restore: bool,
}

/// O controlador (`createWorkspaceFocusController`).
#[derive(Default)]
pub struct FocoWorkspace {
    lembrados: VecDeque<(String, String)>,
    ultima_area: Option<String>,
    pedido: Option<(PedidoFoco, u64)>,
    cancela_com_entrada: bool,
    paleta: Option<i8>,
    pub versao_pedido: u64,
}

pub const PRAZO_PEDIDO_MS: u64 = 2_000;
const LIMITE_LEMBRADOS: usize = 64;

impl FocoWorkspace {
    /// `remember` (focusin): guarda o controle por área (a mais antiga sai depois de 64).
    pub fn lembrar(&mut self, area: &AreaFoco, controle: &str) {
        self.ultima_area = Some(area.name.clone());
        let k = area.chave();
        self.lembrados.retain(|(c, _)| *c != k);
        self.lembrados.push_back((k, controle.to_string()));
        if self.lembrados.len() > LIMITE_LEMBRADOS {
            self.lembrados.pop_front();
        }
    }

    pub fn lembrado(&self, area: &AreaFoco) -> Option<&str> {
        let k = area.chave();
        self.lembrados.iter().find(|(c, _)| *c == k).map(|(_, v)| v.as_str())
    }

    /// `focusArea`: o controle lembrado se ainda existe; senão o primeiro controle; senão a área.
    /// A conversa não volta a um controle antigo (pararia de seguir o turno).
    fn focar_area(&self, area: &AreaFoco, restore: bool) -> Foco {
        let lembrado = if restore { self.lembrado(area) } else { None };
        let controle = lembrado
            .filter(|c| area.name != "conversation" && area.controles.iter().any(|x| x == c))
            .map(String::from)
            .or_else(|| area.controles.first().cloned());
        Foco { area: area.name.clone(), controle }
    }

    /// `focus(name)`: `content` escolhe compositor, Pull requests/principal, conversa e painel.
    pub fn focar(&self, areas: &[AreaFoco], nome: &str, restore: bool) -> Option<Foco> {
        let vis: Vec<&AreaFoco> = areas.iter().filter(|a| a.visible).collect();
        let por = |n: &str| vis.iter().copied().find(|a| a.name == n);
        let area = if nome == "content" {
            por("composer")
                .or_else(|| vis.iter().copied().find(|a| a.name == "pull-requests" || a.principal))
                .or_else(|| por("conversation"))
                .or_else(|| por("panel"))
        } else {
            por(nome)
        }?;
        Some(self.focar_area(area, restore))
    }

    /// `move` (F6 = 1, Shift+F6 = -1): a próxima área visível pela ordem, a partir da área do
    /// foco, de `de_area` ou da última lembrada; sem nenhuma, a primeira (ou a última).
    pub fn mover(&mut self, areas: &[AreaFoco], direcao: i8, de_area: Option<&str>, foco_atual: Option<&str>, bloqueio: Bloqueio) -> Option<Foco> {
        self.cancelar_pedido();
        if (bloqueio.modal_aberto || bloqueio.popup_com_foco) && !bloqueio.so_a_paleta {
            return None;
        }
        let mut vis: Vec<&AreaFoco> = areas.iter().filter(|a| a.visible).collect();
        vis.sort_by_key(|a| a.order);
        if vis.is_empty() {
            return None;
        }
        let atual_nome = de_area.or(foco_atual).map(String::from).or_else(|| self.ultima_area.clone());
        let atual = atual_nome.and_then(|n| vis.iter().position(|a| a.name == n));
        let n = vis.len() as i64;
        let i = match atual {
            None if direcao == 1 => 0,
            None => vis.len() - 1,
            Some(c) => ((c as i64 + direcao as i64 + n) % n) as usize,
        };
        Some(self.focar_area(vis[i], false))
    }

    /// `request`: guarda o pedido até a área aparecer; o clique ou a tecla que o fez não cancela.
    pub fn pedir(&mut self, pedido: PedidoFoco, agora_ms: u64) {
        self.versao_pedido += 1;
        self.pedido = Some((pedido, agora_ms + PRAZO_PEDIDO_MS));
        self.cancela_com_entrada = false;
    }

    /// O fim da tarefa atual (o `queueMicrotask` do T3): daí em diante, entrada do usuário cancela.
    pub fn fim_da_entrada_atual(&mut self) {
        if self.pedido.is_some() {
            self.cancela_com_entrada = true;
        }
    }

    /// Tecla ou clique do usuário.
    pub fn entrada_do_usuario(&mut self) {
        if self.cancela_com_entrada {
            self.cancelar_pedido();
        }
    }

    pub fn cancelar_pedido(&mut self) {
        self.pedido = None;
        self.cancela_com_entrada = false;
    }

    pub fn pedido_pendente(&self) -> Option<&PedidoFoco> {
        self.pedido.as_ref().map(|(p, _)| p)
    }

    /// A cada mudança da tela: tenta cumprir o pedido; desiste depois do prazo.
    pub fn quadro(&mut self, areas: &[AreaFoco], agora_ms: u64) -> Option<Foco> {
        let (p, prazo) = self.pedido.clone()?;
        if agora_ms >= prazo {
            self.cancelar_pedido();
            return None;
        }
        let foco = match &p.selector {
            Some(sel) => areas.iter().find(|a| a.visible && a.name == p.area && a.controles.iter().any(|c| c == sel)).map(|a| Foco { area: a.name.clone(), controle: Some(sel.clone()) }),
            None => self.focar(areas, &p.area, p.restore),
        };
        if foco.is_some() {
            self.cancelar_pedido();
        }
        foco
    }

    /// `queueWorkspaceFocusFromPalette`.
    pub fn enfileirar_da_paleta(&mut self, direcao: i8) {
        self.paleta = Some(direcao);
    }

    /// `restoreWorkspaceFocusFromPalette`: a direção guardada, uma vez (a paleta fechando não bloqueia).
    pub fn restaurar_da_paleta(&mut self) -> Option<i8> {
        self.paleta.take()
    }

    /// `requestWorkspaceContentFocus`.
    pub fn pedir_conteudo(&mut self, agora_ms: u64) {
        self.pedir(PedidoFoco { area: "content".into(), selector: None, restore: true }, agora_ms);
    }
}

/// Gatilho do painel: o usuário abriu o painel ou trocou a aba dele → foco no painel.
pub fn painel_aberto_pede_foco(revisao_mudou: bool, aberto_antes: bool, aberto_agora: bool, aba_antes: Option<&str>, aba_agora: Option<&str>) -> bool {
    revisao_mudou && aberto_agora && (!aberto_antes || aba_antes != aba_agora)
}

/// Gatilho da rota: entrar em `/pull-requests` vindo de outra página → foco na lista.
pub fn rota_pede_foco_em_prs(de: Option<&str>, para: &str) -> bool {
    para == "/pull-requests" && de != Some("/pull-requests")
}
