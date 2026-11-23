//! Colar texto copiado do Word. Origem: apps/web/src/components/chat/composerAttachmentFiles.ts
//! `isImageOnlyClipboardHtml` e `shouldHandleComposerAttachmentPaste` (T3 #40686): Word e Pages põem na área de
//! transferência o texto, o HTML do texto e uma figura do texto; colar tem de inserir o texto. O "Copiar imagem" do
//! navegador põe só um `<img>` no HTML, e aí a imagem vale.

/// O trecho do HTML da área de transferência (formato "HTML Format" do Windows: cabeçalho + fragmento).
fn fragmento(html: &str) -> &str {
    let ini = html.find("<!--StartFragment-->").map(|i| i + "<!--StartFragment-->".len());
    let fim = html.find("<!--EndFragment-->");
    match (ini, fim) {
        (Some(a), Some(b)) if a <= b => &html[a..b],
        _ => html.find('<').map(|i| &html[i..]).unwrap_or(""),
    }
}

/// Tira o conteúdo de `<head>`, `<style>` e `<script>` e as marcas, e troca as entidades de espaço.
fn texto_do_html(html: &str) -> String {
    let mut s = html.to_owned();
    for marca in ["head", "style", "script"] {
        loop {
            let baixo = s.to_ascii_lowercase();
            let Some(a) = baixo.find(&format!("<{marca}")) else { break };
            let fecha = format!("</{marca}>");
            let b = baixo[a..].find(&fecha).map(|b| a + b + fecha.len()).unwrap_or(s.len());
            s.replace_range(a..b, " ");
        }
    }
    let mut out = String::new();
    let mut dentro = false;
    for c in s.chars() {
        match c {
            '<' => dentro = true,
            '>' if dentro => {
                dentro = false;
                out.push(' ');
            }
            _ if !dentro => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&#160;", " ")
}

/// `isImageOnlyClipboardHtml`: o HTML tem uma imagem e nenhum texto visível.
pub fn html_so_imagem(html: &str) -> bool {
    if html.is_empty() {
        return false;
    }
    let f = fragmento(html);
    f.to_ascii_lowercase().contains("<img") && texto_do_html(f).trim().is_empty()
}

/// Com texto e imagem juntos na área de transferência, o texto ganha quando o HTML traz o texto (Word, Pages).
/// Sem HTML não há como saber de onde veio: a imagem continua valendo (comportamento anterior do Rizoma).
pub fn texto_ganha_da_imagem(texto: &str, tem_imagem: bool, html: Option<&str>) -> bool {
    tem_imagem && !texto.is_empty() && html.is_some_and(|h| !h.trim().is_empty() && !html_so_imagem(h))
}
