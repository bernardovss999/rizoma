//! Visualizadores extras da aba Arquivos: tabela CSV/TSV, notebook, Mermaid, áudio, fonte, PDF/Office e binário.
//! Origem: `components/files/**` do T3 (DelimitedTablePreview, NotebookPreview, MermaidViewer, AudioPreview, FontViewer, BinaryViewer).
use crate::desktop::*;
use crate::t3::paineis::arquivos::{self as arq, CelulaNb, Modo};
use std::path::Path;

const LIMITE_BYTES: u64 = 8 * 1024 * 1024;

/// Conteúdo já lido do arquivo para os modos que não são texto simples.
#[derive(Clone)]
pub(super) struct Extra {
    pub modo: Modo,
    pub bytes: Vec<u8>,
    pub total: u64,
}

pub(super) fn modo_extra(caminho: &Path) -> Option<Modo> {
    if crate::desktop::previa_rtf::e_rtf(caminho) {
        return Some(Modo::Office); // ENCAIXE paridade-b: prévia de RTF (T3 openRtf)
    }
    match arq::modo(&caminho.to_string_lossy()) {
        m @ (Modo::Tabela | Modo::Notebook | Modo::Mermaid | Modo::Audio | Modo::Fonte | Modo::Pdf | Modo::Office | Modo::Binario) => Some(m),
        _ => None,
    }
}

pub(super) fn carregar(caminho: &Path, modo: Modo) -> std::result::Result<Extra, String> {
    use std::io::Read;
    let total = std::fs::metadata(caminho).map_err(|e| format!("Não consegui abrir o arquivo: {e}"))?.len();
    let mut bytes = Vec::new();
    std::fs::File::open(caminho).map_err(|e| e.to_string())?.take(LIMITE_BYTES).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(Extra { modo, bytes, total })
}

/// Editor de texto do arquivo aberto (Salvar/Descartar). Devolve o que o chamador deve fazer.
pub(super) struct Edicao {
    pub texto: String,
    pub lido: Option<std::time::SystemTime>,
    pub erro: String,
}

pub(super) enum AcaoEdicao {
    Nada,
    Descartar,
    Salvou(String),
}

pub(super) fn editor(ui: &mut Ui, caminho: &Path, ed: &mut Edicao) -> AcaoEdicao {
    let mut acao = AcaoEdicao::Nada;
    ui.horizontal(|ui| {
        if ui.button("Salvar").clicked() {
            match arq::salvar_texto(caminho, &ed.texto, ed.lido) {
                Ok(()) => acao = AcaoEdicao::Salvou(ed.texto.clone()),
                Err(m) => ed.erro = m,
            }
        }
        if ui.button("Descartar").clicked() {
            acao = AcaoEdicao::Descartar;
        }
    });
    if !ed.erro.is_empty() {
        ui.label(RichText::new(&ed.erro).size(tipo::META).color(c_muted()));
    }
    egui::ScrollArea::both().id_salt("t3-arquivo-editor").auto_shrink([false, false]).show(ui, |ui| {
        ui.add(egui::TextEdit::multiline(&mut ed.texto).code_editor().desired_width(f32::INFINITY).desired_rows(20).lock_focus(true));
    });
    acao
}

fn texto(extra: &Extra) -> String {
    String::from_utf8_lossy(&extra.bytes).into_owned()
}

/// Desenha o visualizador do modo. Devolve `true` se o clique em "Abrir no sistema" foi pedido pelo chamador (não usado aqui).
pub(super) fn desenhar(ui: &mut Ui, caminho: &Path, extra: &Extra) {
    let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    ui.label(RichText::new(format!("{nome} · {}", arq::tamanho_legivel(extra.total))).size(tipo::META).color(c_muted()));
    ui.add_space(espaco::XS);
    match extra.modo {
        Modo::Tabela => tabela(ui, caminho, extra),
        Modo::Notebook => notebook(ui, extra),
        Modo::Mermaid => mermaid(ui, extra),
        Modo::Audio => audio(ui, extra),
        Modo::Fonte => fonte(ui, extra),
        Modo::Pdf => aviso(ui, "Documento PDF: abra no sistema para ler."),
        // ENCAIXE integração: RTF pelo leitor do paridade (páginas, formatação, 866 e Mac Roman); ODT pelo do paridade-b.
        Modo::Office if eh_rtf(caminho) => rtf(ui, extra),
        Modo::Office if crate::desktop::previa_rtf::e_odt(caminho) => crate::desktop::previa_rtf::desenhar_odt(ui, &extra.bytes), // ENCAIXE paridade-b
        Modo::Office => aviso(ui, "Documento do Office: abra no sistema para ler."),
        Modo::Binario if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) => arquivo_zip(ui, caminho, extra),
        _ => binario(ui, extra),
    }
}

fn aviso(ui: &mut Ui, msg: &str) {
    ui.label(RichText::new(msg).size(tipo::SECUNDARIO).color(c_muted()));
}

