use crate::t3::{composer, diff, keys, markdown};
use std::panic::{AssertUnwindSafe, catch_unwind};

// Risco de pânico na janela: o texto do agente (markdown, diff) e o do compositor passam por fatiamento de bytes.
// Este teste sorteia (sempre os mesmos) textos com acentos, emojis, tabs, CRLF e marcas de markdown/diff.
const PEDACOS: &[&str] = &[
    "# ", "## ", "- ", "* ", "1. ", "12) ", "> ", "```", "```rust\n", "~~~", "|", "| a | b |\n|---|---|\n", "**", "__", "*", "_", "`", "``",
    "[a](", ")", "](http://x.y/ç)", "http://exemplo.com/ação", "\t", "    ", "\r\n", "\n", " ", "ç", "ã", "é", "ñ", "日本語", "😀", "👨‍👩‍👧", "\u{200b}",
    "diff --git a/", " b/", "a/ação.rs", "b/ação.rs", "\"a/\\303\\247.rs\"","--- a/x", "+++ b/x", "@@ -1,2 +3,4 @@ seção", "@@ -", "@@ ", "+", "-", "index 1..2 100644\n",
    "rename from ", "rename to ", "new file mode 100644\n", "Binary files a/x and b/x differ\n", "\\ No newline at end of file\n",
    "/", "@", "@src/ção", "/model ", "\\", "0", "9", "a", "Zz",
];

fn sorteio(seed: &mut u64, limite: usize) -> usize {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*seed >> 33) as usize) % limite
}

fn textos() -> Vec<String> {
    let mut seed = 20261119;
    (0..4000)
        .map(|_| {
            let n = 1 + sorteio(&mut seed, 14);
            (0..n).map(|_| PEDACOS[sorteio(&mut seed, PEDACOS.len())]).collect::<String>()
        })
        .collect()
}

#[test]
fn markdown_diff_e_compositor_nao_entram_em_panico() {
    let mut falhas = Vec::new();
    for texto in textos() {
        let tentativa = catch_unwind(AssertUnwindSafe(|| {
            let blocos = markdown::parse(&texto);
            let _ = markdown::to_plain(&markdown::parse_inline(&texto));
            let _ = blocos.len();
            let arquivos = diff::parse_unified(&texto);
            let total = diff::total(&arquivos);
            let _ = (diff::stat_label(total.additions.into(), total.deletions.into()), diff::tree(&arquivos));
            let _ = diff::parse_porcelain_v2(&texto);
            let tamanho = texto.chars().count();
            for cursor in [0, tamanho / 2, tamanho, tamanho + 5] {
                if let Some(gatilho) = composer::detect_trigger(&texto, cursor) {
                    let _ = composer::apply_trigger(&texto, &gatilho, "ç/ã");
                }
            }
            let _ = composer::mentions(&texto);
            let _ = composer::parse_command(&texto);
            let _ = keys::score(&texto, "ação paleta");
            let _ = keys::score("model", &texto);
            let _ = keys::fold_query(&texto);
        }));
        if tentativa.is_err() {
            falhas.push(texto);
        }
    }
    assert!(falhas.is_empty(), "{} textos derrubaram a interface; o primeiro: {:?}", falhas.len(), falhas.first());
}
