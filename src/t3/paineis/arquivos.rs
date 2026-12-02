//! Visualizadores de arquivo: modo por extensão, CSV/TSV, notebook, Mermaid, áudio, fonte, binário, breadcrumbs.
//! Origem: filePreviewMode.ts, DelimitedTablePreview.tsx, NotebookPreview.tsx, MermaidViewer.tsx, AudioPreview.tsx,
//! FontViewer.tsx, BinaryViewer.tsx, FileBreadcrumbs.tsx, fileLineReveal.ts, filePath.ts, previewFailureMessages.ts.
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Texto,
    Markdown,
    Imagem,
    Tabela,
    Notebook,
    Mermaid,
    Audio,
    Fonte,
    Pdf,
    Office,
    Binario,
}

fn extensao(caminho: &str) -> String {
    Path::new(caminho).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// `filePreviewMode`: como o arquivo é mostrado, pela extensão.
pub fn modo(caminho: &str) -> Modo {
    match extensao(caminho).as_str() {
        "md" | "markdown" | "mdx" => Modo::Markdown,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" => Modo::Imagem,
        "csv" | "tsv" => Modo::Tabela,
        "ipynb" => Modo::Notebook,
        "mmd" | "mermaid" => Modo::Mermaid,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "opus" => Modo::Audio,
        "ttf" | "otf" | "woff" | "woff2" => Modo::Fonte,
        "pdf" => Modo::Pdf,
        "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" => Modo::Office,
        "zip" | "gz" | "tar" | "7z" | "exe" | "dll" | "bin" | "so" | "dylib" | "wasm" | "class" | "jar" | "mp4" | "mov" | "mkv" => Modo::Binario,
        _ => Modo::Texto,
    }
}

/// Tabela de texto delimitado (aspas duplas, `""` escapa, quebra de linha dentro de aspas).
pub fn analisar_tabela(texto: &str, separador: char) -> Vec<Vec<String>> {
    let mut linhas = Vec::new();
    let mut linha = Vec::new();
    let mut celula = String::new();
    let mut aspas = false;
    let mut chars = texto.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if aspas && chars.peek() == Some(&'"') => {
                celula.push('"');
                chars.next();
            }
            // Aspa no meio de uma célula (`5" tubo`) é texto; só abre célula entre aspas no começo dela.
            '"' if aspas || celula.is_empty() => aspas = !aspas,
            '"' => celula.push('"'),
            c if c == separador && !aspas => linha.push(std::mem::take(&mut celula)),
            '\r' if !aspas => {}
            '\n' if !aspas => {
                linha.push(std::mem::take(&mut celula));
                linhas.push(std::mem::take(&mut linha));
            }
            c => celula.push(c),
        }
    }
    if !celula.is_empty() || !linha.is_empty() {
        linha.push(celula);
        linhas.push(linha);
    }
    linhas
}

