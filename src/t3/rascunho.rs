//! Lógica do compositor que o t3code documenta em `docs/user/composer.md`, sem interface:
//! - **colar texto grande**: 32 KiB ou mais viram um arquivo anexado em vez de entrar no campo, para não encher o
//!   contexto do modelo; o limite de uma mensagem é de 120.000 caracteres;
//! - **lembrar o prompt enviado**: seta para cima num compositor vazio traz o último prompt, de novo vai mais atrás,
//!   seta para baixo volta; passar do mais novo limpa o campo;
//! - **guardar rascunho** (stash, `Ctrl+S`): guarda o texto para depois e restaura num compositor vazio.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde::{Deserialize, Serialize};

/// O maior texto de uma mensagem, em caracteres.
pub const MAX_MESSAGE_CHARS: usize = 120_000;
/// A partir deste tamanho (em bytes) um trecho colado vira anexo.
pub const PASTE_ATTACH_BYTES: usize = 32 * 1024;

/// O trecho que entrou no campo entre dois quadros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insertion {
    /// Posições em bytes de `after`.
    pub start: usize,
    pub end: usize,
}

/// Compara o texto antes e depois e acha o trecho inserido (prefixo e sufixo comuns). `None` se nada foi acrescentado.
pub fn insertion(before: &str, after: &str) -> Option<Insertion> {
    if after.len() <= before.len() {
        return None;
    }
    let mut start = before.bytes().zip(after.bytes()).take_while(|(a, b)| a == b).count();
    while !after.is_char_boundary(start) {
        start -= 1;
    }
    let tail_max = before.len().saturating_sub(start);
    let mut suffix = before.bytes().rev().zip(after.bytes().rev()).take(tail_max).take_while(|(a, b)| a == b).count();
    let mut end = after.len() - suffix;
    while !after.is_char_boundary(end) && suffix > 0 {
        suffix -= 1;
        end = after.len() - suffix;
    }
    (end > start).then_some(Insertion { start, end })
}

/// O que fazer com o que foi colado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paste {
    /// Fica no campo.
    Inline,
    /// Vira anexo: o trecho (posições em bytes de `after`).
    Attach(Insertion),
}

/// Decide se o trecho inserido entre `before` e `after` vira anexo: 32 KiB ou mais, ou qualquer trecho que faria o
/// texto passar do limite de 120.000 caracteres.
pub fn decide_paste(before: &str, after: &str) -> Paste {
    let Some(ins) = insertion(before, after) else { return Paste::Inline };
    let big = ins.end - ins.start >= PASTE_ATTACH_BYTES;
    let over = after.chars().count() > MAX_MESSAGE_CHARS && before.chars().count() <= MAX_MESSAGE_CHARS;
    if big || over { Paste::Attach(ins) } else { Paste::Inline }
}

/// Quantos caracteres faltam para o limite da mensagem (negativo = passou).
pub fn chars_left(text: &str) -> i64 {
    MAX_MESSAGE_CHARS as i64 - text.chars().count() as i64
}

/// A lembrança de prompts enviados de uma conversa.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recall {
    /// Posição na lista (0 = o mais recente). `None` = não está lembrando.
    pub at: Option<usize>,
    /// O texto que a lembrança pôs no campo; se o campo mudar, a lembrança acaba.
    pub shown: String,
}

impl Recall {
    /// Seta para cima. `history` vai do mais antigo ao mais novo. Só age com o campo vazio ou mostrando o texto
    /// lembrado. Devolve o novo texto do campo.
    pub fn up(&mut self, field: &str, history: &[String]) -> Option<String> {
        if history.is_empty() || !(field.is_empty() || (self.at.is_some() && field == self.shown)) {
            return None;
        }
        let next = match self.at {
            Some(at) if field == self.shown => (at + 1).min(history.len() - 1),
            _ => 0,
        };
        self.at = Some(next);
        self.shown = history[history.len() - 1 - next].clone();
        Some(self.shown.clone())
    }

    /// Seta para baixo: volta para o mais novo; depois do mais novo, limpa o campo.
    pub fn down(&mut self, field: &str, history: &[String]) -> Option<String> {
        let at = self.at?;
        if field != self.shown {
            self.at = None;
            return None;
        }
        if at == 0 {
            self.at = None;
            self.shown.clear();
            return Some(String::new());
        }
        self.at = Some(at - 1);
        self.shown = history.get(history.len().checked_sub(at)?)?.clone();
        Some(self.shown.clone())
    }
}

