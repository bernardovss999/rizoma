//! Anexos do compositor, no lugar do servidor do T3 Code.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origem: `packages/contracts/src/chatAttachment.ts`, `components/chat/composerAttachmentFiles.ts`,
//! `questionAttachments.ts`, `sidebarPendingFileDropStore.ts`, `composerDraftStore.ts`.
//!
//! Arrastar e Ctrl+V (pedido do Bernardo): imagem da área de transferência, arquivo copiado no Explorer
//! e caminho de arquivo viram miniatura ou ficha, com limite e aviso, e seguem com o turno.

mod area;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_ANEXOS: usize = 100;
pub const MAX_IMAGEM: u64 = 10 * 1024 * 1024;
pub const MAX_IMAGENS: u64 = 80 * 1024 * 1024;
pub const MAX_ARQUIVO: u64 = 50 * 1024 * 1024;
pub const MINIATURAS_VISIVEIS: usize = 3;

const EXT_IMAGEM: &[&str] = &["gif", "jpeg", "jpg", "png", "webp"];
const EXT_PREVIA: &[&str] = &[
    "avif", "bmp", "gif", "ico", "heic", "heif", "jpeg", "jpg", "png", "svg", "tif", "tiff", "webp",
];
const EXT_CODIGO: &[&str] = &[
    "rs", "py", "js", "jsx", "ts", "tsx", "go", "java", "c", "h", "cpp", "cs", "rb", "php", "swift", "kt", "sql",
    "sh", "ps1", "toml", "yaml", "yml", "json", "html", "css", "scss", "lua", "vue", "svelte",
];
const EXT_TEXTO: &[&str] = &["txt", "md", "rst", "log", "csv"];
const EXT_PLANILHA: &[&str] = &["xls", "xlsx", "ods", "csv"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classe {
    Imagem,
    Arquivo,
    ImagemNaoSuportada,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidato {
    pub nome: String,
    pub mime: String,
    pub bytes: u64,
    pub caminho: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anexo {
    pub id: String,
    pub nome: String,
    pub mime: String,
    pub bytes: u64,
    pub caminho: String,
    pub classe: Classe,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resultado {
    pub aceitos: Vec<Anexo>,
    pub avisos: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rascunho {
    pub prompt: String,
    pub imagens: Vec<String>,
    pub arquivos: Vec<Anexo>,
}

/// O que fazer com o Ctrl+V.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisaoColar {
    /// O texto segue para o campo.
    Texto,
    /// Arquivos (Explorer, ou linhas que são caminhos existentes).
    Caminhos(Vec<String>),
    /// Imagem que estava na área de transferência.
    Imagem,
    /// T3 #40909: mensagem de chat copiada com texto e figura: o texto cola e a imagem anexa.
    TextoEImagem,
}

/// `clipboardHtmlImageContent`: o que o HTML da área de transferência diz sobre a imagem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HtmlImagem {
    /// "Copiar imagem" do navegador: só um `<img>`.
    SoImagem,
    /// Mensagem de chat (QQ, WeChat): o texto ao lado do `<img>`.
    ImagemETexto,
    /// Sem `<img>` (Word, Pages: a figura é só um retrato do texto).
    Nenhuma,
}

/// Lê o HTML (o formato "HTML Format" do Windows, com o cabeçalho e os marcadores de fragmento).
pub fn conteudo_html_imagem(html: &str) -> HtmlImagem {
    let corpo = match (html.find("<!--StartFragment-->"), html.find("<!--EndFragment-->")) {
        (Some(i), Some(f)) if f > i => &html[i + "<!--StartFragment-->".len()..f],
        _ => html.find('<').map(|i| &html[i..]).unwrap_or(""),
    };
    if !corpo.to_ascii_lowercase().contains("<img") {
        return HtmlImagem::Nenhuma;
    }
    let mut texto = String::new();
    let mut dentro = false;
    let mut oculto = 0usize;
    let mut tag = String::new();
    for c in corpo.chars() {
        match c {
            '<' => {
                dentro = true;
                tag.clear();
            }
            '>' if dentro => {
                dentro = false;
                let fecha = tag.starts_with('/');
                let nome = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
                if matches!(nome.as_str(), "style" | "script" | "head" | "title") {
                    oculto = if fecha { oculto.saturating_sub(1) } else { oculto + 1 };
                }
            }
            c if dentro => tag.push(c),
            c if oculto == 0 => texto.push(c),
            _ => {}
        }
    }
    let texto = texto.replace("&nbsp;", " ").replace("&#160;", " ");
    if texto.chars().all(|c| c.is_whitespace() || c == '\u{a0}') { HtmlImagem::SoImagem } else { HtmlImagem::ImagemETexto }
}

/// `decidir_colar` com o HTML da área de transferência (`shouldHandleComposerAttachmentPaste` e
/// `imagesToAttachBesidePastedText`): sem HTML, vale a decisão de antes.
pub fn decidir_colar_com_html(texto: &str, caminhos: &[String], tem_imagem: bool, html: Option<HtmlImagem>, existe: impl Fn(&str) -> bool) -> DecisaoColar {
    let decisao = decidir_colar(texto, caminhos, tem_imagem, existe);
    if decisao != DecisaoColar::Imagem || texto.is_empty() {
        return decisao;
    }
    match html {
        None | Some(HtmlImagem::SoImagem) => DecisaoColar::Imagem,
        Some(HtmlImagem::ImagemETexto) => DecisaoColar::TextoEImagem,
        Some(HtmlImagem::Nenhuma) => DecisaoColar::Texto,
    }
}

#[derive(Clone, Debug, Default)]
pub struct ConteudoArea {
    pub texto: String,
    /// O "HTML Format" da área de transferência (vazio quando não há).
    pub html: String,
    pub caminhos: Vec<PathBuf>,
    pub imagem_png: Option<Vec<u8>>,
}

/// Nos testes, a área de transferência é de mentira (a de verdade é da pessoa).
#[cfg(test)]
pub(crate) static AREA_DE_TESTE: std::sync::Mutex<Option<ConteudoArea>> = std::sync::Mutex::new(None);

pub fn ler_area() -> ConteudoArea {
    #[cfg(test)]
    if let Some(area) = AREA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return area;
    }
    area::ler()
}

pub fn gravar_png(dir: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let nome = format!("colagem-{}.png", carimbo());
    let path = dir.join(nome);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

fn carimbo() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|_| "0".into())
}

fn ext_de(nome: &str) -> String {
    nome.rsplit_once('.')
        .map(|(_, ext)| ext.trim().to_ascii_lowercase())
        .filter(|ext| !ext.is_empty() && ext.len() <= 8)
        .unwrap_or_default()
}

fn mime_base(mime: &str) -> String {
    mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase()
}

fn generico(mime: &str) -> bool {
    matches!(
        mime,
        "" | "application/octet-stream"
            | "binary/octet-stream"
            | "application/unknown"
            | "video/mp2t"
            | "video/vnd.dlna.mpeg-tts"
    )
}

fn heic(nome: &str, mime: &str) -> bool {
    let mime = mime_base(mime);
    mime == "image/heic" || mime == "image/heif" || (generico(&mime) && matches!(ext_de(nome).as_str(), "heic" | "heif"))
}

fn dng(nome: &str, mime: &str) -> bool {
    let mime = mime_base(mime);
    ext_de(nome) == "dng" || matches!(mime.as_str(), "image/dng" | "image/x-dng" | "image/x-adobe-dng")
}

fn svg(nome: &str, mime: &str) -> bool {
    let mime = mime_base(mime);
    mime == "image/svg+xml" || (generico(&mime) && ext_de(nome) == "svg")
}

fn previa_de_imagem(nome: &str) -> bool {
    let ext = ext_de(nome);
    EXT_PREVIA.contains(&ext.as_str())
}

/// MIME de imagem quando o arquivo chega sem tipo (arrastar de outro app).
pub fn inferir_mime_imagem(nome: &str) -> Option<&'static str> {
    match ext_de(nome).as_str() {
        "gif" => Some("image/gif"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

pub fn mime_arquivo(nome: &str, mime: &str) -> String {
    if dng(nome, mime) {
        return "image/x-adobe-dng".into();
    }
    if svg(nome, mime) {
        return "image/svg+xml".into();
    }
    let mime = mime_base(mime);
    if !mime.is_empty() {
        return mime;
    }
    match ext_de(nome).as_str() {
        "pdf" => "application/pdf",
        "txt" | "md" | "log" => "text/plain",
        "json" => "application/json",
        "csv" => "text/csv",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
    .into()
}

pub fn classificar(nome: &str, mime: &str) -> Classe {
    if svg(nome, mime) || dng(nome, mime) {
        return Classe::Arquivo;
    }
    if heic(nome, mime) {
        return Classe::Imagem;
    }
    let mime_b = mime_base(mime);
    if generico(&mime_b)
        && let Some(inferido) = inferir_mime_imagem(nome)
        && EXT_IMAGEM.contains(&inferido.trim_start_matches("image/"))
    {
        return Classe::Imagem;
    }
    if !mime_b.starts_with("image/") {
        if generico(&mime_b) && inferir_mime_imagem(nome).is_some() {
            return Classe::Imagem;
        }
        return Classe::Arquivo;
    }
    if crate::contratos::anexos::is_supported_image_mime_type(&mime_b) || inferir_mime_imagem(nome).is_some_and(|m| m == mime_b) {
        return Classe::Imagem;
    }
    if previa_de_imagem(nome) {
        Classe::Arquivo
    } else {
        Classe::ImagemNaoSuportada
    }
}

pub fn rotulo(nome: &str, mime: &str) -> &'static str {
    let ext = ext_de(nome);
    let mime = mime_base(mime);
    if ext == "pdf" || mime == "application/pdf" {
        return "PDF";
    }
    if EXT_PLANILHA.contains(&ext.as_str()) || mime.contains("spreadsheet") || mime == "text/csv" {
        return "Planilha";
    }
    if EXT_CODIGO.contains(&ext.as_str()) {
        return "Código";
    }
    if EXT_TEXTO.contains(&ext.as_str()) || mime.starts_with("text/") {
        return "Texto";
    }
    if matches!(ext.as_str(), "doc" | "docx") {
        return "Documento";
    }
    if classificar(nome, &mime) == Classe::Imagem || mime.starts_with("image/") {
        return "Imagem";
    }
    if mime.starts_with("video/") || matches!(ext.as_str(), "mp4" | "webm" | "mov" | "mkv") {
        return "Vídeo";
    }
    "Arquivo"
}

pub fn formatar_tamanho(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        return format!("{:.0} KB", bytes as f64 / 1024.0);
    }
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

pub fn contagem_de_miniaturas(total: usize) -> (usize, usize) {
    let visiveis = total.min(MINIATURAS_VISIVEIS);
    (visiveis, total.saturating_sub(visiveis))
}

fn id_de(caminho: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in caminho.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("anexo-{hash:x}")
}

/// Aceita o que cabe no turno. O que passa do limite volta como aviso, em português.
pub fn aceitar(ja: usize, bytes_de_imagem: u64, existentes: &[String], itens: &[Candidato]) -> Resultado {
    let mut aceitos: Vec<Anexo> = Vec::new();
    let mut avisos: Vec<String> = Vec::new();
    let mut reservados = ja;
    let mut imagens = bytes_de_imagem;
    for item in itens {
        if item.caminho.is_empty() && item.nome.is_empty() {
            continue;
        }
        let nome = if item.nome.is_empty() { "arquivo".to_owned() } else { item.nome.clone() };
        let mut repetido = false;
        if !item.caminho.is_empty() {
            for existente in existentes {
                if existente == &item.caminho {
                    repetido = true;
                }
            }
            for anexo in &aceitos {
                if anexo.caminho == item.caminho {
                    repetido = true;
                }
            }
        }
        if repetido {
            avisos.push(format!("“{nome}” já está anexado."));
            continue;
        }
        let classe = classificar(&nome, &item.mime);
        if classe == Classe::ImagemNaoSuportada {
            avisos.push(format!("“{nome}” não é um tipo de imagem aceito. Use GIF, JPEG, PNG ou WebP."));
            continue;
        }
        if reservados >= MAX_ANEXOS {
            avisos.push(format!("Dá para anexar até {MAX_ANEXOS} arquivos por mensagem."));
            continue;
        }
        if classe == Classe::Imagem {
            if item.bytes > MAX_IMAGEM {
                avisos.push(format!("“{nome}” passa de 10 MiB. O limite de cada imagem é 10 MiB."));
                continue;
            }
            if imagens.saturating_add(item.bytes) > MAX_IMAGENS {
                avisos.push("As imagens juntas passam de 80 MiB. Envie menos imagens ou imagens menores.".into());
                continue;
            }
            imagens = imagens.saturating_add(item.bytes);
        } else if item.bytes == 0 || item.bytes > MAX_ARQUIVO {
            if item.bytes == 0 {
                avisos.push(format!("“{nome}” está vazio."));
            } else {
                avisos.push(format!("“{nome}” passa de 50 MiB. O limite de cada arquivo é 50 MiB."));
            }
            continue;
        }
        reservados += 1;
        let atual = mime_base(&item.mime);
        let mime = if classe == Classe::Imagem {
            if generico(&atual) {
                inferir_mime_imagem(&nome).unwrap_or("image/png").to_owned()
            } else if atual.starts_with("image/") {
                atual
            } else {
                "image/png".into()
            }
        } else {
            mime_arquivo(&nome, &item.mime)
        };
        aceitos.push(Anexo {
            id: id_de(&item.caminho),
            nome,
            mime,
            bytes: item.bytes,
            caminho: item.caminho.clone(),
            classe,
        });
    }
    Resultado { aceitos, avisos }
}

pub fn candidato_de_caminho(path: &Path) -> std::io::Result<Candidato> {
    let meta = std::fs::metadata(path)?;
    if meta.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "pasta"));
    }
    let nome = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "arquivo".into());
    Ok(Candidato {
        nome,
        mime: String::new(),
        bytes: meta.len(),
        caminho: path.display().to_string(),
    })
}

