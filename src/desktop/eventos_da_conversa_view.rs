//! Desenho da fatia de subagentes, trabalho em segundo plano e eventos na conversa.
//! A lógica fica em `t3::eventos_da_conversa`. HTML e app MCP são um quadro: o egui não tem navegador embutido.

use std::collections::HashMap;

use super::*;
use crate::t3::eventos_da_conversa as ev;
use crate::threads::{Message, Role, Thread};

#[derive(Clone, Default)]
struct MemoriaAnuncio {
    mapa: HashMap<String, ev::MemoriaFundo>,
    texto: String,
}

impl Desktop {
    /// Faixa no topo da conversa: pai, worktree, passagem pendente e pedidos de outras threads.
    pub(in crate::desktop) fn faixa_eventos(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let forked = self.threads[index].forked_from.clone();
        let meta = self.threads[index].import_metadata.clone();
        if ev::e_filha_de_subagente(&forked, meta.as_ref()) {
            let pai = ev::id_do_pai(meta.as_ref(), &forked);
            let titulo = self.threads.iter().find(|t| t.id == pai).map(|t| t.title.clone()).unwrap_or_else(|| "a conversa pai".into());
            let mut linha = ev::Linha {
                rotulo: ev::rotulo_subagente_de(&titulo),
                detalhe: String::new(),
                tom: ev::Tom::Neutro,
                icone: ev::Icone::Subagente,
                acao: ev::rotulo_abrir_pai().into(),
                destino: pai,
            };
            if self.divisor(ui, &mut linha) {
                let destino = linha.destino.clone();
                self.open_thread(&destino);
            }
        }
        if let Some(setup) = ev::setup_da_conversa(&self.threads[index].worktree_from, &self.threads[index].cwd, meta.as_ref()) {
            self.linha_de_setup(ui, &setup);
        }
        if let Some(pendente) = ev::handoff_pendente(&self.threads[index].notice_next) {
            let mut linha = pendente;
            self.divisor(ui, &mut linha);
        }
        self.anuncios_de_fundo(ui, &id);
        self.linhagem_ui(ui, index); // ENCAIXE paridade-b: Linhagem (T3 #31295)
    }

    /// Nascimento, troca de modelo e falha, acima dos cartões do subagente.
    pub(in crate::desktop) fn linhas_de_evento(&mut self, ui: &mut Ui, index: usize, at: usize, message: &Message) {
        let anterior = self.threads[index].messages[..at]
            .iter()
            .rev()
            .find(|m| m.role == Role::Agent && !m.model.is_empty())
            .map(|m| m.model.clone())
            .unwrap_or_default();
        let subs: Vec<(String, String, String)> = message
            .subagents
            .iter()
            .map(|s| (s.id.clone(), s.name.clone(), if s.status.live() { "vivo".into() } else { "fim".into() }))
            .collect();
        let linhas = ev::linhas_do_turno(&anterior, &message.model, message.ok == Some(false), &subs);
        for mut linha in linhas {
            let destino = linha.destino.clone();
            if destino.starts_with("sub:") {
                let sub_id = destino.trim_start_matches("sub:");
                if let Some(pedido) = self.pedido_do_subagente(index, at, sub_id) {
                    linha.acao = ev::rotulo_abrir_filha(pedido).into();
                }
            }
            if self.divisor(ui, &mut linha) && destino.starts_with("sub:") {
                self.abrir_filha(index, at, destino.trim_start_matches("sub:"));
            }
        }
    }

