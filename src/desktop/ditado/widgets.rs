//! Ditado › peças de desenho compartilhadas (botão, onda, prévia, grupos, interruptor, lista de microfones, dicionário).

use super::*;

/// As grafias erradas escritas num campo só, separadas por vírgula.
pub(super) fn separar_grafias(texto: &str) -> Vec<String> {
    texto.split(',').map(str::trim).filter(|a| !a.is_empty()).map(str::to_owned).collect()
}

/// Um dicionário editável (pessoal ou do projeto): campo para acrescentar termos separados por vírgula e, em cada
/// termo, as grafias erradas que viram ele.
pub(super) fn dicionario_ui(ui: &mut Ui, sal: &str, lista: &mut Vec<limpeza::Termo>) {
    let id = Id::new(("ditado-novo-termo", sal));
    let mut novo = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_default();
    let mut adicionar = false;
    ui.horizontal(|ui| {
        let largura = ui.available_width() - 90.0;
        let r = ui.add_sized(vec2(largura.max(120.0), altura::CONTROLE), egui::TextEdit::singleline(&mut novo).hint_text("Adicione palavras, separadas por vírgula"));
        adicionar = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if small_btn(ui, "Adicionar").clicked() {
            adicionar = true;
        }
    });
    if adicionar {
        for t in novo.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            lista.push(limpeza::Termo { termo: t.into(), apelidos: Vec::new() });
        }
        novo.clear();
    }
    ui.data_mut(|d| d.insert_temp(id, novo));
    let mut remover = None;
    for (i, termo) in lista.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&termo.termo, tipo::CONTROLE, c_ink()));
            // O texto digitado fica à parte enquanto o campo tem o foco: refazê-lo da lista a cada quadro apagava o
            // espaço e a vírgula recém-digitados. Se a lista mudar por fora, vale a lista.
            let chave = Id::new(("ditado-grafias", sal, i, &termo.termo));
            let mut apelidos = ui
                .data_mut(|d| d.get_temp::<String>(chave))
                .filter(|cru| separar_grafias(cru) == termo.apelidos)
                .unwrap_or_else(|| termo.apelidos.join(", "));
            let r = ui.add_sized(vec2(220.0, altura::PEQUENO), egui::TextEdit::singleline(&mut apelidos).hint_text("Grafias erradas, separadas por vírgula"));
            if r.changed() {
                termo.apelidos = separar_grafias(&apelidos);
            }
            let focado = r.has_focus(); // fora do `data_mut`: perguntar o foco lá dentro trava o contexto do egui
            ui.data_mut(|d| {
                if focado {
                    d.insert_temp(chave, apelidos);
                } else {
                    d.remove_temp::<String>(chave);
                }
            });
            if labeled(botao_icone(ui, Icon::Close, altura::PEQUENO, true), &format!("Remover {}", termo.termo)).clicked() {
                remover = Some(i);
            }
        });
    }
    if let Some(i) = remover {
        lista.remove(i);
    }
    if lista.is_empty() {
        ui.label(RichText::new("Nenhum termo ainda. Nomes de pessoas, projetos e siglas são os que mais ajudam.").size(tipo::META).color(c_muted()));
    }
}

/// O botão só com ícone, fantasma como o `variant="ghost"` do T3 (hover acende uma camada da tinta).
pub(super) fn botao_icone(ui: &mut Ui, qual: Icon, tamanho: f32, ativo: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tamanho), if ativo { Sense::click() } else { Sense::hover() });
    pintar_botao_fantasma(ui, &resp, rect, qual, if ativo { c_ink() } else { c_muted().gamma_multiply(estado::DESABILITADO) }, tamanho < altura::CONTROLE);
    resp
}

pub(super) fn pintar_botao_fantasma(ui: &Ui, resp: &egui::Response, rect: Rect, qual: Icon, cor: Color32, pequeno: bool) {
    let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), estado::TRANSICAO);
    let apertado = if resp.is_pointer_button_down_on() { estado::PRESSIONADO } else { estado::HOVER };
    ui.painter().rect_filled(rect, raio::CONTROLE, camada(apertado, hover));
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), raio::CONTROLE, Stroke::new(1.5_f32, c_foco()), StrokeKind::Inside);
    }
    let lado = if pequeno { icone::PEQUENO } else { icone::PADRAO };
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(lado)), qual, cor);
}

