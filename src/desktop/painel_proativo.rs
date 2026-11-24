//! `useProactivePanels` + `useOpenPanelPullRequestUrl` do T3: o painel direito abre sozinho no PR quando a conversa
//! ganha um pull request ligado. A primeira leitura de uma conversa só guarda o PR (não abre); depois de aberto, o painel
//! que a pessoa fechar continua fechado (cada PR abre uma vez só).
use super::*;
use std::collections::HashMap;

type Vistos = HashMap<String, Option<u64>>;

impl Desktop {
    pub(super) fn painel_proativo(&mut self, ctx: &egui::Context) {
        let Some(id) = self.current.clone() else { return };
        let numero = self.threads.iter().find(|t| t.id == id).and_then(|t| super::atalhos_extra::numero_do_pr(&t.watch_pr));
        let chave = egui::Id::new("t3-painel-proativo");
        let mut vistos: Vistos = ctx.data(|d| d.get_temp(chave)).unwrap_or_default();
        let anterior = vistos.insert(id, numero);
        if anterior == Some(numero) {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(chave, vistos));
        // Primeira vez que esta conversa aparece: só lembra o PR, como `observedThreadPullRequests` do T3.
        let (Some(_), Some(numero)) = (anterior, numero) else { return };
        if !self.padroes().extras.paineis_proativos { return; } // ENCAIXE paridade-c: proactivePanelsEnabled do T3 (ligado por padrão no Rizoma)
        self.t3.diff_open = true;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), super::paineis::AbaDireita::Prs));
        super::paineis::abrir_pr_no_painel(ctx, numero);
    }
}
