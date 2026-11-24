//! O diff do turno que acabou abre sozinho (`useProactivePanels` do T3, metade do diff; contrato em
//! `contratos::paineis_proativos`). Vale com o ajuste "Painéis proativos" (`proactivePanelsEnabled`; no Rizoma vem ligado,
//! porque a v0.1.8 já abria o PR sozinho): quando o turno que estava rodando na conversa aberta termina concluído e mexeu em 3 arquivos
//! ou 50 linhas, o painel direito abre em Alterações, na resposta. Se a pessoa abriu ou fechou o painel durante o turno,
//! a escolha dela vale e nada abre.

use super::*;
use crate::contratos::paineis_proativos::{resolve_proactive_turn_diff_action, should_open_proactive_turn_diff, ArquivoCheckpoint, ResumoDiffTurno};

/// O que se observou da conversa aberta no quadro anterior.
#[derive(Clone, Default)]
struct Observacao {
    conversa: String,
    /// O turno rodando (o índice do último pedido da pessoa), se havia.
    rodando: Option<String>,
    /// O painel estava aberto quando o turno começou.
    painel_no_inicio: bool,
}

/// O resumo do diff do turno no formato do contrato (o diff guardado na resposta).
pub(in crate::desktop) fn resumo_do_diff(diff: &str) -> Option<ResumoDiffTurno> {
    if diff.trim().is_empty() {
        return None;
    }
    let lido = crate::t3::diff::parse_all(diff);
    let files = lido
        .files
        .iter()
        .map(|f| ArquivoCheckpoint { path: f.path().to_owned(), kind: "modified".into(), additions: f.additions as u64, deletions: f.deletions as u64 })
        .collect();
    Some(ResumoDiffTurno { run_id: String::new(), status: "ready".into(), files, files_total: None })
}

/// Abrir o diff deste turno? (`resolveProactiveTurnDiffAction == "open"`)
pub(in crate::desktop) fn diff_merece_abrir(diff: &str) -> bool {
    resolve_proactive_turn_diff_action(resumo_do_diff(diff).as_ref(), Some(true)) == "open"
}

impl Desktop {
    pub(super) fn diff_proativo(&mut self, ctx: &egui::Context) {
        let chave = egui::Id::new("t3-diff-proativo");
        let Some(i) = self.current_index() else {
            ctx.data_mut(|d| d.remove::<Observacao>(chave));
            return;
        };
        let id = self.threads[i].id.clone();
        let turno = self.threads[i].messages.iter().rposition(|m| m.role == crate::threads::Role::User).map(|n| n.to_string());
        let rodando = if self.runs.contains_key(&id) { turno.clone() } else { None };
        let anterior: Option<Observacao> = ctx.data(|d| d.get_temp(chave)).filter(|o: &Observacao| o.conversa == id);
        let painel_no_inicio = match (&anterior, &rodando) {
            (Some(o), Some(_)) if o.rodando.is_some() => o.painel_no_inicio,
            _ => self.t3.diff_open,
        };
        ctx.data_mut(|d| d.insert_temp(chave, Observacao { conversa: id, rodando: rodando.clone(), painel_no_inicio }));
        // Só a virada de "rodando" para "terminou" desta conversa conta (abrir uma conversa já pronta não abre nada).
        let Some(antes) = anterior.and_then(|o| o.rodando.map(|r| (r, o.painel_no_inicio))) else { return };
        let ultima = self.threads[i].messages.iter().rev().find(|m| m.role == crate::threads::Role::Agent);
        let concluido = ultima.is_some_and(|m| m.ok == Some(true));
        let diff = ultima.map(|m| m.diff.clone()).unwrap_or_default();
        if !should_open_proactive_turn_diff(Some(Some(antes.0.as_str())), rodando.as_deref(), turno.as_deref(), concluido) {
            return;
        }
        let ligado = self.padroes().extras.paineis_proativos;
        let escolha_da_pessoa = self.t3.diff_open != antes.1;
        if ligado && !escolha_da_pessoa && diff_merece_abrir(&diff) {
            self.t3.diff_open = true;
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), super::paineis::AbaDireita::Alteracoes));
        }
    }
}
