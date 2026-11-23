//! Lógica dos blocos ricos do Markdown (`ChatMarkdown.tsx`): alertas do GitHub, cópia de tabela e colapso de código.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ChatMarkdown.tsx, MarkdownTable.tsx).

use super::markdown::{to_plain, Align, Block, Inline};

/// Maior PNG local que a conversa decodifica (o resto vira link).
const PNG_MAX_BYTES: u64 = 20 * 1024 * 1024;

/// Lê um PNG local e devolve `([largura, altura], RGBA)`; `None` se não existe, é grande demais ou não é PNG.
pub fn decodificar_png(caminho: &std::path::Path) -> Option<([usize; 2], Vec<u8>)> {
    if caminho.extension().and_then(|e| e.to_str()).is_none_or(|e| !e.eq_ignore_ascii_case("png")) {
        return None;
    }
    if std::fs::metadata(caminho).ok()?.len() > PNG_MAX_BYTES {
        return None;
    }
    let img = image::open(caminho).ok()?.to_rgba8();
    Some(([img.width() as usize, img.height() as usize], img.into_raw()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alerta {
    Nota,
    Dica,
    Importante,
    Aviso,
    Cuidado,
}

impl Alerta {
    pub fn titulo(self) -> &'static str {
        match self {
            Alerta::Nota => "Nota",
            Alerta::Dica => "Dica",
            Alerta::Importante => "Importante",
            Alerta::Aviso => "Aviso",
            Alerta::Cuidado => "Cuidado",
        }
    }
}

fn alerta_de(marca: &str) -> Option<Alerta> {
    match marca.to_ascii_uppercase().as_str() {
        "NOTE" => Some(Alerta::Nota),
        "TIP" => Some(Alerta::Dica),
        "IMPORTANT" => Some(Alerta::Importante),
        "WARNING" => Some(Alerta::Aviso),
        "CAUTION" => Some(Alerta::Cuidado),
        _ => None,
    }
}

/// Uma citação cujo primeiro trecho é `[!NOTE]` (e afins) vira alerta; devolve o tipo e o corpo sem a marca.
pub fn alerta(inner: &[Block]) -> Option<(Alerta, Vec<Block>)> {
    let Some(Block::Paragraph(first)) = inner.first() else { return None };
    let Some(Inline::Text(text)) = first.first() else { return None };
    let rest = text.trim_start().strip_prefix("[!")?;
    let (name, after) = rest.split_once(']')?;
    let kind = alerta_de(name)?;
    let after = after.trim_start_matches([' ', '\t']);
    let mut inlines = first[1..].to_vec();
    if !after.is_empty() {
        inlines.insert(0, Inline::Text(after.to_owned()));
    } else if matches!(inlines.first(), Some(Inline::LineBreak)) {
        inlines.remove(0);
    }
    let mut body = Vec::new();
    if !inlines.is_empty() {
        body.push(Block::Paragraph(inlines));
    }
    body.extend(inner[1..].iter().cloned());
    Some((kind, body))
}

fn celula_md(inlines: &[Inline]) -> String {
    to_plain(inlines).replace('|', "\\|").replace('\n', " ")
}

/// A tabela em Markdown (o "Copiar como Markdown" do `MarkdownTable`).
pub fn tabela_markdown(header: &[Vec<Inline>], align: &[Align], rows: &[Vec<Vec<Inline>>]) -> String {
    let mut out = format!("| {} |\n", header.iter().map(|c| celula_md(c)).collect::<Vec<_>>().join(" | "));
    let sep: Vec<&str> = (0..header.len())
        .map(|i| match align.get(i).copied().unwrap_or(Align::None) {
            Align::Left => ":---",
            Align::Center => ":---:",
            Align::Right => "---:",
            Align::None => "---",
        })
        .collect();
    out.push_str(&format!("| {} |\n", sep.join(" | ")));
    for row in rows {
        out.push_str(&format!("| {} |\n", row.iter().map(|c| celula_md(c)).collect::<Vec<_>>().join(" | ")));
    }
    out
}

fn celula_csv(text: &str) -> String {
    let text = text.replace('\n', " ");
    if text.contains([',', '"']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// A tabela em CSV (o "Copiar como CSV" do `MarkdownTable`).
pub fn tabela_csv(header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>]) -> String {
    let linha = |cells: &[Vec<Inline>]| cells.iter().map(|c| celula_csv(&to_plain(c))).collect::<Vec<_>>().join(",");
    let mut out = linha(header);
    for row in rows {
        out.push('\n');
        out.push_str(&linha(row));
    }
    out.push('\n');
    out
}

const HTML_TABELA: &str = "border-collapse:collapse";
const HTML_CELULA: &str = "border:1px solid #d0d7de;padding:6px 12px;vertical-align:top";
const HTML_CABECALHO: &str = "border:1px solid #d0d7de;padding:6px 12px;vertical-align:top;background-color:#f6f8fa;color:#1f2328;font-weight:600";

fn escapar_html(texto: &str) -> String {
    texto.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn celula_html(tag: &str, inlines: &[Inline], align: Align) -> String {
    let estilo = if tag == "th" { HTML_CABECALHO } else { HTML_CELULA };
    // O cabeçalho começa do lado do início, como na conversa; o destino da colagem centralizaria.
    let alinhar = match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::None if tag == "th" => "left",
        Align::None => "",
    };
    let estilo = if alinhar.is_empty() { estilo.to_owned() } else { format!("{estilo};text-align:{alinhar}") };
    let texto = escapar_html(&to_plain(inlines)).replace('\n', "<br>");
    format!("<{tag} style=\"{estilo}\">{texto}</{tag}>")
}

/// A tabela como `<table>` com estilo embutido (o "Copiar como HTML" do `MarkdownTable`, T3 #33286): quem cola num
/// e-mail, documento ou wiki recebe uma tabela de verdade. O conteúdo das células vai como texto.
pub fn tabela_html(header: &[Vec<Inline>], align: &[Align], rows: &[Vec<Vec<Inline>>]) -> String {
    let linha = |cells: &[Vec<Inline>], tag: &str| {
        let html: String = cells.iter().enumerate().map(|(i, c)| celula_html(tag, c, align.get(i).copied().unwrap_or(Align::None))).collect();
        format!("    <tr>{html}</tr>")
    };
    let mut linhas = Vec::new();
    if !header.is_empty() {
        linhas.extend(["  <thead>".to_owned(), linha(header, "th"), "  </thead>".to_owned()]);
    }
    if rows.iter().any(|r| !r.is_empty()) {
        linhas.push("  <tbody>".to_owned());
        linhas.extend(rows.iter().map(|r| linha(r, "td")));
        linhas.push("  </tbody>".to_owned());
    }
    if linhas.is_empty() {
        return String::new();
    }
    let mut out = vec![format!("<table dir=\"ltr\" style=\"{HTML_TABELA}\">")];
    out.extend(linhas);
    out.push("</table>".to_owned());
    out.join("\n")
}

/// Acima disto o bloco de código abre recolhido, com "Mostrar mais".
pub const LINHAS_ANTES_DE_RECOLHER: usize = 24;

/// As linhas a mostrar: o código todo quando aberto, ou as primeiras quando o bloco é longo e está recolhido.
pub fn linhas_visiveis(total: usize, aberto: bool) -> usize {
    if aberto || total <= LINHAS_ANTES_DE_RECOLHER + 4 { total } else { LINHAS_ANTES_DE_RECOLHER }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::t3::markdown::parse;

    fn quote(text: &str) -> Vec<Block> {
        match parse(text).remove(0) {
            Block::Quote(inner) => inner,
            other => panic!("esperava citação, veio {other:?}"),
        }
    }

    #[test]
    fn alerta_do_github_vira_tipo_e_corpo() {
        let (kind, body) = alerta(&quote("> [!WARNING]\n> Cuidado com o disco.")).expect("alerta");
        assert_eq!(kind, Alerta::Aviso);
        assert_eq!(body.len(), 1);
        match &body[0] {
            Block::Paragraph(i) => assert_eq!(to_plain(i), "Cuidado com o disco."),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn alerta_com_texto_na_mesma_linha_e_minusculo() {
        let (kind, body) = alerta(&quote("> [!note] lembrete")).expect("alerta");
        assert_eq!(kind, Alerta::Nota);
        assert!(matches!(&body[0], Block::Paragraph(i) if to_plain(i) == "lembrete"));
    }

    #[test]
    fn citacao_comum_e_marca_desconhecida_nao_viram_alerta() {
        assert!(alerta(&quote("> só uma citação")).is_none());
        assert!(alerta(&quote("> [!OUTRA]\n> x")).is_none());
    }

    #[test]
    fn tabela_copia_como_markdown_e_csv() {
        let Block::Table { header, align, rows } = parse("| a | b |\n|:--|--:|\n| 1,5 | \"x\" |\n").remove(0) else { panic!() };
        let md = tabela_markdown(&header, &align, &rows);
        assert!(md.contains("| :--- | ---: |") || md.contains(":---"), "{md}");
        assert!(md.contains("| 1,5 | \"x\" |"));
        let csv = tabela_csv(&header, &rows);
        assert_eq!(csv, "a,b\n\"1,5\",\"\"\"x\"\"\"\n");
    }

    #[test]
    fn bloco_longo_recolhe_e_curto_nao() {
        assert_eq!(linhas_visiveis(10, false), 10);
        assert_eq!(linhas_visiveis(28, false), 28);
        assert_eq!(linhas_visiveis(500, false), LINHAS_ANTES_DE_RECOLHER);
        assert_eq!(linhas_visiveis(500, true), 500);
    }
}