    /// Tarefas de fundo, imagens vistas e quadros de HTML/MCP, abaixo dos cartões.
    pub(in crate::desktop) fn resto_da_fatia(&mut self, ui: &mut Ui, index: usize, at: usize, message: &Message) {
        let vivos: Vec<(String, String, String)> = message
            .subagents
            .iter()
            .filter(|s| s.status.live())
            .map(|s| (s.id.clone(), s.name.clone(), s.thread_id.clone()))
            .collect();
        let tarefas = ev::tarefas_dos_passos(&message.tools, &vivos);
        if !tarefas.is_empty() {
            self.detalhes_do_fundo(ui, index, at, &tarefas);
        }
        let cwd = self.threads[index].cwd.clone();
        let imagens = ev::imagens_vistas(&message.tools);
        if !imagens.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new("Imagens vistas").size(tipo::SECUNDARIO).color(c_muted()));
            ui.horizontal_wrapped(|ui| {
                for caminho in &imagens {
                    self.miniatura_do_evento(ui, &cwd, caminho);
                }
            });
        }
        for quadro in ev::quadros(&message.text, &message.tools) {
            self.quadro(ui, &quadro);
        }
    }

    pub(in crate::desktop) fn divisor_de_nota(&mut self, ui: &mut Ui, texto: &str) {
        let mut linha = ev::classificar_nota(texto);
        let encurtou = linha.rotulo.trim() != texto.trim();
        let tom = linha.tom;
        self.divisor(ui, &mut linha);
        // A frase original continua na coluna e quebra a linha: o aviso de passagem não pode sair da janela.
        if encurtou {
            let cor = if tom == ev::Tom::Falha { c_perigo() } else { c_muted() };
            ui.add(egui::Label::new(RichText::new(texto).size(tipo::SECUNDARIO).color(cor)).wrap());
        }
    }

    fn linha_de_setup(&mut self, ui: &mut Ui, setup: &ev::SetupWorktree) {
        let mut linha = ev::linha_do_setup(setup);
        self.divisor(ui, &mut linha);
        for etapa in &setup.etapas {
            let estado = match etapa.estado {
                ev::EstadoEtapa::Pendente => "pendente",
                ev::EstadoEtapa::Rodando => "em andamento",
                ev::EstadoEtapa::Pronta => "pronta",
                ev::EstadoEtapa::Pulada => "pulada",
                ev::EstadoEtapa::Aviso => "aviso",
                ev::EstadoEtapa::Falhou => "falhou",
            };
            let cor = if etapa.estado == ev::EstadoEtapa::Falhou { c_perigo() } else { c_muted() };
            let detalhe = if etapa.detalhe.is_empty() { estado.to_owned() } else { format!("{estado} · {}", etapa.detalhe) };
            ui.label(RichText::new(format!("{} · {detalhe}", ev::rotulo_etapa(etapa.id))).size(tipo::SECUNDARIO).color(cor));
        }
        if !setup.caminho.is_empty() {
            ui.label(RichText::new(&setup.caminho).size(tipo::META).color(c_muted()));
        }
        if !setup.erro.is_empty() {
            ui.label(RichText::new(&setup.erro).size(tipo::SECUNDARIO).color(c_perigo()));
        }
    }

    fn detalhes_do_fundo(&mut self, ui: &mut Ui, index: usize, at: usize, tarefas: &[ev::TarefaFundo]) {
        let aberto_id = egui::Id::new(("detalhes-fundo", &self.threads[index].id, at));
        let mut aberto = ui.data(|d| d.get_temp(aberto_id)).unwrap_or(false);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Trabalho em segundo plano · {}", tarefas.len())).size(tipo::SECUNDARIO).color(c_muted()));
            if super::t3::ghost_button(ui, Icon::ChevronDown, "Detalhes").clicked() {
                aberto = !aberto;
            }
        });
        ui.data_mut(|d| d.insert_temp(aberto_id, aberto));
        if !aberto {
            return;
        }
        for tarefa in tarefas {
            Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::LINHA).inner_margin(margem(espaco::S, espaco::XS)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(bold(ev::titulo_da_tarefa(tarefa), tipo::CONTROLE, c_ink()));
                    ui.label(RichText::new(ev::estado_da_tarefa(tarefa)).size(tipo::SECUNDARIO).color(c_muted()));
                    ui.label(RichText::new(ev::rotulo_tipo(tarefa.tipo)).size(tipo::META).color(c_muted()));
                });
                if !tarefa.comando.is_empty() {
                    ui.label(RichText::new(&tarefa.comando).font(FontId::monospace(tipo::MONO)).color(c_ink()));
                }
            });
            if tarefa.tipo == ev::TipoTarefa::Subagente && super::t3::ghost_button(ui, Icon::ArrowUp, "Abrir subagente").clicked() {
                self.abrir_filha(index, at, &tarefa.id);
            }
        }
    }

    fn miniatura_do_evento(&mut self, ui: &mut Ui, cwd: &str, caminho: &str) {
        let absoluto = if std::path::Path::new(caminho).is_absolute() {
            std::path::PathBuf::from(caminho)
        } else {
            std::path::Path::new(cwd).join(caminho)
        };
        let id = egui::Id::new(("imagem-vista", caminho, cwd));
        let textura = if let Some(pronta) = ui.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
            pronta
        } else {
            let carregada = crate::t3::markdown_blocos::decodificar_png(&absoluto).map(|(tam, rgba)| {
                ui.ctx().load_texture(format!("vista-{caminho}"), egui::ColorImage::from_rgba_unmultiplied(tam, &rgba), egui::TextureOptions::LINEAR)
            });
            ui.data_mut(|d| d.insert_temp(id, carregada.clone()));
            carregada
        };
        if let Some(t) = textura {
            let natural = t.size_vec2();
            let largura = natural.x.min(160.0).max(1.0);
            let tam = vec2(largura, natural.y * largura / natural.x.max(1.0));
            let resposta = ui.add(egui::Image::new((t.id(), tam)).corner_radius(raio::CONTROLE).sense(Sense::hover()));
            ui.painter().rect_stroke(resposta.rect, raio::CONTROLE, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
            super::compositor::copiar_imagem(ui, &resposta, &absoluto);
            resposta.on_hover_text(caminho);
        } else {
            ui.label(RichText::new(caminho).size(tipo::SECUNDARIO).color(c_ink()));
        }
    }

    fn quadro(&mut self, ui: &mut Ui, quadro: &ev::Quadro) {
        ui.add_space(4.0);
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::BOLHA).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(icone::PADRAO), Sense::hover());
                icon(ui.painter(), r, if quadro.tipo == ev::TipoQuadro::Mcp { Icon::Plug } else { Icon::Globe }, c_muted());
                ui.label(bold(ev::rotulo_quadro(quadro.tipo), tipo::CONTROLE, c_ink()));
                if quadro.titulo != ev::rotulo_quadro(quadro.tipo) {
                    ui.label(RichText::new(&quadro.titulo).size(tipo::SECUNDARIO).color(c_muted()));
                }
            });
            ui.label(RichText::new("O egui não embute navegador: o quadro mostra o trecho e abre a página fora do app.").size(tipo::META).color(c_muted()));
            if !quadro.uri.is_empty() {
                ui.label(RichText::new(&quadro.uri).font(FontId::monospace(tipo::MONO)).color(c_ink()));
            }
            if !quadro.corpo.is_empty() {
                ui.label(RichText::new(&quadro.corpo).font(FontId::monospace(tipo::MONO)).size(tipo::META).color(c_muted()));
            }
            let pagina = if quadro.corpo.is_empty() {
                format!("<!DOCTYPE html><html><body><p>{}</p></body></html>", quadro.uri)
            } else {
                quadro.corpo.clone()
            };
            if super::t3::ghost_button(ui, Icon::External, "Abrir aproximação").clicked() {
                abrir_pagina(&pagina);
            }
        });
    }

    fn anuncios_de_fundo(&mut self, ui: &mut Ui, aberta: &str) {
        let mut fotos: Vec<ev::FotoFundo> = self.threads.iter().filter(|t| !t.archived).map(foto_da_conversa).collect();
        // ENCAIXE paridade-b (T3 #40585): "Concluída" fica quieta com parada pedida ou subagente ainda rodando.
        for (foto, t) in fotos.iter_mut().zip(self.threads.iter().filter(|t| !t.archived)) {
            let subs = t.messages.iter().rev().find(|m| m.role == Role::Agent).map(|m| m.subagents.as_slice()).unwrap_or(&[]);
            foto.run_status = crate::t3::paridade_b::anuncio_quieto::status_para_anuncio(foto.run_status, self.t3.estado.parada_pedida(&t.id), crate::t3::paridade_b::anuncio_quieto::fundo_pendente(subs));
        }
        let id = egui::Id::new(("anuncio-fundo", aberta));
        let mut memoria = ui.data(|d| d.get_temp::<MemoriaAnuncio>(id)).unwrap_or_default();
        let (mapa, fala) = ev::proximo_anuncio(&memoria.mapa, &fotos, Some(aberta));
        memoria.mapa = mapa;
        if let Some(fala) = fala {
            memoria.texto = fala;
        }
        ui.data_mut(|d| d.insert_temp(id, memoria.clone()));
        if !memoria.texto.is_empty() {
            ui.label(RichText::new(format!("Anúncio: {}", memoria.texto)).size(tipo::SECUNDARIO).color(c_ink()));
        }
        let faixas: Vec<(String, String, String)> = self
            .threads
            .iter()
            .filter(|t| t.id != aberta && !t.archived)
            .filter_map(|t| {
                let pedido = pedido_da_thread(t);
                if pedido == ev::PedidoFilha::Nenhum {
                    None
                } else {
                    Some((t.id.clone(), t.title.clone(), ev::rotulo_abrir_filha(pedido).to_owned()))
                }
            })
            .collect();
        for (tid, titulo, rotulo) in faixas {
            let mut linha = ev::Linha {
                rotulo: format!("{rotulo} · {titulo}"),
                detalhe: String::new(),
                tom: if rotulo == ev::rotulo_abrir_filha(ev::PedidoFilha::Aprovacao) { ev::Tom::Falha } else { ev::Tom::Neutro },
                icone: ev::Icone::Subagente,
                acao: rotulo,
                destino: tid,
            };
            if self.divisor(ui, &mut linha) {
                let destino = linha.destino.clone();
                self.open_thread(&destino);
            }
        }
    }

    fn pedido_do_subagente(&self, index: usize, at: usize, sub_id: &str) -> Option<ev::PedidoFilha> {
        let thread_id = self.threads[index].messages.get(at)?.subagents.iter().find(|s| s.id == sub_id)?.thread_id.clone();
        if thread_id.is_empty() {
            return Some(ev::PedidoFilha::Nenhum);
        }
        self.threads.iter().find(|t| t.id == thread_id).map(pedido_da_thread)
    }

    fn abrir_filha(&mut self, pai_idx: usize, at: usize, sub_id: &str) {
        let existente = self.threads[pai_idx]
            .messages
            .get(at)
            .and_then(|m| m.subagents.iter().find(|s| s.id == sub_id))
            .map(|s| s.thread_id.clone())
            .unwrap_or_default();
        if !existente.is_empty() && self.threads.iter().any(|t| t.id == existente) {
            self.open_thread(&existente);
            return;
        }
        let pai = self.threads[pai_idx].clone();
        let nome = pai.messages.get(at).and_then(|m| m.subagents.iter().find(|s| s.id == sub_id)).map(|s| s.name.clone()).unwrap_or_else(|| "subagente".into());
        if pai.messages.get(at).and_then(|m| m.subagents.iter().find(|s| s.id == sub_id)).is_none() {
            return;
        }
        let mut id = ev::id_da_filha(&pai.id, sub_id);
        if self.threads.iter().any(|t| t.id == id) {
            id = format!("{id}-{}", self.threads.len());
        }
        let agora = crate::local::now_stamp();
        let mut filha = pai;
        filha.messages.clear();
        filha.id = id.clone();
        filha.session = None;
        filha.queue.clear();
        filha.pinned = false;
        filha.archived = false;
        filha.notice_next.clear();
        filha.watch_pr.clear();
        filha.watch_fix = false;
        filha.watch_seen.clear();
        filha.forked_from = self.threads[pai_idx].id.clone();
        filha.title = format!("Subagente: {nome}");
        filha.titled = true;
        filha.created = agora.clone();
        filha.updated = agora.clone();
        filha.import_metadata = Some(ev::meta_de_filha(&self.threads[pai_idx].id));
        let titulo_pai = self.threads[pai_idx].title.clone();
        filha.messages.push(Message {
            role: Role::Note,
            text: ev::nota_de_filha(&titulo_pai),
            ok: Some(true),
            at: agora,
            ..Default::default()
        });
        self.threads.push(filha);
        if let Some(sub) = self.threads[pai_idx].messages.get_mut(at).and_then(|m| m.subagents.iter_mut().find(|s| s.id == sub_id)) {
            sub.thread_id = id.clone();
        }
        self.open_thread(&id);
    }

    /// Divisor do sistema: fio, ícone, rótulo e, se houver, um botão. Devolve se o botão foi clicado.
    fn divisor(&mut self, ui: &mut Ui, linha: &mut ev::Linha) -> bool {
        let cor = if linha.tom == ev::Tom::Falha { c_perigo() } else { c_muted() };
        let mut clicou = false;
        ui.add_space(2.0);
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(28.0, 18.0), Sense::hover());
            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - 36.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if let Some(which) = icone_da_linha(linha.icone) {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                        icon(ui.painter(), r, which, cor);
                    }
                    ui.label(RichText::new(&linha.rotulo).size(tipo::SECUNDARIO).color(cor));
                    if !linha.detalhe.is_empty() {
                        ui.label(RichText::new(format!("· {}", linha.detalhe)).size(tipo::SECUNDARIO).color(cor));
                    }
                });
                if !linha.acao.is_empty() && super::t3::ghost_button(ui, Icon::ArrowUp, &linha.acao).clicked() {
                    clicou = true;
                }
            });
            let (r, _) = ui.allocate_exact_size(vec2(28.0, 18.0), Sense::hover());
            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
        });
        clicou
    }
}