/// Citar uma resposta do agente no compositor (`Cite in composer` do t3code): o texto vira citação em Markdown
/// (`> `), no máximo `max_lines` linhas, e uma linha em branco depois para a pessoa escrever. Acrescenta ao que já
/// está no campo, separado por uma linha em branco.
pub fn quote_into(field: &str, reply: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = reply.trim().lines().collect();
    let mut quoted: Vec<String> = lines.iter().take(max_lines).map(|l| if l.trim().is_empty() { ">".to_owned() } else { format!("> {}", l.trim_end()) }).collect();
    if lines.len() > max_lines {
        quoted.push("> …".to_owned());
    }
    let block = quoted.join("
");
    let head = field.trim_end();
    if head.is_empty() { format!("{block}

") } else { format!("{head}

{block}

") }
}

/// Um rascunho guardado.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stash {
    pub text: String,
    pub at: String,
}

/// Guarda o rascunho no começo da lista (o mais novo primeiro). Texto vazio não guarda; o mesmo texto não repete.
pub fn stash_push(list: &mut Vec<Stash>, text: &str, at: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    list.retain(|s| s.text != text);
    list.insert(0, Stash { text: text.to_owned(), at: at.to_owned() });
    list.truncate(30);
    true
}

/// Tira o rascunho `index` da lista e devolve o texto.
pub fn stash_take(list: &mut Vec<Stash>, index: usize) -> Option<String> {
    (index < list.len()).then(|| list.remove(index).text)
}

/// Uma linha curta para a paleta: o começo do rascunho numa linha só.
pub fn preview(text: &str, max: usize) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max { flat } else { format!("{}…", flat.chars().take(max).collect::<String>().trim_end()) }
}

pub fn load_stash(path: &std::path::Path) -> Vec<Stash> {
    std::fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default()
}

pub fn save_stash(path: &std::path::Path, list: &[Stash]) -> std::io::Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(list).unwrap_or_else(|_| "[]".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_o_trecho_colado_no_meio_e_com_acento() {
        let ins = insertion("olá mundo", "olá bela mundo").unwrap();
        assert_eq!(&"olá bela mundo"[ins.start..ins.end], "bela ");
        assert_eq!(insertion("abc", "abc"), None);
        assert_eq!(insertion("abc", "ab"), None);
        let ins = insertion("ação", "ação ação").unwrap();
        assert!("ação ação".is_char_boundary(ins.start) && "ação ação".is_char_boundary(ins.end));
    }

    #[test]
    fn colar_32_kib_vira_anexo_e_pouco_texto_fica() {
        let grande = "x".repeat(PASTE_ATTACH_BYTES);
        let depois = format!("antes {grande} depois");
        match decide_paste("antes  depois", &depois) {
            Paste::Attach(ins) => assert_eq!(depois[ins.start..ins.end].len(), PASTE_ATTACH_BYTES),
            outro => panic!("{outro:?}"),
        }
        assert_eq!(decide_paste("a", &format!("a{}", "y".repeat(PASTE_ATTACH_BYTES - 1))), Paste::Inline);
    }

    #[test]
    fn colar_que_estoura_o_limite_de_120_mil_caracteres_vira_anexo() {
        let antes = "a".repeat(MAX_MESSAGE_CHARS - 10);
        let depois = format!("{antes}{}", "b".repeat(20));
        assert!(matches!(decide_paste(&antes, &depois), Paste::Attach(_)));
        assert_eq!(chars_left(&depois), -10);
        // Já estava passado do limite: não decide de novo a cada quadro.
        assert_eq!(decide_paste(&depois, &format!("{depois}c")), Paste::Inline);
    }

    #[test]
    fn seta_para_cima_percorre_os_prompts_e_para_baixo_volta_e_limpa() {
        let history: Vec<String> = ["um", "dois", "três"].iter().map(|s| s.to_string()).collect();
        let mut recall = Recall::default();
        assert_eq!(recall.up("", &history).as_deref(), Some("três"));
        assert_eq!(recall.up("três", &history).as_deref(), Some("dois"));
        assert_eq!(recall.up("dois", &history).as_deref(), Some("um"));
        assert_eq!(recall.up("um", &history).as_deref(), Some("um"), "no mais antigo fica");
        assert_eq!(recall.down("um", &history).as_deref(), Some("dois"));
        assert_eq!(recall.down("dois", &history).as_deref(), Some("três"));
        assert_eq!(recall.down("três", &history).as_deref(), Some(""));
        assert_eq!(recall.at, None);
    }

    #[test]
    fn lembrar_so_age_com_campo_vazio_ou_texto_lembrado() {
        let history = vec!["pedido".to_owned()];
        let mut recall = Recall::default();
        assert_eq!(recall.up("estou digitando", &history), None);
        assert_eq!(recall.up("", &[]), None);
        recall.up("", &history);
        // Editar o texto lembrado vira rascunho normal: a seta não atropela.
        assert_eq!(recall.up("pedido editado", &history), None);
        assert_eq!(recall.down("pedido editado", &history), None);
        assert_eq!(recall.at, None);
    }

    #[test]
    fn citar_a_resposta_poe_o_sinal_de_citacao_e_corta_o_excesso() {
        assert_eq!(quote_into("", "um

dois", 10), "> um
>
> dois

");
        assert_eq!(quote_into("meu texto ", "a
b
c", 2), "meu texto

> a
> b
> …

");
        assert_eq!(quote_into("", "   ", 5), "

");
    }

    #[test]
    fn rascunhos_guardam_sem_repetir_e_restauram() {
        let mut list = Vec::new();
        assert!(!stash_push(&mut list, "   ", "10:00"));
        assert!(stash_push(&mut list, "primeiro", "10:00"));
        assert!(stash_push(&mut list, "segundo", "10:01"));
        assert!(stash_push(&mut list, "primeiro", "10:02"));
        assert_eq!(list.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["primeiro", "segundo"]);
        assert_eq!(stash_take(&mut list, 1).as_deref(), Some("segundo"));
        assert_eq!(stash_take(&mut list, 5), None);
        let path = std::env::temp_dir().join(format!("rizoma-stash-{}.json", std::process::id()));
        save_stash(&path, &list).unwrap();
        assert_eq!(load_stash(&path), list);
        let _ = std::fs::remove_file(&path);
        assert_eq!(preview("linha um\n   linha   dois e mais um monte de texto", 20), "linha um linha dois…");
    }
}
