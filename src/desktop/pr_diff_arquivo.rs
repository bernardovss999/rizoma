//! O diff de cada arquivo na aba Código do PR, com as linhas longas cortadas e a nota do corte em destaque
//! (`PullRequestCodeTab.tsx` e `cutLineNotes.ts` do T3; no servidor, `diffFileSection` e `truncateLongDiffLines` de
//! `diffFileRevisions.ts`, com `WITHHELD_FILE_MAX_LINE_LENGTH = 1000` de `GitHubPullRequestApi.ts`).
//!
//! O GitHub não dá diff por arquivo: o T3 baixa o diff inteiro do PR, recorta a seção do arquivo e corta as linhas do
//! corpo que passam de 1.000 caracteres, com " …[N more characters]" no fim. O cliente pinta essa nota em tom de
//! aviso, para não ser lida como código. Aqui o `gh pr diff` roda numa thread à parte, uma vez por PR.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use super::*;
use crate::contratos::linhas_cortadas::{cut_line_note, cut_line_note_start};
use eframe::egui::text::LayoutJob;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// O limite de caracteres por linha do corpo do diff (`WITHHELD_FILE_MAX_LINE_LENGTH`).
pub(crate) const MAX_LINHA: usize = 1_000;
const ENTRADA: &str = "diff --git ";

/// Os caminhos do cabeçalho `diff --git a/x b/y` (o novo, senão o velho), sem o prefixo.
fn caminho_da_entrada(cabecalho: &str) -> Option<String> {
    let mut novo = None;
    let mut velho = None;
    for linha in cabecalho.lines() {
        if let Some(p) = linha.strip_prefix("+++ ") {
            novo = (p != "/dev/null").then(|| p.strip_prefix("b/").unwrap_or(p).to_owned());
        } else if let Some(p) = linha.strip_prefix("--- ") {
            velho = (p != "/dev/null").then(|| p.strip_prefix("a/").unwrap_or(p).to_owned());
        } else if let Some(p) = linha.strip_prefix("rename to ") {
            novo = Some(p.to_owned());
        }
    }
    if novo.is_none() && velho.is_none() {
        // Sem +++/--- (binário ou só modo): o "b/..." do fim da primeira linha.
        let primeira = cabecalho.lines().next()?.strip_prefix(ENTRADA)?;
        return primeira.rsplit_once(" b/").map(|(_, b)| b.to_owned());
    }
    novo.or(velho)
}

/// A seção de um arquivo num patch de vários (`diffFileSection`); `None` quando nenhuma seção nomeia o caminho.
pub(crate) fn secao_do_arquivo(patch: &str, caminho: &str) -> Option<String> {
    let mut inicios: Vec<usize> = Vec::new();
    if patch.starts_with(ENTRADA) {
        inicios.push(0);
    }
    inicios.extend(patch.match_indices(&format!("\n{ENTRADA}")).map(|(i, _)| i + 1));
    for (n, &inicio) in inicios.iter().enumerate() {
        let fim = inicios.get(n + 1).copied().unwrap_or(patch.len());
        let secao = &patch[inicio..fim];
        // Só o cabeçalho nomeia o arquivo; os trechos podem ter megabytes.
        let cabecalho = secao.find("\n@@").map_or(secao, |h| &secao[..h]);
        if caminho_da_entrada(cabecalho).as_deref() == Some(caminho) {
            return Some(secao.to_owned());
        }
    }
    None
}

