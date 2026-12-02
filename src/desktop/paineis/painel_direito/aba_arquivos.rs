//! Painel direito › aba Arquivos: árvore, visualizador e edição.

use super::*;

impl Desktop {
    pub(super) fn t3_arquivos(&mut self, ui: &mut Ui, cwd: &str) {
        let id = Id::new("t3-arquivos-estado");
        let compartilhado: Arc<Mutex<EstadoArquivos>> = ui.ctx().data_mut(|d| {
            d.get_temp::<Arc<Mutex<EstadoArquivos>>>(id).unwrap_or_else(|| {
                let novo = Arc::new(Mutex::new(EstadoArquivos::default()));
                d.insert_temp(id, novo.clone());
                novo
            })
        });
        let mut estado = compartilhado.lock().unwrap_or_else(|e| e.into_inner());
        if estado.raiz != cwd {
            *estado = EstadoArquivos { raiz: cwd.to_owned(), ..Default::default() };
        }
        // As pastas abertas da última vez (guardadas na pasta de dados do app, não no projeto) chegam em segundo plano.
        if !estado.abertas_lidas {
            let c = cwd.to_owned();
            if let Some(guardado) = abertas_guardadas().obter(ui.ctx(), cwd.to_owned(), move || super::super::super::estado_da_interface::ler_migrando(Path::new(&c), "arquivos-abertas.json")) {
                let lidas: Vec<PathBuf> = crate::t3::paineis::arquivos::expansao_de_json(Path::new(cwd), &guardado.unwrap_or_default());
                estado.abertas.extend(lidas);
                estado.abertas_lidas = true;
            }
        }
        // O arquivo que o visualizador pediu chega de uma thread (arquivo grande, imagem, notebook): nada trava o quadro.
        if let Some(chave) = estado.carregando.clone()
            && let Some(carregado) = carregados().tirar(&chave)
        {
            estado.carregando = None;
            aplicar_carregado(ui.ctx(), &mut estado, &chave.0, &carregado, chave.2);
        }
        ui.horizontal(|ui| {
            ui.label(display("Arquivos", tipo::TITULO_SECAO, c_ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("Atualizar").clicked() {
                    listagens().envelhecer(|_| true);
                }
            });
        });
        if estado.carregando.is_some() {
            ui.label(RichText::new("Carregando o arquivo…").size(tipo::META).color(c_muted()));
        }
        if let Some((caminho, conteudo)) = estado.visualizando.clone() {
            // T3 #40631: a prévia cortada carrega inteira fora da janela e entra no lugar dela (contratos/texto_inteiro.rs).
            let mut aviso_grande = false;
            if estado.edicao.is_none() && matches!(&conteudo, Ok(t) if t.contains("(arquivo cortado em")) {
                use crate::contratos::texto_inteiro::Carga;
                let id_inteiro = Id::new("t3-arquivo-inteiro");
                let agora = ui.input(|i| i.time);
                match ui.ctx().data(|d| d.get_temp::<Carga>(id_inteiro)).filter(|c| c.caminho == caminho) {
                    Some(carga) => {
                        if let Some(texto) = carga.tomar(agora) {
                            ui.ctx().data_mut(|d| d.remove::<Carga>(id_inteiro));
                            estado.visualizando = Some((caminho.clone(), Ok(texto)));
                            ui.ctx().request_repaint();
                            return;
                        }
                        aviso_grande = carga.grande();
                        if carga.lendo() {
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                        }
                    }
                    None => {
                        let acordar = ui.ctx().clone();
                        let carga = Carga::iniciar(caminho.clone(), agora, move || acordar.request_repaint());
                        ui.ctx().data_mut(|d| d.insert_temp(id_inteiro, carga));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                    }
                }
            }
            let mut fechar = false;
            let mut editar = false;
            let mut carregar_mais = false;
            ui.horizontal(|ui| {
                if ui.small_button("Voltar").clicked() {
                    fechar = true;
                }
                // O RTF aparece como texto convertido: editar gravaria o texto por cima do documento.
                let rtf = caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("rtf"));
                if !rtf && estado.edicao.is_none() && estado.extra.is_none() && estado.imagem.is_none() && matches!(&conteudo, Ok(t) if t.len() < LIMITE_VISUALIZADOR) && ui.small_button("Editar").clicked() {
                    editar = true;
                }
                if matches!(&conteudo, Ok(t) if t.contains("(arquivo cortado em")) && estado.limite < LIMITE_VISUALIZADOR * 64 && ui.small_button("Carregar mais").clicked() {
                    estado.limite = estado.limite.max(LIMITE_VISUALIZADOR) * 4;
                    carregar_mais = true;
                }
                if ui.small_button("Abrir no sistema").clicked() {
                    abrir_no_sistema(&caminho);
                }
                // T3 #34769: copiar o conteúdo do arquivo de texto aberto inteiro (nem mídia, nem documento, nem cortado).
                if let Some(texto) = crate::t3::paineis::arquivos::conteudo_copiavel(estado.extra.is_some() || estado.imagem.is_some(), conteudo.as_ref().ok().map(String::as_str)) {
                    let id_copiado = egui::Id::new(("arquivo-copiado", &caminho));
                    let copiado = ui.data(|d| d.get_temp::<f64>(id_copiado)).is_some_and(|t| ui.input(|i| i.time) - t < 2.0);
                    if ui.small_button(if copiado { "Copiado" } else { "Copiar conteúdo" }).clicked() {
                        ui.ctx().copy_text(texto.to_owned());
                        let agora = ui.input(|i| i.time);
                        ui.data_mut(|d| d.insert_temp(id_copiado, agora));
                    }
                    if copiado {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                    }
                }
                let rel = caminho.strip_prefix(cwd).unwrap_or(&caminho).to_string_lossy().into_owned();
                let migalhas = crate::t3::paineis::arquivos::migalhas(&rel);
                let ultima = migalhas.len().saturating_sub(1);
                for (i, (parte, _)) in migalhas.iter().enumerate() {
                    if i > 0 {
                        ui.label(RichText::new("/").size(tipo::MONO).color(c_muted()));
                    }
                    let r = ui.add(egui::Label::new(RichText::new(parte).monospace().size(tipo::MONO).color(if i == ultima { c_ink() } else { c_muted() })).sense(Sense::click()));
                    if i != ultima && r.clicked() {
                        fechar = true;
                    }
                }
                // `useFileMetadata`: o tamanho do arquivo aberto, como na dica do T3.
                if let Some(bytes) = estado.tamanho {
                    ui.label(RichText::new(format!("· {}", super::super::ajuda_metadados::tamanho(bytes))).size(tipo::META).color(c_muted()));
                }
            });
            ui.add_space(espaco::XS);
            if carregar_mais {
                let chave = (caminho.clone(), proximo_pedido(), true);
                let (c, cw, limite) = (caminho.clone(), cwd.to_owned(), estado.limite);
                match carregados().obter(ui.ctx(), chave.clone(), move || Arc::new(carregar_para_visualizar(&c, &cw, Some(limite)))) {
                    Some(carregado) => {
                        carregados().tirar(&chave);
                        aplicar_carregado(ui.ctx(), &mut estado, &caminho, &carregado, true);
                    }
                    None => estado.carregando = Some(chave),
                }
                ui.ctx().request_repaint();
                return;
            }
            if editar && let Ok(t) = &conteudo {
                estado.edicao = Some(super::super::arquivos_visualizador::Edicao { texto: t.clone(), lido: crate::t3::paineis::arquivos::modificado_em(&caminho), erro: String::new() });
            }
            if fechar {
                estado.visualizando = None;
                estado.extra = None;
                estado.linha = None;
                estado.edicao = None;
                return;
            }
            if let Some(ed) = estado.edicao.as_mut() {
                match super::super::arquivos_visualizador::editor(ui, &caminho, ed) {
                    super::super::arquivos_visualizador::AcaoEdicao::Descartar => estado.edicao = None,
                    super::super::arquivos_visualizador::AcaoEdicao::Salvou(novo) => {
                        estado.edicao = None;
                        estado.tamanho = Some(novo.len() as u64);
                        estado.visualizando = Some((caminho.clone(), Ok(novo)));
                    }
                    super::super::arquivos_visualizador::AcaoEdicao::Nada => {}
                }
                return;
            }
            let tipo_arq = super::super::arquivos_extra::tipo_de_visualizacao(&caminho);
            let textura = estado.imagem.clone();
            let extra = estado.extra.clone();
            let linha_alvo = estado.linha;
            if aviso_grande {
                ui.label(RichText::new(crate::contratos::texto_inteiro::AVISO_GRANDE).size(tipo::META).color(c_muted()));
            }
            // T3 #39616: Ctrl+F busca no arquivo de texto aberto; Enter vai à próxima ocorrência e a rolagem a mostra.
            let mut achado: Option<u32> = None;
            let mut rolar_ao_achado = false;
            if let Ok(texto) = &conteudo
                && extra.is_none()
                && textura.is_none()
                && tipo_arq != super::super::arquivos_extra::Visualizacao::Markdown
            {
                let id_busca = egui::Id::new(("t3-arquivo-busca", &caminho));
                let (mut consulta, mut indice): (String, usize) = ui.data(|d| d.get_temp(id_busca)).unwrap_or_default();
                let antes = (consulta.clone(), indice);
                let linhas = crate::t3::paineis::arquivos::linhas_que_casam(texto, &consulta);
                ui.horizontal(|ui| {
                    let campo = ui.add(egui::TextEdit::singleline(&mut consulta).hint_text("Buscar no arquivo").desired_width(200.0));
                    // Com o ponteiro no painel, Ctrl+F é do arquivo (fora dele continua sendo a busca na conversa).
                    let no_painel = ui.ctx().pointer_hover_pos().is_some_and(|p| ui.clip_rect().contains(p));
                    if no_painel && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                        campo.request_focus();
                    }
                    let enter = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let voltar = ui.input(|i| i.modifiers.shift);
                    let n = linhas.len();
                    if !consulta.trim().is_empty() {
                        ui.label(RichText::new(if n == 0 { "Nenhuma ocorrência".to_owned() } else { format!("{} de {n}", indice.min(n - 1) + 1) }).size(tipo::META).color(c_muted()));
                    }
                    let anterior = ui.add_enabled(n > 0, egui::Button::new("↑").small()).on_hover_text("Ocorrência anterior").clicked();
                    let proxima = ui.add_enabled(n > 0, egui::Button::new("↓").small()).on_hover_text("Próxima ocorrência").clicked();
                    if n > 0 && (proxima || (enter && !voltar)) {
                        indice = (indice.min(n - 1) + 1) % n;
                    } else if n > 0 && (anterior || (enter && voltar)) {
                        indice = (indice.min(n - 1) + n - 1) % n;
                    }
                    if enter {
                        campo.request_focus();
                    }
                });
                if consulta != antes.0 {
                    indice = 0;
                }
                let linhas = crate::t3::paineis::arquivos::linhas_que_casam(texto, &consulta);
                achado = linhas.get(indice.min(linhas.len().saturating_sub(1))).copied();
                rolar_ao_achado = (consulta.clone(), indice) != antes && achado.is_some();
                ui.data_mut(|d| d.insert_temp(id_busca, (consulta, indice)));
            }
            egui::ScrollArea::both().id_salt("t3-arquivo-visualizador").max_height((ui.available_height() - 52.0).max(120.0)).auto_shrink([false, false]).show(ui, |ui| match &conteudo {
                _ if extra.is_some() => match &extra {
                    Some(Ok(e)) => super::super::arquivos_visualizador::desenhar(ui, &caminho, e),
                    Some(Err(m)) => {
                        ui.label(RichText::new(m).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    None => {}
                },
                Ok(_) if textura.is_some() => {
                    if let Some(t) = &textura {
                        let tam = t.size_vec2();
                        let escala = (ui.available_width() / tam.x).min(1.0);
                        let resposta = ui.add(egui::Image::new((t.id(), tam * escala)));
                        crate::desktop::compositor::copiar_imagem(ui, &resposta, &caminho);
                    }
                }
                Ok(texto) if tipo_arq == super::super::arquivos_extra::Visualizacao::Markdown => {
                    use super::super::arquivos_extra::Bloco;
                    for bloco in super::super::arquivos_extra::markdown_blocos(texto) {
                        match bloco {
                            Bloco::Titulo(n, t) => {
                                ui.label(display(&t, if n <= 1 { tipo::TITULO_SECAO + 4.0 } else { tipo::TITULO_SECAO }, c_ink()));
                            }
                            Bloco::Item(t) => {
                                ui.label(RichText::new(format!("•  {t}")).size(tipo::SECUNDARIO).color(c_ink()));
                            }
                            Bloco::Codigo(t) => {
                                ui.label(RichText::new(t).monospace().size(tipo::MONO).color(c_muted()));
                            }
                            Bloco::Paragrafo(t) => {
                                ui.label(RichText::new(t).size(tipo::SECUNDARIO).color(c_ink()));
                            }
                            Bloco::Vazio => {
                                ui.add_space(espaco::XS);
                            }
                        }
                    }
                }
                Ok(texto) => {
                    // T3 #40631: só as linhas à vista são desenhadas; as outras viram espaço da mesma altura.
                    use crate::contratos::texto_inteiro::{contar_linhas, faixa_visivel};
                    let altura = ui.fonts(|f| f.row_height(&egui::FontId::monospace(tipo::MONO))) + ui.spacing().item_spacing.y;
                    let total = contar_linhas(texto);
                    let (topo, clip) = (ui.cursor().top(), ui.clip_rect());
                    let (de, ate) = faixa_visivel(total, altura, topo, clip.top(), clip.bottom());
                    // ENCAIXE integração: a busca (T3 #39616) também rola até a linha achada fora da faixa desenhada (T3 #40631).
                    if let Some(n) = (if rolar_ao_achado { achado } else { linha_alvo }).map(|n| n as usize).filter(|n| *n >= 1 && *n <= total && !(de < *n && *n <= ate)) {
                        ui.scroll_to_rect(Rect::from_min_size(pos2(clip.left(), topo + (n - 1) as f32 * altura), vec2(1.0, altura)), Some(Align::Center));
                    }
                    ui.add_space(de as f32 * altura);
                    for (i, l) in texto.lines().enumerate().skip(de).take(ate - de) {
                        let n = i as u32 + 1;
                        let do_achado = achado == Some(n);
                        let alvo = linha_alvo == Some(n) || do_achado;
                        let r = ui.add(egui::Label::new(RichText::new(format!("{n:>4}  {l}")).monospace().size(tipo::MONO).color(if alvo { c_ink() } else { c_muted() }).background_color(if alvo { c_muted().gamma_multiply(0.2) } else { Color32::TRANSPARENT })).extend());
                        if (linha_alvo == Some(n) && achado.is_none()) || (do_achado && rolar_ao_achado) {
                            r.scroll_to_me(Some(Align::Center));
                        }
                    }
                    ui.add_space(total.saturating_sub(ate) as f32 * altura);
                }
                Err(erro) => {
                    ui.label(RichText::new(erro).size(tipo::SECUNDARIO).color(c_muted()));
                }
            });
            if conteudo.is_ok() && estado.extra.is_none() && estado.imagem.is_none() {
                let rel = caminho.strip_prefix(cwd).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
                if let Some(prompt) = super::super::caixa_de_comentario(ui, cwd, &rel) {
                    if !self.composer.is_empty() {
                        self.composer.push_str("

");
                    }
                    self.composer.push_str(&prompt);
                }
            }
            return;
        }
        let raiz = PathBuf::from(cwd);
        match listagem(ui.ctx(), &raiz) {
            None => {
                ui.label(RichText::new("Lendo a pasta…").size(tipo::SECUNDARIO).color(c_muted()));
                return;
            }
            Some(l) if !l.ok => {
                ui.label(RichText::new("Esta conversa não tem pasta de trabalho.").size(tipo::SECUNDARIO).color(c_muted()));
                return;
            }
            Some(_) => {}
        }
        let mut linhas: Vec<Linha> = Vec::new();
        coletar(ui.ctx(), &raiz, 0, &estado.abertas, &mut linhas);
        let mut alternar: Option<PathBuf> = None;
        let mut visualizar: Option<PathBuf> = None;
        let abertas = estado.abertas.clone();
        let composer_area = self.ag.composer_rect;
        let mut mencionar: Option<PathBuf> = None;
        egui::ScrollArea::vertical().id_salt("t3-arquivos-rolagem").auto_shrink([false, false]).show_rows(ui, altura::CONTROLE, linhas.len(), |ui, faixa| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (lista, posicao, nivel) in &linhas[faixa] {
                let entrada = &lista[*posicao];
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), altura::CONTROLE), Sense::click_and_drag());
                let hover = motion::toggle(ui.ctx(), resp.id.with("h"), resp.hovered(), estado::TRANSICAO);
                if hover > 0.0 {
                    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
                }
                let mut x = rect.left() + espaco::S + *nivel as f32 * espaco::M;
                if entrada.pasta {
                    let aberta = abertas.contains(&entrada.caminho);
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(icone::MINI)), if aberta { Icon::ChevronDown } else { Icon::ChevronRight }, c_muted());
                    x += espaco::L;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), if aberta { Icon::FolderOpen } else { Icon::Folder }, c_muted().gamma_multiply(0.75));
                } else {
                    x += espaco::L;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(icone::PEQUENO)), icone_do_arquivo(&entrada.nome), c_muted().gamma_multiply(0.85));
                }
                ui.painter().with_clip_rect(rect).text(pos2(x + 20.0, rect.center().y), Align2::LEFT_CENTER, &entrada.nome, FontId::monospace(tipo::MONO), c_ink());
                if resp.clicked() {
                    if entrada.pasta {
                        alternar = Some(entrada.caminho.clone());
                    } else {
                        visualizar = Some(entrada.caminho.clone());
                    }
                }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, entrada.nome.as_str()));
                // `WorkspaceEntryTooltip`: nome · tamanho (`useFileMetadata`), lido só quando a dica aparece.
                let resp = resp.on_hover_ui(|ui| {
                    // O tamanho vem do cache em segundo plano (um `stat` por arquivo, uma vez), não do quadro.
                    let chave = entrada.caminho.to_string_lossy().into_owned();
                    let k = chave.clone();
                    let meta = metadados_em_cache().obter(ui.ctx(), chave, move || super::super::ajuda_metadados::ler(&k, "")).flatten();
                    ui.label(super::super::ajuda_metadados::dica(&entrada.nome, meta));
                });
                // Arrastar um arquivo da árvore até o compositor o menciona (`fileTreeDragMention`); o menu faz o mesmo.
                if !entrada.pasta && resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if !entrada.pasta && resp.drag_stopped() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| composer_area.is_some_and(|r| r.contains(p))) {
                    mencionar = Some(entrada.caminho.clone());
                }
                resp.context_menu(|ui| {
                    if !entrada.pasta && ui.button("Mencionar no pedido").clicked() {
                        mencionar = Some(entrada.caminho.clone());
                        ui.close();
                    }
                    if ui.button("Copiar caminho").clicked() {
                        ui.ctx().copy_text(entrada.caminho.to_string_lossy().into_owned());
                        ui.close();
                    }
                    if ui.button("Abrir").clicked() {
                        abrir_no_sistema(&entrada.caminho);
                        ui.close();
                    }
                });
            }
        });
        if let Some(caminho) = mencionar {
            let rel = caminho.strip_prefix(&raiz).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
            if !self.composer.is_empty() && !self.composer.ends_with(' ') {
                self.composer.push(' ');
            }
            self.composer.push_str(&format!("@{rel} "));
            self.t3.focus_composer = true;
        }
        let pedido_id = Id::new("t3-arquivos-abrir");
        if let Some(destino) = ui.ctx().data_mut(|d| d.remove_temp::<String>(pedido_id)) {
            let (rel, linha) = crate::t3::paineis::arquivos::caminho_e_linha(&destino);
            let c = PathBuf::from(&rel);
            visualizar = Some(if c.is_absolute() { c } else { raiz.join(c) });
            estado.linha = linha;
        }
        if let Some(caminho) = visualizar {
            let chave = (caminho.clone(), proximo_pedido(), false);
            let (c, cw) = (caminho.clone(), cwd.to_owned());
            match carregados().obter(ui.ctx(), chave.clone(), move || Arc::new(carregar_para_visualizar(&c, &cw, None))) {
                Some(carregado) => {
                    carregados().tirar(&chave);
                    aplicar_carregado(ui.ctx(), &mut estado, &caminho, &carregado, false);
                }
                None => estado.carregando = Some(chave),
            }
        }
        let alternar_foi = alternar.is_some();
        if let Some(caminho) = alternar
            && !estado.abertas.remove(&caminho)
        {
            estado.abertas.insert(caminho);
        }
        if alternar_foi {
            let lista: Vec<PathBuf> = estado.abertas.iter().cloned().collect();
            let json = crate::t3::paineis::arquivos::expansao_para_json(&raiz, &lista);
            // Fora da pasta do projeto (nada de `.rizoma/` no repositório do usuário) e fora da thread da janela.
            abertas_guardadas().definir(cwd.to_owned(), Some(json.clone()));
            super::super::super::estado_da_interface::gravar_em_segundo_plano(&raiz, "arquivos-abertas.json", json);
        }
    }
}
