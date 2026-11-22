//! Desfazer ações da conversa como o T3: cada ação (encerrar, adiar, desafixar, arquivar, descartar rascunho) toma
//! posse da conversa; uma ação posterior na mesma conversa invalida a anterior, e um Desfazer velho não revive. Um
//! aviso compacto junta as ações iguais mais recentes ("Arquivou 3 conversas"), some em 5 s confirmando-as, e
//! Ctrl+Z desfaz o grupo inteiro mesmo de dentro de um campo de texto até a pessoa digitar outra coisa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/client-runtime/src/state/threadUndo.ts`
//! e `apps/web/src/hooks/showThreadUndoNotice.ts`.

use std::collections::HashMap;

pub const VALIDADE_MS: i64 = 5_000;

/// `ThreadUndo.begin`/`invalidate`: quem é o dono atual de cada (tipo, conversa).
#[derive(Debug, Default)]
pub struct Posse {
    atuais: HashMap<(String, String), u64>,
    proximo: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reivindicacao {
    chave: (String, String),
    token: u64,
}

impl Posse {
    pub fn comecar(&mut self, tipo: &str, conversa: &str) -> Reivindicacao {
        self.proximo += 1;
        let chave = (tipo.to_owned(), conversa.to_owned());
        self.atuais.insert(chave.clone(), self.proximo);
        Reivindicacao { chave, token: self.proximo }
    }

    pub fn atual(&self, r: &Reivindicacao) -> bool {
        self.atuais.get(&r.chave) == Some(&r.token)
    }

    pub fn terminar(&mut self, r: &Reivindicacao) {
        if self.atual(r) {
            self.atuais.remove(&r.chave);
        }
    }

