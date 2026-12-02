//! Camada de seleção da resposta e o que a bolha do pedido mostra a mais.
//!
//! O egui não entrega o retângulo da seleção de texto. Esta camada mede o galley,
//! calcula as faixas em `t3::selecao::caixa_da_selecao` e ancora a barra citar/comentar nesse retângulo.

use super::icones::{Icon, icon};
use super::t3::ghost_button;
use super::t3::ghost_button_rotulado;
use super::*;
use crate::t3::selecao::{self, AnexoBolha, Citacao, Dispensa};
use eframe::egui::{FontId, Sense, TextEdit};

#[derive(Clone)]
struct TrechoGuardado {
    inicio: usize,
    fim: usize,
    texto: String,
    citacao: Option<Citacao>,
}

#[derive(Clone)]
struct EditorAberto {
    texto: String,
    salvo: Option<String>,
    indice: Option<usize>,
}

fn id_trecho(thread: &str, at: usize) -> egui::Id {
    egui::Id::new(("citacao-selecionada", thread, at))
}

fn id_editor_bolha(thread: &str, at: usize) -> egui::Id {
    egui::Id::new(("editor-citacao-bolha", thread, at))
}

fn id_editor_compositor() -> egui::Id {
    egui::Id::new(("editor-citacao-compositor",))
}

