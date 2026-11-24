//! Configurações › Geral › Adiar: as opções do menu "Adiar" (`SnoozePresetsRow` do T3, `SnoozePresetsSettings.tsx`).
//!
//! Cada linha tem "Quando" (Daqui a, Hoje, Amanhã ou um dia da semana), a quantidade e a unidade ou a hora, a prévia
//! do que o menu mostra e o botão de remover. As linhas se ordenam pela hora de acordar como o menu, mas só quando o
//! foco e o ponteiro saem da lista: uma linha nunca muda de lugar no meio da edição. "Adicionar opção" no limite de 8
//! não se desliga de verdade (T3 #33279): fica com cara de desligado e não faz nada, para o foco não cair e a lista
//! não se reordenar sob o ponteiro.

use super::*;
use crate::contratos::opcoes_adiar::{self as adiar, OpcaoAdiar};
use crate::padroes::Padroes;

pub(in crate::desktop) const ADICIONAR: &str = "Adicionar opção";

pub(in crate::desktop) fn rotulo_grupo(n: usize) -> String {
    format!("Opção de adiar {n}")
}

pub(in crate::desktop) fn rotulo_remover(n: usize) -> String {
    format!("Remover opção de adiar {n}")
}

fn id_lista() -> egui::Id {
    egui::Id::new("ajustes-adiar-lista")
}

/// A seção inteira. `now_ms` é o relógio local do Rizoma (o mesmo do menu da barra lateral).
pub(super) fn secao_adiar(ui: &mut Ui, p: &mut Padroes, now_ms: u64) {
    super::super::paineis::section_title(ui, "Adiar", "As opções de todo menu Adiar, da mais cedo para a mais tarde. Dia da semana é o próximo depois de hoje.");
    crate::desktop::relogio::a_cada(ui.ctx(), crate::desktop::relogio::MINUTO, now_ms as i64); // useNowMinute: as prévias viram no minuto
    let mut opcoes = adiar::normalizar(&p.extras.opcoes_adiar);
    let antes = opcoes.clone();
    grupo(ui, |ui, l| {
        linha_corpo(ui, l, |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("Opções de adiar", tipo::CORPO, c_ink()));
                if !adiar::igual_ao_padrao(&opcoes) && super::redefinir::botao_redefinir(ui, "opções de adiar").clicked() {
                    opcoes = adiar::ordenar(&adiar::padrao(), now_ms);
                }
            });
            lista(ui, &mut opcoes, now_ms);
        });
    });
    if opcoes != antes {
        p.extras.opcoes_adiar = opcoes;
    }
}

fn lista(ui: &mut Ui, opcoes: &mut Vec<OpcaoAdiar>, now_ms: u64) {
    let topo = ui.cursor().min;
    let previas = adiar::previas(opcoes, now_ms);
    let mut remover = None;
    let mut trocar: Option<(usize, OpcaoAdiar)> = None;
    for (i, opcao) in opcoes.iter().enumerate() {
        let linha = ui.horizontal(|ui| {
            if let Some(nova) = campos(ui, i, opcao) {
                trocar = Some((i, nova));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let x = crate::desktop::t3::botao_icone_fantasma(ui, Icon::Close, 24.0, false, true);
                let x = x.on_hover_text("Remover");
                x.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, rotulo_remover(i + 1)));
                if x.clicked() {
                    remover = Some(i);
                }
                let (texto, cor) = match &previas[i] {
                    p @ adiar::Previa::Menu { .. } => (p.texto(), c_ink()),
                    p => (p.texto(), c_muted()),
                };
                ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(cor));
            });
        });
        let rotulo = rotulo_grupo(i + 1);
        linha.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &rotulo));
    }
    ui.label(RichText::new(adiar::resumo_do_menu(opcoes, now_ms)).size(tipo::SECUNDARIO).color(c_muted()));
    let cheio = opcoes.len() >= adiar::MAX_OPCOES;
    let mut adicionar = false;
    ui.horizontal(|ui| {
        // Não é `add_enabled(false, …)`: o botão desligado perde o foco, e a lista leria isso como sair e se ordenaria.
        let r = ui.add(egui::Button::new(RichText::new(format!("+  {ADICIONAR}")).color(if cheio { c_muted() } else { c_ink() })).frame(false));
        if r.clicked() && !cheio {
            adicionar = true;
        }
        if cheio {
            ui.label(RichText::new(format!("Até {} opções", adiar::MAX_OPCOES)).size(tipo::SECUNDARIO).color(c_muted()));
        }
    });
    let mexeu = adicionar || trocar.is_some() || remover.is_some();
    if let Some((i, nova)) = trocar {
        opcoes[i] = nova;
    }
    if let Some(i) = remover {
        opcoes.remove(i);
    }
    if adicionar {
        let nova = adiar::proxima_candidata(opcoes);
        opcoes.push(nova);
    }
    // Ordena como o menu só quando o foco e o ponteiro saíram da lista.
    let area = egui::Rect::from_min_max(topo, ui.cursor().min + vec2(ui.available_width(), 0.0));
    let ctx = ui.ctx().clone();
    let foco_dentro = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| area.intersects(r.rect));
    let ponteiro_dentro = ctx.pointer_hover_pos().is_some_and(|p| area.contains(p));
    ctx.data_mut(|d| d.insert_temp(id_lista(), area));
    if !foco_dentro && !ponteiro_dentro && !mexeu {
        let ordenadas = adiar::ordenar(opcoes, now_ms);
        if ordenadas != *opcoes {
            *opcoes = ordenadas;
        }
    }
}