/// Trecho que vai no pedido para o agente abrir o arquivo sem entupir o contexto.
pub fn texto_de_contexto(anexo: &Anexo) -> String {
    let cabeca = format!(
        "Anexo {} ({}, {}). Caminho: {}",
        anexo.nome,
        rotulo(&anexo.nome, &anexo.mime),
        formatar_tamanho(anexo.bytes),
        anexo.caminho
    );
    let ext = ext_de(&anexo.nome);
    let legivel = rotulo(&anexo.nome, &anexo.mime) == "Texto"
        || rotulo(&anexo.nome, &anexo.mime) == "Código"
        || ext == "csv";
    if !legivel {
        return format!("{cabeca}\nAbra o arquivo se precisar do conteúdo.");
    }
    let Ok(raw) = std::fs::read(&anexo.caminho) else {
        return format!("{cabeca}\nNão consegui ler o arquivo daqui. Abra pelo caminho.");
    };
    let texto = String::from_utf8_lossy(&raw);
    let mut curto: String = texto.chars().take(8_000).collect();
    if texto.chars().count() > 8_000 {
        curto.push_str("\n…[cortado]");
    }
    format!("{cabeca}\n\n{curto}")
}

fn normalizar_caminho(bruto: &str) -> String {
    let mut texto = bruto.trim().trim_matches('"').trim_matches('\'').trim().to_owned();
    if let Some(resto) = texto.strip_prefix("file:///") {
        texto = resto.replace('/', "\\");
        if !texto.contains(':') {
            texto = texto.replace('\\', "/");
        }
    } else if let Some(resto) = texto.strip_prefix("file://") {
        texto = resto.to_owned();
    }
    texto
}