impl Desktop {
    pub(in crate::desktop) fn cabecalho_da_bolha(&mut self, ui: &mut Ui, message: &crate::threads::Message, enviando: bool) {
        let rotulo = selecao::rotulo_de_origem(message.role, message.import_metadata.as_ref());
        if rotulo.is_none() && !enviando {
            return;
        }
        // Dentro da coluna da rolagem (altura ilimitada), `Align::Center` solto manda a linha para longe e
        // estica a conversa, como já acontecia com a hora do pedido. O `horizontal` segura a altura.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = espaco::XS;
                if enviando {
                    ui.label(RichText::new(selecao::ROTULO_ENVIANDO).size(tipo::META).color(c_muted()));
                }
                if let Some(rotulo) = rotulo {
                    ui.label(RichText::new(rotulo).size(tipo::META).color(c_muted()));
                }
            });
        });
    }

    pub(in crate::desktop) fn botao_link_do_prompt(&mut self, ui: &mut Ui, texto: &str) {
        let Some(link) = selecao::link_do_pedido(texto) else { return };
        if ghost_button_rotulado(ui, Icon::External, "Link", "Copiar link do prompt").on_hover_text("Copia um link que abre este pedido como rascunho").clicked() {
            ui.ctx().copy_text(link);
            self.notice("Link do prompt copiado.", false);
        }
    }

    pub(in crate::desktop) fn anexos_da_bolha(&mut self, ui: &mut Ui, texto: &str, key: &str) {
        let (_, anexos) = selecao::separar_anexos(texto);
        if anexos.is_empty() {
            return;
        }
        let previa_id = egui::Id::new(("previa-anexo", key));
        let aberta: Option<String> = ui.data(|d| d.get_temp(previa_id));
        for anexo in &anexos {
            self.cartao_de_anexo(ui, anexo, key, &aberta, previa_id);
        }
        ui.add_space(espaco::XS);
    }

    fn cartao_de_anexo(&mut self, ui: &mut Ui, anexo: &AnexoBolha, key: &str, aberta: &Option<String>, previa_id: egui::Id) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::XS;
            if anexo.imagem {
                self.miniatura_da_selecao(ui, &anexo.caminho);
            } else {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(icone::PADRAO), Sense::hover());
                icon(ui.painter(), r, Icon::File, c_muted());
            }
            ui.label(RichText::new(&anexo.nome).size(tipo::SECUNDARIO).color(c_ink()));
            if let Some(meta) = super::tamanho_anexo::do_anexo(ui.ctx(), &anexo.nome, &anexo.caminho) { ui.label(RichText::new(meta).size(tipo::META).color(c_muted())); } // ENCAIXE paridade-c: formatBytes (T3)
            if ghost_button_rotulado(ui, Icon::Eye, "Prévia", &format!("Pré-visualizar {}", anexo.nome)).clicked() {
                let proxima = if aberta.as_deref() == Some(anexo.caminho.as_str()) { None } else { Some(anexo.caminho.clone()) };
                ui.data_mut(|d| {
                    if let Some(caminho) = proxima { d.insert_temp(previa_id, caminho); } else { d.remove::<String>(previa_id); }
                });
            }
            if ghost_button_rotulado(ui, Icon::External, "Baixar", &format!("Baixar {}", anexo.nome)).clicked() {
                match selecao::copiar_anexo(std::path::Path::new(&anexo.caminho), &pasta_downloads()) {
                    Ok(destino) => self.notice(format!("Anexo baixado em {}.", destino.display()), false),
                    Err(erro) => self.notice(erro, true),
                }
            }
        });
        if aberta.as_deref() == Some(anexo.caminho.as_str()) {
            let _ = key;
            Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::S, espaco::XS)).show(ui, |ui| {
                ui.set_max_width(320.0);
                if anexo.imagem {
                    self.miniatura_larga(ui, &anexo.caminho);
                }
                ui.add(egui::Label::new(RichText::new(selecao::previa_de_arquivo(std::path::Path::new(&anexo.caminho))).size(tipo::SECUNDARIO).color(c_ink())).wrap());
            });
        }
    }

    fn miniatura_da_selecao(&mut self, ui: &mut Ui, caminho: &str) {
        if let Some(textura) = textura_do_anexo(ui, caminho) {
            let resposta = ui.add(egui::Image::from_texture(&textura).fit_to_exact_size(vec2(48.0, 48.0)));
            super::compositor::copiar_imagem(ui, &resposta, std::path::Path::new(caminho));
        }
    }

    fn miniatura_larga(&mut self, ui: &mut Ui, caminho: &str) {
        if let Some(textura) = textura_do_anexo(ui, caminho) {
            let resposta = ui.add(egui::Image::from_texture(&textura).max_size(vec2(320.0, 220.0)));
            super::compositor::copiar_imagem(ui, &resposta, std::path::Path::new(caminho));
        }
    }

    pub(in crate::desktop) fn chips_da_bolha(&mut self, ui: &mut Ui, texto: &str) {
        let achados = selecao::citar_no_texto(texto);
        if achados.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(espaco::XS, espaco::XXS);
            for achado in &achados {
                let rotulo = selecao::rotulo_citacao(&achado.citacao);
                let acesso = format!("Ver trecho citado: {rotulo}");
                if ghost_button_rotulado(ui, Icon::Chat, &rotulo, &acesso).on_hover_text(&achado.citacao.texto).clicked() {
                    self.t3.busca = (true, achado.citacao.texto.clone(), 0, true);
                }
            }
        });
        ui.add_space(espaco::XXS);
    }

    pub(in crate::desktop) fn chips_do_compositor(&mut self, ui: &mut Ui) {
        let achados = selecao::citar_no_texto(&self.composer);
        if achados.is_empty() && ui.data(|d| d.get_temp::<EditorAberto>(id_editor_compositor())).is_none() {
            return;
        }
        if !achados.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(espaco::XS, espaco::XXS);
                for (i, achado) in achados.iter().enumerate() {
                    let rotulo = selecao::rotulo_citacao(&achado.citacao);
                    Frame::new().fill(c_bright()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::XS, espaco::XXS)).show(ui, |ui| {
                        ui.label(RichText::new(rotulo).size(tipo::SECUNDARIO).color(c_ink()));
                        let acesso = if achado.citacao.comentario.is_some() { format!("Editar comentário da citação {}", i + 1) } else { format!("Comentar citação {}", i + 1) };
                        if ghost_button_rotulado(ui, Icon::Pencil, "Comentar", &acesso).clicked() {
                            let editor = EditorAberto { texto: achado.citacao.comentario.clone().unwrap_or_default(), salvo: achado.citacao.comentario.clone(), indice: Some(i) };
                            ui.data_mut(|d| d.insert_temp(id_editor_compositor(), editor));
                        }
                    });
                }
            });
            ui.add_space(espaco::XS);
        }
        self.editor_do_compositor(ui);
    }

    fn editor_do_compositor(&mut self, ui: &mut Ui) {
        let Some(mut editor) = ui.data(|d| d.get_temp::<EditorAberto>(id_editor_compositor())) else { return };
        let mut fechar = false;
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::S, espaco::XS)).show(ui, |ui| {
            ui.set_max_width(360.0);
            ui.label(RichText::new("Comentário da citação").size(tipo::META).color(c_muted()));
            ui.add(TextEdit::multiline(&mut editor.texto).desired_rows(3).desired_width(f32::INFINITY).hint_text("O que este trecho pede"));
            ui.horizontal(|ui| {
                if ghost_button(ui, Icon::Check, "Salvar comentário").clicked() {
                    match selecao::dispensar_comentario("salvar", Some(&editor.texto), editor.salvo.as_deref()) {
                        Dispensa::Manter => self.notice("O comentário passa de 8.000 caracteres.", true),
                        Dispensa::Fechar => fechar = true,
                        Dispensa::Gravar(comentario) => {
                            if let Some(indice) = editor.indice
                                && let Some(novo) = selecao::gravar_comentario_na_posicao(&self.composer, indice, &comentario)
                            {
                                self.composer = novo;
                                self.notice("Comentário gravado na citação.", false);
                            }
                            fechar = true;
                        }
                    }
                }
                if ghost_button(ui, Icon::Close, "Cancelar").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    fechar = true;
                }
            });
        });
        ui.data_mut(|d| {
            if fechar { d.remove::<EditorAberto>(id_editor_compositor()); } else { d.insert_temp(id_editor_compositor(), editor); }
        });
    }

    pub(in crate::desktop) fn botao_responder(&mut self, ui: &mut Ui, thread: &str, at: usize, resposta: &str) {
        if ghost_button(ui, Icon::Chat, "Responder a esta resposta").on_hover_text("Cita o trecho selecionado; sem seleção, cita a resposta inteira").clicked() {
            let guardado: Option<TrechoGuardado> = ui.data(|d| d.get_temp(id_trecho(thread, at)));
            let com_trecho = guardado.as_ref().is_some_and(|t| !t.texto.trim().is_empty());
            self.composer = match &guardado {
                Some(t) if t.citacao.is_some() => selecao::responder_com_citacao(&self.composer, resposta, t.citacao.as_ref()),
                Some(t) if !t.texto.trim().is_empty() => selecao::texto_ao_responder(&self.composer, resposta, Some(&t.texto)),
                _ => selecao::texto_ao_responder(&self.composer, resposta, None),
            };
            self.t3.focus_composer = true;
            self.notice(if com_trecho { "Trecho citado na resposta." } else { "Resposta citada." }, false);
        }
    }

    /// Texto selecionável da resposta, com a barra flutuante no retângulo que esta camada calcula.
    pub(in crate::desktop) fn camada_de_selecao(&mut self, ui: &mut Ui, thread: &str, at: usize, corpo: &str) {
        let corpo: String = corpo.chars().take(selecao::MAX_TEXTO).collect();
        if corpo.trim().is_empty() {
            return;
        }
        ui.add_space(espaco::XXS);
        // Recolhida por padrão: um segundo texto do tamanho da resposta inteira empurrava as abas do grupo
        // para fora da área visível. Abre ao pedir a seleção.
        let aberta_id = egui::Id::new(("camada-aberta", thread, at));
        let mut aberta = ui.data(|d| d.get_temp::<bool>(aberta_id)).unwrap_or(false);
        if ghost_button(ui, Icon::Pencil, "Selecione um trecho").clicked() {
            aberta = !aberta;
            ui.data_mut(|d| d.insert_temp(aberta_id, aberta));
        }
        if !aberta {
            return;
        }
        let largura = ui.available_width().max(40.0);
        let galley = ui.painter().layout(corpo.clone(), FontId::proportional(tipo::CORPO), c_ink(), largura);
        let tamanho = galley.size();
        let altura = tamanho.y.min(148.0);
        egui::ScrollArea::vertical().id_salt(("camada-selecao", thread, at)).max_height(altura.max(tipo::CORPO + 8.0)).show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(tamanho, Sense::click_and_drag());
            ui.painter().galley(rect.min, galley.clone(), c_ink());
            let faixa = self.atualizar_selecao(ui, &response, &galley, rect, thread, at, &corpo);
            for caixa in &faixa {
                let r = egui::Rect::from_min_size(pos2(rect.min.x + caixa.x, rect.min.y + caixa.y), vec2(caixa.w, caixa.h));
                ui.painter().rect_filled(r, 1.0, c_ink().gamma_multiply(0.14));
            }
            if let Some(uniao) = unir_faixas(&faixa) {
                self.barra_flutuante(ui, thread, at, &corpo, rect, uniao);
            }
        });
    }

    fn atualizar_selecao(&mut self, ui: &mut Ui, response: &egui::Response, galley: &egui::Galley, rect: egui::Rect, thread: &str, at: usize, corpo: &str) -> Vec<selecao::Caixa> {
        let id = id_trecho(thread, at);
        if let Some(ponteiro) = ui.input(|i| i.pointer.interact_pos())
            && (response.drag_started() || response.dragged())
        {
            let indice = indice_no_galley(galley, ponteiro - rect.min);
            let inicio = if response.drag_started() { indice } else { ui.data(|d| d.get_temp::<TrechoGuardado>(id)).map(|t| t.inicio).unwrap_or(indice) };
            guardar_trecho(ui, id, thread, at, corpo, inicio, indice);
        } else if let Some(ponteiro) = ui.input(|i| i.pointer.interact_pos()).filter(|_| response.double_clicked() || response.triple_clicked()) {
            // ENCAIXE paridade-b (T3 #33221): duplo clique pega a palavra, triplo a linha; a barra Citar vem na hora.
            let indice = indice_no_galley(galley, ponteiro - rect.min);
            let (inicio, fim) = if response.triple_clicked() { crate::t3::paridade_b::selecao_clique::linha_em(corpo, indice) } else { crate::t3::paridade_b::selecao_clique::palavra_em(corpo, indice) };
            guardar_trecho(ui, id, thread, at, corpo, inicio, fim);
        } else if response.clicked() {
            ui.data_mut(|d| d.remove::<TrechoGuardado>(id));
        }
        self.faixas_de(galley, ui, thread, at)
    }

    fn faixas_de(&self, galley: &egui::Galley, ui: &Ui, thread: &str, at: usize) -> Vec<selecao::Caixa> {
        let Some(guardado) = ui.data(|d| d.get_temp::<TrechoGuardado>(id_trecho(thread, at))) else { return Vec::new() };
        if guardado.inicio == guardado.fim || guardado.texto.trim().is_empty() {
            return Vec::new();
        }
        let ra = retangulo_do_cursor(galley, guardado.inicio);
        let rb = retangulo_do_cursor(galley, guardado.fim);
        selecao::caixa_da_selecao(ra, rb, 0.0, galley.size().x)
    }

    fn barra_flutuante(&mut self, ui: &mut Ui, thread: &str, at: usize, corpo: &str, rect: egui::Rect, uniao: selecao::Caixa) {
        let limite = ui.clip_rect();
        let (x, y) = selecao::ancora_da_barra(
            selecao::Caixa { x: rect.min.x + uniao.x, y: rect.min.y + uniao.y, w: uniao.w, h: uniao.h },
            selecao::Caixa { x: limite.left(), y: limite.top(), w: limite.width(), h: limite.height() },
            280.0,
            36.0,
        );
        let editor_id = id_editor_bolha(thread, at);
        egui::Area::new(egui::Id::new(("barra-selecao", thread, at))).order(egui::Order::Tooltip).fixed_pos(pos2(x, y)).show(ui.ctx(), |ui| {
            Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::XS, espaco::XXS)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ghost_button(ui, Icon::Copy, "Citar trecho").clicked() {
                        self.inserir_trecho(ui, thread, at, corpo, None);
                    }
                    if ghost_button(ui, Icon::Pencil, "Comentar trecho").clicked() {
                        ui.data_mut(|d| d.insert_temp(editor_id, EditorAberto { texto: String::new(), salvo: None, indice: None }));
                    }
                });
                self.editor_do_trecho(ui, thread, at, corpo);
            });
        });
    }

    fn editor_do_trecho(&mut self, ui: &mut Ui, thread: &str, at: usize, corpo: &str) {
        let editor_id = id_editor_bolha(thread, at);
        let Some(mut editor) = ui.data(|d| d.get_temp::<EditorAberto>(editor_id)) else { return };
        let mut fechar = false;
        ui.add(TextEdit::multiline(&mut editor.texto).id(egui::Id::new(("campo-comentario", thread, at))).desired_rows(3).desired_width(260.0).hint_text("Comentário sobre o trecho"));
        ui.horizontal(|ui| {
            if ghost_button(ui, Icon::Check, "Salvar comentário").clicked() {
                match selecao::dispensar_comentario("salvar", Some(&editor.texto), editor.salvo.as_deref()) {
                    Dispensa::Manter => self.notice("O comentário passa de 8.000 caracteres.", true),
                    Dispensa::Fechar => fechar = true,
                    Dispensa::Gravar(comentario) => {
                        self.inserir_trecho(ui, thread, at, corpo, Some(comentario));
                        fechar = true;
                    }
                }
            }
            if ghost_button(ui, Icon::Close, "Cancelar").clicked() {
                fechar = true;
            }
        });
        ui.data_mut(|d| {
            if fechar { d.remove::<EditorAberto>(editor_id); } else { d.insert_temp(editor_id, editor); }
        });
    }

    fn inserir_trecho(&mut self, ui: &mut Ui, thread: &str, at: usize, corpo: &str, comentario: Option<String>) {
        let guardado: Option<TrechoGuardado> = ui.data(|d| d.get_temp(id_trecho(thread, at)));
        let Some(guardado) = guardado else {
            self.notice("Selecione um trecho com texto.", true);
            return;
        };
        let mut citacao = guardado.citacao.clone().or_else(|| selecao::citacao_da_selecao("local", thread, &format!("{thread}#{at}"), corpo, 0, guardado.texto.chars().count()));
        if let (Some(c), Some(comentario)) = (citacao.as_mut(), comentario) {
            match selecao::com_comentario(c.clone(), &comentario) {
                Some(nova) => *c = nova,
                None => {
                    self.notice("O comentário passa de 8.000 caracteres.", true);
                    return;
                }
            }
        }
        if let Some(citacao) = citacao.as_ref() {
            self.composer = selecao::inserir_citacao(&self.composer, citacao);
            self.notice(if citacao.comentario.is_some() { "Trecho comentado no compositor." } else { "Trecho citado no compositor." }, false);
        } else if !guardado.texto.trim().is_empty() {
            self.composer = selecao::texto_ao_responder(&self.composer, corpo, Some(&guardado.texto));
            self.notice("Trecho citado no compositor.", false);
        } else {
            self.notice("Selecione um trecho com texto.", true);
            return;
        }
        self.t3.focus_composer = true;
        ui.data_mut(|d| d.remove::<TrechoGuardado>(id_trecho(thread, at)));
    }
}

