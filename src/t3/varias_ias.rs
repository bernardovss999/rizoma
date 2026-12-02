//! "Várias IAs": 2 ou 3 agentes no MESMO chat (v0.2.7). O pedido vai para uma IA (a primeira, ou a de um `@Nome`
//! no começo); quando ela termina, o Rizoma entrega a resposta à próxima IA (uma de cada vez, nunca em paralelo, para
//! duas não editarem o mesmo arquivo), que responde ou diz `[sem acréscimo]`. A cadeia tem um limite de passagens.
//! As conversas antigas em grupo (uma por agente, `Thread::group`) continuam abrindo com as abas.
//!
//! Adaptado do t3code (relações entre threads e trabalho paralelo: `apps/web/src/components/chat/
//! ThreadRelationshipsControl.tsx`, `ThreadLineageWorkflowRow.tsx`), Copyright (c) 2026 T3 Tools Inc., MIT.
//! No Rizoma tudo roda dentro do app (cada conversa no executor local de turnos), sem servidor.

pub const MAX: usize = 3;

/// Liga ou desliga um destino na escolha, com no máximo `MAX`. Devolve se mudou.
pub fn toggle(selected: &mut Vec<String>, label: &str) -> bool {
    if let Some(at) = selected.iter().position(|s| s == label) {
        selected.remove(at);
        return true;
    }
    if selected.len() >= MAX {
        return false;
    }
    selected.push(label.to_owned());
    true
}

/// Só vale com dois ou mais destinos ainda instalados, na ordem escolhida.
pub fn targets(selected: &[String], available: &[String]) -> Vec<String> {
    let list: Vec<String> = selected.iter().filter(|s| available.contains(s)).take(MAX).cloned().collect();
    if list.len() >= 2 { list } else { Vec::new() }
}

/// As conversas do grupo, na ordem em que foram criadas.
pub fn members<T>(threads: &[T], group: &str, group_of: impl Fn(&T) -> &str) -> Vec<usize> {
    if group.is_empty() {
        return Vec::new();
    }
    threads.iter().enumerate().filter(|(_, t)| group_of(t) == group).map(|(i, _)| i).collect()
}

/// O rótulo do botão no compositor (v0.2.2: "Várias IAs · 3", como no vídeo).
pub fn button_label(selected: usize) -> String {
    if selected >= 2 { format!("Várias IAs · {selected}") } else { "Várias IAs".into() }
}

pub fn new_group(nanos: u128) -> String {
    format!("g{nanos}")
}

/// Quantas vezes o Rizoma passa a vez de uma IA para outra, sozinho, por pedido da pessoa.
pub const MAX_PASSAGENS: usize = 4;

/// A resposta que encerra a cadeia: a IA não tem nada a acrescentar. Não aparece na conversa como fala.
pub const SEM_ACRESCIMO: &str = "[sem acréscimo]";

/// O estado da cadeia de passagens de um pedido (só em memória: reiniciar o app encerra a cadeia).
#[derive(Clone, Debug, PartialEq)]
pub struct Cadeia {
    /// O pedido da pessoa como foi para a primeira IA (com os anexos já em texto).
    pub pedido: String,
    pub images: Vec<String>,
    /// Passagens ainda permitidas.
    pub restantes: usize,
    /// O turno que acabou de terminar foi uma passagem (só nele `[sem acréscimo]` encerra sem mostrar).
    pub em_passagem: bool,
}

impl Cadeia {
    pub fn nova(pedido: String, images: Vec<String>) -> Self {
        Self { pedido, images, restantes: MAX_PASSAGENS, em_passagem: false }
    }
}

/// Por que a cadeia parou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fim {
    SemAcrescimo,
    Limite,
    Falhou,
    Vazio,
    SemOutros,
}