/// `existe` diz se o caminho está no disco. Imagem na área ganha do texto. Caminhos do Explorer ganham de tudo.
pub fn decidir_colar(texto: &str, caminhos: &[String], tem_imagem: bool, existe: impl Fn(&str) -> bool) -> DecisaoColar {
    if !caminhos.is_empty() {
        return DecisaoColar::Caminhos(caminhos.to_vec());
    }
    let linhas: Vec<String> = texto
        .lines()
        .map(normalizar_caminho)
        .filter(|l| !l.is_empty())
        .collect();
    if !linhas.is_empty() && linhas.iter().all(|l| existe(l)) {
        return DecisaoColar::Caminhos(linhas);
    }
    if tem_imagem {
        return DecisaoColar::Imagem;
    }
    DecisaoColar::Texto
}

/// `decidir_colar` sabendo o HTML da área de transferência (T3 #40686): texto do Word/Pages com a figura do texto
/// cola o texto; o "Copiar imagem" do navegador (HTML só com `<img>`) continua colando a imagem.
pub fn decidir_colar_com_html_word(texto: &str, caminhos: &[String], tem_imagem: bool, html: Option<&str>, existe: impl Fn(&str) -> bool) -> DecisaoColar {
    let tem_imagem = tem_imagem && !crate::t3::paridade_b::colar_word::texto_ganha_da_imagem(texto, tem_imagem, html);
    decidir_colar(texto, caminhos, tem_imagem, existe)
}

