//! Lista de PRs depois de uma ação que muda o estado (fechar, reabrir, mesclar).
//! Origem: pullRequestList.logic.ts `pullRequestListAnsweredEmpty` (T3 #29438): fechar o último PR aberto
//! tira ele da lista de abertos, em vez de a lista ficar parada no estado antigo.
use super::pr_lista::{Entrada, EstadoLista};

/// Estado que o PR passa a ter depois de `gh pr close|reopen|merge N` dar certo; `None` se a ação não muda o estado.
pub fn estado_apos(args: &[String]) -> Option<(u64, EstadoLista)> {
    let (sub, num) = match args {
        [pr, sub, num, ..] if pr == "pr" => (sub.as_str(), num.parse::<u64>().ok()?),
        _ => return None,
    };
    let novo = match sub {
        "close" => EstadoLista::Closed,
        "reopen" => EstadoLista::Open,
        "merge" => EstadoLista::Merged,
        _ => return None,
    };
    Some((num, novo))
}

/// Aplica na lista local o efeito da ação que deu certo. Devolve `true` se alguma linha mudou.
pub fn aplicar_acao(lista: &mut [Entrada], args: &[String]) -> bool {
    let Some((num, novo)) = estado_apos(args) else { return false };
    let mut mudou = false;
    for e in lista.iter_mut().filter(|e| e.numero == num && e.estado != novo) {
        e.estado = novo;
        mudou = true;
    }
    mudou
}

/// `pullRequestListAnsweredEmpty`: a lista respondeu vazia (sem linhas, sem carregar e sem erro geral).
/// Erros de um projeto só não contam: a lista vazia ainda é "nenhum PR".
pub fn respondeu_vazia(linhas: usize, carregando: bool, erro_geral: bool) -> bool {
    linhas == 0 && !carregando && !erro_geral
}
