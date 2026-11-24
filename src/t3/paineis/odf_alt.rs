//! T3 #41383 (`extendedDocumentPreview.ts`, `odfHtml`): numa prévia OpenDocument, a imagem de um `draw:frame` leva
//! como texto alternativo o título e a descrição do quadro (`svg:title` e `svg:desc`, filhos diretos, aparados e
//! juntos por um espaço). Os prefixos valem pelo namespace declarado (`xmlns:s="…svg-compatible:1.0"` é `svg`).
//!
//! A prévia de .odt do Rizoma é só texto (`paridade_b::odt`), então a imagem vira o marcador `[Imagem: alt]` no
//! lugar dela (sem título nem descrição, a imagem fica como está) e o título e a descrição saem do texto corrido.
//! [`marcar_imagens`] reescreve o `content.xml` antes da leitura.

const NS_DRAW: &str = "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0";
const NS_SVG: &str = "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0";
const NS_TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
const NS_OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";

struct No {
    nome: String,
    /// Do `<` da abertura até depois do `>` do fechamento.
    ini: usize,
    fim: usize,
    /// O conteúdo entre a abertura e o fechamento (vazio quando a tag fecha sozinha).
    dentro: (usize, usize),
    filhos: Vec<usize>,
    /// A marca de abertura sem `<` e `>` (para ler atributos).
    marca: (usize, usize),
}

fn desescapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        out.push_str(&resto[..i]);
        let depois = &resto[i..];
        let fim = depois.find(';').filter(|&f| f <= 10);
        let ch = fim.and_then(|f| match &depois[1..f] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        });
        match (ch, fim) {
            (Some(c), Some(f)) => {
                out.push(c);
                resto = &depois[f + 1..];
            }
            _ => {
                out.push('&');
                resto = &depois[1..];
            }
        }
    }
    out.push_str(resto);
    out
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Os elementos do XML (sem comentários, instruções nem CDATA) e as declarações `xmlns:prefixo="uri"`.
fn ler(xml: &str) -> (Vec<No>, Vec<(String, String)>) {
    let mut nos: Vec<No> = Vec::new();
    let mut ns = Vec::new();
    let mut pilha: Vec<usize> = Vec::new();
    let mut i = 0;
    while let Some(rel) = xml[i..].find('<') {
        let ini = i + rel;
        let resto = &xml[ini..];
        let fim_marca = if resto.starts_with("<!--") {
            resto.find("-->").map(|f| f + 3)
        } else if resto.starts_with("<![CDATA[") {
            resto.find("]]>").map(|f| f + 3)
        } else {
            resto.find('>').map(|f| f + 1)
        };
        let Some(tam) = fim_marca else { break };
        let fim = ini + tam;
        i = fim;
        let marca = &xml[ini + 1..fim - 1];
        if marca.starts_with('?') || marca.starts_with('!') {
            continue;
        }
        if let Some(nome) = marca.strip_prefix('/') {
            let nome = nome.trim();
            // Fecha até o elemento de mesmo nome (XML malformado não derruba a leitura).
            while let Some(topo) = pilha.pop() {
                if nos[topo].nome == nome {
                    nos[topo].fim = fim;
                    nos[topo].dentro.1 = ini;
                    break;
                }
                nos[topo].fim = ini;
                nos[topo].dentro.1 = ini;
            }
            continue;
        }
        let sozinha = marca.ends_with('/');
        let corpo = marca.trim_end_matches('/');
        let nome = corpo.split_whitespace().next().unwrap_or("").to_owned();
        let mut resto_attrs = corpo;
        // `xmlns:p="uri"` só no começo de um atributo (o próprio URI do ODF contém "xmlns:").
        while let Some(p) = resto_attrs.match_indices("xmlns:").map(|(p, _)| p).find(|&p| resto_attrs[..p].ends_with(char::is_whitespace)) {
            let depois = &resto_attrs[p + 6..];
            let Some(igual) = depois.find('=') else { break };
            let prefixo = depois[..igual].trim().to_owned();
            let valor = depois[igual + 1..].trim_start();
            let Some(aspas) = valor.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
            let uri = valor[1..].split(aspas).next().unwrap_or("");
            ns.push((prefixo, uri.to_owned()));
            resto_attrs = &valor[1 + uri.len()..];
        }
        let indice = nos.len();
        nos.push(No { nome, ini, fim, dentro: (fim, fim), filhos: Vec::new(), marca: (ini + 1, fim - 1) });
        if let Some(&pai) = pilha.last() {
            nos[pai].filhos.push(indice);
        }
        if !sozinha {
            pilha.push(indice);
        }
    }
    for topo in pilha {
        nos[topo].fim = xml.len();
        nos[topo].dentro.1 = xml.len();
    }
    (nos, ns)
}

