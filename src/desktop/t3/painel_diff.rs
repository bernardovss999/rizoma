//! O painel de diff (`DiffPanel.tsx`): arquivos alterados do turno ou da conversa, com o diff ao vivo.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/DiffPanel.tsx).

use super::*;
use crate::desktop::commits::{LIMITE_DE_LINHAS, cabecalho_do_arquivo, contagem_mais_menos, largura_da_contagem, linhas_do_arquivo, pintar_contagem};

impl Desktop {
    /// O diff de uma resposta e o total dele, lidos uma vez por versão do texto (não a cada quadro).
    pub(in crate::desktop) fn parsed_diff_total(&mut self, key: &str, text: &str) -> (Arc<Vec<FileDiff>>, diff::Stat) {
        if let Some((len, files, total)) = self.t3.parsed.get(key)
            && *len == text.len()
        {
            return (files.clone(), *total);
        }
        let parsed = diff::parse_all(text);
        self.t3.parsed.insert(key.to_owned(), (text.len(), parsed.files.clone(), parsed.total));
        (parsed.files, parsed.total)
    }

    pub(in crate::desktop) fn t3_diff(&mut self, ui: &mut Ui, index: usize) {
        // Cada conversa guarda o arquivo escolhido e as pastas dobradas do próprio diff.
        let conversa_atual = self.threads[index].id.clone();
        self.diff_por_conversa(ui.ctx(), &conversa_atual);
        let thread = &self.threads[index];
        let cwd = thread.cwd.clone();
        let latest = crate::desktop::diff_turno::resposta_do_diff(ui.ctx(), &thread.id, &thread.messages); // ENCAIXE paridade-c: diff por turno (T3 "Turn N")
        let (position, saved) = latest.map_or((0, ""), |(i, message)| (i + 1, message.diff.as_str()));
        let key = if self.t3.diff.live { format!("{}|pasta{}", thread.id, crate::desktop::diff_ramo::sufixo_chave(ui.ctx(), &thread.id)) } else { format!("{}|turno|{position}|{}", thread.id, saved.len()) };
        if self.t3.diff.key != key {
            self.t3.diff.key = key;
            self.t3.diff.note.clear();
            self.t3.diff.rx = None;
            self.t3.diff.set(diff::Parsed::default());
            if self.t3.diff.live {
                self.refresh_live_diff(ui.ctx(), &cwd);
            } else {
                // O diff guardado pode ser grande: é lido fora da thread da janela.
                let (sender, receiver) = mpsc::channel();
                let (text, wake) = (saved.to_owned(), ui.ctx().clone());
                thread::spawn(move || {
                    let _ = sender.send(Some(diff::parse_all(&text)));
                    wake.request_repaint();
                });
                self.t3.diff.rx = Some(receiver);
                self.t3.diff.loading = true;
            }
        }
        if let Some(rx) = &self.t3.diff.rx
            && let Ok(answer) = rx.try_recv()
        {
            self.t3.diff.rx = None;
            self.t3.diff.loading = false;
            match answer {
                Some(parsed) => self.t3.diff.set(parsed),
                None => self.t3.diff.note = "Esta pasta não é um repositório git.".into(),
            }
        }
        let files = self.t3.diff.files.clone();
        let total = self.t3.diff.total;
        // Cabeçalho do painel (`DiffPanel`): título de seção, total +/−, atualizar e fechar, todos de 28 px.
        ui.horizontal(|ui| {
            ui.label(display("Alterações", tipo::TITULO_SECAO, c_ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = espaco::LINHA;
                if botao_de_icone(ui, Icon::Close, "Fechar (Ctrl+D)") {
                    self.t3.diff_open = false;
                }
                if self.t3.diff.live && botao_de_icone(ui, Icon::Refresh, "Atualizar o diff") {
                    self.refresh_live_diff(ui.ctx(), &cwd);
                }
                if !total.is_zero() {
                    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).inner_margin(margem(espaco::S + espaco::XXS, espaco::XXS)).show(ui, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| contagem_mais_menos(ui, total.additions, total.deletions, tipo::SECUNDARIO));
                    });
                }
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::LINHA;
            crate::desktop::diff_turno::chip_turno(ui, &self.threads[index].id, &self.threads[index].messages, &mut self.t3.diff.live, &mut self.t3.commits.open); // ENCAIXE paridade-c
            if chip(ui, "Pasta agora", self.t3.diff.live && !self.t3.commits.open && !crate::desktop::diff_ramo::ativo(ui.ctx())).on_hover_text("O que mudou na pasta em relação ao último commit do git.").clicked() {
                self.t3.diff.live = true;
                self.t3.commits.open = false;
                crate::desktop::diff_ramo::definir_ativo(ui.ctx(), false); // ENCAIXE paridade-c: escopo Ramo (baseRefChoices do T3)
            }
            crate::desktop::diff_ramo::chip_ramo(ui, &mut self.t3.diff.live, &mut self.t3.commits.open); // ENCAIXE paridade-c
            if chip(ui, "Commits", self.t3.commits.open).on_hover_text("Um commit de cada vez, ou cole um link de commit.").clicked() {
                self.t3.commits.open = true;
            }
            let oculta_id = egui::Id::new("t3-diff-ocultar-testes");
            let mut oculta: bool = ui.ctx().data(|d| d.get_temp(oculta_id)).unwrap_or(false);
            if chip(ui, "Ocultar testes", oculta).on_hover_text("Esconde arquivos de teste da lista de alterações.").clicked() {
                oculta = !oculta;
                ui.ctx().data_mut(|d| d.insert_temp(oculta_id, oculta));
            }
            let lado_id = egui::Id::new("t3-diff-lado-a-lado");
            let mut lado: bool = ui.ctx().data(|d| d.get_temp(lado_id)).unwrap_or(false);
            if chip(ui, "Lado a lado", lado).on_hover_text("Mostra o antes e o depois em duas colunas.").clicked() {
                lado = !lado;
                ui.ctx().data_mut(|d| d.insert_temp(lado_id, lado));
            }
            if self.t3.diff.loading {
                ui.spinner();
            }
        });
        if self.t3.diff.live && !self.t3.commits.open {
            crate::desktop::diff_ramo::linha_da_base(ui, &cwd, &self.threads[index].id.clone()); // ENCAIXE paridade-c
        }
        ui.add_space(espaco::XS);
        if self.t3_commits_view(ui, &cwd) {
            return;
        }
        if files.is_empty() {
            let frase_ramo = if self.t3.diff.live { crate::desktop::diff_ramo::frase_vazia(ui.ctx(), &cwd) } else { None }; // ENCAIXE paridade-c
            let text = if self.t3.diff.loading {
                "Lendo as alterações…"
            } else if !self.t3.diff.note.is_empty() {
                self.t3.diff.note.as_str()
            } else if let Some(frase) = frase_ramo.as_deref() {
                frase
            } else if self.t3.diff.live {
                "Nenhuma alteração na pasta em relação ao último commit."
            } else {
                "Esta thread ainda não tem diff. Ele aparece quando o agente edita arquivos numa pasta com git."
            };
            // Vazio: frase curta, cinza e centrada (`DiffPanel`, `text-xs text-muted-foreground/70`).
            // v0.1.6: com a pasta limpa (jornada fechada), a placa da escada em cima da frase.
            ui.add_space(espaco::XL);
            let frase = RichText::new(text).size(tipo::SECUNDARIO).color(c_muted());
            if self.t3.diff.live && !self.t3.diff.loading && self.t3.diff.note.is_empty() {
                gravuras::vazio_centrado(ui, gravuras::Placa::Escada, frase);
            } else {
                ui.vertical_centered(|ui| ui.add(egui::Label::new(frase).wrap()));
            }
            return;
        }
        let picked = self.t3.diff.picked.clone().filter(|p| files.iter().any(|f| f.path() == p)).unwrap_or_else(|| files[0].path().to_owned());
        // Árvore de arquivos (`ChangedFilesTree`): bloco rebaixado de raio 8, linhas de 28 px.
        let ocultar_testes: bool = ui.ctx().data(|d| d.get_temp(egui::Id::new("t3-diff-ocultar-testes"))).unwrap_or(false);
        let rows: Vec<diff::TreeRow> = self
            .t3
            .diff
            .rows
            .iter()
            .filter(|r| r.is_dir || crate::desktop::paineis::visible_with_hide_tests(ocultar_testes, &r.path, Some(picked.as_str())))
            .cloned()
            .collect();
        super::super::dobrar_diff::botao(ui, &rows, &mut self.t3.diff.collapsed); // ENCAIXE paridade-c: diffCollapse do T3
        let visible: Vec<diff::TreeRow> = diff::visible_rows(&rows, &self.t3.diff.collapsed).into_iter().cloned().collect();
        Frame::new().fill(camada(estado::HOVER * 0.6, 1.0)).corner_radius(raio::CONTROLE).inner_margin(margem(espaco::XS, espaco::XS)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("t3-arvore").max_height((ui.available_height() * 0.32).max(90.0)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in &visible {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), altura::CONTROLE), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                    let selected = !row.is_dir && row.path == picked;
                    if selected {
                        ui.painter().rect_filled(rect, raio::LINHA, fundo_da_linha_escolhida());
                    } else if hover > 0.0 {
                        ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
                    }
                    let mut x = rect.left() + espaco::S + row.depth as f32 * espaco::M;
                    if row.is_dir {
                        let closed = self.t3.diff.collapsed.contains(&row.path);
                        icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(icone::MINI)), if closed { Icon::ChevronRight } else { Icon::ChevronDown }, c_muted());
                        x += espaco::L;
                        icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), Icon::Folder, c_muted().gamma_multiply(0.75));
                        if response.clicked() {
                            if closed {
                                self.t3.diff.collapsed.remove(&row.path);
                            } else {
                                self.t3.diff.collapsed.insert(row.path.clone());
                            }
                        }
                    } else {
                        x += espaco::L;
                        icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), Icon::File, c_muted().gamma_multiply(0.85));
                        if response.clicked() {
                            self.t3.diff.picked = Some(row.path.clone());
                        }
                    }
                    // Pasta em cinza e 11,5; arquivo na tinta e 12,5 (`text-2xs` e `text-xs` do T3).
                    let (tamanho, cor) = if row.is_dir { (tipo::META, mix(c_muted(), c_ink(), hover * 0.6)) } else { (tipo::MONO, c_ink()) };
                    let largura_stat = row.stat.as_ref().map_or(0.0, |s| largura_da_contagem(ui, s.additions, s.deletions));
                    let nome_clip = ui.painter().with_clip_rect(Rect::from_min_max(rect.min, pos2(rect.right() - largura_stat - espaco::S, rect.bottom())));
                    nome_clip.text(pos2(x + 20.0, rect.center().y), Align2::LEFT_CENTER, &row.name, FontId::monospace(tamanho), cor);
                    if let Some(stat) = &row.stat {
                        pintar_contagem(ui, pos2(rect.right() - espaco::S, rect.center().y), stat.additions, stat.deletions);
                    }
                    if !row.is_dir {
                        let completo = std::path::Path::new(&cwd).join(&row.path);
                        response.context_menu(|ui| {
                            if ui.button("Copiar caminho").clicked() {
                                ui.ctx().copy_text(completo.to_string_lossy().into_owned());
                                ui.close();
                            }
                            if ui.button("Abrir no editor").clicked() {
                                crate::desktop::paineis::abrir_no_sistema(&completo);
                                ui.close();
                            }
                        });
                    }
                }
            });
        });
        ui.add_space(espaco::LINHA);
        // O diff do arquivo escolhido, empilhado (uma coluna), como o padrão do t3code.
        let Some(file) = files.iter().find(|f| f.path() == picked) else {
            return;
        };
        let conversa_id = self.threads[index].id.clone();
        self.linha_visto_no_diff(ui, &conversa_id, file, &files); // ENCAIXE paridade-c: marcar arquivo visto no diff (T3 filesViewedStore)
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            cabecalho_do_arquivo(ui, file);
            let lado: bool = ui.ctx().data(|d| d.get_temp(egui::Id::new("t3-diff-lado-a-lado"))).unwrap_or(false);
            if lado {
                crate::desktop::paineis::linhas_lado_a_lado(ui, file, ("t3-diff-lado", &picked), LIMITE_DE_LINHAS);
            } else {
                linhas_do_arquivo(ui, file, ("t3-diff-linhas", &picked), LIMITE_DE_LINHAS);
            }
        });
        if let Some(prompt) = crate::desktop::paineis::caixa_de_comentario(ui, &cwd, &picked) {
            if !self.composer.is_empty() {
                self.composer.push_str("\n\n");
            }
            self.composer.push_str(&prompt);
        }
    }

    pub(in crate::desktop) fn refresh_live_diff(&mut self, ctx: &egui::Context, cwd: &str) {
        let (sender, receiver) = mpsc::channel();
        let (path, wake) = (PathBuf::from(cwd), ctx.clone());
        let pedido = crate::desktop::diff_ramo::pedido_atual(ctx); // ENCAIXE paridade-c: escopo Ramo
        thread::spawn(move || {
            let _ = sender.send(crate::desktop::diff_ramo::ler_pedido(&wake, &path, &pedido).map(|text| diff::parse_all(&text)));
            wake.request_repaint();
        });
        self.t3.diff.rx = Some(receiver);
        self.t3.diff.loading = true;
    }
}