fn pasta_downloads() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).map(|p| p.join("Downloads")).filter(|p| p.is_dir()).unwrap_or_else(std::env::temp_dir)
}

fn textura_do_anexo(ui: &Ui, caminho: &str) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(("tex-anexo", caminho));
    if let Some(pronta) = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(pronta);
    }
    let (tam, rgba) = crate::t3::markdown_blocos::decodificar_png(std::path::Path::new(caminho))?;
    let imagem = egui::ColorImage::from_rgba_unmultiplied(tam, &rgba);
    let textura = ui.ctx().load_texture(format!("anexo-{caminho}"), imagem, egui::TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, textura.clone()));
    Some(textura)
}

fn guardar_trecho(ui: &Ui, id: egui::Id, thread: &str, at: usize, corpo: &str, inicio: usize, fim: usize) {
    let texto = recorte(corpo, inicio, fim);
    let citacao = selecao::citacao_da_selecao("local", thread, &format!("{thread}#{at}"), corpo, inicio, fim);
    ui.data_mut(|d| d.insert_temp(id, TrechoGuardado { inicio, fim, texto, citacao }));
}

fn recorte(texto: &str, a: usize, b: usize) -> String {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    texto.chars().skip(a).take(b.saturating_sub(a)).collect()
}

fn indice_no_galley(galley: &egui::Galley, relativo: egui::Vec2) -> usize {
    let tamanho = galley.size();
    let p = egui::vec2(relativo.x.clamp(0.0, tamanho.x.max(0.0)), relativo.y.clamp(0.0, tamanho.y.max(0.0)));
    galley.cursor_from_pos(p).index
}

fn retangulo_do_cursor(galley: &egui::Galley, indice: usize) -> selecao::Caixa {
    let r = galley.pos_from_cursor(egui::text::CCursor::new(indice));
    selecao::Caixa { x: r.left(), y: r.top(), w: r.width().max(1.0), h: r.height().max(1.0) }
}

fn unir_faixas(faixas: &[selecao::Caixa]) -> Option<selecao::Caixa> {
    let mut iter = faixas.iter().copied();
    let primeiro = iter.next()?;
    let mut x1 = primeiro.x;
    let mut y1 = primeiro.y;
    let mut x2 = primeiro.x + primeiro.w;
    let mut y2 = primeiro.y + primeiro.h;
    for caixa in iter {
        x1 = x1.min(caixa.x);
        y1 = y1.min(caixa.y);
        x2 = x2.max(caixa.x + caixa.w);
        y2 = y2.max(caixa.y + caixa.h);
    }
    Some(selecao::Caixa { x: x1, y: y1, w: (x2 - x1).max(1.0), h: (y2 - y1).max(1.0) })
}

#[cfg(test)]
#[path = "../../tests/regression/chat-selecao-sem-trecho-origem-steer-e-anexo.rs"]
mod regressao_selecao;
