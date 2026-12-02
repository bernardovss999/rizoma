//! Rotinas › o cartão da rotina e o cartão das execuções (calendário e lista do dia).

use super::*;

impl Desktop {
    /// O cartão da rotina do vídeo (q_053–059).
    pub(super) fn cartao_da_rotina(&mut self, ui: &mut Ui, r: &Rotina, proxima: Option<i64>, rodando: bool, agora: i64) {
        let ctx = ui.ctx().clone();
        let v = c_visual();
        let cli = rotinas::rotulo_do_cli(&r.agente.cli);
        let projeto = match (&r.projeto, r.opcoes.projeto_nome.as_str()) {
            (_, nome) if !nome.is_empty() => nome.to_owned(),
            (Some(p), _) if !p.is_empty() => p.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(p).to_owned(),
            _ => "sem projeto".to_owned(),
        };
        let mut agente = if cli.is_empty() { "agente do projeto".to_owned() } else { cli.clone() };
        if let Some(m) = r.agente.modelo.as_ref().filter(|m| !m.is_empty()) {
            agente.push_str(&format!(" ({})", crate::ecosystem::pretty(m)));
        }
        let mut partes: Vec<String> = Vec::new();
        let instrucao = resumo_da_instrucao(&r.instrucoes);
        if !instrucao.is_empty() {
            partes.push(instrucao);
        }
        partes.push(agente);
        partes.push(projeto);
        let subtitulo = partes.join(" · ");
        let nome = if r.nome.trim().is_empty() { "Sem nome" } else { r.nome.as_str() };

        visual::cartao_com(ui, vec2(30.0, 26.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Título, subtítulo e o interruptor.
            let largura = ui.available_width();
            let (topo, _) = ui.allocate_exact_size(vec2(largura, 56.0), Sense::hover());
            let direita = 140.0;
            let clip = ui.painter().with_clip_rect(Rect::from_min_max(topo.min, pos2(topo.right() - direita, topo.bottom())));
            clip.text(pos2(topo.left(), topo.top() + 14.0), Align2::LEFT_CENTER, nome, font(23.0, "dm-bold"), v.texto);
            let pasta = r.projeto.clone().unwrap_or_default();
            let sub = clip.text(pos2(topo.left(), topo.top() + 44.0), Align2::LEFT_CENTER, &subtitulo, font(14.0, "dm"), v.texto_2);
            if !pasta.is_empty() {
                ui.interact(sub, ui.id().with(("rotina-sub", &r.id)), Sense::hover()).on_hover_text(pasta);
            }
            let lugar = Rect::from_min_max(pos2(topo.right() - direita, topo.top()), pos2(topo.right(), topo.top() + 30.0));
            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::right_to_left(Align::Center)));
            let mut ativa = r.ativa;
            let mudou = filho
                .scope(|ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space((direita - 50.0 - 12.0 - ui.painter().layout_no_wrap(if ativa { "Ativa".into() } else { "Pausada".into() }, font(14.0, "medio"), v.texto).size().x).max(0.0));
                        visual::interruptor_com_estado(ui, &mut ativa, "Rotina ativa", "Ativa", "Pausada").changed()
                    })
                    .inner
                })
                .inner;
            if mudou {
                self.agir(&ctx, Acao::Toggle(r.id.clone(), ativa));
            }

            // Gatilho.
            ui.add_space(26.0);
            let (faixa, _) = ui.allocate_exact_size(vec2(largura, visual::medida::SEGMENTADO), Sense::hover());
            ui.painter().text(pos2(faixa.left(), faixa.center().y), Align2::LEFT_CENTER, "Gatilho", font(14.0, "dm"), v.texto_2);
            let seg = (largura - ROTULO).min(500.0);
            let lugar = Rect::from_min_size(pos2(faixa.left() + ROTULO, faixa.top()), vec2(seg, faixa.height()));
            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
            let atual = tipo_do_gatilho(&r.gatilho);
            if let Some(novo) = visual::segmentado_em(&mut filho, ("rotina-gatilho", &r.id), &GATILHOS, atual, Segmentos { largura: Some(seg), ..Segmentos::NORMAL }) {
                self.trocar_gatilho(r, gatilho_para(novo, &r.gatilho));
            }

            // A linha do gatilho: o campo do cron com a frase, ou o horário com a próxima.
            ui.add_space(18.0);
            let (faixa, _) = ui.allocate_exact_size(vec2(largura, visual::medida::CAMPO), Sense::hover());
            let proxima_txt = proxima.filter(|_| r.ativa).map(|p| com_virgula(&crate::agenda::when_label(p, agora, crate::automacoes::fuso::offset_at(agora))));
            let x = faixa.left() + ROTULO;
            match &r.gatilho {
                Gatilho::Cron { expressao } => {
                    let id = egui::Id::new(("rotina-cron", &r.id));
                    let mut texto: String = ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| expressao.clone());
                    let lugar = Rect::from_min_size(pos2(x, faixa.top()), vec2(174.0_f32.min(largura - ROTULO), faixa.height()));
                    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
                    let campo = visual::campo(&mut filho, &mut texto, CRON_PADRAO, lugar.width(), true);
                    let campo = labeled(campo, "Expressão cron");
                    let valido = rotinas::cron::Cron::parse(texto.trim()).is_ok();
                    if campo.has_focus() || campo.changed() {
                        ctx.data_mut(|d| d.insert_temp(id, texto.clone()));
                    }
                    if campo.lost_focus() {
                        ctx.data_mut(|d| d.remove::<String>(id));
                        if valido && texto.trim() != expressao.trim() {
                            self.trocar_gatilho(r, Gatilho::Cron { expressao: texto.trim().to_owned() });
                        }
                    }
                    let frase = if !valido {
                        "Expressão inválida · minuto hora dia mês dia-da-semana".to_owned()
                    } else {
                        let mut f = frase_do_cron(texto.trim()).unwrap_or_else(|| "Cron".into());
                        if let Some(p) = &proxima_txt
                            && texto.trim() == expressao.trim()
                        {
                            f.push_str(&format!(" · próxima: {p}"));
                        }
                        f
                    };
                    let clip = ui.painter().with_clip_rect(Rect::from_min_max(faixa.min, faixa.max));
                    clip.text(pos2(lugar.right() + 14.0, faixa.center().y), Align2::LEFT_CENTER, frase, font(14.0, "dm"), v.texto_2);
                }
                outro => {
                    let mut frase = match outro {
                        Gatilho::Manual => "Só quando você rodar".to_owned(),
                        Gatilho::AoAbrirApp => "Roda quando o Rizoma abre".to_owned(),
                        g => rotinas::descrever_gatilho(g),
                    };
                    if let Some(p) = &proxima_txt {
                        frase.push_str(&format!(" · próxima: {p}"));
                    }
                    if !r.ativa {
                        frase.push_str(" · pausada");
                    }
                    let fim = ui.painter().text(pos2(x, faixa.center().y), Align2::LEFT_CENTER, frase, font(14.0, "dm"), v.texto_2);
                    if tipo_do_gatilho(outro) == 2 {
                        let lugar = Rect::from_min_max(pos2(fim.right() + 12.0, faixa.top()), pos2(faixa.right(), faixa.bottom()));
                        let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(lugar).layout(Layout::left_to_right(Align::Center)));
                        if visual::chip(&mut filho, Some(Icon::Pencil), "Mudar horário").clicked() {
                            self.agir(&ctx, Acao::Edit(r.id.clone()));
                        }
                    }
                }
            }

            // O resultado e as ações.
            ui.add_space(22.0);
            visual::divisor(ui);
            ui.add_space(16.0);
            let resultado = match &r.destino {
                Destino::ThreadNova => "Uma thread nova a cada execução".to_owned(),
                Destino::Thread(id) => match self.threads.iter().find(|t| &t.id == id) {
                    Some(t) => format!("Na thread “{}”", t.title),
                    None => "Numa thread fixa".to_owned(),
                },
                Destino::Memoria => "Uma nota na memória do projeto".to_owned(),
            };
            ui.horizontal(|ui| {
                ui.set_min_height(visual::medida::BOTAO);
                if r.agente.cli.is_empty() {
                    ui.label(RichText::new(&resultado).font(font(13.0, "dm")).color(v.texto_2));
                } else {
                    visual::logo_provedor(ui, crate::ecosystem::harness_logo(&cli), 20.0);
                    ui.label(RichText::new(&resultado).font(font(13.0, "dm")).color(v.texto_2));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::S;
                    let mais = botao_do_cabecalho(ui, Icon::More, "Mais ações", false);
                    egui::Popup::menu(&mais).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                        ui.set_min_width(160.0);
                        if ui.button("Duplicar").clicked() {
                            self.agir(&ctx, Acao::Duplicate(r.id.clone()));
                            ui.close();
                        }
                        if ui.button(RichText::new("Apagar…").color(c_perigo())).clicked() {
                            self.agir(&ctx, Acao::AskDelete(r.id.clone(), r.nome.clone()));
                            ui.close();
                        }
                    });
                    if visual::botao_secundario(ui, Some(Icon::Pencil), "Editar").clicked() {
                        self.agir(&ctx, Acao::Edit(r.id.clone()));
                    }
                    let rodar = ui.add_enabled_ui(!rodando, |ui| visual::botao_principal(ui, Some(Icon::Play), if rodando { "Rodando" } else { "Rodar agora" })).inner;
                    if rodar.clicked() {
                        self.agir(&ctx, Acao::RunNow(r.id.clone()));
                    }
                });
            });
        });
    }

    /// "Execuções · novembro" (q_061–063): o calendário do mês e, embaixo, a lista do dia escolhido (ou do mês).
    pub(super) fn cartao_de_execucoes(&mut self, ui: &mut Ui, r: &Rotina, execucoes: &[Execucao], agora: i64) {
        let ctx = ui.ctx().clone();
        let v = c_visual();
        let fuso = |ms: i64| crate::automacoes::fuso::offset_at(ms);
        let (hoje_a, hoje_m, hoje_d, ..) = rotinas::calendario::civil(agora + fuso(agora) * 1000);
        let chave_mes = egui::Id::new(("rotina-mes", &r.id));
        let chave_dia = egui::Id::new(("rotina-dia", &r.id));
        let (ano, mes): (i64, u32) = ctx.data(|d| d.get_temp(chave_mes)).unwrap_or((hoje_a, hoje_m));
        let mut dia_escolhido: Option<u32> = ctx.data(|d| d.get_temp(chave_dia)).flatten();
        let por_dia = execucoes_do_mes(execucoes, ano, mes, &fuso);
        let do_mes: Vec<&Execucao> = por_dia.values().flatten().copied().collect();
        let concluidas = do_mes.iter().filter(|e| e.estado == EstadoExecucao::Concluida).count();
        let mut novo_mes = None;
        let mut abrir = None;

        visual::cartao_com(ui, vec2(30.0, 24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let largura = ui.available_width();
            // Título, navegação do mês e a contagem.
            let (topo, _) = ui.allocate_exact_size(vec2(largura, 36.0), Sense::hover());
            icon(ui.painter(), Rect::from_center_size(pos2(topo.left() + 10.0, topo.center().y), Vec2::splat(20.0)), Icon::Calendar, v.texto);
            let titulo = format!("Execuções · {}", nome_do_mes(mes));
            let t = ui.painter().text(pos2(topo.left() + 32.0, topo.center().y), Align2::LEFT_CENTER, &titulo, font(20.0, "dm-bold"), v.texto);
            let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(t.right() + 10.0, topo.top()), pos2(t.right() + 80.0, topo.bottom()))).layout(Layout::left_to_right(Align::Center)));
            filho.spacing_mut().item_spacing.x = 2.0;
            if visual::botao_redondo_fantasma(&mut filho, Icon::ChevronLeft, "Mês anterior", 28.0).clicked() {
                novo_mes = Some(if mes == 1 { (ano - 1, 12) } else { (ano, mes - 1) });
            }
            if (ano, mes) != (hoje_a, hoje_m) && visual::botao_redondo_fantasma(&mut filho, Icon::ChevronRight, "Próximo mês", 28.0).clicked() {
                novo_mes = Some(if mes == 12 { (ano + 1, 1) } else { (ano, mes + 1) });
            }
            let mut job = egui::text::LayoutJob::default();
            job.append(&concluidas.to_string(), 0.0, egui::TextFormat { font_id: font(14.5, "dm-bold"), color: v.texto, ..Default::default() });
            job.append(&format!(" de {} concluídas", do_mes.len()), 0.0, egui::TextFormat { font_id: font(14.5, "dm"), color: v.texto_2, ..Default::default() });
            let g = ui.painter().layout_job(job);
            let pos = pos2(topo.right() - g.size().x, topo.center().y - g.size().y / 2.0);
            ui.painter().galley(pos, g, v.texto);
            let rotulo_contagem = format!("{concluidas} de {} concluídas", do_mes.len());
            ui.interact(Rect::from_min_size(pos, vec2(10.0, 10.0)), ui.id().with("contagem"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo_contagem));

            // O calendário.
            ui.add_space(12.0);
            let coluna = largura / 7.0;
            let (sem, _) = ui.allocate_exact_size(vec2(largura, 24.0), Sense::hover());
            for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() {
                ui.painter().text(pos2(sem.left() + coluna * i as f32 + 10.0, sem.center().y), Align2::LEFT_CENTER, *d, font(12.0, "dm"), v.texto_2);
            }
            let (vazias, dias) = grade_do_mes(ano, mes);
            let semanas = (vazias + dias as usize).div_ceil(7);
            let alto = 58.0;
            let (grade, _) = ui.allocate_exact_size(vec2(largura, alto * semanas as f32), Sense::hover());
            let passado_do_mes = (ano, mes) < (hoje_a, hoje_m);
            for d in 1..=dias {
                let casa = vazias + d as usize - 1;
                let (sx, sy) = (casa % 7, casa / 7);
                let cel = Rect::from_min_size(pos2(grade.left() + coluna * sx as f32, grade.top() + alto * sy as f32), vec2(coluna, alto));
                ui.painter().line_segment([cel.left_top(), cel.right_top()], Stroke::new(1.0_f32, v.grade));
                let hoje = (ano, mes, d) == (hoje_a, hoje_m, hoje_d);
                let futuro = !passado_do_mes && (ano, mes) == (hoje_a, hoje_m) && d > hoje_d;
                let resposta = ui.interact(cel, ui.id().with(("dia", d)), Sense::click());
                let escolhido = dia_escolhido == Some(d);
                let execs = por_dia.get(&d);
                if escolhido {
                    ui.painter().rect_filled(cel.shrink(4.0), 8, v.elevado);
                } else if resposta.hovered() && execs.is_some() {
                    ui.painter().rect_filled(cel.shrink(4.0), 8, v.elevado.gamma_multiply(0.6));
                }
                if hoje {
                    ui.painter().rect_stroke(cel.shrink(4.0), 8, Stroke::new(1.5_f32, v.texto), StrokeKind::Inside);
                }
                let cor_numero = if hoje {
                    v.texto
                } else if futuro {
                    mix(v.texto_3, v.cartao, 0.55)
                } else {
                    v.texto_3
                };
                ui.painter().text(pos2(cel.left() + 10.0, cel.top() + 16.0), Align2::LEFT_CENTER, d.to_string(), font(13.0, if hoje { "medio" } else { "dm" }), cor_numero);
                if let Some(execs) = execs {
                    // Um ponto por execução (até três; mais que isso vira "+N").
                    let n = execs.len().min(3);
                    let passo = 15.0;
                    let x0 = cel.center().x - passo * (n as f32 - 1.0) / 2.0;
                    for (k, e) in execs.iter().take(3).enumerate() {
                        sinal_do_estado(ui.painter(), pos2(x0 + passo * k as f32, cel.bottom() - 16.0), 5.0, e.estado);
                    }
                    if execs.len() > 3 {
                        ui.painter().text(pos2(x0 + passo * 3.0 - 2.0, cel.bottom() - 16.0), Align2::LEFT_CENTER, format!("+{}", execs.len() - 3), font(10.5, "dm"), v.texto_2);
                    }
                    let resumo = format!("{d} de {}: {} execuç{}", nome_do_mes(mes), execs.len(), if execs.len() == 1 { "ão" } else { "ões" });
                    let resposta = labeled(resposta, &resumo).on_hover_text(&resumo);
                    if resposta.clicked() {
                        dia_escolhido = if escolhido { None } else { Some(d) };
                    }
                }
            }

            // A lista: do dia escolhido, ou as últimas do mês.
            ui.add_space(14.0);
            let lista: Vec<&Execucao> = match dia_escolhido {
                Some(d) => por_dia.get(&d).cloned().unwrap_or_default().into_iter().rev().collect(),
                None if do_mes.is_empty() => execucoes.iter().take(5).collect(),
                None => do_mes.iter().rev().take(8).copied().collect(),
            };
            let (cab, _) = ui.allocate_exact_size(vec2(largura, 28.0), Sense::hover());
            let cabeca = match dia_escolhido {
                Some(d) => format!("Dia {d}"),
                None if do_mes.is_empty() && !execucoes.is_empty() => "Últimas execuções".to_owned(),
                None => "Mais recentes".to_owned(),
            };
            ui.painter().text(pos2(cab.left(), cab.center().y), Align2::LEFT_CENTER, cabeca, font(13.0, "medio"), v.texto_2);
            if execucoes.is_empty() {
                ui.add_space(espaco::XS);
                ui.label(RichText::new("Ainda não rodou.").font(font(14.0, "dm")).color(v.texto_2));
                return;
            }
            for e in lista {
                visual::divisor(ui);
                if self.linha_de_execucao(ui, e, agora) {
                    abrir = e.thread_id.clone();
                }
            }
        });
        if let Some(m) = novo_mes {
            ctx.data_mut(|d| {
                d.insert_temp(chave_mes, m);
                d.insert_temp::<Option<u32>>(chave_dia, None);
            });
        } else {
            ctx.data_mut(|d| d.insert_temp(chave_dia, dia_escolhido));
        }
        if let Some(t) = abrir {
            self.agir(&ctx, Acao::Open(t));
        }
    }

    /// Uma execução: o sinal do estado, o estado e quando, a duração e o começo da resposta. Devolve se foi clicada
    /// (abre a thread).
    pub(super) fn linha_de_execucao(&self, ui: &mut Ui, e: &Execucao, agora: i64) -> bool {
        let v = c_visual();
        let largura = ui.available_width();
        let alto = if e.resumo.trim().is_empty() && e.erro.is_none() { 44.0 } else { 58.0 };
        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, alto), if e.thread_id.is_some() { Sense::click() } else { Sense::hover() });
        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered() && e.thread_id.is_some(), estado::TRANSICAO);
        let pintor = ui.painter();
        if hover > 0.0 {
            pintor.rect_filled(linha.shrink2(vec2(-6.0, 3.0)), 8, v.elevado.gamma_multiply(hover * 0.6));
        }
        let y1 = linha.top() + 21.0;
        sinal_do_estado(pintor, pos2(linha.left() + 6.0, y1), 4.0, e.estado);
        let estado_txt = pintor.text(pos2(linha.left() + 20.0, y1), Align2::LEFT_CENTER, e.estado.rotulo(), font(14.0, "medio"), v.texto);
        let meta = format!("{} · {}", quando_foi(e.inicio_ms, agora), e.origem.label());
        pintor.text(pos2(estado_txt.right() + espaco::S, y1), Align2::LEFT_CENTER, meta, font(12.5, "dm"), v.texto_2);
        let direita = match e.fim_ms {
            Some(fim) => duracao(fim - e.inicio_ms),
            None if e.estado.aberta() => duracao(agora - e.inicio_ms),
            None => String::new(),
        };
        let mut x_direita = linha.right();
        if e.thread_id.is_some() {
            icon(pintor, Rect::from_center_size(pos2(x_direita - 6.0, y1), Vec2::splat(icone::MINI)), Icon::ChevronRight, v.texto_3);
            x_direita -= 20.0;
        }
        pintor.text(pos2(x_direita, y1), Align2::RIGHT_CENTER, direita, font(12.5, "dm"), v.texto_2);
        let resumo = e.erro.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| e.resumo.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_owned());
        if !resumo.is_empty() {
            let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 40.0, linha.bottom())));
            clip.text(pos2(linha.left() + 20.0, linha.top() + 41.0), Align2::LEFT_CENTER, resumo, font(13.0, "dm"), v.texto_2);
        }
        e.thread_id.is_some() && labeled(resposta, "Abrir a thread da execução").clicked()
    }

    /// Sem nenhuma rotina: o `Empty` do T3 (ícone, título, uma frase, a ação) e os modelos para começar, em cartão.
    pub(super) fn rotinas_vazio(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let v = c_visual();
        let area = ui.available_rect_before_wrap();
        egui::ScrollArea::vertical().id_salt("rotinas-vazio").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_min_height(area.height());
            em_coluna(ui, 600.0, |ui| {
                ui.add_space((area.height() * 0.14).max(espaco::XXL));
                ui.vertical_centered(|ui| {
                    let (caixa, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    ui.painter().circle_filled(caixa.center(), 20.0, v.elevado);
                    ui.painter().circle_stroke(caixa.center(), 20.0, Stroke::new(1.0_f32, v.elevado_contorno));
                    icon(ui.painter(), Rect::from_center_size(caixa.center(), Vec2::splat(18.0)), Icon::Calendar, v.texto);
                    ui.add_space(espaco::M);
                    ui.label(RichText::new("Nenhuma rotina ainda").font(font(20.0, "dm-bold")).color(v.texto));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Uma rotina põe um agente para trabalhar sozinho num projeto, na hora marcada.").font(font(14.0, "dm")).color(v.texto_2));
                    ui.add_space(espaco::L);
                    if visual::botao_principal(ui, Some(Icon::Plus), "Nova rotina").clicked() {
                        self.agir(&ctx, Acao::New);
                    }
                });
                ui.add_space(espaco::XXL);
                visual::cartao(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    visual::titulo_de_cartao(ui, None, "Começar com um modelo", None);
                    ui.add_space(espaco::S);
                    for (i, modelo) in crate::agenda::MODELOS.iter().enumerate() {
                        if i > 0 {
                            visual::divisor(ui);
                        }
                        let largura = ui.available_width();
                        let (linha, resposta) = ui.allocate_exact_size(vec2(largura, 54.0), Sense::click());
                        let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered(), estado::TRANSICAO);
                        let pintor = ui.painter();
                        if hover > 0.0 {
                            pintor.rect_filled(linha.shrink2(vec2(-8.0, 3.0)), 10, v.elevado.gamma_multiply(hover * 0.6));
                        }
                        pintor.text(pos2(linha.left(), linha.top() + 18.0), Align2::LEFT_CENTER, modelo.name, font(15.0, "medio"), v.texto);
                        let clip = pintor.with_clip_rect(Rect::from_min_max(linha.min, pos2(linha.right() - 70.0, linha.bottom())));
                        clip.text(pos2(linha.left(), linha.top() + 37.0), Align2::LEFT_CENTER, modelo.prompt, font(12.5, "dm"), v.texto_2);
                        pintor.text(pos2(linha.right(), linha.center().y), Align2::RIGHT_CENTER, "Usar", font(13.0, "medio"), mix(v.texto_2, v.texto, hover));
                        if labeled(resposta, modelo.name).clicked() {
                            self.agir(&ctx, Acao::Template(i));
                        }
                    }
                });
            });
            ui.add_space(espaco::XXL);
        });
    }
}
