//! Desenho dos blocos de trabalho na linha do tempo: comando, saída, falha, limite, diff, plano,
//! compactação, aprovação e selo. A lógica mora em `t3::atividade_blocos`.

use super::super::icones::{Icon, icon};
use super::*;
use crate::t3::atividade_blocos::{self, IconePasso, Passo};
use crate::t3::realce::{self, Tom};
use crate::t3::timeline::{StepKind, step_title};

pub(in crate::desktop) fn icone_egui(icone: IconePasso) -> Icon {
    match icone {
        IconePasso::Terminal => Icon::Terminal,
        IconePasso::Olho => Icon::File, // v0.2.2: "Leu …" com o ícone de arquivo do vídeo.
        IconePasso::Lapis => Icon::Pencil,
        IconePasso::Busca => Icon::Search,
        IconePasso::Globo => Icon::Globe,
        IconePasso::Conversa => Icon::Chat,
        IconePasso::Check => Icon::Check,
        IconePasso::Cadeado => Icon::Lock,
        IconePasso::Chave => Icon::Wrench,
        IconePasso::PullRequest => Icon::PullRequest,
        IconePasso::Browser => Icon::Browser,
        IconePasso::Device => Icon::Device,
        IconePasso::Computer => Icon::Computer,
        IconePasso::Code => Icon::Code,
        IconePasso::Todo => Icon::ListChecks,
        IconePasso::Zap => Icon::Bolt,
    }
}

