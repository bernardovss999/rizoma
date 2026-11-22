//! Onde o texto ditado entra no rascunho: no cursor ou no lugar da seleção de quando a gravação começou, sem apagar o
//! que foi escrito ou colado enquanto se falava, e com o espaço entre palavras que o idioma pede.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `resolveTranscriptCommit` e
//! `mapPosition` de `packages/client-runtime/src/voice-input/controller.ts` e `replaceTextRange` de
//! `packages/shared/src/composerTrigger.ts`. O T3 conta posições em unidades UTF-16; aqui as posições são índices de
//! caractere (o `CCursor` do egui), então um emoji nunca é partido ao meio.

/// O rascunho de um campo: dono (a thread ou o campo), texto e seleção em índices de caractere (`início ≤ fim`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rascunho {
    pub dono: String,
    pub texto: String,
    pub selecao: (usize, usize),
}

impl Rascunho {
    /// Rascunho com o cursor no fim do texto.
    pub fn no_fim(dono: impl Into<String>, texto: impl Into<String>) -> Self {
        let texto = texto.into();
        let n = texto.chars().count();
        Self { dono: dono.into(), texto, selecao: (n, n) }
    }
}

/// O que fazer com a transcrição pronta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Insercao {
    /// Grava `texto` no campo e põe o cursor em `selecao`.
    Inserir { texto: String, selecao: (usize, usize) },
    /// O rascunho sumiu ou o campo mostra outro dono: nada é inserido.
    Obsoleto,
    /// Nada foi ouvido.
    Vazio,
}

/// Idiomas escritos sem espaço entre palavras (`WORD_SPACELESS_LANGUAGES` do T3).
const IDIOMAS_SEM_ESPACO: [&str; 7] = ["ja", "zh", "yue", "th", "lo", "km", "my"];

/// Onde a posição `posicao` de `antes` cai em `depois`, ficando depois de qualquer coisa inserida nela.
fn mapear_posicao(antes: &[char], depois: &[char], posicao: usize, sufixo_primeiro: bool) -> usize {
    let comum = antes.len().min(depois.len());
    let igual_do_fim = |d: usize| antes[antes.len() - 1 - d] == depois[depois.len() - 1 - d];
    let (mut prefixo, mut sufixo) = (0usize, 0usize);
    if sufixo_primeiro {
        while sufixo < comum && igual_do_fim(sufixo) {
            sufixo += 1;
        }
    }
    while prefixo < comum - sufixo && antes[prefixo] == depois[prefixo] {
        prefixo += 1;
    }
    if !sufixo_primeiro {
        while sufixo < comum - prefixo && igual_do_fim(sufixo) {
            sufixo += 1;
        }
    }
    if posicao < prefixo {
        return posicao;
    }
    if posicao >= antes.len() - sufixo {
        return (posicao + depois.len()).saturating_sub(antes.len());
    }
    depois.len() - sufixo
}

/// Letra latina (aproximação do `\p{Script=Latin}`: os blocos latinos do Unicode).
fn latina(c: char) -> bool {
    let u = c as u32;
    c.is_ascii_alphabetic()
        || (c.is_alphabetic()
            && matches!(u, 0x00AA | 0x00BA | 0x00C0..=0x024F | 0x0250..=0x02AF | 0x1D00..=0x1DBF | 0x1E00..=0x1EFF | 0x2C60..=0x2C7F | 0xA720..=0xA7FF | 0xAB30..=0xAB6F | 0xFB00..=0xFB06 | 0xFF21..=0xFF3A | 0xFF41..=0xFF5A))
}

/// `\p{L}`, `\p{M}` ou `\p{N}` (marcas combinantes das escritas indianas contam como alfabéticas no Rust).
fn letra_ou_numero(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric() || marca_combinante(c)
}