/// Os campos de uma opção; devolve a opção trocada.
fn campos(ui: &mut Ui, i: usize, opcao: &OpcaoAdiar) -> Option<OpcaoAdiar> {
    let mut nova = None;
    // A memória do outro tipo (minutos e hora), para desfazer um clique errado no "Quando" sem redigitar.
    let mem_id = egui::Id::new(("adiar-memoria", i));
    let (mem_min, mem_hora): (u32, String) = ui.data(|d| d.get_temp(mem_id)).unwrap_or((60, "09:00".into()));
    let quando = match opcao {
        OpcaoAdiar::Depois { .. } => "after".to_owned(),
        OpcaoAdiar::Em { day, .. } => day.clone(),
    };
    egui::ComboBox::from_id_salt(("adiar-quando", i)).width(120.0).selected_text(adiar::nome_quando(&quando)).show_ui(ui, |ui| {
        for v in std::iter::once("after").chain(adiar::DIAS) {
            if ui.selectable_label(quando == v, adiar::nome_quando(v)).clicked() && quando != v {
                let memoria = match opcao {
                    OpcaoAdiar::Depois { minutes } => (*minutes, mem_hora.clone()),
                    OpcaoAdiar::Em { time, .. } => (mem_min, time.clone()),
                };
                ui.data_mut(|d| d.insert_temp(mem_id, memoria.clone()));
                nova = adiar::com_quando(opcao, v, memoria.0, &memoria.1);
            }
        }
    });
    match opcao {
        OpcaoAdiar::Depois { minutes } => {
            // A unidade escolhida fica enquanto se passa de 59 a 60 minutos (não pula para horas).
            let un_id = egui::Id::new(("adiar-unidade", i));
            let escolhida: u32 = ui.data(|d| d.get_temp(un_id)).unwrap_or_else(|| adiar::dividir_minutos(*minutes).1);
            let unidade = if minutes % escolhida == 0 { escolhida } else { adiar::dividir_minutos(*minutes).1 };
            let maximo = adiar::MAX_MINUTOS / unidade;
            let mut qtd = minutes / unidade;
            let r = ui.add(egui::DragValue::new(&mut qtd).range(1..=maximo).speed(0.2));
            let r = r.on_hover_text("Quantidade");
            if r.changed() && qtd * unidade != *minutes {
                nova = Some(OpcaoAdiar::Depois { minutes: qtd.clamp(1, maximo) * unidade });
            }
            let nome = |u: u32, n: u32| match (u, n == 1) {
                (1, true) => "minuto",
                (1, false) => "minutos",
                (60, true) => "hora",
                (60, false) => "horas",
                (_, true) => "dia",
                _ => "dias",
            };
            egui::ComboBox::from_id_salt(("adiar-unidade-combo", i)).width(90.0).selected_text(nome(unidade, qtd)).show_ui(ui, |ui| {
                for u in [1, 60, 24 * 60] {
                    if ui.selectable_label(u == unidade, nome(u, qtd)).clicked() && u != unidade {
                        ui.data_mut(|d| d.insert_temp(un_id, u));
                        nova = Some(OpcaoAdiar::Depois { minutes: (qtd * u).min(adiar::MAX_MINUTOS) });
                    }
                }
            });
        }
        OpcaoAdiar::Em { day, time } => {
            ui.label(RichText::new("às").size(tipo::SECUNDARIO).color(c_muted()));
            let rascunho_id = egui::Id::new(("adiar-hora", i));
            let mut rascunho: String = ui.data(|d| d.get_temp(rascunho_id)).unwrap_or_else(|| time.clone());
            let r = ui.add(egui::TextEdit::singleline(&mut rascunho).desired_width(56.0).hint_text("09:00"));
            if r.changed() && adiar::hora_valida(rascunho.trim()).is_some() && rascunho.trim() != time {
                nova = Some(OpcaoAdiar::Em { day: day.clone(), time: rascunho.trim().to_owned() });
            }
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(rascunho_id, rascunho));
            } else {
                ui.data_mut(|d| d.remove::<String>(rascunho_id));
            }
        }
    }
    nova
}