/// Se o passo abre ao clicar (T3 #40076): uma nota repete no detalhe o que a linha já mostra, então só abre quando a
/// linha a corta; os outros passos abrem quando têm detalhe ou falharam.
pub(in crate::desktop) fn passo_expande(tipo: StepKind, titulo_mostrado: &str, detalhe: &str, falhou: bool) -> bool {
    if detalhe.is_empty() && !falhou {
        return false;
    }
    tipo != StepKind::Note || falhou || titulo_mostrado.trim() != detalhe.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// v0.2.2: linha de um passo (66 px de vídeo ≈ 44; 34 mantém conversas longas legíveis).
const PASSO_ALTURA: f32 = 34.0;
/// Centro da coluna de estado (✓, giro ou ✕), do ícone do passo e início do texto.
const PASSO_ESTADO: f32 = 10.0;
const PASSO_ICONE: f32 = 36.0;
const PASSO_TEXTO: f32 = 54.0;

impl Desktop {
    pub(in crate::desktop) fn passo_de_atividade(&mut self, ui: &mut Ui, chave: &str, indice: usize, linha: &str, registro: Option<&Passo>, ativo: bool, diff_turno: &str) {
        let (nome, detalhe_linha) = linha.split_once(" · ").unwrap_or((linha, ""));
        let detalhe = registro.map(|p| p.detail.as_str()).filter(|s| !s.is_empty()).unwrap_or(detalhe_linha);
        let (tipo, mut titulo) = step_title(nome, detalhe, ativo);
        let falhou = registro.is_some_and(|p| p.failed) || nome.starts_with("Negado:");
        let icone = icone_egui(atividade_blocos::icone_do_passo(nome, tipo));
        // v0.2.2: "Criou …" com o + do vídeo; "Editou …" segue com o lápis.
        let icone = if titulo.starts_with("Criou") || titulo.starts_with("Criando") { Icon::Plus } else { icone };
        // v0.2.2: os passos do vídeo (q_029–035): texto claro (`#d4d4d4`), ícone cinza e, à esquerda, o estado pela forma.
        let cor = if falhou { c_perigo() } else if ativo { c_ink() } else { mix(c_muted(), c_ink(), 0.6) };
        let passo_id = Id::new(("passo-aberto", chave, indice));
        let aberto: bool = ui.data(|d| d.get_temp(passo_id)).unwrap_or(false);
        let max = ui.available_width() - PASSO_TEXTO - 8.0;
        while titulo.chars().count() > 8 && ui.painter().layout_no_wrap(titulo.clone(), FontId::proportional(tipo::CORPO), cor).size().x > max {
            titulo = format!("{}…", titulo.chars().take(titulo.chars().count().saturating_sub(4)).collect::<String>().trim_end());
        }
        let expande = passo_expande(tipo, &titulo, detalhe, falhou);
        let aberto = aberto && expande;
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), PASSO_ALTURA), if expande { Sense::click() } else { Sense::hover() });
        if response.clicked() {
            ui.data_mut(|d| d.insert_temp(passo_id, !aberto));
        }
        response.widget_info(|| egui::WidgetInfo::labeled(if expande { egui::WidgetType::Button } else { egui::WidgetType::Label }, true, &titulo));
        if expande && response.hovered() {
            ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, 1.0));
        }
        let estado_centro = pos2(rect.left() + PASSO_ESTADO, rect.center().y);
        let lado = icone::PADRAO;
        if falhou {
            icon(ui.painter(), Rect::from_center_size(estado_centro, Vec2::splat(lado)), Icon::Close, c_perigo());
        } else if ativo {
            super::giro(ui, estado_centro, lado, c_muted());
        } else {
            icon(ui.painter(), Rect::from_center_size(estado_centro, Vec2::splat(lado)), Icon::Check, c_ink());
        }
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + PASSO_ICONE, rect.center().y), Vec2::splat(lado)), icone, c_muted());
        ui.painter().text(pos2(rect.left() + PASSO_TEXTO, rect.center().y), Align2::LEFT_CENTER, titulo, FontId::proportional(tipo::LEITURA), cor);
        if falhou {
            ui.label(RichText::new(atividade_blocos::FALHA_DA_FERRAMENTA).size(tipo::SECUNDARIO).color(c_perigo()));
        }
        if let Some(aviso) = atividade_blocos::texto_limite(detalhe).or_else(|| registro.and_then(|p| atividade_blocos::texto_limite(&p.output))) {
            ui.label(RichText::new(aviso).size(tipo::SECUNDARIO).color(c_aviso()));
        }
        if !aberto {
            if expande && !detalhe.is_empty() {
                response.on_hover_text(detalhe);
            }
            return;
        }
        Frame::new().fill(c_card()).corner_radius(raio::LINHA).inner_margin(margem(espaco::S, espaco::XS)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if tipo == StepKind::Command && !detalhe.is_empty() {
                let comando = atividade_blocos::comando_visivel(detalhe);
                pintar_comando(ui, &comando);
                if ghost_button(ui, Icon::Copy, "Copiar").clicked() {
                    ui.ctx().copy_text(detalhe.to_string());
                    self.notice("Comando copiado.", false);
                }
                let saida = registro.map(|p| p.output.as_str()).unwrap_or("");
                let truncada = registro.is_some_and(|p| p.truncated);
                let painel = atividade_blocos::painel_saida(saida, truncada, ativo);
                if painel.carregando {
                    ui.label(RichText::new("Carregando saída…").italics().size(tipo::SECUNDARIO).color(c_muted()));
                } else if painel.vazio {
                    ui.label(RichText::new(atividade_blocos::SEM_SAIDA).italics().size(tipo::SECUNDARIO).color(c_muted()));
                } else {
                    if painel.truncada {
                        ui.label(RichText::new(atividade_blocos::SAIDA_OCULTA).italics().size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    egui::ScrollArea::vertical().id_salt(("saida", chave, indice)).max_height(160.0).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(saida).font(FontId::monospace(tipo::MONO)).color(c_muted())).wrap().selectable(true));
                    });
                }
            } else if !detalhe.is_empty() {
                ui.add(egui::Label::new(RichText::new(detalhe).font(FontId::monospace(tipo::MONO)).color(c_ink())).wrap().selectable(true));
            }
            let diff = atividade_blocos::diff_do_passo(tipo, detalhe, diff_turno);
            if !diff.is_empty() {
                ui.add_space(espaco::XXS);
                for linha in diff.lines().take(24) {
                    let cor = if linha.starts_with('+') {
                        crate::desktop::commits::cor_mais() // v0.2.2: monocromático
                    } else if linha.starts_with('-') {
                        crate::desktop::commits::cor_menos()
                    } else {
                        c_muted()
                    };
                    ui.add(egui::Label::new(RichText::new(linha).font(FontId::monospace(tipo::META)).color(cor)).wrap().selectable(true));
                }
            }
        });
    }

    pub(in crate::desktop) fn linha_de_compactacao(&self, ui: &mut Ui, message: &crate::threads::Message) {
        let Some(c) = &message.compactacao else { return };
        let texto = atividade_blocos::linha_compactacao(c);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Contexto compactado").size(tipo::SECUNDARIO).color(c_muted()));
            ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink()));
        });
    }

    pub(in crate::desktop) fn cartao_de_plano(&mut self, ui: &mut Ui, chave: &str, message: &crate::threads::Message, cwd: &str) {
        if message.plano.trim().is_empty() {
            return;
        }
        let markdown = message.plano.clone();
        let id = Id::new(("plano-aberto", chave));
        let mut aberto: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
        let titulo = atividade_blocos::titulo_plano(&markdown);
        let pode = atividade_blocos::pode_recolher(&markdown);
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::BOLHA).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                tag(ui, "Plano", c_bright(), c_ink());
                ui.add(egui::Label::new(bold(&titulo, tipo::CORPO, c_ink())).truncate());
            });
            let corpo = if pode && !aberto { atividade_blocos::previa_recolhida(&markdown, 10) } else { atividade_blocos::markdown_exibido(&markdown) };
            ui.add(egui::Label::new(RichText::new(corpo).size(tipo::SECUNDARIO).color(c_ink())).wrap().selectable(true));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(espaco::XXS, espaco::XXS);
                if pode && ghost_button(ui, if aberto { Icon::ChevronDown } else { Icon::ChevronRight }, if aberto { "Recolher plano" } else { "Expandir plano" }).clicked() {
                    aberto = !aberto;
                }
                if ghost_button(ui, Icon::Copy, "Copiar").clicked() {
                    ui.ctx().copy_text(atividade_blocos::markdown_para_gravar(&markdown));
                    self.notice("Plano copiado.", false);
                }
                if ghost_button(ui, Icon::File, "Baixar").clicked() {
                    let nome = atividade_blocos::nome_do_arquivo(&markdown);
                    let pasta = std::env::var("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Downloads")).unwrap_or_else(|_| std::path::PathBuf::from(cwd));
                    let destino = pasta.join(&nome);
                    match std::fs::write(&destino, atividade_blocos::markdown_para_gravar(&markdown)) {
                        Ok(()) => self.notice(format!("Plano baixado em {}.", destino.display()), false),
                        Err(erro) => self.notice(format!("Não consegui baixar o plano: {erro}"), true),
                    }
                }
                if ghost_button(ui, Icon::Folder, "Salvar").clicked() {
                    ui.data_mut(|d| d.insert_temp(id.with("salvando"), true));
                }
                if ghost_button(ui, Icon::Play, "Implementar plano").clicked() {
                    self.composer = atividade_blocos::prompt_implementar(&markdown);
                    self.t3.focus_composer = true;
                    self.notice("O plano foi para o compositor.", false);
                }
            });
            if ui.data(|d| d.get_temp::<bool>(id.with("salvando"))).unwrap_or(false) {
                let mut caminho: String = ui.data(|d| d.get_temp(id.with("caminho"))).unwrap_or_else(|| atividade_blocos::nome_do_arquivo(&markdown));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut caminho).hint_text("docs/plano.md").desired_width(220.0));
                    if ghost_button(ui, Icon::Check, "Gravar").clicked() {
                        match atividade_blocos::caminho_relativo_seguro(&caminho) {
                            Some(rel) => {
                                let destino = std::path::Path::new(cwd).join(&rel);
                                if let Some(pai) = destino.parent() {
                                    let _ = std::fs::create_dir_all(pai);
                                }
                                match std::fs::write(&destino, atividade_blocos::markdown_para_gravar(&markdown)) {
                                    Ok(()) => {
                                        self.notice(format!("Plano salvo em {rel}."), false);
                                        ui.data_mut(|d| d.insert_temp(id.with("salvando"), false));
                                    }
                                    Err(erro) => self.notice(format!("Não consegui salvar o plano: {erro}"), true),
                                }
                            }
                            None => self.notice("Use um caminho relativo, dentro da pasta da conversa.", true),
                        }
                    }
                });
                ui.data_mut(|d| d.insert_temp(id.with("caminho"), caminho));
            }
        });
        ui.data_mut(|d| d.insert_temp(id, aberto));
        ui.add_space(espaco::XS);
    }

    pub(in crate::desktop) fn linha_de_aprovacao(&mut self, ui: &mut Ui, thread_id: &str) {
        let Some(session) = self.runs.get(thread_id).and_then(|run| run.session.as_ref()) else { return };
        let Some(approval) = session.approval() else { return };
        let tipo = atividade_blocos::tipo_aprovacao(&approval.tool);
        let mut decisao = None;
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_aviso())).corner_radius(raio::LINHA).inner_margin(margem(espaco::S, espaco::XS)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(icone::PADRAO), Sense::hover());
                icon(ui.painter(), r, icone_egui(atividade_blocos::icone_do_passo(&approval.tool, StepKind::Other)), c_muted());
                ui.label(bold(atividade_blocos::rotulo_aprovacao(tipo), tipo::CONTROLE, c_ink()));
                ui.label(RichText::new("Aguardando aprovação").size(tipo::SECUNDARIO).color(c_aviso()));
            });
            if !approval.detail.is_empty() {
                ui.add(egui::Label::new(RichText::new(&approval.detail).font(FontId::monospace(tipo::MONO)).color(c_ink())).wrap().selectable(true));
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(espaco::XXS, espaco::XXS);
                if ghost_button(ui, Icon::Check, atividade_blocos::acao_aprovacao(tipo)).clicked() {
                    decisao = Some(DecisaoLinha::UmaVez);
                }
                if ghost_button(ui, Icon::Shield, atividade_blocos::SEMPRE_NA_SESSAO).clicked() {
                    decisao = Some(DecisaoLinha::Sessao);
                }
                if ghost_button(ui, Icon::Close, "Recusar").clicked() {
                    decisao = Some(DecisaoLinha::Recusar);
                }
            });
        });
        if let Some(decisao) = decisao {
            let resultado = match decisao {
                DecisaoLinha::UmaVez => session.decide(&approval.id, true),
                DecisaoLinha::Recusar => session.decide(&approval.id, false),
                DecisaoLinha::Sessao => session.decide_sessao(&approval.id),
            };
            if let Err(erro) = resultado {
                self.notice(erro, true);
            }
        }
        ui.add_space(espaco::XXS);
    }
}