    pub fn invalidar(&mut self, tipo: &str, conversa: &str) {
        self.atuais.remove(&(tipo.to_owned(), conversa.to_owned()));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Passo {
    Reabrir { restaurar_reaberta_em: Option<Option<String>> },
    TirarAdiamento,
    Fixar { chave_de_ordem: Option<String> },
    ReordenarAtiva { chave_de_ordem: String },
    Adiar { ate_ms: i64 },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoConversa {
    pub fixada_em: Option<String>,
    pub chave_fixada: Option<String>,
    pub chave_ativa: Option<String>,
    pub reaberta_em: Option<String>,
    pub adiada_ate_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoDesfazivel {
    Encerrar,
    Adiar,
    Desafixar,
}

/// `planThreadUndo`.
pub fn planejar(acao: AcaoDesfazivel, conversa: Option<&EstadoConversa>) -> Vec<Passo> {
    if acao == AcaoDesfazivel::Adiar {
        return vec![Passo::TirarAdiamento];
    }
    let fixar = Passo::Fixar { chave_de_ordem: conversa.and_then(|c| c.chave_fixada.clone()) };
    // Fixar limpa o adiamento no servidor; ele volta depois de restaurar a posição.
    let adiar: Vec<Passo> = conversa.and_then(|c| c.adiada_ate_ms).map(|ate_ms| Passo::Adiar { ate_ms }).into_iter().collect();
    if acao == AcaoDesfazivel::Desafixar {
        return std::iter::once(fixar).chain(adiar).collect();
    }
    // Encerrar limpa a posição manual entre as ativas; a fixada volta pela fixação.
    let posicao: Vec<Passo> = match conversa {
        Some(c) if c.fixada_em.is_some() => vec![fixar],
        Some(EstadoConversa { chave_ativa: Some(k), .. }) => vec![Passo::ReordenarAtiva { chave_de_ordem: k.clone() }],
        _ => Vec::new(),
    };
    let reabrir = Passo::Reabrir { restaurar_reaberta_em: conversa.map(|c| c.reaberta_em.clone()) };
    std::iter::once(reabrir).chain(posicao).chain(adiar).collect()
}

/// `executeThreadUndo`: para no primeiro passo que falha; um adiamento que já venceu é pulado.
pub fn executar(plano: &[Passo], agora_ms: i64, mut fazer: impl FnMut(&Passo) -> bool) -> bool {
    let Some((primeiro, resto)) = plano.split_first() else { return true };
    let mut ok = fazer(primeiro);
    for passo in resto {
        if !ok {
            return false;
        }
        if matches!(passo, Passo::Adiar { ate_ms } if *ate_ms <= agora_ms) {
            continue;
        }
        ok = fazer(passo);
    }
    ok
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Encerrou,
    Adiou,
    Desafixou,
    Arquivou,
    Descartou,
}

impl Tipo {
    pub fn resumo(self, n: usize) -> String {
        let (verbo, coisa) = match self {
            Tipo::Encerrou => ("Encerrou", "conversa"),
            Tipo::Adiou => ("Adiou", "conversa"),
            Tipo::Desafixou => ("Desafixou", "conversa"),
            Tipo::Arquivou => ("Arquivou", "conversa"),
            Tipo::Descartou => ("Descartou", "rascunho"),
        };
        format!("{verbo} {n} {coisa}{}", if n == 1 { "" } else { "s" })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub tipo: Tipo,
    pub conversa: String,
    pub reivindicacao: Reivindicacao,
}

/// O aviso de desfazer: as entradas vivas, a validade e a posse do Ctrl+Z.
#[derive(Debug, Default)]
pub struct Aviso {
    vivas: Vec<Entrada>,
    expira_em: Option<i64>,
    atalho_tomado: bool,
    /// Entradas confirmadas (expiradas ou invalidadas): o `commit` de cada uma.
    pub confirmadas: Vec<Entrada>,
}

impl Aviso {
    /// `showThreadUndoNotice`: só entra quem ainda é o dono; renova a validade e toma o Ctrl+Z.
    pub fn mostrar(&mut self, posse: &Posse, entrada: Entrada, agora_ms: i64) {
        if !posse.atual(&entrada.reivindicacao) {
            return;
        }
        self.vivas.push(entrada);
        self.atalho_tomado = true;
        self.atualizar(posse);
        self.expira_em = Some(agora_ms + VALIDADE_MS);
    }

    /// `refreshNotice`: tira na hora as que perderam a posse.
    pub fn atualizar(&mut self, posse: &Posse) {
        let (vivas, velhas): (Vec<Entrada>, Vec<Entrada>) = self.vivas.drain(..).partition(|e| posse.atual(&e.reivindicacao));
        self.vivas = vivas;
        self.confirmadas.extend(velhas);
        if self.vivas.is_empty() {
            self.expira_em = None;
        }
    }

    fn grupo(&self) -> Vec<usize> {
        let Some(ultima) = self.vivas.last() else { return Vec::new() };
        (0..self.vivas.len()).rev().take_while(|&i| self.vivas[i].tipo == ultima.tipo).collect()
    }

    /// O texto do aviso, ou `None` sem nada para desfazer.
    pub fn texto(&self) -> Option<String> {
        let g = self.grupo();
        self.vivas.last().map(|u| u.tipo.resumo(g.len()))
    }

    /// Passados 5 s, tudo é confirmado e o aviso some.
    pub fn expirar(&mut self, posse: &mut Posse, agora_ms: i64) {
        if self.expira_em.is_some_and(|t| agora_ms >= t) {
            for e in self.vivas.drain(..) {
                posse.terminar(&e.reivindicacao);
                self.confirmadas.push(e);
            }
            self.expira_em = None;
        }
    }

    /// Desfaz o grupo mais recente: devolve as entradas a restaurar (só as que ainda são donas), tomando a posse
    /// antes, para um segundo Desfazer não restaurar o grupo duas vezes.
    pub fn desfazer(&mut self, posse: &mut Posse) -> Vec<Entrada> {
        let g = self.grupo();
        let mut grupo: Vec<Entrada> = Vec::new();
        for i in g {
            grupo.push(self.vivas.remove(i));
        }
        grupo.reverse();
        let atuais: Vec<Entrada> = grupo.into_iter().filter(|e| posse.atual(&e.reivindicacao)).collect();
        for e in &atuais {
            posse.terminar(&e.reivindicacao);
        }
        self.atualizar(posse);
        atuais
    }

    /// `threadUndoClaimsShortcut`.
    pub fn toma_o_atalho(&self) -> bool {
        self.atalho_tomado && !self.vivas.is_empty()
    }

    /// `releaseThreadUndoShortcut`: outra tecla ou edição devolve o Ctrl+Z ao campo.
    pub fn soltar_atalho(&mut self) {
        self.atalho_tomado = false;
    }
}

/// O anúncio depois de desfazer: só o que de fato voltou.
pub fn anuncio_desfeito(tipo: Tipo, desfeitas: usize) -> Option<String> {
    if desfeitas == 0 {
        return None;
    }
    let acao = match tipo {
        Tipo::Encerrou => "o encerramento",
        Tipo::Adiou => "o adiamento",
        Tipo::Desafixou => "a desafixação",
        Tipo::Arquivou => "o arquivamento",
        Tipo::Descartou => "o descarte",
    };
    let coisa = if tipo == Tipo::Descartou { "rascunho" } else { "conversa" };
    Some(format!("Desfez {acao} de {desfeitas} {coisa}{}", if desfeitas == 1 { "" } else { "s" }))
}