/// A onda de barras do nível (`VoiceWaveform`): a mais nova à direita, altura `max(0,2; nível)` e opacidade
/// `0,3 + nível × 0,55`; com movimento reduzido, todas em 0,4.
/// v0.2.2: as barrinhas do vídeo: 3 px de largura, pontas redondas, brancas, 3 px de intervalo, centradas na faixa.
pub(super) fn onda_de_nivel(ui: &Ui, rect: Rect, niveis: &[f32], reduzido: bool) {
    let (largura, folga) = (3.0, 3.0);
    let cabe = ((rect.width() + folga) / (largura + folga)).floor() as usize;
    let n = cabe.min(BARRAS);
    let usado = n as f32 * (largura + folga) - folga;
    let x0 = rect.center().x - usado / 2.0;
    for i in 0..n {
        let nivel = niveis.len().checked_sub(n - i).and_then(|k| niveis.get(k)).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let escala = if reduzido { 0.4 } else { nivel.max(0.35) };
        let x = x0 + i as f32 * (largura + folga);
        let h = rect.height() * escala;
        let barra = Rect::from_center_size(pos2(x + largura / 2.0, rect.center().y), vec2(largura, h));
        ui.painter().rect_filled(barra, 2, c_ink().gamma_multiply(0.45 + nivel * 0.55));
    }
}

/// A caixa do texto ao vivo: confirmado na cor do texto e provisório em cinza, presa no fim.
pub(super) fn previa(ui: &mut Ui, p: &Parcial, nome: &str) {
    let resp = Frame::new()
        .fill(mix(c_card(), c_ink(), 0.03))
        .stroke(Stroke::new(1.0_f32, c_line().gamma_multiply(0.8)))
        .corner_radius(raio::CONTROLE)
        .inner_margin(Margin::symmetric(espaco::M as i8, espaco::S as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(128.0).stick_to_bottom(true).id_salt(("ditado-previa", nome)).show(ui, |ui| {
                ui.add(egui::Label::new(texto_parcial(p, ui.available_width())).wrap());
            });
        });
    labeled(resp.response, nome);
}

/// O texto ao vivo: o confirmado na cor do texto; o provisório (que ainda pode mudar) em cinza.
pub(super) fn texto_parcial(p: &Parcial, largura: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let formato = |cor: Color32| egui::TextFormat { font_id: FontId::proportional(tipo::CORPO), color: cor, ..Default::default() };
    job.append(&p.confirmado, 0.0, formato(c_ink()));
    if !p.provisorio.is_empty() {
        let espaco = if p.confirmado.is_empty() { "" } else { " " };
        job.append(&format!("{espaco}{}", p.provisorio), 0.0, formato(c_muted()));
    }
    job.wrap.max_width = largura;
    job
}

/// Um título de seção das Configurações (`SettingsSection`).
pub(super) fn subtitulo(ui: &mut Ui, texto: &str) {
    ui.add_space(espaco::L);
    ui.label(RichText::new(texto).size(tipo::CONTROLE).color(c_muted()));
    ui.add_space(espaco::XS);
}

/// O grupo de linhas de uma seção: cartão com borda fina e linhas separadas.
pub(super) fn grupo(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CARTAO).inner_margin(Margin::symmetric(espaco::L as i8, espaco::M as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = espaco::S;
        add(ui);
    });
}

pub(super) fn divisor(ui: &mut Ui) {
    let r = ui.available_rect_before_wrap();
    let y = ui.cursor().top() + 1.0;
    ui.painter().hline(r.x_range(), y, Stroke::new(1.0_f32, c_line().gamma_multiply(0.7)));
    ui.add_space(3.0);
}

