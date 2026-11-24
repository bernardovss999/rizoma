//! "Visto" em cada arquivo do painel de diff (`filesViewedStore.ts` e o checkbox "Viewed" do `DiffPanel` do T3; lógica
//! em `t3::paineis::vistos`, a mesma da aba Código do PR).
//!
//! Marcar guarda a revisão do arquivo (hash do caminho e das linhas); se o arquivo muda depois, a marca vira "Mudou
//! depois de visto". As marcas são por conversa e ficam em `vistos-diff.json` na pasta de dados.

use super::*;
use crate::t3::diff::FileDiff;
use crate::t3::paineis::vistos::{self, Estado, Vistos};
use std::collections::BTreeMap;

pub(in crate::desktop) const ROTULO: &str = "Visto";
pub(in crate::desktop) const MUDOU: &str = "Mudou depois de visto";

type Mapa = BTreeMap<String, Vistos>;

fn id_mapa() -> egui::Id {
    egui::Id::new("vistos-no-diff")
}

/// A revisão de um arquivo do diff: muda quando o caminho ou qualquer linha muda.
pub(in crate::desktop) fn revisao_do_arquivo(file: &FileDiff) -> String {
    let mut texto = format!("{}\n{}:{}", file.path(), file.additions, file.deletions);
    for linha in file.hunks.iter().flat_map(|h| h.lines.iter()) {
        texto.push('\n');
        texto.push_str(&linha.text);
    }
    vistos::revisao(&texto)
}

impl Desktop {
    fn vistos_do_diff(&self, ctx: &egui::Context) -> Mapa {
        if let Some(m) = ctx.data(|d| d.get_temp::<Mapa>(id_mapa())) {
            return m;
        }
        let lido: Mapa = self
            .local
            .as_ref()
            .and_then(|l| std::fs::read_to_string(l.data_path("vistos-diff.json")).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        ctx.data_mut(|d| d.insert_temp(id_mapa(), lido.clone()));
        lido
    }

    fn gravar_vistos_do_diff(&self, ctx: &egui::Context, mapa: Mapa) {
        ctx.data_mut(|d| d.insert_temp(id_mapa(), mapa.clone()));
        if let Some(caminho) = self.local.as_ref().map(|l| l.data_path("vistos-diff.json")) {
            std::thread::spawn(move || {
                let _ = std::fs::write(caminho, serde_json::to_string(&mapa).unwrap_or_default());
            });
        }
    }

    /// A linha "Visto" embaixo do cabeçalho do arquivo, com a contagem do diff inteiro.
    pub(in crate::desktop) fn linha_visto_no_diff(&mut self, ui: &mut Ui, conversa: &str, file: &FileDiff, todos: &[FileDiff]) {
        let mut mapa = self.vistos_do_diff(ui.ctx());
        let vistos = mapa.entry(conversa.to_owned()).or_default();
        let rev = revisao_do_arquivo(file);
        let estado = vistos.estado(file.path(), &rev);
        let itens: Vec<(String, String)> = todos.iter().map(|f| (f.path().to_owned(), revisao_do_arquivo(f))).collect();
        let mut mudou = false;
        ui.horizontal(|ui| {
            ui.add_space(espaco::M);
            let mut visto = estado == Estado::Visto;
            if ui.checkbox(&mut visto, ROTULO).changed() {
                vistos.alternar(file.path(), &rev);
                if estado == Estado::Obsoleto {
                    // Obsoleto: o clique marca de novo na revisão atual.
                    vistos.marcar(file.path(), &rev);
                }
                mudou = true;
            }
            if estado == Estado::Obsoleto {
                ui.label(RichText::new(MUDOU).size(tipo::META).color(c_aviso()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(espaco::M);
                ui.label(RichText::new(format!("{} de {} arquivos vistos", vistos.contar(&itens), itens.len())).size(tipo::META).color(c_muted()));
            });
        });
        if mudou {
            self.gravar_vistos_do_diff(ui.ctx(), mapa);
        }
    }
}