fn marca_combinante(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// Decide a inserção: `capturado` é o rascunho no começo da gravação; `atual`, o de agora.
pub fn resolver(capturado: &Rascunho, atual: Option<&Rascunho>, transcricao: &str, idioma: &str) -> Insercao {
    let Some(atual) = atual.filter(|a| a.dono == capturado.dono) else { return Insercao::Obsoleto };
    let trecho = transcricao.trim();
    if trecho.is_empty() {
        return Insercao::Vazio;
    }
    let texto: Vec<char> = atual.texto.chars().collect();
    let antes: Vec<char> = capturado.texto.chars().collect();
    // Uma edição feita durante a gravação (citação, colagem) nunca é substituída. A posição dela é ambígua em texto
    // repetido, então a fala entra depois da seleção nos dois alinhamentos extremos.
    let inalterado = atual.texto == capturado.texto;
    let fim = if inalterado {
        capturado.selecao.1
    } else {
        mapear_posicao(&antes, &texto, capturado.selecao.1.min(antes.len()), false).max(mapear_posicao(&antes, &texto, capturado.selecao.1.min(antes.len()), true))
    };
    let inicio = if inalterado { capturado.selecao.0 } else { fim };
    let (inicio, fim) = (inicio.min(texto.len()), fim.min(texto.len()).max(inicio.min(texto.len())));
    let lingua = idioma.split(['-', '_']).next().unwrap_or("").to_lowercase();
    let mut insercao = trecho.to_owned();
    if inicio == fim && !IDIOMAS_SEM_ESPACO.contains(&lingua.as_str()) {
        let auto = lingua == "auto" || lingua.is_empty();
        let esquerda: Vec<char> = texto[inicio.saturating_sub(2)..inicio].to_vec();
        let direita: Vec<char> = texto[inicio..(inicio + 2).min(texto.len())].to_vec();
        let borda_esquerda = esquerda.last().is_some_and(|&c| {
            let pontuacao = ".!?,:;)]}'\"".contains(c);
            if auto { c.is_ascii_alphanumeric() || pontuacao } else { letra_ou_numero(c) || pontuacao }
        });
        let borda_direita = direita.first().is_some_and(|&c| {
            let abre = "([{'\"".contains(c);
            if auto { c.is_ascii_alphanumeric() || abre } else { letra_ou_numero(c) || abre }
        });
        let primeiro = trecho.chars().next().unwrap_or(' ');
        let ultimo = trecho.chars().last().unwrap_or(' ');
        let espaco_esquerda = (!auto || latina(primeiro) || primeiro.is_numeric())
            && borda_esquerda
            && direita.first().is_none_or(|c| c.is_whitespace());
        let espaco_direita = (!auto || latina(ultimo) || ultimo.is_numeric())
            && borda_direita
            && esquerda.last().is_none_or(|c| c.is_whitespace());
        insercao = format!("{}{}{}", if espaco_esquerda { " " } else { "" }, trecho, if espaco_direita { " " } else { "" });
    }
    let novo: String = texto[..inicio].iter().chain(insercao.chars().collect::<Vec<_>>().iter()).chain(texto[fim..].iter()).collect();
    let cursor = inicio + insercao.chars().count();
    Insercao::Inserir { texto: novo, selecao: (cursor, cursor) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rascunho(texto: &str, selecao: (usize, usize)) -> Rascunho {
        Rascunho { dono: "ambiente:thread".into(), texto: texto.into(), selecao }
    }

    fn texto_de(i: Insercao) -> String {
        match i {
            Insercao::Inserir { texto, .. } => texto,
            outro => panic!("esperava inserir, veio {outro:?}"),
        }
    }

    fn n(s: &str) -> usize {
        s.chars().count()
    }

    #[test]
    fn idioma_detectado_respeita_a_fronteira_entre_escritas() {
        for (texto, falado, esperado) in [("Hello", "world", "Hello world"), ("Hello", "世界", "Hello世界"), ("Hello", "𝟚", "Hello 𝟚"), ("你好", "世界", "你好世界")] {
            let c = rascunho(texto, (n(texto), n(texto)));
            assert_eq!(texto_de(resolver(&c, Some(&c), falado, "auto")), esperado);
        }
    }

    #[test]
    fn insere_no_cursor_com_o_espaco_do_idioma_gravado() {
        for (caso, texto, cursor, falado, idioma, esperado) in [
            ("coreano", "코드를", 3, "검토해 주세요", "ko_KR", "코드를 검토해 주세요"),
            ("letra suplementar", "𞤀", 1, "𞤦", "ff-Adlm", "𞤀 𞤦"),
            ("marca combinante no fim", "नमस्ते", 6, "दुनिया", "hi-IN", "नमस्ते दुनिया"),
            ("palavra não ASCII depois do cursor", "Änderungen", 0, "Weitere", "de_DE", "Weitere Änderungen"),
            ("japonês sem espaço", "修正キャッシュ", 7, "テストも", "ja-JP", "修正キャッシュテストも"),
            ("tailandês sem espaço", "โลก", 0, "สวัสดี", "th-TH", "สวัสดีโลก"),
            ("português", "Revise o menu", 13, "e os ícones", "pt-BR", "Revise o menu e os ícones"),
            ("português no meio", "Abrir arquivo", 5, "o", "pt", "Abrir o arquivo"),
        ] {
            let c = rascunho(texto, (cursor, cursor));
            assert_eq!(texto_de(resolver(&c, Some(&c), falado, idioma)), esperado, "{caso}");
        }
    }

    #[test]
    fn substitui_a_selecao_gravada_em_volta_de_emoji_e_tokens() {
        let texto = "Fix 🧪 then $review please";
        let inicio = texto[..texto.find("$review").unwrap()].chars().count();
        let c = rascunho(texto, (inicio, inicio + n("$review")));
        assert_eq!(
            resolver(&c, Some(&c), "use the mobile skill", "en-US"),
            Insercao::Inserir { texto: "Fix 🧪 then use the mobile skill please".into(), selecao: (inicio + 20, inicio + 20) }
        );
    }

    #[test]
    fn preserva_o_que_entrou_durante_a_gravacao() {
        for (caso, selecao, atual, esperado) in [
            ("no começo da seleção", (6, 11), "hello [cite]world", "hello [cite]world new text"),
            ("dentro da seleção", (6, 11), "hello wo[cite]rld", "hello wo[cite]rld new text"),
            ("no cursor", (6, 6), "hello [cite] world", "hello [cite] new text world"),
            ("que repete a seleção", (0, 5), "hello there hello world", "hello there hello new text world"),
            ("que repete a seleção ao lado", (0, 5), "hello hello world", "hello hello new text world"),
        ] {
            let c = rascunho("hello world", selecao);
            let a = rascunho(atual, (0, 0));
            assert_eq!(texto_de(resolver(&c, Some(&a), "new text", "en-US")), esperado, "{caso}");
        }
    }

    #[test]
    fn preserva_todas_as_citacoes_inseridas_durante_a_gravacao() {
        let c = rascunho("[todo", (0, 1));
        let atual = "[A](t3-citation://v1/a)[todo[B](t3-citation://v1/b)";
        assert_eq!(texto_de(resolver(&c, Some(&rascunho(atual, (0, 0))), "spoken", "en-US")), format!("{atual} spoken"));
    }

    #[test]
    fn emoji_trocado_durante_a_gravacao_continua_inteiro() {
        let c = rascunho("🔔", (0, 0));
        assert_eq!(texto_de(resolver(&c, Some(&rascunho("🤔", (0, 0))), "hello", "en-US")), "🤔hello");
    }

    #[test]
    fn nao_insere_em_rascunho_sumido_nem_de_outro_dono() {
        let c = rascunho("hello world", (6, 11));
        assert_eq!(resolver(&c, None, "text", "en-US"), Insercao::Obsoleto);
        let outro = Rascunho { dono: "outro".into(), ..c.clone() };
        assert_eq!(resolver(&c, Some(&outro), "text", "en-US"), Insercao::Obsoleto);
        assert_eq!(resolver(&c, Some(&c), "   ", "en-US"), Insercao::Vazio);
    }

    #[test]
    fn rascunho_vazio_recebe_o_texto_sem_espaco_e_com_o_cursor_no_fim() {
        let c = Rascunho::no_fim("t", "");
        assert_eq!(resolver(&c, Some(&c), " Olá ", "pt"), Insercao::Inserir { texto: "Olá".into(), selecao: (3, 3) });
    }
}