pub fn separador(caminho: &str) -> char {
    if extensao(caminho) == "tsv" { '\t' } else { ',' }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Aspas {
    Fora,
    Dentro,
    Fechada,
}

/// `createCsvPreviewDetector` do T3: acha `,` ou `;` olhando os primeiros registros (fora de aspas) e comparando-os
/// com o cabeçalho até um deles separar os dois; empate duradouro fica com a vírgula. O Excel em português grava `;`.
pub fn detectar_separador_csv(texto: &str) -> char {
    struct Detector {
        cab_virgulas: usize,
        cab_pontos: usize,
        virgulas: usize,
        pontos: usize,
        no_cabecalho: bool,
        registros: usize,
        com_conteudo: bool,
        aspas: Aspas,
        inicio_com_aspas: bool,
        inicio_de_campo: bool,
        depois_de_cr: bool,
    }
    impl Detector {
        fn fim_de_registro(&mut self) -> Option<char> {
            let (conteudo, virgulas, pontos) = (self.com_conteudo, self.virgulas, self.pontos);
            self.com_conteudo = false;
            self.virgulas = 0;
            self.pontos = 0;
            if !conteudo {
                return None;
            }
            if self.no_cabecalho {
                self.no_cabecalho = false;
                self.cab_virgulas = virgulas;
                self.cab_pontos = pontos;
                return (pontos == 0).then_some(',');
            }
            self.registros += 1;
            if pontos != self.cab_pontos {
                return Some(',');
            }
            (self.cab_virgulas == 0 || virgulas != self.cab_virgulas).then_some(';')
        }
    }
    let mut d = Detector { cab_virgulas: 0, cab_pontos: 0, virgulas: 0, pontos: 0, no_cabecalho: true, registros: 0, com_conteudo: false, aspas: Aspas::Fora, inicio_com_aspas: false, inicio_de_campo: true, depois_de_cr: false };
    for c in texto.trim_start_matches('\u{feff}').chars() {
        if d.depois_de_cr {
            d.depois_de_cr = false;
            if c == '\n' {
                continue;
            }
        }
        if d.aspas == Aspas::Dentro {
            d.com_conteudo = true;
            if c == '"' {
                d.aspas = Aspas::Fechada;
            }
            continue;
        }
        if d.aspas == Aspas::Fechada {
            if c == '"' {
                d.aspas = Aspas::Dentro;
                continue;
            }
            d.aspas = Aspas::Fora;
            // O primeiro campo do registro tem aspas com qualquer separador; o que vem depois do fecho decide.
            if d.inicio_com_aspas {
                d.inicio_com_aspas = false;
                if c == ',' || c == ';' {
                    return c;
                }
            }
        }
        if c == '\n' || c == '\r' {
            if let Some(achado) = d.fim_de_registro() {
                return achado;
            }
            d.depois_de_cr = c == '\r';
            d.inicio_de_campo = true;
            continue;
        }
        let inicio_do_registro = !d.com_conteudo;
        d.com_conteudo = true;
        if c == '"' && d.inicio_de_campo {
            d.aspas = Aspas::Dentro;
            d.inicio_com_aspas = inicio_do_registro;
        } else if c == ',' {
            d.virgulas += 1;
        } else if c == ';' {
            d.pontos += 1;
        }
        d.inicio_de_campo = c == ',' || c == ';';
    }
    // Fim da amostra (completa): fecha o registro em andamento.
    if (d.no_cabecalho || d.com_conteudo) && d.aspas != Aspas::Dentro && let Some(achado) = d.fim_de_registro() {
        return achado;
    }
    if d.registros > 0 || d.no_cabecalho {
        return ',';
    }
    if d.cab_pontos > d.cab_virgulas { ';' } else { ',' }
}

/// O separador de um arquivo da tabela: `.tsv` é tabulação; `.csv`, o que `detectar_separador_csv` achar.
pub fn separador_do_texto(caminho: &str, texto: &str) -> char {
    if extensao(caminho) == "tsv" { '\t' } else { detectar_separador_csv(texto) }
}

/// A tabela de um arquivo `.csv`/`.tsv`: separador achado e linhas em branco antes do cabeçalho ignoradas (o cabeçalho é
/// a primeira linha com texto).
pub fn tabela_do_arquivo(caminho: &str, texto: &str) -> Vec<Vec<String>> {
    let mut tabela = analisar_tabela(texto, separador_do_texto(caminho, texto));
    let em_branco = tabela.iter().take_while(|l| l.iter().all(String::is_empty)).count();
    tabela.drain(..em_branco);
    tabela
}

/// Largura de cada coluna em caracteres (limitada a `max`).
pub fn larguras(tabela: &[Vec<String>], max: usize) -> Vec<usize> {
    let cols = tabela.iter().map(Vec::len).max().unwrap_or(0);
    (0..cols).map(|i| tabela.iter().filter_map(|l| l.get(i)).map(|c| c.chars().count()).max().unwrap_or(0).min(max)).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CelulaNb {
    Markdown(String),
    Codigo { fonte: String, saida: String },
    Bruta(String),
}

/// Células de um notebook Jupyter (`.ipynb`); `fonte` pode ser texto ou lista de linhas.
pub fn analisar_notebook(json: &str) -> Result<Vec<CelulaNb>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Notebook ilegível: {e}"))?;
    let celulas = v.get("cells").and_then(|c| c.as_array()).ok_or("Notebook sem células.")?;
    let junta = |x: Option<&serde_json::Value>| match x {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(a)) => a.iter().filter_map(|l| l.as_str()).collect::<String>(),
        _ => String::new(),
    };
    Ok(celulas
        .iter()
        .map(|c| {
            let fonte = junta(c.get("source"));
            match c.get("cell_type").and_then(|t| t.as_str()) {
                Some("markdown") => CelulaNb::Markdown(fonte),
                Some("code") => {
                    let saida = c
                        .get("outputs")
                        .and_then(|o| o.as_array())
                        .map(|o| {
                            o.iter()
                                .map(|s| {
                                    if s.get("text").is_some() {
                                        junta(s.get("text"))
                                    } else if let Some(d) = s.get("data") {
                                        crate::contratos::saida_notebook::dados(d) // T3 #40998: saída só em HTML também aparece
                                    } else {
                                        junta(s.get("evalue"))
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("")
                        })
                        // T3 #39643: a saída gravada no notebook pode ter cores de terminal; a prévia mostra o texto.
                        .map(|s| crate::contratos::saida_terminal::terminal_output_plain_text(&s))
                        .unwrap_or_default();
                    CelulaNb::Codigo { fonte, saida }
                }
                _ => CelulaNb::Bruta(fonte),
            }
        })
        .collect())
}

/// Tipo do diagrama Mermaid (primeira palavra útil) e os nós/arestas contados de forma simples.
pub fn mermaid_resumo(fonte: &str) -> (String, usize, usize) {
    let linhas: Vec<&str> = fonte.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("%%")).collect();
    let tipo = linhas.first().map(|l| l.split_whitespace().next().unwrap_or("").to_owned()).unwrap_or_default();
    let arestas = linhas.iter().skip(1).filter(|l| l.contains("-->") || l.contains("---") || l.contains("->>") || l.contains("-->>")).count();
    let mut nos = std::collections::BTreeSet::new();
    for l in linhas.iter().skip(1) {
        for parte in l.split(['-', '>', '|', '=']).map(str::trim).filter(|p| !p.is_empty()) {
            let id: String = parte.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !id.is_empty() && !matches!(id.as_str(), "end" | "subgraph" | "style" | "classDef" | "class" | "participant" | "title") {
                nos.insert(id);
            }
        }
    }
    (tipo, nos.len(), arestas)
}

/// Duração de um WAV em segundos (cabeçalho RIFF); outros formatos devolvem `None`.
pub fn duracao_wav(bytes: &[u8]) -> Option<f64> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12;
    let (mut taxa_bytes, mut dados) = (0u32, None);
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let tam = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        if id == b"fmt " && pos + 20 <= bytes.len() {
            taxa_bytes = u32::from_le_bytes(bytes[pos + 16..pos + 20].try_into().ok()?);
        } else if id == b"data" {
            dados = Some(tam.min(bytes.len().saturating_sub(pos + 8)));
            break;
        }
        pos += 8 + tam + (tam & 1);
    }
    (taxa_bytes > 0).then_some(dados? as f64 / f64::from(taxa_bytes))
}

