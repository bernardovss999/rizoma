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
/// Lado do quadrado do "Visto" (26 px de vídeo).
const CAIXA: f32 = 17.0;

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

    /// A caixa "Visto" na ponta direita das abas de arquivo (v0.2.2, q_041): pílula de raio 8 com contorno, quadrado
    /// de raio 5 que vira branco com ✓ preto, e o rótulo. A contagem ("2 de 3 arquivos vistos") vai na dica e no nome
    /// acessível; "mudou depois de visto" aparece ao lado, em cinza.
    pub(in crate::desktop) fn caixa_visto_no_diff(&mut self, ui: &mut Ui, conversa: &str, file: &FileDiff, todos: &[FileDiff]) {
        let mut mapa = self.vistos_do_diff(ui.ctx());
        let vistos = mapa.entry(conversa.to_owned()).or_default();
        let rev = revisao_do_arquivo(file);
        let estado = vistos.estado(file.path(), &rev);
        let itens: Vec<(String, String)> = todos.iter().map(|f| (f.path().to_owned(), revisao_do_arquivo(f))).collect();
        let contagem = format!("{} de {} arquivos vistos", vistos.contar(&itens), itens.len());
        let fonte = FontId::proportional(tipo::CORPO);
        let galley = ui.painter().layout_no_wrap(ROTULO.to_owned(), fonte, c_ink());
        let (rect, resp) = ui.allocate_exact_size(vec2(8.0 + CAIXA + 8.0 + galley.size().x + 12.0, 32.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), estado::TRANSICAO);
        let marcado = estado == Estado::Visto;
        let liga = motion::toggle(ui.ctx(), resp.id.with("v"), marcado, 0.16);
        ui.painter().rect(rect, 8, camada(estado::HOVER, hover), Stroke::new(1.0_f32, super::t3::c_contorno()), StrokeKind::Inside);
        let caixa = Rect::from_center_size(pos2(rect.left() + 8.0 + CAIXA / 2.0, rect.center().y), Vec2::splat(CAIXA));
        ui.painter().rect(caixa, 5, c_ink().gamma_multiply(liga), Stroke::new(1.5_f32, mix(mix(c_muted(), c_card(), 0.35), c_ink(), liga)), StrokeKind::Inside);
        if liga > 0.01 {
            icon(ui.painter(), Rect::from_center_size(caixa.center(), Vec2::splat(12.0 * (0.5 + 0.5 * liga))), Icon::Check, c_paper().gamma_multiply(liga));
        }
        ui.painter().galley_with_override_text_color(pos2(caixa.right() + 8.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
        if resp.has_focus() {
            ui.painter().rect_stroke(rect.expand(1.0), 9, Stroke::new(1.5_f32, c_foco()), StrokeKind::Outside);
        }
        let nome = format!("{ROTULO} · {contagem}");
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, marcado, &nome));
        let resp = resp.on_hover_text(&contagem);
        let mut mudou = false;
        if resp.clicked() {
            vistos.alternar(file.path(), &rev);
            if estado == Estado::Obsoleto {
                // Obsoleto: o clique marca de novo na revisão atual.
                vistos.marcar(file.path(), &rev);
            }
            mudou = true;
        }
        if estado == Estado::Obsoleto {
            ui.label(RichText::new(MUDOU).size(tipo::META).color(c_muted()));
        }
        if mudou {
            self.gravar_vistos_do_diff(ui.ctx(), mapa);
        }
    }
}
