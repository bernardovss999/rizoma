//! Perguntas do agente e respostas com anexos, como o T3 Code (`docs/user/question-attachments.md`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origens: `packages/client-runtime/src/state/pendingUserInput.ts` e `.test.ts` (resolver a resposta, alternar opções,
//! montar todas as respostas), `apps/web/src/pendingUserInput.ts` (progresso, resposta digitada que sobra) e
//! `packages/contracts/src/chatAttachment.ts` (limites: 100 anexos, imagem até 10 MB, imagens somando 80 MB, arquivo
//! até 50 MB). Aqui os anexos viajam como caminhos de arquivos do próprio computador na resposta, que é a próxima
//! mensagem da conversa (o Rizoma roda o CLI sem canal aberto: a pergunta vira a pergunta do `AskUserQuestion`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_ANEXOS: usize = 100;
pub const MAX_IMAGEM_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_IMAGENS_TOTAL_BYTES: u64 = 80 * 1024 * 1024;
pub const MAX_ARQUIVO_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opcao {
    pub label: String,
    #[serde(default)]
    pub description: String,
    /// Valor exato que o provedor espera; sem ele a opção é achada pelo rótulo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pergunta {
    pub id: String,
    #[serde(default)]
    pub header: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<Opcao>,
    #[serde(default)]
    pub multi_select: bool,
    /// `Some(false)`: só as opções oferecidas valem, e então não há anexos (como no T3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_custom_answer: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

impl Pergunta {
    pub fn aceita_resposta_livre(&self) -> bool {
        self.allow_custom_answer != Some(false)
    }

    /// Só uma pergunta que aceita resposta livre oferece anexos.
    pub fn aceita_anexos(&self) -> bool {
        self.aceita_resposta_livre()
    }
}

/// As perguntas de um `AskUserQuestion` do Claude (`{"questions":[{question, header, options:[{label, description}],
/// multiSelect}]}`). Perguntas sem texto são ignoradas; os ids saem `q1`, `q2`…
pub fn perguntas_do_claude(input: &Value) -> Vec<Pergunta> {
    let Some(lista) = input.get("questions").and_then(Value::as_array) else { return Vec::new() };
    let mut saida = Vec::new();
    for item in lista {
        let texto = item.get("question").and_then(Value::as_str).unwrap_or("").trim();
        if texto.is_empty() {
            continue;
        }
        let options = item
            .get("options")
            .and_then(Value::as_array)
            .map(|opcoes| {
                opcoes
                    .iter()
                    .filter_map(|o| {
                        let label = o.get("label").and_then(Value::as_str)?.trim();
                        (!label.is_empty()).then(|| Opcao {
                            label: label.to_owned(),
                            description: o.get("description").and_then(Value::as_str).unwrap_or("").trim().to_owned(),
                            value: None,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        saida.push(Pergunta {
            id: format!("q{}", saida.len() + 1),
            header: item.get("header").and_then(Value::as_str).unwrap_or("").trim().to_owned(),
            question: texto.to_owned(),
            options,
            multi_select: item.get("multiSelect").and_then(Value::as_bool).unwrap_or(false),
            ..Default::default()
        });
    }
    saida
}

/// O rascunho da resposta a uma pergunta. Cada pergunta guarda os próprios anexos ao navegar entre elas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rascunho {
    pub selecionadas: Vec<String>,
    pub personalizada: Option<String>,
    pub anexos: Vec<String>,
    /// Há envio de anexo em andamento ou com falha: a resposta ainda não pode seguir.
    pub anexos_bloqueados: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resposta {
    Texto(String),
    Opcoes(Vec<String>),
}

fn aparar(valor: Option<&str>) -> Option<String> {
    let v = valor?.trim();
    (!v.is_empty()).then(|| v.to_owned())
}

/// Valores exatos de opções com `value`; o rótulo só vale para opção sem `value`.
fn resolver_opcao(p: &Pergunta, valor: &str) -> Option<String> {
    if p.options.iter().any(|o| o.value.as_deref() == Some(valor)) {
        return Some(valor.to_owned());
    }
    let rotulo = valor.trim();
    (!rotulo.is_empty() && p.options.iter().any(|o| o.value.is_none() && o.label.trim() == rotulo)).then(|| rotulo.to_owned())
}

/// As seleções do rascunho que nomeiam uma opção oferecida, sem repetir, na ordem da seleção.
pub fn normalizar_selecao(p: &Pergunta, valores: &[String]) -> Vec<String> {
    let mut saida: Vec<String> = Vec::new();
    for v in valores {
        if let Some(r) = resolver_opcao(p, v)
            && !saida.contains(&r)
        {
            saida.push(r);
        }
    }
    saida
}

/// A resposta a enviar para uma pergunta, ou `None` enquanto não foi respondida.
pub fn resolver(p: &Pergunta, rascunho: Option<&Rascunho>) -> Option<Resposta> {
    if rascunho.is_some_and(|r| r.anexos_bloqueados) {
        return None;
    }
    let anexos = rascunho.map_or(0, |r| r.anexos.len());
    let custom_bruto = rascunho.and_then(|r| r.personalizada.as_deref());
    let personalizada = if !p.aceita_resposta_livre() {
        None
    } else if p.initial_answer.is_some() {
        custom_bruto.map(str::to_owned)
    } else {
        aparar(custom_bruto)
    };
    if let Some(c) = &personalizada
        && !c.is_empty()
    {
        return Some(Resposta::Texto(c.clone()));
    }
    if p.required == Some(false) && p.options.is_empty() {
        return Some(Resposta::Texto(String::new()));
    }
    let selecionadas = normalizar_selecao(p, rascunho.map_or(&[][..], |r| r.selecionadas.as_slice()));
    let so_anexos = || (p.aceita_resposta_livre() && anexos > 0).then(|| Resposta::Texto(String::new()));
    if p.multi_select {
        if !selecionadas.is_empty() {
            return Some(Resposta::Opcoes(selecionadas));
        }
        return personalizada.map(Resposta::Texto).or_else(so_anexos);
    }
    selecionadas.into_iter().next().map(Resposta::Texto).or(personalizada.map(Resposta::Texto)).or_else(so_anexos)
}

/// Digitar uma resposta livre solta as opções escolhidas (a menos que a pergunta traga resposta inicial).
pub fn definir_personalizada(p: &Pergunta, rascunho: &Rascunho, texto: &str) -> Rascunho {
    if !p.aceita_resposta_livre() {
        return rascunho.clone();
    }
    let selecionadas = if p.initial_answer.is_some() || !texto.trim().is_empty() { Vec::new() } else { normalizar_selecao(p, &rascunho.selecionadas) };
    Rascunho { selecionadas, personalizada: Some(texto.to_owned()), ..rascunho.clone() }
}

/// A opção está marcada (uma resposta livre digitada apaga a marca).
pub fn opcao_marcada(p: &Pergunta, rascunho: Option<&Rascunho>, valor: &str) -> bool {
    if p.aceita_resposta_livre() && aparar(rascunho.and_then(|r| r.personalizada.as_deref())).is_some() {
        return false;
    }
    resolver_opcao(p, valor).is_some_and(|r| normalizar_selecao(p, rascunho.map_or(&[][..], |r| r.selecionadas.as_slice())).contains(&r))
}

/// Marca ou desmarca uma opção oferecida; opção desconhecida deixa o rascunho como está.
pub fn alternar_opcao(p: &Pergunta, rascunho: &Rascunho, valor: &str) -> Rascunho {
    let Some(r) = resolver_opcao(p, valor) else { return rascunho.clone() };
    let selecionadas = if p.multi_select {
        let mut atuais = normalizar_selecao(p, &rascunho.selecionadas);
        if let Some(pos) = atuais.iter().position(|v| *v == r) {
            atuais.remove(pos);
        } else {
            atuais.push(r);
        }
        atuais
    } else {
        vec![r]
    };
    Rascunho { selecionadas, personalizada: Some(String::new()), ..rascunho.clone() }
}

/// Todas as respostas por id, ou `None` enquanto alguma pergunta está sem resposta.
pub fn montar_respostas(perguntas: &[Pergunta], rascunhos: &[(String, Rascunho)]) -> Option<Vec<(String, Resposta)>> {
    perguntas
        .iter()
        .map(|p| resolver(p, rascunhos.iter().find(|(id, _)| *id == p.id).map(|(_, r)| r)).map(|r| (p.id.clone(), r)))
        .collect()
}

/// Resposta digitada que a navegação deixou sobrar vai para o fim do rascunho da mensagem (`carryDisplacedCustomAnswerIntoPrompt`).
pub fn levar_resposta_para_o_rascunho(rascunho_da_mensagem: &str, resposta: Option<&str>) -> String {
    let sobra = resposta.map_or("", str::trim);
    if sobra.is_empty() {
        return rascunho_da_mensagem.to_owned();
    }
    if rascunho_da_mensagem.trim().is_empty() {
        return sobra.to_owned();
    }
    format!("{}\n\n{sobra}", rascunho_da_mensagem.trim_end())
}

/// Quantas perguntas já têm resposta e se dá para seguir (`derivePendingUserInputProgress`).
pub fn progresso(perguntas: &[Pergunta], rascunhos: &[(String, Rascunho)]) -> (usize, bool) {
    let respondidas = perguntas.iter().filter(|p| resolver(p, rascunhos.iter().find(|(id, _)| *id == p.id).map(|(_, r)| r)).is_some()).count();
    (respondidas, respondidas == perguntas.len())
}

pub fn eh_imagem(caminho: &str) -> bool {
    let minusculo = caminho.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|e| minusculo.ends_with(e))
}

/// Confere os limites do conjunto de respostas: `(caminho, bytes)` de todos os anexos.
pub fn validar_anexos(anexos: &[(String, u64)]) -> Result<(), String> {
    if anexos.len() > MAX_ANEXOS {
        return Err(format!("São no máximo {MAX_ANEXOS} anexos nas respostas."));
    }
    let mut imagens_total = 0;
    for (caminho, bytes) in anexos {
        let nome = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho);
        if eh_imagem(caminho) {
            if *bytes > MAX_IMAGEM_BYTES {
                return Err(format!("A imagem {nome} passa de 10 MB."));
            }
            imagens_total += bytes;
        } else if *bytes > MAX_ARQUIVO_BYTES {
            return Err(format!("O arquivo {nome} passa de 50 MB."));
        }
    }
    if imagens_total > MAX_IMAGENS_TOTAL_BYTES {
        return Err("As imagens passam de 80 MB no total.".into());
    }
    Ok(())
}

/// A mensagem enviada ao agente com as respostas: o que ele perguntou, o que a pessoa respondeu e os caminhos dos
/// anexos de cada pergunta (o agente os abre com as ferramentas dele).
pub fn texto_da_resposta(perguntas: &[Pergunta], respostas: &[(String, Resposta)], rascunhos: &[(String, Rascunho)]) -> String {
    let mut saida = String::from("Respostas às suas perguntas:");
    for (n, p) in perguntas.iter().enumerate() {
        let Some((_, resposta)) = respostas.iter().find(|(id, _)| *id == p.id) else { continue };
        let titulo = if p.header.is_empty() { p.question.clone() } else { format!("{}: {}", p.header, p.question) };
        saida.push_str(&format!("\n\n{}. {titulo}\n", n + 1));
        match resposta {
            Resposta::Texto(t) if t.is_empty() => saida.push_str("Resposta: (só anexos)"),
            Resposta::Texto(t) => saida.push_str(&format!("Resposta: {t}")),
            Resposta::Opcoes(v) => saida.push_str(&format!("Resposta: {}", v.join("; "))),
        }
        let anexos = rascunhos.iter().find(|(id, _)| *id == p.id).map(|(_, r)| r.anexos.as_slice()).unwrap_or(&[]);
        if p.aceita_anexos() && !anexos.is_empty() {
            saida.push_str("\nAnexos (abra os arquivos pelos caminhos):");
            for a in anexos {
                saida.push_str(&format!("\n- {a}"));
            }
        }
    }
    saida
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(label: &str, value: Option<&str>) -> Opcao {
        Opcao { label: label.into(), description: String::new(), value: value.map(Into::into) }
    }

    fn pergunta(id: &str, opcoes: Vec<Opcao>) -> Pergunta {
        Pergunta { id: id.into(), header: "H".into(), question: format!("Pergunta {id}?"), options: opcoes, ..Default::default() }
    }

    fn rasc(sel: &[&str], custom: Option<&str>) -> Rascunho {
        Rascunho { selecionadas: sel.iter().map(|s| s.to_string()).collect(), personalizada: custom.map(Into::into), ..Default::default() }
    }

    fn texto(s: &str) -> Option<Resposta> {
        Some(Resposta::Texto(s.into()))
    }

    #[test]
    fn texto_exato_do_editor_e_resposta_limpa_de_proposito() {
        let mut p = pergunta("q", vec![]);
        p.initial_answer = Some("padrão".into());
        assert_eq!(resolver(&p, Some(&rasc(&[], Some("  espaços  ")))), texto("  espaços  "));
        assert_eq!(resolver(&p, Some(&rasc(&[], Some("")))), texto(""), "apagar de propósito conta como respondida");
        assert_eq!(resolver(&p, None), None);
    }

    #[test]
    fn resposta_livre_vence_a_opcao_marcada() {
        let p = pergunta("q", vec![op("A", None), op("B", None)]);
        assert_eq!(resolver(&p, Some(&rasc(&["A"], Some("  outra coisa ")))), texto("outra coisa"));
        assert_eq!(resolver(&p, Some(&rasc(&["A"], None))), texto("A"));
        assert!(!opcao_marcada(&p, Some(&rasc(&["A"], Some("x"))), "A"), "digitar apaga a marca");
        assert!(opcao_marcada(&p, Some(&rasc(&["A"], None)), "A"));
    }

    #[test]
    fn so_aceita_o_que_foi_oferecido_quando_a_pergunta_nao_aceita_texto() {
        let mut p = pergunta("q", vec![op("A", None)]);
        p.allow_custom_answer = Some(false);
        assert_eq!(resolver(&p, Some(&rasc(&[], Some("livre")))), None);
        assert_eq!(resolver(&p, Some(&rasc(&["A"], Some("livre")))), texto("A"));
        let mut com_anexo = rasc(&[], None);
        com_anexo.anexos.push("C:/a.png".into());
        assert_eq!(resolver(&p, Some(&com_anexo)), None, "sem resposta livre, anexo sozinho não responde");
        assert!(!p.aceita_anexos(), "pergunta só de opções não oferece anexos");
        assert_eq!(definir_personalizada(&p, &rasc(&["A"], None), "x"), rasc(&["A"], None));
    }

    #[test]
    fn opcao_com_valor_exige_o_valor_e_sem_valor_casa_pelo_rotulo() {
        let p = pergunta("q", vec![op("Rápido", Some("fast")), op("Lento", None)]);
        assert_eq!(resolver(&p, Some(&rasc(&["Rápido"], None))), None, "rótulo não vale quando a opção tem valor");
        assert_eq!(resolver(&p, Some(&rasc(&["fast"], None))), texto("fast"));
        assert_eq!(resolver(&p, Some(&rasc(&["  Lento "], None))), texto("Lento"));
        assert_eq!(resolver(&p, Some(&rasc(&["desconhecida"], None))), None);
    }

    #[test]
    fn pergunta_opcional_so_de_texto_pode_ficar_em_branco() {
        let mut p = pergunta("q", vec![]);
        p.required = Some(false);
        assert_eq!(resolver(&p, None), texto(""));
    }

    #[test]
    fn anexo_sozinho_responde_e_mantem_a_opcao_marcada() {
        let p = pergunta("q", vec![op("A", None)]);
        let mut r = rasc(&[], None);
        assert_eq!(resolver(&p, Some(&r)), None);
        r.anexos.push("C:/nota.pdf".into());
        assert_eq!(resolver(&p, Some(&r)), texto(""), "só o anexo basta");
        r.selecionadas.push("A".into());
        assert_eq!(resolver(&p, Some(&r)), texto("A"), "a opção marcada continua valendo com anexo");
        r.anexos_bloqueados = true;
        assert_eq!(resolver(&p, Some(&r)), None, "envio em andamento ou com falha bloqueia");
    }

    #[test]
    fn alternar_opcoes_uma_ou_varias_e_desconhecida_nao_muda() {
        let mut p = pergunta("q", vec![op("A", None), op("B", None)]);
        let r = alternar_opcao(&p, &Rascunho::default(), "A");
        assert_eq!(r.selecionadas, vec!["A"]);
        assert_eq!(alternar_opcao(&p, &r, "B").selecionadas, vec!["B"], "única: troca");
        assert_eq!(alternar_opcao(&p, &r, "Z"), r, "desconhecida: igual");
        p.multi_select = true;
        let r = alternar_opcao(&p, &alternar_opcao(&p, &Rascunho::default(), "A"), "B");
        assert_eq!(resolver(&p, Some(&r)), Some(Resposta::Opcoes(vec!["A".into(), "B".into()])));
        let r = alternar_opcao(&p, &r, "A");
        assert_eq!(r.selecionadas, vec!["B"], "desmarca só a escolhida");
        let r = alternar_opcao(&p, &r, "B");
        assert_eq!(resolver(&p, Some(&r)), None, "sem nenhuma opção marcada volta a não responder");
    }

    #[test]
    fn digitar_solta_as_opcoes_marcadas() {
        let p = pergunta("q", vec![op("A", None)]);
        let r = definir_personalizada(&p, &rasc(&["A"], None), "meu texto");
        assert!(r.selecionadas.is_empty());
        let r = definir_personalizada(&p, &rasc(&["A"], None), "   ");
        assert_eq!(r.selecionadas, vec!["A"], "só espaços não solta a opção");
    }

    #[test]
    fn monta_todas_as_respostas_ou_nada() {
        let ps = vec![pergunta("a", vec![op("X", None)]), pergunta("b", vec![])];
        let so_a = vec![("a".to_string(), rasc(&["X"], None))];
        assert_eq!(montar_respostas(&ps, &so_a), None);
        assert_eq!(progresso(&ps, &so_a), (1, false));
        let todos = vec![("a".to_string(), rasc(&["X"], None)), ("b".to_string(), rasc(&[], Some("livre")))];
        assert_eq!(montar_respostas(&ps, &todos), Some(vec![("a".into(), Resposta::Texto("X".into())), ("b".into(), Resposta::Texto("livre".into()))]));
        assert_eq!(progresso(&ps, &todos), (2, true));
    }

    #[test]
    fn resposta_que_sobra_vai_para_o_fim_do_rascunho() {
        assert_eq!(levar_resposta_para_o_rascunho("meu rascunho", None), "meu rascunho");
        assert_eq!(levar_resposta_para_o_rascunho("  ", Some(" resposta ")), "resposta");
        assert_eq!(levar_resposta_para_o_rascunho("rascunho  \n", Some("resposta")), "rascunho\n\nresposta");
    }

    #[test]
    fn limites_de_anexos_do_t3() {
        let mb = 1024 * 1024;
        assert!(validar_anexos(&[("a.png".into(), 10 * mb), ("b.pdf".into(), 50 * mb)]).is_ok());
        assert!(validar_anexos(&[("a.png".into(), 10 * mb + 1)]).unwrap_err().contains("10 MB"));
        assert!(validar_anexos(&[("b.pdf".into(), 50 * mb + 1)]).unwrap_err().contains("50 MB"));
        let nove: Vec<_> = (0..9).map(|i| (format!("{i}.jpg"), 9 * mb)).collect();
        assert!(validar_anexos(&nove).unwrap_err().contains("80 MB"), "81 MB de imagens");
        let cem: Vec<_> = (0..100).map(|i| (format!("{i}.txt"), 1)).collect();
        assert!(validar_anexos(&cem).is_ok());
        let cento_e_um: Vec<_> = (0..101).map(|i| (format!("{i}.txt"), 1)).collect();
        assert!(validar_anexos(&cento_e_um).unwrap_err().contains("100"));
    }

    #[test]
    fn perguntas_do_ask_user_question_do_claude() {
        let input = serde_json::json!({"questions":[
            {"question":"Qual banco?","header":"Banco","multiSelect":false,"options":[{"label":"SQLite","description":"local"},{"label":"Postgres","description":"servidor"}]},
            {"question":"  ","header":"vazia","options":[]},
            {"question":"Cores?","multiSelect":true,"options":[{"label":"Azul"}]}
        ]});
        let ps = perguntas_do_claude(&input);
        assert_eq!(ps.len(), 2);
        assert_eq!((ps[0].id.as_str(), ps[0].header.as_str(), ps[0].options.len()), ("q1", "Banco", 2));
        assert_eq!(ps[0].options[1].description, "servidor");
        assert!(ps[1].multi_select && ps[1].id == "q2");
        assert!(perguntas_do_claude(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn texto_da_resposta_leva_os_anexos_de_cada_pergunta() {
        let mut a = pergunta("q1", vec![op("SQLite", None)]);
        a.header = "Banco".into();
        let mut b = pergunta("q2", vec![op("X", None)]);
        b.allow_custom_answer = Some(false);
        let mut ra = rasc(&["SQLite"], None);
        ra.anexos = vec!["C:/p/esquema.png".into(), "C:/p/notas.txt".into()];
        let mut rb = rasc(&["X"], None);
        rb.anexos = vec!["C:/ignorado.png".into()];
        let rs = vec![("q1".to_string(), ra), ("q2".to_string(), rb)];
        let ps = vec![a, b];
        let respostas = montar_respostas(&ps, &rs).unwrap();
        let t = texto_da_resposta(&ps, &respostas, &rs);
        assert!(t.starts_with("Respostas às suas perguntas:"));
        assert!(t.contains("1. Banco: Pergunta q1?\nResposta: SQLite\nAnexos (abra os arquivos pelos caminhos):\n- C:/p/esquema.png\n- C:/p/notas.txt"));
        assert!(t.contains("2. H: Pergunta q2?\nResposta: X"));
        assert!(!t.contains("ignorado.png"), "pergunta só de opções não leva anexo");
        let so_anexo = vec![("q1".to_string(), Rascunho { anexos: vec!["C:/a.png".into()], ..Default::default() })];
        let rr = montar_respostas(&ps[..1], &so_anexo).unwrap();
        assert!(texto_da_resposta(&ps[..1], &rr, &so_anexo).contains("Resposta: (só anexos)"));
    }
}
