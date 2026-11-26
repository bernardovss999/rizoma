//! Os resultados das duas fontes juntos. v0.2.2: no desenho do vídeo (q_081–083) — o campo de busca e os resultados
//! no mesmo cartão; cada resultado com o título em negrito, o caminho em cinza embaixo e a barra de relevância à
//! direita. Antes (até a v0.2.1) cada resultado era uma caixa com o selo colorido da origem.

use super::*;
use crate::desktop::visual;
use crate::tema::c_visual;

impl Desktop {
    /// O cartão da busca (campo e resultados) e, sem busca, a explicação, os recentes e a exploração embaixo.
    pub(in crate::desktop) fn memoria_body(&mut self, ui: &mut Ui, query: &str, docs: &[crate::acervo::Doc]) {
        let rows = if query.is_empty() {
            None
        } else {
            let found = self.live_found(query);
            Some((found.is_some(), build_rows(found.as_deref().unwrap_or(&[]), self.hits.as_deref().unwrap_or(&[]), self.mem_scope, 2 * PER_SOURCE)))
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        visual::cartao_com(ui, vec2(26.0, 24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.memoria_search(ui, rows.as_ref().map(|(_, r)| r.len()));
            if let Some((indexado, rows)) = &rows {
                ui.add_space(12.0);
                self.memoria_results(ui, *indexado, rows);
            }
        });
        ui.add_space(espaco::L);
        if query.is_empty() {
            self.memoria_empty(ui, docs);
            ui.add_space(10.0);
        }
        self.memoria_explore(ui, docs);
    }

    pub(in crate::desktop) fn memoria_results(&mut self, ui: &mut Ui, indexado: bool, rows: &[Row]) {
        let v = c_visual();
        if !indexado && rows.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Montando o índice das notas. Os resultados aparecem em instantes; Enter busca já.").font(font(13.0, "dm")).color(v.texto_2));
            });
            return;
        }
        if rows.is_empty() {
            let hint = match self.mem_scope {
                1 | 2 => "Nada nessa fonte. Tente “Tudo”, menos palavras ou outra grafia.",
                _ => "Nenhuma nota tem essas palavras. Tente menos palavras ou um sinônimo. Acentos e plural não importam.",
            };
            ui.add_space(espaco::S);
            ui.label(RichText::new("Nenhum resultado").font(font(16.0, "dm-bold")).color(v.texto));
            ui.add_space(espaco::XS);
            // A gravura do capítulo III (os olhos) no espaço livre do vazio, nunca atrás do texto.
            gravuras::vazio(ui, gravuras::Placa::Olhos, RichText::new(hint).font(font(13.0, "dm")).color(v.texto_2));
            return;
        }
        let since = self.hits_at;
        let open = self.selected.as_ref().map(|s| (matches!(s.source, Source::Vault), s.note.path.clone()));
        let mut clicked = None;
        for (index, row) in rows.iter().enumerate() {
            reveal(ui, index, since, |ui| {
                let on = open.as_ref().is_some_and(|(vault, path)| *vault == (row.origin == Origin::Obsidian) && *path == row.path);
                if self.memoria_row(ui, index, row, on) {
                    clicked = Some(row.clone());
                }
            });
        }
        if let Some(row) = clicked {
            self.open_row(ui.ctx(), &row);
        }
    }

    /// Uma linha de resultado como no vídeo: título em 16/600, embaixo o caminho (e o trecho achado) em cinza, a
    /// origem discreta e a barra de relevância à direita. A nota aberta fica com o fundo elevado. Devolve se foi
    /// clicada.
    pub(in crate::desktop) fn memoria_row(&self, ui: &mut Ui, index: usize, row: &Row, selected: bool) -> bool {
        let v = c_visual();
        let largura = ui.available_width();
        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 64.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
        let on = motion::toggle(ui.ctx(), resposta.id.with(("on", index)), selected, estado::TRANSICAO);
        let pintor = ui.painter();
        let fundo = linha.expand2(vec2(10.0, -2.0));
        let realce = (on + hover * 0.6).min(1.0);
        if realce > 0.0 {
            pintor.rect_filled(fundo, 12, v.elevado.gamma_multiply(realce));
        }
        let barra_w = 80.0;
        let direita = linha.right() - 6.0;
        let fim_texto = direita - barra_w - 28.0;
        let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(fim_texto, linha.bottom())));
        clip.text(pos2(linha.left() + 6.0, linha.top() + 22.0), Align2::LEFT_CENTER, &row.title, font(16.0, "dm-bold"), v.texto);
        let origem = match row.origin {
            Origin::Obsidian => "Obsidian".to_owned(),
            Origin::Memory => match &row.project {
                Some(p) => format!("AI Memory · {}", self.projects.iter().find(|x| x.id == *p).map(|x| x.title.clone()).unwrap_or_else(|| p.clone())),
                None => "AI Memory".to_owned(),
            },
        };
        let mut baixo = Vec::new();
        if row.origin == Origin::Memory {
            baixo.push(origem.clone());
        }
        baixo.push(row.path.clone());
        if !row.snippet.is_empty() {
            baixo.push(row.snippet.clone());
        }
        clip.text(pos2(linha.left() + 6.0, linha.top() + 46.0), Align2::LEFT_CENTER, baixo.join(" · "), font(13.0, "dm"), v.texto_2);
        if let Some(r) = row.relevancia {
            let barra = Rect::from_min_size(pos2(direita - barra_w, linha.center().y - 2.0), vec2(barra_w, 4.0));
            visual::pintar_barra_fina(pintor, barra, r);
        }
        let rotulo = format!("{} · {origem} · {}", row.title, row.path);
        let resposta = resposta.on_hover_text(&origem);
        labeled(resposta, &rotulo).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// Abre a nota do resultado ao lado (leitura em segundo plano).
    pub(in crate::desktop) fn open_row(&mut self, ctx: &egui::Context, row: &Row) {
        let source = match row.origin {
            Origin::Obsidian => Source::Vault,
            Origin::Memory => Source::Memory(row.project.clone().unwrap_or_else(|| self.project.clone())),
        };
        let hit = Hit { title: row.title.clone(), path: row.path.clone(), kind: String::new(), start: None, end: None, text: String::new() };
        self.read(ctx, source, hit);
    }
}