/// Linha que o campo de automação ou da esteira guarda quando o anexo não é o compositor do chat.
pub fn linha_no_campo(anexo: &Anexo) -> String {
    format!("[Anexo: {} · {} · {}]", anexo.nome, rotulo(&anexo.nome, &anexo.mime), anexo.caminho)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolturaPendente {
    pub id: String,
    pub thread_id: String,
    pub caminhos: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct FilaSoltura {
    seq: u64,
    pendentes: Vec<SolturaPendente>,
}

impl FilaSoltura {
    pub fn enfileirar(&mut self, thread_id: &str, caminhos: Vec<String>) -> String {
        self.seq += 1;
        let id = format!("soltura-{}", self.seq);
        self.pendentes.push(SolturaPendente { id: id.clone(), thread_id: thread_id.to_owned(), caminhos });
        id
    }

    pub fn consumir(&mut self, thread_id: &str) -> Option<Vec<String>> {
        let mut saiu = Vec::new();
        self.pendentes.retain(|item| {
            if item.thread_id == thread_id {
                saiu.extend(item.caminhos.iter().cloned());
                false
            } else {
                true
            }
        });
        (!saiu.is_empty()).then_some(saiu)
    }

    pub fn limpar_thread(&mut self, thread_id: &str) {
        self.pendentes.retain(|item| item.thread_id != thread_id);
    }
}

pub fn carregar_rascunhos(path: &Path) -> Vec<(String, Rascunho)> {
    let Ok(raw) = std::fs::read_to_string(path) else { return Vec::new() };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn gravar_rascunhos(path: &Path, itens: &[(String, Rascunho)]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(itens).unwrap_or_else(|_| "[]".into()))
}

/// O rascunho mudou de verdade (o `composerDraftContentChanged` do T3, sem os bytes da imagem).
pub fn rascunho_mudou(antes: &Rascunho, depois: &Rascunho) -> bool {
    antes.prompt != depois.prompt
        || antes.imagens != depois.imagens
        || antes.arquivos.len() != depois.arquivos.len()
        || antes.arquivos.iter().zip(&depois.arquivos).any(|(a, b)| a.id != b.id)
}

/// Id do rascunho de anexo de uma pergunta, no formato do T3 (`questionAttachmentDraftId`), sem o ambiente remoto.
pub fn id_rascunho_pergunta(thread_id: &str, pedido: &str, pergunta: &str) -> String {
    format!("question-{thread_id}-{pedido}-{pergunta}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifica_imagem_arquivo_e_tipo_recusado() {
        assert_eq!(classificar("foto.png", ""), Classe::Imagem);
        assert_eq!(classificar("foto.PNG", "application/octet-stream"), Classe::Imagem);
        assert_eq!(classificar("relatorio.pdf", ""), Classe::Arquivo);
        assert_eq!(classificar("planilha.xlsx", ""), Classe::Arquivo);
        assert_eq!(classificar("app.rs", "text/plain"), Classe::Arquivo);
        assert_eq!(classificar("logo.svg", "image/svg+xml"), Classe::Arquivo);
        assert_eq!(classificar("raw.dng", ""), Classe::Arquivo);
        assert_eq!(classificar("foto.heic", ""), Classe::Imagem);
        assert_eq!(classificar("estranha.bmp", "image/bmp"), Classe::Arquivo);
        assert_eq!(classificar("x.xyz", "image/x-exr"), Classe::ImagemNaoSuportada);
        assert_eq!(rotulo("a.pdf", ""), "PDF");
        assert_eq!(rotulo("a.xlsx", ""), "Planilha");
        assert_eq!(rotulo("a.rs", ""), "Código");
        assert_eq!(rotulo("a.txt", ""), "Texto");
    }

    #[test]
    fn limites_avisam_e_nao_passam() {
        let ok = Candidato { nome: "a.png".into(), mime: "image/png".into(), bytes: 12, caminho: "a.png".into() };
        let grande = Candidato { nome: "b.png".into(), mime: "image/png".into(), bytes: MAX_IMAGEM + 1, caminho: "b.png".into() };
        let pdf = Candidato { nome: "c.pdf".into(), mime: "".into(), bytes: MAX_ARQUIVO + 1, caminho: "c.pdf".into() };
        let vazio = Candidato { nome: "d.txt".into(), mime: "".into(), bytes: 0, caminho: "d.txt".into() };
        let ruim = Candidato { nome: "e.xyz".into(), mime: "image/x-exr".into(), bytes: 10, caminho: "e.xyz".into() };
        let r = aceitar(0, 0, &[], &[ok.clone(), grande, pdf, vazio, ruim, ok]);
        assert_eq!(r.aceitos.len(), 1);
        assert!(r.avisos.iter().any(|a| a.contains("10 MiB")));
        assert!(r.avisos.iter().any(|a| a.contains("50 MiB")));
        assert!(r.avisos.iter().any(|a| a.contains("vazio")));
        assert!(r.avisos.iter().any(|a| a.contains("não é um tipo")));
        assert!(r.avisos.iter().any(|a| a.contains("já está")));
        let cheio = aceitar(MAX_ANEXOS, 0, &[], &[Candidato { nome: "z.txt".into(), mime: "".into(), bytes: 4, caminho: "z.txt".into() }]);
        assert!(cheio.aceitos.is_empty());
        assert!(cheio.avisos[0].contains("100"));
    }

    #[test]
    fn colar_imagem_explorer_e_caminho() {
        let existe = |p: &str| p == "C:/tmp/nota.txt" || p == "C:/tmp/a.pdf";
        assert_eq!(decidir_colar("olá", &[], false, existe), DecisaoColar::Texto);
        assert_eq!(decidir_colar("legenda", &[], true, existe), DecisaoColar::Imagem);
        assert_eq!(
            decidir_colar("", &["C:/tmp/a.pdf".into()], false, existe),
            DecisaoColar::Caminhos(vec!["C:/tmp/a.pdf".into()])
        );
        assert_eq!(
            decidir_colar("C:/tmp/nota.txt\nC:/tmp/a.pdf", &[], false, existe),
            DecisaoColar::Caminhos(vec!["C:/tmp/nota.txt".into(), "C:/tmp/a.pdf".into()])
        );
        assert_eq!(decidir_colar("não é caminho", &[], false, existe), DecisaoColar::Texto);
        assert!(linha_no_campo(&Anexo {
            id: "1".into(),
            nome: "a.pdf".into(),
            mime: "application/pdf".into(),
            bytes: 10,
            caminho: "C:/a.pdf".into(),
            classe: Classe::Arquivo,
        }).contains("PDF"));
    }

    #[test]
    fn fila_da_barra_e_rascunho_por_conversa() {
        let mut fila = FilaSoltura::default();
        fila.enfileirar("t1", vec!["a.png".into()]);
        fila.enfileirar("t1", vec!["c.png".into()]);
        fila.enfileirar("t2", vec!["b.pdf".into()]);
        assert_eq!(fila.consumir("t1"), Some(vec!["a.png".into(), "c.png".into()]));
        assert_eq!(fila.consumir("t1"), None);
        assert_eq!(fila.consumir("t2").unwrap().len(), 1);
        let dir = std::env::temp_dir().join(format!("rizoma-rascunho-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rascunhos.json");
        let item = ("nova".into(), Rascunho { prompt: "oi".into(), imagens: vec!["a.png".into()], arquivos: vec![] });
        gravar_rascunhos(&path, &[item.clone()]).unwrap();
        assert_eq!(carregar_rascunhos(&path), vec![item]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(contagem_de_miniaturas(5), (3, 2));
        assert_eq!(id_rascunho_pergunta("th", "rq", "q1"), "question-th-rq-q1");
    }
}
