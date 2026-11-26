//! Painel das perguntas do agente sobre o compositor, com anexos na resposta (T3 `ComposerPendingUserInputPanel`
//! e `docs/user/question-attachments.md`). A lógica (resolver, alternar, limites, texto enviado) está em
//! `t3::pergunta`; aqui só o desenho e o envio, que é a próxima mensagem da conversa.

use super::*;
use crate::t3::pergunta::{self, Pergunta, Rascunho};
use crate::threads::Role;

/// O que a pessoa já respondeu: cada pergunta guarda os próprios anexos ao navegar entre elas.
#[derive(Default)]
pub(super) struct Estado {
    atual: usize,
    rascunhos: Vec<(String, Rascunho)>,
    tamanhos: HashMap<String, u64>,
    erro: String,
}

impl Estado {
    fn rascunho(&mut self, id: &str) -> &mut Rascunho {
        if !self.rascunhos.iter().any(|(q, _)| q == id) {
            self.rascunhos.push((id.to_owned(), Rascunho::default()));
        }
        &mut self.rascunhos.iter_mut().find(|(q, _)| q == id).expect("acabou de entrar").1
    }

    fn anexos_com_tamanho(&self) -> Vec<(String, u64)> {
        self.rascunhos.iter().flat_map(|(_, r)| r.anexos.iter().map(|a| (a.clone(), self.tamanhos.get(a).copied().unwrap_or(0)))).collect()
    }
}

impl Desktop {
    /// As perguntas que o agente deixou na última mensagem da conversa `index`, se ainda esperam resposta.
    fn perguntas_pendentes(&self, index: usize) -> Vec<Pergunta> {
        let thread = &self.threads[index];
        if self.runs.contains_key(&thread.id) {
            return Vec::new();
        }
        thread.messages.last().filter(|m| m.role == Role::Agent && m.ok.is_some()).map(|m| m.questions.clone()).unwrap_or_default()
    }