/// Corta as linhas do corpo que passam de `maximo` e diz quanto saiu; os cabeçalhos ficam inteiros
/// (`truncateLongDiffLines`).
pub(crate) fn cortar_linhas_longas(patch: &str, maximo: usize) -> String {
    let mut no_corpo = false;
    patch
        .split('\n')
        .map(|linha| {
            if linha.starts_with(ENTRADA) {
                no_corpo = false;
            } else if linha.starts_with("@@") {
                no_corpo = true;
            }
            let total = linha.chars().count();
            if !no_corpo || total <= maximo + 1 {
                return linha.to_owned();
            }
            let mantido: String = linha.chars().take(maximo + 1).collect();
            format!("{mantido}{}", cut_line_note((total - 1 - maximo) as u64))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// O texto de uma linha do diff já desenhado, com a nota do corte em tom de aviso (`markCutLineNotes`).
pub(in crate::desktop) fn galeria_da_linha(ui: &Ui, texto: &str, fonte: &FontId) -> std::sync::Arc<egui::Galley> {
    let Some(inicio) = cut_line_note_start(texto) else {
        return ui.painter().layout_no_wrap(texto.to_owned(), fonte.clone(), c_ink());
    };
    // `cut_line_note_start` conta caracteres; o LayoutJob quer bytes.
    let corte = texto.char_indices().nth(inicio).map_or(texto.len(), |(b, _)| b);
    let mut job = LayoutJob::default();
    job.append(&texto[..corte], 0.0, egui::TextFormat { font_id: fonte.clone(), color: c_ink(), ..Default::default() });
    job.append(&texto[corte..], 0.0, egui::TextFormat { font_id: fonte.clone(), color: c_aviso(), background: c_aviso().gamma_multiply(0.18), ..Default::default() });
    ui.painter().layout_job(job)
}

// --- o diff do PR, baixado uma vez -------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Carga {
    Carregando,
    Pronto(Arc<String>),
    Erro(String),
}

type Cache = Arc<Mutex<HashMap<(String, u64), Carga>>>;

fn cache(ctx: &egui::Context) -> Cache {
    let id = egui::Id::new("t3-pr-diff-cache");
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with::<Cache>(id, Default::default).clone())
}

/// Guarda o diff de um PR já lido (os testes semeiam por aqui, sem `gh`).
pub(crate) fn semear(ctx: &egui::Context, cwd: &str, numero: u64, diff: &str) {
    cache(ctx).lock().unwrap().insert((cwd.to_owned(), numero), Carga::Pronto(Arc::new(diff.to_owned())));
}

fn carga(ctx: &egui::Context, cwd: &str, numero: u64) -> Carga {
    let c = cache(ctx);
    let chave = (cwd.to_owned(), numero);
    if let Some(atual) = c.lock().unwrap().get(&chave).cloned() {
        return atual;
    }
    if cfg!(test) {
        return Carga::Erro("sem gh nos testes".to_owned()); // os testes semeiam o diff
    }
    c.lock().unwrap().insert(chave.clone(), Carga::Carregando);
    let wake = ctx.clone();
    std::thread::spawn(move || {
        let n = numero.to_string();
        let r = crate::gitops::run_program("gh", std::path::Path::new(&chave.0), &["pr", "diff", &n, "--color=never"], None);
        let nova = match r {
            Ok(texto) => Carga::Pronto(Arc::new(texto)),
            Err(e) => Carga::Erro(e),
        };
        c.lock().unwrap().insert(chave, nova);
        wake.request_repaint();
    });
    Carga::Carregando
}

fn id_abertos() -> egui::Id {
    egui::Id::new("t3-pr-diff-abertos")
}

/// "Mostrar diff"/"Ocultar diff" debaixo da linha do arquivo, e o diff dele quando aberto.
pub(in crate::desktop) fn diff_do_arquivo(ui: &mut Ui, cwd: &str, numero: u64, caminho: &str) {
    let chave = format!("{cwd}|{numero}|{caminho}");
    let mut abertos: HashSet<String> = ui.ctx().data(|d| d.get_temp(id_abertos())).unwrap_or_default();
    let aberto = abertos.contains(&chave);
    // O nome do arquivo (sem a pasta) no rótulo: a linha de cima já lê o caminho inteiro.
    let nome = caminho.rsplit('/').next().unwrap_or(caminho);
    let rotulo = if aberto { format!("Ocultar diff de {nome}") } else { format!("Mostrar diff de {nome}") };
    let botao = ui.add(egui::Button::new(RichText::new(if aberto { "Ocultar diff" } else { "Mostrar diff" }).size(tipo::META).color(c_muted())).frame(false));
    if labeled(botao, &rotulo).clicked() {
        if aberto {
            abertos.remove(&chave);
        } else {
            abertos.insert(chave.clone());
        }
        ui.ctx().data_mut(|d| d.insert_temp(id_abertos(), abertos));
        return;
    }
    if !aberto {
        return;
    }
    match carga(ui.ctx(), cwd, numero) {
        Carga::Carregando => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Lendo o diff do pull request…").size(tipo::SECUNDARIO).color(c_muted()));
            });
        }
        Carga::Erro(e) => {
            ui.label(RichText::new(format!("Não consegui ler o diff: {e}")).size(tipo::SECUNDARIO).color(c_muted()));
        }
        Carga::Pronto(texto) => match secao_do_arquivo(&texto, caminho) {
            None => {
                ui.label(RichText::new(format!("O diff do GitHub não traz {caminho}.")).size(tipo::SECUNDARIO).color(c_muted()));
            }
            Some(secao) => {
                // Recortado e lido uma vez por versão do diff, não a cada quadro.
                let id = egui::Id::new(("t3-pr-diff-arquivo", &chave, texto.len()));
                let arquivos: Arc<Vec<crate::t3::diff::FileDiff>> = match ui.ctx().data(|d| d.get_temp(id)) {
                    Some(a) => a,
                    None => {
                        let a = crate::t3::diff::parse_all(&cortar_linhas_longas(&secao, MAX_LINHA)).files;
                        ui.ctx().data_mut(|d| d.insert_temp(id, a.clone()));
                        a
                    }
                };
                if let Some(arquivo) = arquivos.first() {
                    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        crate::desktop::commits::linhas_do_arquivo(ui, arquivo, ("t3-pr-diff", &chave), crate::desktop::commits::LIMITE_DE_LINHAS);
                    });
                }
            }
        },
    }
}