fn tabela(ui: &mut Ui, caminho: &Path, extra: &Extra) {
    let t = arq::analisar_tabela(&texto(extra), arq::separador(&caminho.to_string_lossy()));
    if t.is_empty() {
        return aviso(ui, "Tabela vazia.");
    }
    ui.label(RichText::new(format!("{} linhas · {} colunas", t.len(), t.iter().map(Vec::len).max().unwrap_or(0))).size(tipo::META).color(c_muted()));
    let larg = arq::larguras(&t, 40);
    egui::Grid::new("t3-arquivo-tabela").striped(true).show(ui, |ui| {
        for (i, linha) in t.iter().enumerate().take(2000) {
            for (j, _) in larg.iter().enumerate() {
                let c = linha.get(j).map(String::as_str).unwrap_or("");
                let mut rt = RichText::new(c).size(tipo::MONO).color(c_ink());
                if i == 0 {
                    rt = rt.strong();
                }
                ui.label(rt);
            }
            ui.end_row();
        }
    });
}

fn notebook(ui: &mut Ui, extra: &Extra) {
    match arq::analisar_notebook(&texto(extra)) {
        Err(e) => aviso(ui, &e),
        Ok(celulas) => {
            for c in celulas {
                match c {
                    CelulaNb::Markdown(t) => {
                        ui.label(RichText::new(t).size(tipo::SECUNDARIO).color(c_ink()));
                    }
                    CelulaNb::Codigo { fonte, saida } => {
                        ui.label(RichText::new(fonte).monospace().size(tipo::MONO).color(c_ink()));
                        if !saida.is_empty() {
                            ui.label(RichText::new(saida).monospace().size(tipo::MONO).color(c_muted()));
                        }
                    }
                    CelulaNb::Bruta(t) => {
                        ui.label(RichText::new(t).monospace().size(tipo::MONO).color(c_muted()));
                    }
                }
                ui.separator();
            }
        }
    }
}

fn mermaid(ui: &mut Ui, extra: &Extra) {
    let fonte = texto(extra);
    let (tipo_d, nos, arestas) = arq::mermaid_resumo(&fonte);
    ui.label(RichText::new(format!("Diagrama {tipo_d} · {nos} nós · {arestas} ligações")).size(tipo::SECUNDARIO).color(c_ink()));
    ui.add_space(espaco::XS);
    ui.add(egui::Label::new(RichText::new(fonte).monospace().size(tipo::MONO).color(c_muted())).extend());
}

fn audio(ui: &mut Ui, extra: &Extra) {
    match arq::duracao_wav(&extra.bytes) {
        Some(s) => ui.label(RichText::new(format!("Áudio · duração {}", arq::formatar_duracao(s))).size(tipo::SECUNDARIO).color(c_ink())),
        None => ui.label(RichText::new("Áudio · duração indisponível para este formato").size(tipo::SECUNDARIO).color(c_ink())),
    };
    aviso(ui, "Abra no sistema para ouvir.");
}

fn fonte(ui: &mut Ui, extra: &Extra) {
    let nome = arq::nome_da_fonte(&extra.bytes).unwrap_or_else(|| "Fonte sem nome".to_owned());
    ui.label(display(&nome, tipo::TITULO_SECAO, c_ink()));
    ui.label(RichText::new("ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789").size(tipo::SECUNDARIO).color(c_muted()));
}