fn prefixo<'a>(ns: &'a [(String, String)], uri: &str, padrao: &'a str) -> &'a str {
    ns.iter().find(|(_, u)| u == uri).map_or(padrao, |(p, _)| p.as_str())
}

/// O texto de um elemento (`text()` do T3): texto dos descendentes, `text:s` vira espaços, `text:tab` tabulação.
fn texto(xml: &str, nos: &[No], i: usize, p_text: &str, p_office: &str) -> String {
    let no = &nos[i];
    if no.nome == format!("{p_office}:annotation") {
        return String::new();
    }
    if no.nome == format!("{p_text}:s") {
        // `repeat(node.attrs["text:c"], 100)`: de 1 a 100 espaços.
        let marca = &xml[no.marca.0..no.marca.1];
        let chave = format!("{p_text}:c=");
        let n = marca.find(&chave).and_then(|p| marca[p + chave.len() + 1..].split(['"', '\'']).next()?.trim().parse::<usize>().ok());
        return " ".repeat(n.unwrap_or(1).clamp(1, 100));
    }
    if no.nome == format!("{p_text}:tab") {
        return "\t".into();
    }
    if no.nome == format!("{p_text}:line-break") {
        return "\n".into();
    }
    let mut out = String::new();
    let mut cursor = no.dentro.0;
    for &f in &no.filhos {
        out.push_str(&desescapar(&xml[cursor..nos[f].ini]));
        out.push_str(&texto(xml, nos, f, p_text, p_office));
        cursor = nos[f].fim;
    }
    out.push_str(&desescapar(&xml[cursor.min(no.dentro.1)..no.dentro.1]));
    out
}

/// O texto alternativo de cada imagem de quadro, na ordem do documento (`""` sem título nem descrição).
pub fn descricoes_das_imagens(xml: &str) -> Vec<String> {
    trocas(xml).into_iter().filter_map(|(_, troca)| match troca {
        Troca::Imagem(alt) => Some(alt),
        Troca::Tirar => None,
    }).collect()
}

enum Troca {
    /// Imagem filha direta de um `draw:frame`, com o texto alternativo do quadro.
    Imagem(String),
    /// `svg:title`/`svg:desc`: o `odfHtml` não os desenha como texto (viram o alt da imagem).
    Tirar,
}

/// As trocas no XML, por posição: imagens de quadro e títulos/descrições (prefixos resolvidos pelo namespace).
fn trocas(xml: &str) -> Vec<((usize, usize), Troca)> {
    let (nos, ns) = ler(xml);
    let (p_draw, p_svg) = (prefixo(&ns, NS_DRAW, "draw"), prefixo(&ns, NS_SVG, "svg"));
    let (p_text, p_office) = (prefixo(&ns, NS_TEXT, "text"), prefixo(&ns, NS_OFFICE, "office"));
    let (quadro, imagem) = (format!("{p_draw}:frame"), format!("{p_draw}:image"));
    let (titulo, descricao) = (format!("{p_svg}:title"), format!("{p_svg}:desc"));
    let mut out = Vec::new();
    for no in &nos {
        if no.nome == titulo || no.nome == descricao {
            out.push(((no.ini, no.fim), Troca::Tirar));
        }
        if no.nome != quadro {
            continue;
        }
        let filho = |nome: &str| no.filhos.iter().copied().find(|&f| nos[f].nome == nome);
        let alt = [filho(&titulo), filho(&descricao)]
            .into_iter()
            .map(|f| f.map(|f| texto(xml, &nos, f, p_text, p_office).trim().to_owned()).unwrap_or_default())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        for &f in no.filhos.iter().filter(|&&f| nos[f].nome == imagem) {
            out.push(((nos[f].ini, nos[f].fim), Troca::Imagem(alt.clone())));
        }
    }
    out.sort_by_key(|((ini, _), _)| *ini);
    out
}

/// O `content.xml` para a prévia só de texto: cada imagem de quadro com título ou descrição vira `[Imagem: alt] `
/// (texto escapado) no lugar da figura, e os `svg:title`/`svg:desc` saem do texto corrido, com qualquer prefixo.
pub fn marcar_imagens(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut cursor = 0;
    for ((ini, fim), troca) in trocas(xml) {
        if ini < cursor {
            continue;
        }
        out.push_str(&xml[cursor..ini]);
        match troca {
            Troca::Imagem(alt) if alt.is_empty() => out.push_str(&xml[ini..fim]),
            Troca::Imagem(alt) => out.push_str(&escapar(&format!("[Imagem: {alt}] "))),
            Troca::Tirar => {}
        }
        cursor = fim;
    }
    out.push_str(&xml[cursor..]);
    out
}