/// Uma linha de configuração (`SettingsRow`): título e descrição à esquerda, controle à direita.
pub(super) fn linha(ui: &mut Ui, titulo: &str, descricao: &str, controle: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let largura = ui.available_width();
        let esquerda = (largura - 280.0).max(largura * 0.5);
        ui.allocate_ui_with_layout(vec2(esquerda, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(esquerda);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(titulo).size(tipo::CORPO).color(c_ink()));
            if !descricao.is_empty() {
                ui.add(egui::Label::new(RichText::new(descricao).size(tipo::SECUNDARIO).color(c_muted())).wrap());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), controle);
    });
}

/// A chave liga/desliga do T3 (`Switch`): trilho de 32×18, bolinha que corre, só preto/branco/cinza.
pub(super) fn interruptor(ui: &mut Ui, valor: &mut bool, nome: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    if resp.clicked() {
        *valor = !*valor;
        resp.mark_changed();
    }
    let t = motion::toggle(ui.ctx(), resp.id.with("liga"), *valor, estado::TRANSICAO);
    // O `Switch` do T3: desligado = trilho do campo e bolinha clara; ligado = trilho na tinta e bolinha no fundo.
    let escuro = crate::tema::escuro();
    let trilho_desligado = if escuro { mix(c_card(), c_ink(), 0.22) } else { Color32::from_gray(212) };
    let bolinha_desligada = if escuro { c_ink() } else { Color32::WHITE };
    let trilho = mix(trilho_desligado, c_ink(), t);
    ui.painter().rect_filled(rect, 9, trilho);
    let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, mix(bolinha_desligada, crate::tema::c_sobre_destaque(), t));
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 11, Stroke::new(1.5_f32, c_foco()), StrokeKind::Outside);
    }
    labeled(resp, nome)
}

/// A ordem dos microfones (`MicrophoneOrderList`): número, nome, "Em uso"/"Desconectado", subir, descer, esquecer.
pub(super) fn lista_de_microfones(ui: &mut Ui, ordem: &[microfones::Entrada], dispositivos: &[Dispositivo]) -> Option<Vec<microfones::Entrada>> {
    let em_uso = microfones::preferido(ordem, dispositivos).chave();
    let conhecidos = dispositivos.iter().any(|d| !d.id.is_empty());
    let mut nova = None;
    Frame::new().stroke(Stroke::new(1.0_f32, c_line().gamma_multiply(0.8))).corner_radius(raio::CONTROLE).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (i, e) in ordem.iter().enumerate() {
            if i > 0 {
                divisor(ui);
            }
            let chave = e.chave();
            let nome = microfones::nome(e, dispositivos);
            let desconectado = matches!(e, microfones::Entrada::Device { id, .. } if conhecidos && !dispositivos.iter().any(|d| d.id == *id));
            Frame::new().inner_margin(Margin { left: espaco::M as i8, right: espaco::XS as i8, top: 2, bottom: 2 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new((i + 1).to_string()).size(tipo::META).color(c_muted()));
                    ui.label(RichText::new(&nome).size(tipo::CONTROLE).color(c_ink()));
                    if chave == em_uso {
                        tag(ui, "Em uso", c_ink().gamma_multiply(0.1), c_ink());
                    } else if desconectado {
                        ui.label(RichText::new("Desconectado").size(tipo::SELO).color(c_muted()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if matches!(e, microfones::Entrada::Device { .. }) && labeled(botao_icone(ui, Icon::Close, altura::PEQUENO, true), &format!("Esquecer {nome}")).on_hover_text("Esquecer").clicked() {
                            nova = Some(microfones::esquecer(ordem, &chave));
                        }
                        if labeled(botao_icone(ui, Icon::ArrowDown, altura::PEQUENO, i + 1 < ordem.len()), &format!("Descer {nome}")).clicked() {
                            nova = Some(microfones::mover(ordem, &chave, 1));
                        }
                        if labeled(botao_icone(ui, Icon::ArrowUp, altura::PEQUENO, i > 0), &format!("Subir {nome}")).clicked() {
                            nova = Some(microfones::mover(ordem, &chave, -1));
                        }
                    });
                });
            });
        }
    });
    nova
}