enum DecisaoLinha {
    UmaVez,
    Sessao,
    Recusar,
}

fn pintar_comando(ui: &mut Ui, comando: &str) {
    let lang = atividade_blocos::linguagem_do_comando(comando);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
        ui.label(RichText::new("$ ").font(FontId::monospace(tipo::MONO)).color(c_muted()));
        for linha in realce::linhas(lang, comando) {
            for (tom, texto) in linha {
                if texto.is_empty() {
                    continue;
                }
                let cor = match tom {
                    Tom::Comentario => c_muted(),
                    Tom::Palavra => c_ink(),
                    Tom::Texto => c_ink().gamma_multiply(0.82),
                    Tom::Numero => c_ink().gamma_multiply(0.7),
                    _ => c_ink().gamma_multiply(0.92),
                };
                ui.label(RichText::new(texto).font(FontId::monospace(tipo::MONO)).color(cor));
            }
            ui.label(RichText::new(" ").font(FontId::monospace(tipo::MONO)));
        }
    });
}

pub(in crate::desktop) fn dica_do_subagente(ui: &mut Ui, sub: &crate::t3::subagentes::Subagent, agora_ms: u64) {
    let estado = atividade_blocos::classificar_subagente(sub.status, sub.steps.len(), &sub.summary);
    let tempo = atividade_blocos::tempo_do_subagente(sub.started_ms, sub.finished_ms, agora_ms, estado);
    ui.set_max_width(320.0);
    ui.label(bold(&sub.name, tipo::CONTROLE, c_ink()));
    let cor = match estado {
        atividade_blocos::EstadoDica::Failed | atividade_blocos::EstadoDica::Cancelled | atividade_blocos::EstadoDica::Interrupted => c_perigo(),
        atividade_blocos::EstadoDica::Done => c_muted(),
        _ => c_ink(),
    };
    ui.label(RichText::new(format!("{} · {tempo}", estado.rotulo())).size(tipo::SECUNDARIO).color(cor));
    if !sub.model.is_empty() {
        ui.label(RichText::new(&sub.model).size(tipo::SECUNDARIO).color(c_muted()));
    }
    if !sub.task.is_empty() {
        ui.label(RichText::new(&sub.task).size(tipo::SECUNDARIO).color(c_ink()));
    }
}