fn pedido_da_thread(thread: &Thread) -> ev::PedidoFilha {
    let pergunta = thread.messages.iter().rev().find(|m| m.role == Role::Agent).is_some_and(|m| !m.questions.is_empty() && m.ok.is_none());
    let pedido = ev::pedido_da_meta(thread.import_metadata.as_ref(), pergunta);
    if pedido == ev::PedidoFilha::Nenhum && thread.access == "approve" && thread.running() {
        ev::PedidoFilha::Aprovacao
    } else {
        pedido
    }
}

fn foto_da_conversa(thread: &Thread) -> ev::FotoFundo {
    let pedido = match pedido_da_thread(thread) {
        ev::PedidoFilha::Aprovacao => Some(ev::PedidoFundo::Aprovacao),
        ev::PedidoFilha::Pergunta => Some(ev::PedidoFundo::Pergunta),
        ev::PedidoFilha::Nenhum => None,
    };
    let ultimo = thread.messages.iter().enumerate().rev().find(|(_, m)| m.role == Role::Agent);
    let rodando = thread.running();
    let (run_id, run_status) = if let Some((i, m)) = ultimo {
        let status = if rodando {
            None
        } else if m.text.to_ascii_lowercase().contains("interromp") {
            Some(ev::StatusRun::Interrompida)
        } else if m.ok == Some(false) {
            Some(ev::StatusRun::Falhou)
        } else if m.reverted {
            Some(ev::StatusRun::Desfeita)
        } else if m.ok == Some(true) {
            Some(ev::StatusRun::Concluida)
        } else {
            None
        };
        (Some(format!("{i}")), status)
    } else {
        (None, None)
    };
    ev::FotoFundo {
        chave: thread.id.clone(),
        titulo: thread.title.clone(),
        pedido,
        pedido_id: pedido.map(|_| thread.messages.len().to_string()),
        run_id: run_id.clone(),
        run_status,
        active_run_id: if rodando { run_id } else { None },
        adiada: false,
    }
}

fn icone_da_linha(icone: ev::Icone) -> Option<Icon> {
    Some(match icone {
        ev::Icone::Nenhum => return None,
        ev::Icone::Subagente => Icon::Bot,
        ev::Icone::Handoff => Icon::Refresh,
        ev::Icone::Modelo => Icon::Cpu,
        ev::Icone::Conta => Icon::User,
        ev::Icone::Falha => Icon::Close,
        ev::Icone::Worktree => Icon::Branch,
    })
}

fn abrir_pagina(codigo: &str) {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    codigo.hash(&mut hasher);
    let id = format!("{:x}", hasher.finish());
    let dir = std::env::temp_dir().join("rizoma-paginas");
    if let Ok(path) = crate::t3::html_render::write_page(&dir, &id, 1, codigo) {
        let _ = std::process::Command::new("explorer.exe").arg(&path).spawn();
    }
}