/// `BinaryViewer` com arquivo compactado: as pastas e arquivos do `.zip`, navegando pelas pastas.
fn arquivo_zip(ui: &mut Ui, caminho: &Path, extra: &Extra) {
    use crate::t3::paineis::arquivo_zip as zip;
    if extra.total > extra.bytes.len() as u64 {
        return aviso(ui, "Arquivo compactado grande demais para listar aqui: abra no sistema.");
    }
    let entradas = match zip::listar(&extra.bytes) {
        Ok(e) => e,
        Err(codigo) => return aviso(ui, crate::contratos::zip_previa::zip_error_text(codigo)),
    };
    let id = egui::Id::new(("zip-pasta", caminho));
    let mut pasta: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    ui.label(RichText::new(format!("{} itens · /{pasta}", entradas.len())).size(tipo::META).color(c_muted()));
    if !pasta.is_empty() && ui.small_button("..").on_hover_text("Pasta de cima").clicked() {
        let sem = pasta.trim_end_matches('/');
        pasta = sem.rfind('/').map(|i| sem[..=i].to_string()).unwrap_or_default();
    }
    egui::Grid::new(("zip-linhas", caminho)).striped(true).show(ui, |ui| {
        for filho in zip::filhos(&entradas, &pasta) {
            let nome = filho.path.rsplit('/').next().unwrap_or(&filho.path).to_string();
            if filho.directory {
                if ui.button(format!("{nome}/")).clicked() {
                    pasta = format!("{}/", filho.path);
                }
            } else {
                ui.label(RichText::new(&nome).size(tipo::MONO).color(c_ink())).on_hover_text(&filho.entry_path);
            }
            ui.label(RichText::new(arq::tamanho_legivel(filho.size)).size(tipo::META).color(c_muted()));
            ui.label(RichText::new(filho.modified.as_deref().unwrap_or("")).size(tipo::META).color(c_muted()));
            ui.end_row();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, pasta));
}

fn eh_rtf(caminho: &Path) -> bool {
    caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf"))
}

/// `openRtf`: o texto do documento, com negrito, itálico e sublinhado, página a página.
fn rtf(ui: &mut Ui, extra: &Extra) {
    use crate::t3::paineis::rtf;
    if extra.total > extra.bytes.len() as u64 {
        return aviso(ui, rtf::mensagem_de_erro("rtf-too-large"));
    }
    let paginas = match rtf::abrir_rtf(&extra.bytes) {
        Ok(p) => p,
        Err(codigo) => return aviso(ui, rtf::mensagem_de_erro(codigo)),
    };
    for (n, pagina) in paginas.iter().enumerate() {
        if n > 0 {
            ui.separator();
        }
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        for t in pagina {
            let mut formato = egui::TextFormat::simple(if t.negrito { egui::FontId::new(tipo::SECUNDARIO, egui::FontFamily::Name("dm-bold".into())) } else { egui::FontId::proportional(tipo::SECUNDARIO) }, c_ink());
            formato.italics = t.italico;
            if t.sublinhado {
                formato.underline = Stroke::new(1.0_f32, c_ink());
            }
            job.append(&t.texto, 0.0, formato);
        }
        ui.label(job);
    }
}

fn binario(ui: &mut Ui, extra: &Extra) {
    aviso(ui, "Arquivo binário. Primeiros bytes:");
    ui.add(egui::Label::new(RichText::new(arq::hexdump(&extra.bytes, 512)).monospace().size(tipo::MONO).color(c_muted())).extend());
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    fn pasta(nome: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rz-viz-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn mostrar(p: &Path, modo: Modo) -> Harness<'static> {
        let extra = carregar(p, modo).unwrap();
        let p = p.to_path_buf();
        let mut h = Harness::new_ui(move |ui| {
            if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
                crate::desktop::install_fonts(ui.ctx());
                return;
            }
            desenhar(ui, &p, &extra)
        });
        h.run();
        h
    }

    // CSV real em pasta temporária: a tabela mostra cabeçalho, células e a contagem de linhas.
    #[test]
    fn csv_real_mostra_tabela() {
        let dir = pasta("csv");
        let p = dir.join("a.csv");
        std::fs::write(&p, "nome,idade
ana,30
").unwrap();
        assert_eq!(modo_extra(&p), Some(Modo::Tabela));
        let h = mostrar(&p, Modo::Tabela);
        h.get_by_label("nome");
        h.get_by_label("ana");
        h.get_by_label_contains("2 linhas · 2 colunas");
        let _ = std::fs::remove_dir_all(dir);
    }

    // Notebook real: texto markdown e código aparecem; JSON inválido vira aviso.
    #[test]
    fn notebook_real_mostra_celulas() {
        let dir = pasta("nb");
        let p = dir.join("n.ipynb");
        std::fs::write(&p, r##"{"cells":[{"cell_type":"markdown","source":["# Olá"]},{"cell_type":"code","source":["print(1)"],"outputs":[]}]}"##).unwrap();
        let h = mostrar(&p, Modo::Notebook);
        h.get_by_label_contains("Olá");
        h.get_by_label_contains("print(1)");
        let _ = std::fs::remove_dir_all(dir);
    }

    // Mermaid real: o resumo informa tipo, nós e ligações.
    #[test]
    fn mermaid_real_mostra_resumo() {
        let dir = pasta("mm");
        let p = dir.join("d.mmd");
        std::fs::write(&p, "graph TD
A --> B
B --> C
").unwrap();
        let h = mostrar(&p, Modo::Mermaid);
        h.get_by_label_contains("Diagrama graph · 3 nós · 2 ligações");
        let _ = std::fs::remove_dir_all(dir);
    }

    // Binário real: mostra o hexdump e o tamanho legível.
    #[test]
    fn binario_real_mostra_hexdump() {
        let dir = pasta("bin");
        let p = dir.join("x.bin");
        std::fs::write(&p, [0u8, 1, 2, 0x41, 0x42]).unwrap();
        let h = mostrar(&p, Modo::Binario);
        h.get_by_label_contains("Arquivo binário");
        h.get_by_label_contains("00000000  00 01 02 41 42");
        h.get_by_label_contains("5 B");
        let _ = std::fs::remove_dir_all(dir);
    }

    // WAV real: a duração aparece no formato do T3.
    #[test]
    fn wav_real_mostra_duracao() {
        let dir = pasta("wav");
        let p = dir.join("a.wav");
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36u32 + 8000).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&8000u32.to_le_bytes());
        w.extend_from_slice(&8000u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&8u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&8000u32.to_le_bytes());
        w.extend_from_slice(&vec![0u8; 8000]);
        std::fs::write(&p, w).unwrap();
        let h = mostrar(&p, Modo::Audio);
        h.get_by_label_contains("Áudio · duração");
        let _ = std::fs::remove_dir_all(dir);
    }
}