pub fn formatar_duracao(s: f64) -> String {
    let t = s.max(0.0).round() as u64;
    format!("{}:{:02}", t / 60, t % 60)
}

/// Nome interno da fonte (tabela `name`, id 4 = nome completo, senão id 1) de TTF/OTF.
pub fn nome_da_fonte(bytes: &[u8]) -> Option<String> {
    let u16be = |o: usize| bytes.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let u32be = |o: usize| bytes.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let tabelas = u16be(4)?;
    let mut nome_off = None;
    for i in 0..tabelas {
        let r = 12 + i * 16;
        if bytes.get(r..r + 4)? == b"name" {
            nome_off = Some(u32be(r + 8)?);
        }
    }
    let base = nome_off?;
    let n = u16be(base + 2)?;
    let armazenamento = base + u16be(base + 4)?;
    let mut melhor: Option<(usize, String)> = None;
    for i in 0..n {
        let r = base + 6 + i * 12;
        let (plataforma, id, tam, off) = (u16be(r)?, u16be(r + 6)?, u16be(r + 8)?, u16be(r + 10)?);
        if id != 4 && id != 1 {
            continue;
        }
        let dados = bytes.get(armazenamento + off..armazenamento + off + tam)?;
        let texto = if plataforma == 3 || plataforma == 0 {
            String::from_utf16_lossy(&dados.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
        } else {
            String::from_utf8_lossy(dados).into_owned()
        };
        let prioridade = if id == 4 { 2 } else { 1 };
        if melhor.as_ref().is_none_or(|(p, _)| prioridade > *p) {
            melhor = Some((prioridade, texto));
        }
    }
    melhor.map(|(_, t)| t).filter(|t| !t.is_empty())
}

/// Hexdump de até `max` bytes: `00000000  48 65 …  |He…|`.
pub fn hexdump(bytes: &[u8], max: usize) -> String {
    bytes
        .iter()
        .take(max)
        .copied()
        .collect::<Vec<u8>>()
        .chunks(16)
        .enumerate()
        .map(|(i, c)| {
            let hex: String = (0..16).map(|j| c.get(j).map(|b| format!("{b:02x} ")).unwrap_or_else(|| "   ".into())).collect();
            let asc: String = c.iter().map(|b| if (0x20..0x7f).contains(b) { *b as char } else { '.' }).collect();
            format!("{:08x}  {hex} |{asc}|", i * 16)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn tamanho_legivel(bytes: u64) -> String {
    const U: [&str; 4] = ["B", "KB", "MB", "GB"];
    let (mut v, mut i) = (bytes as f64, 0);
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", U[i]).replace('.', ",") }
}

/// `FileBreadcrumbs`: cada pasta do caminho com o caminho acumulado até ela.
pub fn migalhas(caminho_relativo: &str) -> Vec<(String, String)> {
    let mut acc = String::new();
    caminho_relativo
        .replace('\\', "/")
        .split('/')
        .filter(|p| !p.is_empty())
        .map(|p| {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(p);
            (p.to_owned(), acc.clone())
        })
        .collect()
}

/// `fileLineReveal`: `src/a.rs:42` ou `src/a.rs:42:7` -> (caminho, linha). Letra de unidade do Windows é preservada.
pub fn caminho_e_linha(destino: &str) -> (String, Option<u32>) {
    let partes: Vec<&str> = destino.rsplitn(3, ':').collect();
    let numero = |s: &str| s.parse::<u32>().ok().filter(|n| *n > 0);
    match partes.as_slice() {
        [col, lin, resto] if numero(col).is_some() && numero(lin).is_some() => ((*resto).to_owned(), numero(lin)),
        [lin, resto, ..] if numero(lin).is_some() && !resto.is_empty() => (destino[..destino.len() - lin.len() - 1].to_owned(), numero(lin)),
        _ => (destino.to_owned(), None),
    }
}

/// Lê no máximo `limite` bytes de `caminho`; devolve (texto, truncado). Texto grande é paginado pelo chamador.
pub fn ler_limitado(caminho: &Path, limite: usize) -> Result<(String, bool), String> {
    use std::io::Read;
    let f = std::fs::File::open(caminho).map_err(|e| format!("Não consegui abrir o arquivo: {e}"))?;
    let mut buf = Vec::new();
    f.take(limite as u64 + 1).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let cortado = buf.len() > limite;
    buf.truncate(limite);
    if buf.contains(&0) {
        return Err("Arquivo binário: não dá para mostrar como texto.".into());
    }
    Ok((String::from_utf8_lossy(&buf).into_owned(), cortado))
}

/// Pastas abertas da árvore, lembradas por projeto (`fileTreeExpansion` do T3): caminhos relativos em JSON.
pub fn expansao_para_json(raiz: &Path, abertas: &[std::path::PathBuf]) -> String {
    let mut rel: Vec<String> = abertas.iter().map(|p| p.strip_prefix(raiz).unwrap_or(p).to_string_lossy().replace('\\', "/")).collect();
    rel.sort();
    serde_json::to_string(&rel).unwrap_or_else(|_| "[]".into())
}

/// Lê de volta as pastas abertas; JSON ruim ou pasta que sumiu não entram.
pub fn expansao_de_json(raiz: &Path, texto: &str) -> Vec<std::path::PathBuf> {
    serde_json::from_str::<Vec<String>>(texto).unwrap_or_default().into_iter().map(|r| raiz.join(r)).filter(|p| p.is_dir()).collect()
}

/// Grava o texto editado sem deixar o arquivo pela metade (escreve num temporário e renomeia). Se o arquivo mudou no
/// disco depois de lido (`lido`), recusa em vez de sobrescrever (`fileSaveCoordinator` do T3).
pub fn salvar_texto(caminho: &Path, novo: &str, lido: Option<std::time::SystemTime>) -> Result<(), String> {
    let atual = std::fs::metadata(caminho).and_then(|m| m.modified()).ok();
    if lido.is_some() && atual.is_some() && lido != atual {
        return Err("O arquivo mudou no disco depois que você abriu. Feche e abra de novo para não perder as mudanças.".into());
    }
    let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = caminho.with_file_name(format!(".{nome}.rizoma-tmp"));
    std::fs::write(&tmp, novo).map_err(|e| format!("Não consegui salvar: {e}"))?;
    std::fs::rename(&tmp, caminho).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Não consegui salvar: {e}")
    })
}

/// Data de modificação do arquivo (para detectar mudança externa antes de salvar).
pub fn modificado_em(caminho: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(caminho).and_then(|m| m.modified()).ok()
}

/// Linhas `[de, de+tam)` de um texto grande (`LargeTextViewer` mostra uma janela por vez).
pub fn janela_de_linhas(texto: &str, de: usize, tam: usize) -> (Vec<&str>, usize) {
    let total = texto.lines().count();
    (texto.lines().skip(de).take(tam).collect(), total)
}

/// Mensagem de falha de prévia (`previewFailureMessages`).
pub fn mensagem_de_falha(codigo: &str) -> &'static str {
    match codigo {
        "too-large" => "O arquivo é grande demais para a prévia.",
        "unsupported" => "Este tipo de arquivo não tem prévia.",
        "not-found" => "O arquivo não existe mais.",
        "decode" => "Não foi possível decodificar o arquivo.",
        _ => "Não foi possível mostrar a prévia.",
    }
}

#[cfg(test)]
mod tests_expansao {
    use super::*;

    // Pastas reais: as abertas voltam depois de fechar e abrir; a que foi apagada some.
    #[test]
    fn expansao_volta_e_ignora_pasta_apagada() {
        let raiz = std::env::temp_dir().join(format!("rz-exp-{}", std::process::id()));
        std::fs::create_dir_all(raiz.join("a/b")).unwrap();
        std::fs::create_dir_all(raiz.join("c")).unwrap();
        let json = expansao_para_json(&raiz, &[raiz.join("a"), raiz.join("a/b"), raiz.join("c")]);
        std::fs::remove_dir_all(raiz.join("c")).unwrap();
        let lidas = expansao_de_json(&raiz, &json);
        assert_eq!(lidas, vec![raiz.join("a"), raiz.join("a/b")]);
        assert!(expansao_de_json(&raiz, "lixo").is_empty());
        let _ = std::fs::remove_dir_all(raiz);
    }
}

#[cfg(test)]
mod tests_salvar {
    use super::*;

    // Arquivo real: salvar troca o conteúdo sem deixar temporário; se o arquivo mudou por fora, recusa e não sobrescreve.
    #[test]
    fn salvar_grava_e_recusa_quando_mudou_por_fora() {
        let dir = std::env::temp_dir().join(format!("rz-salvar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.txt");
        std::fs::write(&p, "antigo").unwrap();
        let lido = modificado_em(&p);
        salvar_texto(&p, "novo", lido).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "novo");
        assert!(!dir.join(".a.txt.rizoma-tmp").exists());
        let velho = Some(std::time::SystemTime::UNIX_EPOCH);
        let e = salvar_texto(&p, "outro", velho).unwrap_err();
        assert!(e.contains("mudou no disco"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "novo");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/csv-ponto-e-virgula-virava-uma-coluna.rs"]
mod csv_ponto_e_virgula;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modo_por_extensao() {
        assert_eq!(modo("a/b.CSV"), Modo::Tabela);
        assert_eq!(modo("x.ipynb"), Modo::Notebook);
        assert_eq!(modo("d.mmd"), Modo::Mermaid);
        assert_eq!(modo("a.mp3"), Modo::Audio);
        assert_eq!(modo("f.woff2"), Modo::Fonte);
        assert_eq!(modo("r.pdf"), Modo::Pdf);
        assert_eq!(modo("p.pptx"), Modo::Office);
        assert_eq!(modo("t.rs"), Modo::Texto);
        assert_eq!(modo("sem_extensao"), Modo::Texto);
        assert_eq!(modo("a.zip"), Modo::Binario);
        assert_eq!(modo("README.md"), Modo::Markdown);
    }

    #[test]
    fn tabela_com_aspas_virgulas_e_quebras() {
        let t = analisar_tabela("nome,obs\n\"Silva, Ana\",\"disse \"\"oi\"\"\"\n\"a\nb\",x\r\n", ',');
        assert_eq!(t[0], ["nome", "obs"]);
        assert_eq!(t[1], ["Silva, Ana", "disse \"oi\""]);
        assert_eq!(t[2], ["a\nb", "x"]);
        assert_eq!(t.len(), 3);
        assert_eq!(analisar_tabela("a\tb\n1\t2", '\t')[1], ["1", "2"]);
        assert_eq!(separador("x.tsv"), '\t');
        assert_eq!(larguras(&t, 5), [5, 5]);
        assert!(analisar_tabela("", ',').is_empty());
    }

    #[test]
    fn notebook_le_celulas_e_saidas() {
        let nb = r##"{"cells":[{"cell_type":"markdown","source":["# T\n","texto"]},
          {"cell_type":"code","source":"print(1)","outputs":[{"output_type":"stream","text":["1\n"]},{"data":{"text/plain":["2"]}}]},
          {"cell_type":"raw","source":"x"}]}"##;
        let c = analisar_notebook(nb).unwrap();
        assert_eq!(c[0], CelulaNb::Markdown("# T\ntexto".into()));
        assert_eq!(c[1], CelulaNb::Codigo { fonte: "print(1)".into(), saida: "1\n2".into() });
        assert_eq!(c[2], CelulaNb::Bruta("x".into()));
        assert!(analisar_notebook("{}").is_err());
        assert!(analisar_notebook("nada").is_err());
    }

    #[test]
    fn mermaid_resume_tipo_nos_e_arestas() {
        let (tipo, nos, arestas) = mermaid_resumo("%% c\nflowchart TD\n  A[Início] --> B\n  B --> C\n");
        assert_eq!(tipo, "flowchart");
        assert_eq!(nos, 3);
        assert_eq!(arestas, 2);
    }

    #[test]
    fn wav_duracao_e_formato() {
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&[1, 0, 1, 0]);
        w.extend_from_slice(&8000u32.to_le_bytes());
        w.extend_from_slice(&8000u32.to_le_bytes());
        w.extend_from_slice(&[1, 0, 8, 0]);
        w.extend_from_slice(b"data");
        w.extend_from_slice(&24000u32.to_le_bytes());
        w.extend(std::iter::repeat_n(0u8, 24000));
        assert_eq!(duracao_wav(&w), Some(3.0));
        assert_eq!(formatar_duracao(65.4), "1:05");
        assert_eq!(duracao_wav(b"nao e wav"), None);
    }

    #[test]
    fn fonte_le_o_nome_da_tabela_name() {
        // Fonte mínima: cabeçalho com 1 tabela `name` com um registro (plataforma 1, id 4) "Teste".
        let mut f = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        f.extend_from_slice(b"name");
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&28u32.to_be_bytes());
        f.extend_from_slice(&30u32.to_be_bytes());
        f.extend_from_slice(&[0, 0, 0, 1, 0, 18]); // formato, contagem=1, offset das strings=18
        f.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 4, 0, 5, 0, 0]); // plataforma 1, id 4, tam 5, off 0
        f.extend_from_slice(b"Teste");
        assert_eq!(nome_da_fonte(&f).as_deref(), Some("Teste"));
        assert_eq!(nome_da_fonte(b"xx"), None);
    }

    #[test]
    fn hexdump_tamanho_e_migalhas() {
        let h = hexdump(b"Hello, world! 0123456789", 32);
        assert!(h.starts_with("00000000  48 65 6c 6c"));
        assert!(h.contains("|Hello, world! 01|"));
        assert_eq!(h.lines().count(), 2);
        assert_eq!(hexdump(b"abc", 2).lines().count(), 1);
        assert_eq!(tamanho_legivel(512), "512 B");
        assert_eq!(tamanho_legivel(1536), "1,5 KB");
        assert_eq!(migalhas("src\\a/b.rs"), [("src".to_owned(), "src".to_owned()), ("a".to_owned(), "src/a".to_owned()), ("b.rs".to_owned(), "src/a/b.rs".to_owned())]);
    }

    #[test]
    fn caminho_e_linha_aceita_coluna_e_unidade_do_windows() {
        assert_eq!(caminho_e_linha("src/a.rs:42"), ("src/a.rs".into(), Some(42)));
        assert_eq!(caminho_e_linha("src/a.rs:42:7"), ("src/a.rs".into(), Some(42)));
        assert_eq!(caminho_e_linha("C:\\x\\a.rs"), ("C:\\x\\a.rs".into(), None));
        assert_eq!(caminho_e_linha("C:\\x\\a.rs:9"), ("C:\\x\\a.rs".into(), Some(9)));
        assert_eq!(caminho_e_linha("a.rs:0"), ("a.rs:0".into(), None));
    }

    #[test]
    fn leitura_limitada_trunca_recusa_binario_e_janela() {
        let dir = std::env::temp_dir().join(format!("rz-vis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = dir.join("t.txt");
        std::fs::write(&t, "l1\nl2\nl3\nl4\n").unwrap();
        let (txt, cortado) = ler_limitado(&t, 5).unwrap();
        assert!(cortado);
        assert_eq!(txt, "l1\nl2");
        assert!(!ler_limitado(&t, 100).unwrap().1);
        let b = dir.join("b.bin");
        std::fs::write(&b, [1u8, 0, 2]).unwrap();
        assert!(ler_limitado(&b, 10).unwrap_err().contains("binário"));
        assert!(ler_limitado(&dir.join("nada"), 10).is_err());
        let (j, total) = janela_de_linhas("a\nb\nc\nd", 1, 2);
        assert_eq!((j, total), (vec!["b", "c"], 4));
        assert_eq!(mensagem_de_falha("too-large"), "O arquivo é grande demais para a prévia.");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// O que "Copiar conteúdo" copia (`FilePreviewPanel`, T3 #34769): o texto inteiro do arquivo aberto. Mídia, documento
/// e arquivo cortado (lido só em parte) não oferecem a cópia; texto vazio também não.
pub fn conteudo_copiavel(midia_ou_documento: bool, conteudo: Option<&str>) -> Option<&str> {
    let texto = conteudo?;
    if midia_ou_documento || texto.is_empty() || texto.contains("(arquivo cortado em") {
        return None;
    }
    Some(texto)
}

/// As linhas (a partir de 1) em que a busca no arquivo casa, sem diferenciar maiúsculas (T3 #39616).
pub fn linhas_que_casam(texto: &str, consulta: &str) -> Vec<u32> {
    let q = consulta.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    texto.lines().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q)).map(|(i, _)| i as u32 + 1).collect()
}