impl Fim {
    /// A linha curta que o chat mostra (`None` quando o erro já está na própria resposta).
    pub fn nota(self) -> Option<&'static str> {
        match self {
            Self::SemAcrescimo | Self::Vazio => Some("As IAs terminaram."),
            Self::Limite => Some("Limite de passagens entre IAs atingido."),
            Self::Falhou | Self::SemOutros => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Passo {
    /// Entregar a resposta a este participante.
    Passar(String),
    Encerrar(Fim),
}

/// A resposta é o aviso de "sem acréscimo" (tolera crase, negrito, ponto final e maiúsculas).
pub fn e_sem_acrescimo(resposta: &str) -> bool {
    resposta.trim().trim_matches(|c: char| c == '`' || c == '*' || c == '.' || c.is_whitespace()).to_lowercase() == SEM_ACRESCIMO
}

/// A vez depois de `quem` falar: o próximo da lista, em círculo (nunca o próprio).
pub fn proximo(participantes: &[String], quem: &str) -> Option<String> {
    let at = participantes.iter().position(|p| p == quem)?;
    let next = &participantes[(at + 1) % participantes.len()];
    (next != quem).then(|| next.clone())
}

/// Decide o que fazer quando `quem` termina um turno com `resposta`. Gasta uma passagem quando passa a vez.
pub fn decidir(cadeia: &mut Cadeia, participantes: &[String], quem: &str, resposta: &str, ok: bool) -> Passo {
    if !ok {
        return Passo::Encerrar(Fim::Falhou);
    }
    if resposta.trim().is_empty() {
        return Passo::Encerrar(Fim::Vazio);
    }
    if cadeia.em_passagem && e_sem_acrescimo(resposta) {
        return Passo::Encerrar(Fim::SemAcrescimo);
    }
    if cadeia.restantes == 0 {
        return Passo::Encerrar(Fim::Limite);
    }
    let Some(para) = proximo(participantes, quem) else { return Passo::Encerrar(Fim::SemOutros) };
    cadeia.restantes -= 1;
    cadeia.em_passagem = true;
    Passo::Passar(para)
}

/// `@Codex` no começo do pedido escolhe a IA que responde primeiro (nome completo, sem espaços, ou a primeira palavra).
pub fn direcionar(participantes: &[String], texto: &str) -> Option<String> {
    let resto = texto.trim_start().strip_prefix('@')?;
    let digitado: String = resto.chars().take_while(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let digitado = digitado.trim_end_matches([',', ':', ';']);
    if digitado.is_empty() {
        return None;
    }
    participantes.iter().find(|p| {
        let nome = p.to_lowercase();
        nome.replace(' ', "") == digitado || nome.split_whitespace().next() == Some(digitado)
    }).cloned()
}

/// As respostas das outras IAs que `para` ainda não viu: de trás para frente, até a última fala dele ou o pedido.
pub fn respostas_novas(messages: &[crate::threads::Message], para: &str) -> Vec<(String, String)> {
    use crate::threads::Role;
    let mut novas = Vec::new();
    for m in messages.iter().rev() {
        match m.role {
            Role::User => break,
            Role::Agent if m.author == para => break,
            Role::Agent if !m.text.trim().is_empty() && m.ok == Some(true) => novas.push((m.author.clone(), m.text.trim().to_owned())),
            _ => {}
        }
    }
    novas.reverse();
    novas
}

/// A frase que situa a IA no chat (vai antes do primeiro pedido que ela recebe).
pub fn cabecalho(participantes: &[String], eu: &str) -> String {
    let outras: Vec<&str> = participantes.iter().map(String::as_str).filter(|p| *p != eu).collect();
    format!("[Chat com várias IAs. Você é {eu}; as outras são {}. Quando você terminar, a sua resposta é entregue a elas.]", outras.join(", "))
}

/// O que a IA que recebe a vez lê: o pedido, o que as outras entregaram e a regra de só falar se tiver o que somar.
pub fn prompt_de_passagem(participantes: &[String], para: &str, pedido: &str, respostas: &[(String, String)]) -> String {
    let mut texto = format!("{}\n\nPedido da pessoa:\n{}\n", cabecalho(participantes, para), pedido.trim());
    for (quem, resposta) in respostas {
        texto.push_str(&format!("\n[{quem} respondeu]:\n{resposta}\n"));
    }
    texto.push_str(&format!(
        "\nResponda só se tiver algo a acrescentar (continuar o trabalho, corrigir ou completar). Se não tiver nada a acrescentar, responda exatamente `{SEM_ACRESCIMO}`, sem mais nada."
    ));
    texto
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escolhe_no_maximo_tres_e_desliga_no_segundo_clique() {
        let mut s = Vec::new();
        for label in ["Claude Code", "Codex CLI", "Grok CLI", "OpenCode CLI"] {
            toggle(&mut s, label);
        }
        assert_eq!(s, ["Claude Code", "Codex CLI", "Grok CLI"]);
        assert!(toggle(&mut s, "Codex CLI"));
        assert_eq!(s, ["Claude Code", "Grok CLI"]);
    }

    #[test]
    fn so_vale_com_dois_destinos_instalados() {
        let available = vec!["Claude Code".to_string(), "Codex CLI".to_string()];
        assert!(targets(&["Claude Code".into()], &available).is_empty());
        assert!(targets(&["Claude Code".into(), "Sumiu".into()], &available).is_empty());
        assert_eq!(targets(&["Codex CLI".into(), "Claude Code".into()], &available), ["Codex CLI", "Claude Code"]);
    }

    #[test]
    fn membros_do_grupo_em_ordem() {
        let threads = ["g1", "", "g1", "g2"];
        assert_eq!(members(&threads, "g1", |t| t), vec![0, 2]);
        assert!(members(&threads, "", |t| t).is_empty());
        assert_eq!(button_label(0), "Várias IAs");
        // v0.2.2: o rótulo do vídeo ("Várias IAs · 3").
        assert_eq!(button_label(3), "Várias IAs · 3");
    }

    fn nomes(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    /// Executor simulado: cada IA responde pelo roteiro; devolve quem falou, na ordem, e como a cadeia terminou.
    fn simular(participantes: &[String], primeiro: &str, mut responde: impl FnMut(&str, usize) -> (String, bool)) -> (Vec<String>, Fim) {
        let mut cadeia = Cadeia::nova("pedido".into(), Vec::new());
        let (mut quem, mut falas) = (primeiro.to_owned(), Vec::new());
        loop {
            let (texto, ok) = responde(&quem, falas.len());
            falas.push(quem.clone());
            match decidir(&mut cadeia, participantes, &quem, &texto, ok) {
                Passo::Passar(para) => quem = para,
                Passo::Encerrar(fim) => return (falas, fim),
            }
        }
    }

    #[test]
    fn passa_a_vez_em_ordem_e_em_circulo() {
        let p = nomes(&["A", "B", "C"]);
        assert_eq!(proximo(&p, "A").as_deref(), Some("B"));
        assert_eq!(proximo(&p, "C").as_deref(), Some("A"));
        assert_eq!(proximo(&p, "Sumiu"), None);
        let (falas, fim) = simular(&p, "A", |_, _| ("tenho algo".into(), true));
        assert_eq!(falas, ["A", "B", "C", "A", "B"], "o pedido mais 4 passagens");
        assert_eq!(fim, Fim::Limite);
    }

    #[test]
    fn limite_de_passagens_para_o_pingue_pongue() {
        let p = nomes(&["A", "B"]);
        let (falas, fim) = simular(&p, "A", |_, _| ("obrigado!".into(), true));
        assert_eq!(falas.len(), 1 + MAX_PASSAGENS);
        assert_eq!(fim, Fim::Limite);
        assert_eq!(fim.nota(), Some("Limite de passagens entre IAs atingido."));
    }

    #[test]
    fn sem_acrescimo_encerra_a_cadeia() {
        let p = nomes(&["A", "B"]);
        let (falas, fim) = simular(&p, "A", |quem, _| if quem == "B" { ("`[Sem acréscimo]`.".into(), true) } else { ("feito".into(), true) });
        assert_eq!(falas, ["A", "B"]);
        assert_eq!(fim, Fim::SemAcrescimo);
        assert_eq!(fim.nota(), Some("As IAs terminaram."));
    }

    #[test]
    fn sem_acrescimo_na_primeira_resposta_e_fala_normal() {
        // Só uma passagem pode dizer "sem acréscimo": a resposta direta ao pedido da pessoa segue a cadeia.
        let p = nomes(&["A", "B"]);
        let mut c = Cadeia::nova("x".into(), Vec::new());
        assert_eq!(decidir(&mut c, &p, "A", SEM_ACRESCIMO, true), Passo::Passar("B".into()));
    }

    #[test]
    fn erro_ou_resposta_vazia_nao_passa_a_vez() {
        let p = nomes(&["A", "B"]);
        let mut c = Cadeia::nova("x".into(), Vec::new());
        assert_eq!(decidir(&mut c, &p, "A", "Erro: caiu", false), Passo::Encerrar(Fim::Falhou));
        assert_eq!(decidir(&mut c, &p, "A", "  \n", true), Passo::Encerrar(Fim::Vazio));
        assert_eq!(c.restantes, MAX_PASSAGENS, "nada foi gasto");
        assert_eq!(Fim::Falhou.nota(), None);
    }

    #[test]
    fn nao_repassa_a_si_mesma() {
        let mut c = Cadeia::nova("x".into(), Vec::new());
        assert_eq!(decidir(&mut c, &nomes(&["A"]), "A", "oi", true), Passo::Encerrar(Fim::SemOutros));
        assert_eq!(proximo(&nomes(&["A"]), "A"), None);
    }

    #[test]
    fn arroba_direciona_para_a_outra_ia() {
        let p = nomes(&["Claude Code", "Codex CLI"]);
        assert_eq!(direcionar(&p, "@Codex revise isto").as_deref(), Some("Codex CLI"));
        assert_eq!(direcionar(&p, "  @codexcli, revise").as_deref(), Some("Codex CLI"));
        assert_eq!(direcionar(&p, "@claude faça").as_deref(), Some("Claude Code"));
        assert_eq!(direcionar(&p, "@arquivo.rs veja"), None);
        assert_eq!(direcionar(&p, "sem arroba @codex"), None);
    }

    #[test]
    fn a_passagem_leva_pedido_resposta_e_a_regra_de_encerrar() {
        use crate::threads::{Message, Role};
        let agente = |autor: &str, texto: &str| Message { role: Role::Agent, author: autor.into(), text: texto.into(), ok: Some(true), ..Default::default() };
        let msgs = vec![
            Message { role: Role::User, text: "velho".into(), ..Default::default() },
            agente("A", "antiga"),
            Message { role: Role::User, text: "novo".into(), ..Default::default() },
            agente("A", "primeira"),
            agente("B", "segunda"),
            agente("A", "terceira"),
        ];
        // C não falou desde o pedido: vê as três; B vê só o que veio depois da fala dele.
        assert_eq!(respostas_novas(&msgs, "C").len(), 3);
        assert_eq!(respostas_novas(&msgs, "B"), [("A".to_owned(), "terceira".to_owned())]);
        let p = nomes(&["A", "B"]);
        let texto = prompt_de_passagem(&p, "B", "faça X", &[("A".into(), "fiz X".into())]);
        assert!(texto.contains("Você é B") && texto.contains("faça X") && texto.contains("[A respondeu]:\nfiz X"), "{texto}");
        assert!(texto.contains(SEM_ACRESCIMO));
    }
}
