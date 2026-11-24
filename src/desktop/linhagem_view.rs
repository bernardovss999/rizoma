//! Seção "Linhagem" no topo da conversa: as conversas filhas (bifurcações e subagentes), em páginas.
//! Lógica em `crate::t3::paridade_b::linhagem` (T3 ThreadRelationshipsControl, #31295).
use crate::desktop::*;
use crate::t3::paridade_b::linhagem::{esgota, janela, rotulo_mais, titulo, INICIAL, PAGINA};

impl Desktop {
    pub(in crate::desktop) fn linhagem_ui(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let filhas: Vec<(String, String, bool, bool)> = self
            .threads
            .iter()
            .filter(|t| !t.archived && t.forked_from == id)
            .map(|t| (t.id.clone(), t.title.clone(), self.runs.contains_key(&t.id), t.messages.last().is_some_and(|m| m.ok == Some(false))))
            .collect();
        if filhas.is_empty() {
            return;
        }
        let chave = egui::Id::new(("linhagem", id.as_str()));
        let (mut aberta, mut visiveis): (bool, usize) = ui.data(|d| d.get_temp(chave)).unwrap_or((true, INICIAL));
        let rodando = filhas.iter().filter(|f| f.2).count();
        let falhas = filhas.iter().filter(|f| f.3).count();
        let mut cabecalho = titulo(rodando);
        if falhas > 0 {
            cabecalho.push_str(&format!(" · {falhas} falharam"));
        }
        if !aberta {
            cabecalho.push_str(&format!(" · {}", filhas.len()));
        }
        if ui.add(egui::Button::new(RichText::new(cabecalho).size(tipo::META).color(c_muted())).frame(false)).clicked() {
            aberta = !aberta;
        }
        let mut abrir: Option<String> = None;
        if aberta {
            let (mostrar, escondidas) = janela(filhas.len(), visiveis);
            let id_lista = chave.with("lista");
            let lista = egui::ScrollArea::vertical().id_salt(chave.with("rolagem")).max_height(216.0).auto_shrink([false, true]).show(ui, |ui| {
                for (fid, titulo, rodando, falhou) in &filhas[..mostrar] {
                    let marca = if *rodando { " · rodando" } else if *falhou { " · falhou" } else { "" };
                    if ui.add(egui::Button::new(RichText::new(format!("{titulo}{marca}")).size(tipo::SECUNDARIO).color(c_ink())).frame(false)).clicked() {
                        abrir = Some(fid.clone());
                    }
                }
            });
            // A lista recebe o foco quando o botão some (última página), como o `tabIndex={-1}` do T3.
            let alvo = ui.interact(lista.inner_rect, id_lista, egui::Sense::focusable_noninteractive());
            alvo.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Conversas relacionadas"));
            if escondidas > 0 && small_btn(ui, rotulo_mais(escondidas)).clicked() {
                visiveis += PAGINA;
                if esgota(escondidas) {
                    ui.memory_mut(|m| m.request_focus(id_lista));
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(chave, (aberta, visiveis)));
        if let Some(fid) = abrir {
            self.open_thread(&fid);
        }
    }
}