impl Desktop {
    /// O que a interface refaz quando um turno do agente termina: o diff "Pasta agora" e as listas de arquivos e de
    /// scripts da pasta, que o agente pode ter mudado. As leituras acontecem em segundo plano, quando a tela pedir.
    pub(in crate::desktop) fn ao_fim_do_turno(&mut self, id: &str) {
        if self.t3.diff.live {
            // Apagar a chave faz o painel de diff reler a pasta no próximo quadro em que ele estiver aberto.
            self.t3.diff.key.clear();
        }
        if let Some(thread) = self.threads.iter().find(|t| t.id == id) {
            let cwd = std::path::PathBuf::from(&thread.cwd);
            crate::desktop::paineis::invalidar_pasta(&cwd);
        }
    }
}

// --- diff: arquivo escolhido e pastas dobradas por conversa (T3: `diffPanelStore` guarda por conversa) ---------------

type EstadoDoDiff = (Option<String>, std::collections::HashSet<String>);

impl Desktop {
    /// Troca o arquivo escolhido e as pastas dobradas do diff quando a conversa mudou: cada conversa guarda os seus.
    pub(in crate::desktop) fn diff_por_conversa(&mut self, ctx: &egui::Context, conversa: &str) {
        let dono = egui::Id::new("t3-diff-dono-do-estado");
        let guardados = egui::Id::new("t3-diff-estado-por-conversa");
        let anterior: Option<String> = ctx.data(|d| d.get_temp(dono));
        if anterior.as_deref() == Some(conversa) {
            return;
        }
        // Na primeira vez o estado que já existe é desta conversa: nada a trocar.
        let Some(antes) = anterior else {
            ctx.data_mut(|d| d.insert_temp(dono, conversa.to_owned()));
            return;
        };
        let mut mapa: std::collections::HashMap<String, EstadoDoDiff> = ctx.data(|d| d.get_temp(guardados)).unwrap_or_default();
        mapa.insert(antes, (self.t3.diff.picked.take(), std::mem::take(&mut self.t3.diff.collapsed)));
        let (picked, collapsed) = mapa.get(conversa).cloned().unwrap_or_default();
        self.t3.diff.picked = picked;
        self.t3.diff.collapsed = collapsed;
        ctx.data_mut(|d| {
            d.insert_temp(guardados, mapa);
            d.insert_temp(dono, conversa.to_owned());
        });
    }
}


