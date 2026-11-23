//! Editar uma mensagem que está na fila (`packages/client-runtime/src/queuedRunEdit.ts`).
//!
//! A edição termina ao salvar, ao cancelar ou quando a execução sai da fila; nesse caso uma edição alterada vai
//! para o rascunho da conversa se ele estiver vazio, senão é descartada. Uma pergunta aberta bloqueia a edição.
//! O salvar "pausa" a vigia: o resultado decide o destino; um salvar velho não mexe numa edição nova.
//!
//! No T3 a vigia assina um átomo; aqui a tela chama `observar_execucoes` quando a projeção muda.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoExecucao {
    pub id: String,
    pub status: String,
}

/// `makeQueuedRunsAtom`: conversa apagada lê como sem execuções; fora do shell (arquivada) não é apagada.
pub fn queued_runs(apagada_no_shell: bool, status_detalhe: &str, execucoes: Option<&[EstadoExecucao]>) -> Option<Vec<EstadoExecucao>> {
    if apagada_no_shell || status_detalhe == "deleted" {
        return Some(vec![]);
    }
    execucoes.map(<[_]>::to_vec)
}

fn saiu_da_fila(execucoes: Option<&[EstadoExecucao]>, run: &str) -> bool {
    execucoes.is_some_and(|e| !e.iter().any(|x| x.id == run && x.status == "queued"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaidaEdicao {
    Kept,
    Discarded,
    Clean,
}

/// `resolveQueuedEditExit`.
pub fn resolve_queued_edit_exit(alterada: bool, rascunho_vazio: bool) -> SaidaEdicao {
    match (alterada, rascunho_vazio) {
        (false, _) => SaidaEdicao::Clean,
        (true, true) => SaidaEdicao::Kept,
        (true, false) => SaidaEdicao::Discarded,
    }
}

/// `queuedRunEditBlockedReason`.
pub fn queued_run_edit_blocked_reason(perguntas_abertas: usize) -> Option<&'static str> {
    (perguntas_abertas > 0).then_some("Responda à pergunta para editar as mensagens na fila")
}

pub trait EdicaoNaFila: Clone {
    fn run_id(&self) -> &str;
}

struct Vigia {
    id: u64,
    run: String,
    ativa: bool,
}

/// Ficha de um salvar em andamento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FichaSalvar {
    vigia: u64,
}

/// `makeQueuedRunEditStore`.
pub struct ArmazemEdicaoFila<E: EdicaoNaFila> {
    edicoes: HashMap<String, E>,
    salvando: HashSet<String>,
    vigias: HashMap<String, Vigia>,
    proxima: u64,
    /// Edições que saíram da fila, para a tela decidir com `resolve_queued_edit_exit`.
    pub sairam: Vec<(String, E)>,
}

impl<E: EdicaoNaFila> Default for ArmazemEdicaoFila<E> {
    fn default() -> Self {
        Self { edicoes: HashMap::new(), salvando: HashSet::new(), vigias: HashMap::new(), proxima: 1, sairam: vec![] }
    }
}

impl<E: EdicaoNaFila> ArmazemEdicaoFila<E> {
    pub fn get(&self, chave: &str) -> Option<&E> {
        self.edicoes.get(chave)
    }

    pub fn salvando(&self, chave: &str) -> bool {
        self.salvando.contains(chave)
    }

    fn checa(&mut self, chave: &str, execucoes: Option<&[EstadoExecucao]>) {
        let Some(v) = self.vigias.get(chave) else { return };
        if !v.ativa || !saiu_da_fila(execucoes, &v.run) {
            return;
        }
        let run = v.run.clone();
        self.vigias.remove(chave);
        if self.edicoes.get(chave).is_some_and(|e| e.run_id() == run) {
            let e = self.edicoes.remove(chave).unwrap();
            self.sairam.push((chave.to_owned(), e));
        }
    }

    /// Começa uma edição (troca a que estiver aberta). Se a execução já saiu da fila, sai na hora.
    pub fn begin(&mut self, chave: &str, edicao: E, execucoes: Option<&[EstadoExecucao]>) {
        self.vigias.remove(chave);
        let id = self.proxima;
        self.proxima += 1;
        self.vigias.insert(chave.to_owned(), Vigia { id, run: edicao.run_id().to_owned(), ativa: true });
        self.edicoes.insert(chave.to_owned(), edicao);
        self.checa(chave, execucoes);
    }

    /// A projeção mudou: confere se a execução da edição saiu da fila.
    pub fn observar_execucoes(&mut self, chave: &str, execucoes: Option<&[EstadoExecucao]>) {
        self.checa(chave, execucoes);
    }

    pub fn update(&mut self, chave: &str, f: impl FnOnce(&E) -> E) {
        if let Some(e) = self.edicoes.get(chave) {
            let n = f(e);
            self.edicoes.insert(chave.to_owned(), n);
        }
    }

    pub fn end(&mut self, chave: &str) {
        self.vigias.remove(chave);
        self.edicoes.remove(chave);
    }

    /// `startSave`: reserva a edição para salvar (ou `None` sem edição ou com salvar em andamento) e pausa a vigia.
    pub fn start_save(&mut self, chave: &str) -> Option<FichaSalvar> {
        if self.salvando.contains(chave) {
            return None;
        }
        let v = self.vigias.get_mut(chave)?;
        v.ativa = false;
        self.salvando.insert(chave.to_owned());
        Some(FichaSalvar { vigia: v.id })
    }

    /// Conclui o salvar. Falso, sem mudar nada, se a edição acabou ou recomeçou nesse meio-tempo. Sucesso encerra a
    /// edição; falha retoma a vigia e diz se a edição sobreviveu.
    pub fn finish_save(&mut self, chave: &str, ficha: FichaSalvar, sucesso: bool, execucoes: Option<&[EstadoExecucao]>) -> bool {
        self.salvando.remove(chave);
        if self.vigias.get(chave).map(|v| v.id) != Some(ficha.vigia) {
            return false;
        }
        if sucesso {
            self.end(chave);
            return true;
        }
        if let Some(v) = self.vigias.get_mut(chave) {
            v.ativa = true;
        }
        self.checa(chave, execucoes);
        self.vigias.get(chave).map(|v| v.id) == Some(ficha.vigia)
    }
}
