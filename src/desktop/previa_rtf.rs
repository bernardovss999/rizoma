//! Prévia de RTF na aba Arquivos (T3 `openRtf` em extendedDocumentPreview.ts): o documento lido em páginas, com
//! negrito, itálico e sublinhado, em vez do código RTF cru. A leitura fica em `crate::t3::paridade_b::rtf`.
use crate::desktop::*;
use crate::t3::paridade_b::rtf::{abrir_rtf, Pagina};
use eframe::egui::text::{LayoutJob, TextFormat};

/// O arquivo é RTF (pela extensão)?
pub(in crate::desktop) fn e_rtf(caminho: &std::path::Path) -> bool {
    caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf"))
}

fn trabalho_da_pagina(p: &Pagina) -> LayoutJob {
    let mut job = LayoutJob::default();
    for t in p {
        let fonte = if t.negrito { font(tipo::CORPO, "dm-bold") } else { FontId::proportional(tipo::CORPO) };
        let formato = TextFormat {
            font_id: fonte,
            color: c_ink(),
            italics: t.italico,
            underline: if t.sublinhado { Stroke::new(1.0_f32, c_ink()) } else { Stroke::NONE },
            ..Default::default()
        };
        job.append(&t.texto, 0.0, formato);
    }
    job
}

/// O arquivo é um texto OpenDocument (.odt)?
pub(in crate::desktop) fn e_odt(caminho: &std::path::Path) -> bool {
    caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("odt"))
}

/// Desenha o RTF lido; um RTF que não abre mostra o motivo.
pub(in crate::desktop) fn desenhar(ui: &mut Ui, bytes: &[u8]) {
    desenhar_paginas(ui, abrir_rtf(bytes).map_err(|e| e.mensagem()));
}

/// Desenha o .odt lido (T3 openDocument, #40509); um documento que não abre mostra o motivo.
pub(in crate::desktop) fn desenhar_odt(ui: &mut Ui, bytes: &[u8]) {
    desenhar_paginas(ui, crate::t3::paridade_b::odt::abrir_odt(bytes).map_err(|e| e.mensagem()));
}

fn desenhar_paginas(ui: &mut Ui, lido: std::result::Result<Vec<Pagina>, &'static str>) {
    match lido {
        Err(erro) => {
            ui.label(RichText::new(erro).size(tipo::SECUNDARIO).color(c_muted()));
        }
        Ok(paginas) => {
            let total = paginas.len();
            egui::ScrollArea::vertical().id_salt("previa-rtf").auto_shrink([false, false]).show(ui, |ui| {
                for (i, p) in paginas.iter().enumerate() {
                    if total > 1 {
                        ui.label(RichText::new(format!("Página {} de {total}", i + 1)).size(tipo::META).color(c_muted()));
                    }
                    let mut job = trabalho_da_pagina(p);
                    job.wrap.max_width = ui.available_width();
                    ui.add(egui::Label::new(job).wrap().selectable(true));
                    if i + 1 < total {
                        ui.separator();
                    }
                }
            });
        }
    }
}