/// Fundo do arquivo escolhido na árvore do diff: a camada neutra de selecionado (o `accent` do T3), que lê nos dois
/// temas. Era menta a 45 %: no escuro a tinta clara ficava em 4,7:1, abaixo dos 7:1 do resto do texto principal.
pub(in crate::desktop) fn fundo_da_linha_escolhida() -> Color32 {
    camada(estado::SELECIONADO, 1.0)
}

/// Botão só de ícone do cabeçalho do painel: quadrado de 28 px, ícone de 16 e fundo de hover.
fn botao_de_icone(ui: &mut Ui, qual: Icon, dica: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(altura::CONTROLE), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(icone::PADRAO)), qual, mix(c_muted(), c_ink(), hover));
    response.on_hover_text(dica).clicked()
}

#[cfg(test)]
#[path = "../../../tests/regression/arvore_do_diff_ilegivel_no_escuro.rs"]
mod arvore_do_diff_ilegivel_no_escuro;
#[cfg(test)]
#[path = "../../../tests/regression/diff_pasta_agora_fica_velho_no_fim_do_turno.rs"]
mod diff_pasta_agora_fica_velho_no_fim_do_turno;
#[cfg(test)]
#[path = "../../../tests/regression/diff_escolhido_vaza_entre_conversas.rs"]
mod diff_escolhido_vaza_entre_conversas;