    /// Desenha o painel (nada, se não há pergunta pendente) e envia a resposta quando a pessoa confirma.
    pub(super) fn pergunta_painel(&mut self, ui: &mut Ui, index: usize) {
        let perguntas = self.perguntas_pendentes(index);
        if perguntas.is_empty() {
            return;
        }
        let ctx = ui.ctx().clone();
        let thread_id = self.threads[index].id.clone();
        let mut estado = self.ag.perguntas_ui.remove(&thread_id).unwrap_or_default();
        estado.atual = estado.atual.min(perguntas.len() - 1);
        let (respondidas, completo) = pergunta::progresso(&perguntas, &estado.rascunhos);
        let q = perguntas[estado.atual].clone();
        let mut anexar = false;
        let mut remover: Option<String> = None;
        let mut enviar = false;
        let mut ir: Option<usize> = None;
        Frame::new().fill(PAPER.gamma_multiply(0.05)).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CARTAO).inner_margin(margem(espaco::L, espaco::M)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let titulo = if q.header.is_empty() { "Pergunta do agente".to_owned() } else { q.header.clone() };
                ui.label(bold(titulo, tipo::SECUNDARIO, c_muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} de {} · {respondidas} respondida(s)", estado.atual + 1, perguntas.len())).size(tipo::SECUNDARIO).color(c_muted()));
                });
            });
            let rtl = crate::t3::polimento::direcao::do_texto(&q.question) == Some(crate::t3::polimento::direcao::Lado::Rtl);
            ui.with_layout(Layout::top_down(if rtl { Align::Max } else { Align::Min }), |ui| {
                ui.set_width(ui.available_width());
                ui.label(bold(q.question.clone(), tipo::CORPO, c_ink()));
            });
            ui.add_space(espaco::XS);
            for (indice, opcao) in q.options.iter().enumerate() {
                let valor = opcao.value.clone().unwrap_or_else(|| opcao.label.clone());
                let rascunho = estado.rascunhos.iter().find(|(id, _)| *id == q.id).map(|(_, r)| r);
                let marcada = pergunta::opcao_marcada(&q, rascunho, &valor);
                let texto = if opcao.description.is_empty() { opcao.label.clone() } else { format!("{} — {}", opcao.label, opcao.description) };
                ui.horizontal(|ui| {
                    if ui.selectable_label(marcada, texto).clicked() {
                        let novo = pergunta::alternar_opcao(&q, estado.rascunho(&q.id), &valor);
                        *estado.rascunho(&q.id) = novo;
                    }
                    if let Some(tecla) = crate::t3::polimento::atalho::rotulo(indice) {
                        ui.label(RichText::new(tecla.to_string()).size(tipo::META).color(c_muted()));
                    }
                });
            }
            if q.aceita_resposta_livre() {
                let mut texto = estado.rascunho(&q.id).personalizada.clone().unwrap_or_default();
                let edicao = ui.add(egui::TextEdit::singleline(&mut texto).hint_text("Ou escreva a sua resposta…").desired_width(f32::INFINITY));
                if edicao.changed() {
                    let novo = pergunta::definir_personalizada(&q, estado.rascunho(&q.id), &texto);
                    *estado.rascunho(&q.id) = novo;
                }
            }
            // Com o cursor num campo de texto (o da resposta livre ou o compositor), o número é texto, não atalho.
            let digitando = ui.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ui.ctx(), id).is_some());
            if !digitando && let Some(indice) = digito_apertado(ui) && let Some(valor) = crate::t3::polimento::atalho::valor(&q.options, indice) {
                let novo = pergunta::alternar_opcao(&q, estado.rascunho(&q.id), &valor);
                *estado.rascunho(&q.id) = novo;
            }
            if q.aceita_anexos() {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Anexar arquivos").on_hover_text("O agente recebe os caminhos dos arquivos com a sua resposta.").clicked() {
                        anexar = true;
                    }
                    for caminho in estado.rascunho(&q.id).anexos.clone() {
                        let nome = std::path::Path::new(&caminho).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| caminho.clone());
                        if ui.small_button(format!("{nome}  ×")).on_hover_text(&caminho).clicked() {
                            remover = Some(caminho);
                        }
                    }
                });
            }
            if !estado.erro.is_empty() {
                ui.label(RichText::new(estado.erro.clone()).size(tipo::SECUNDARIO).color(c_perigo()));
            }
            ui.horizontal(|ui| {
                if perguntas.len() > 1 {
                    if ui.add_enabled(estado.atual > 0, egui::Button::new("Anterior")).clicked() {
                        ir = Some(estado.atual - 1);
                    }
                    if ui.add_enabled(estado.atual + 1 < perguntas.len(), egui::Button::new("Próxima")).clicked() {
                        ir = Some(estado.atual + 1);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(completo, egui::Button::new("Enviar respostas")).clicked() {
                        enviar = true;
                    }
                });
            });
        });
        ui.add_space(6.0);
        if let Some(n) = ir {
            estado.atual = n;
        }
        if let Some(caminho) = remover {
            estado.rascunho(&q.id).anexos.retain(|a| *a != caminho);
            estado.erro.clear();
        }
        if anexar && !self.cb.bg.dialog {
            self.cb.bg.dialog = true;
            let (tid, qid) = (thread_id.clone(), q.id.clone());
            self.background(
                &ctx,
                || crate::pick::pick_file().map(|p| (p.clone(), std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0))),
                move |d, escolhido| {
                    d.cb.bg.dialog = false;
                    let Some((caminho, bytes)) = escolhido else { return };
                    let st = d.ag.perguntas_ui.entry(tid).or_default();
                    let mut todos = st.anexos_com_tamanho();
                    todos.push((caminho.clone(), bytes));
                    match pergunta::validar_anexos(&todos) {
                        Ok(()) => {
                            st.erro.clear();
                            st.tamanhos.insert(caminho.clone(), bytes);
                            let r = st.rascunho(&qid);
                            if !r.anexos.contains(&caminho) {
                                r.anexos.push(caminho);
                            }
                        }
                        Err(erro) => st.erro = erro,
                    }
                },
            );
        }
        if enviar && let Some(respostas) = pergunta::montar_respostas(&perguntas, &estado.rascunhos) {
            let texto = pergunta::texto_da_resposta(&perguntas, &respostas, &estado.rascunhos);
            let imagens: Vec<String> = estado.rascunhos.iter().flat_map(|(_, r)| r.anexos.iter().filter(|a| pergunta::eh_imagem(a)).cloned()).collect();
            self.dispatch_turn(&ctx, index, texto, Vec::new(), imagens);
            return; // a resposta foi enviada: o rascunho das perguntas acaba aqui
        }
        self.ag.perguntas_ui.insert(thread_id, estado);
    }
}

/// 1–9 escolhem a opção, como no T3. Ctrl, Alt e a tecla de comando não disparam.
fn digito_apertado(ui: &egui::Ui) -> Option<usize> {
    const TECLAS: [egui::Key; 9] = [
        egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5,
        egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9,
    ];
    ui.input_mut(|i| {
        if i.modifiers.command || i.modifiers.ctrl || i.modifiers.alt {
            return None;
        }
        TECLAS.iter().position(|tecla| i.consume_key(egui::Modifiers::NONE, *tecla))
    })
}
