//! Páginas de Configurações no desenho do T3: navegação à esquerda e uma página por vez.
//! Preto, branco e cinza. O tema importado só mostra os valores; não troca a paleta padrão.

use super::nucleo::{self, nome_pagina};
use super::super::paineis::section_title;
use super::{EFFORTS, dica, grupo, linha_chave, linha_controle, linha_pilha};
use super::redefinir::linha_chave_padrao; // ENCAIXE paridade-c: botão de redefinir por ajuste (T3 #30925)
use super::super::*;
use crate::padroes::Padroes;

pub(super) fn desenhar(app: &mut Desktop, ui: &mut Ui) {
    content_em(ui, largura::PAGINA, |ui| {
        let mut p = app.padroes();
        let before = p.clone();
        let travadas = politica(app);
        let mut pagina: String = ui.data(|d| d.get_temp(egui::Id::new("ajustes-pagina"))).unwrap_or_else(|| {
            // Capturas: `RIZOMA_PREVIEW_AJUSTES=provedores` abre direto numa página de Configurações.
            #[cfg(feature = "preview")]
            if let Ok(pg) = std::env::var("RIZOMA_PREVIEW_AJUSTES") {
                return pg;
            }
            "geral".into()
        });
        let mut busca: String = ui.data(|d| d.get_temp(egui::Id::new("ajustes-busca"))).unwrap_or_default();
        if !nucleo::pagina_valida(&pagina) {
            pagina = "geral".into();
        }
        // O microfone sem modelo pede a seção Voz. A página curta cabe na janela e o ditado limpa a bandeira.
        if app.ag.ditado.ir_para_voz {
            pagina = "voz".into();
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::L;
            ui.vertical(|ui| {
                ui.set_width(188.0);
                // v0.2.2: o campo do vídeo e a navegação em linhas de 32 px, a escolhida no fundo `#1e1e1e`.
                visual::campo(ui, &mut busca, "Buscar configuração", 188.0, false);
                for (grupo_nome, ids) in nucleo::GRUPOS {
                    ui.add_space(espaco::M);
                    ui.label(RichText::new(*grupo_nome).size(tipo::META).color(crate::tema::c_visual().texto_3));
                    ui.add_space(espaco::XXS);
                    for id in *ids {
                        let selecionada = pagina == *id && busca.trim().is_empty();
                        if item_da_navegacao(ui, nome_pagina(id), selecionada).clicked() {
                            pagina = (*id).to_owned();
                            busca.clear();
                        }
                    }
                }
            });
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().max(280.0));
                if !busca.trim().is_empty() {
                    let achados = nucleo::buscar(&busca);
                    section_title(ui, "Busca", "O nome da configuração ou da página.");
                    if achados.is_empty() {
                        ui.label(RichText::new("Nenhuma configuração com esse nome.").size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    grupo(ui, |ui, l| {
                        for item in achados {
                            let titulo = format!("{} · {}", nome_pagina(item.pagina), item.titulo);
                            linha_controle(ui, l, &titulo, "", 88.0, |ui| {
                                if secondary(ui, "Abrir").clicked() {
                                    pagina = item.pagina.to_owned();
                                    busca.clear();
                                }
                            });
                        }
                    });
                } else {
                    match pagina.as_str() {
                        "aparencia" => aparencia(app, ui, &mut p, &travadas),
                        "conversas" => conversas(ui, &mut p, &travadas),
                        "diffs" => diffs(ui, &mut p),
                        "atalhos" => atalhos(app, ui),
                        "voz" => voz(app, ui, &mut p),
                        "provedores" => provedores(app, ui, &mut p, &travadas),
                        "modelos" => modelos(app, ui, &mut p),
                        "threads" => threads(ui, &mut p),
                        "navegador" => navegador(ui, &mut p),
                        "tarefas" => {
                            tarefas(ui, &mut p);
                            app.lista_de_tarefas(ui, false);
                        }
                        "mcp" => mcp(ui, &mut p),
                        "projetos" => projetos(app, ui, &mut p),
                        "fonte" => fonte(ui, &mut p),
                        "worktrees" => worktrees(ui, &mut p),
                        "editor" => editor(ui, &mut p),
                        "uso" => uso(ui, &mut p),
                        "notificacoes" => notificacoes(ui, &mut p),
                        "manutencao" => manutencao(app, ui),
                        "laboratorio" => laboratorio(ui, &mut p),
                        "sobre" => sobre(ui),
                        "arquivadas" => arquivadas(app, ui),
                        "avancado" => avancado(ui, &mut p, &travadas),
                        _ => geral(app, ui, &mut p, &travadas),
                    }
                }
            });
        });
        ui.data_mut(|d| {
            d.insert_temp(egui::Id::new("ajustes-pagina"), pagina);
            d.insert_temp(egui::Id::new("ajustes-busca"), busca);
        });
        if p != before {
            let paths_changed = p.exe_paths != before.exe_paths;
            let p_paths = p.exe_paths.clone();
            app.save_padroes(p);
            if app.current.is_none() {
                app.apply_padroes();
            }
            app.apply_custom_prices();
            if paths_changed {
                app.reload_harnesses(ui.ctx(), p_paths);
            }
            ui.ctx().request_repaint();
        }
    });
}

/// Um item da navegação de Configurações: linha de 32 px, raio 10; a escolhida no fundo `#1e1e1e` com o texto claro,
/// as outras em texto 2 que clareia no hover.
fn item_da_navegacao(ui: &mut Ui, rotulo: &str, escolhido: bool) -> egui::Response {
    let v = crate::tema::c_visual();
    let (rect, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), altura::PADRAO), Sense::click());
    let hover = motion::toggle(ui.ctx(), resposta.id.with("h"), resposta.hovered() && !escolhido, estado::TRANSICAO);
    let on = motion::toggle(ui.ctx(), resposta.id.with("on"), escolhido, estado::TRANSICAO);
    ui.painter().rect_filled(rect, 10, mix(v.escolhido.gamma_multiply(hover * 0.6), v.escolhido, on));
    let fonte = if escolhido { font(tipo::CORPO, "medio") } else { font(tipo::CORPO, "dm") };
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, rotulo, fonte, mix(mix(v.texto_2, v.texto, hover), v.texto, on));
    let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
    resposta.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, escolhido, rotulo));
    resposta
}

fn politica(app: &Desktop) -> Vec<String> {
    let Some(local) = &app.local else { return Vec::new() };
    std::fs::read_to_string(local.data_path("politica.json")).ok().map(|s| nucleo::chaves_travadas(&s)).unwrap_or_default()
}

fn trava(ui: &mut Ui, travadas: &[String], chave: &str) -> bool {
    if nucleo::pode_alterar(travadas, chave) {
        return false;
    }
    ui.label(RichText::new("A organização trava este ajuste.").size(tipo::SELO).color(c_muted()));
    true
}

fn escolher(ui: &mut Ui, atual: &str, opcoes: &[(&str, &str)]) -> Option<String> {
    let mut escolhido = None;
    ui.horizontal_wrapped(|ui| {
        for (id, rotulo) in opcoes {
            if chip(ui, rotulo, atual == *id).clicked() {
                escolhido = Some((*id).to_owned());
            }
        }
    });
    escolhido
}

fn geral(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes, travadas: &[String]) {
    section_title(ui, "Exibição", "Idioma e hora. O padrão do Rizoma continua em português.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Idioma", "Sistema segue o Windows. Dá para fixar português ou inglês.", |ui| {
            if !trava(ui, travadas, "idioma") {
                if let Some(v) = escolher(ui, &p.extras.idioma, &[("system", "Sistema"), ("pt-BR", "Português"), ("en", "English")]) {
                    p.extras.idioma = v;
                }
            }
            let efetivo = nucleo::resolver_idioma(&p.extras.idioma, "pt-BR");
            let frase = if efetivo == "en" { "Interface language: English." } else { "Idioma da interface: português." };
            ui.label(RichText::new(frase).size(tipo::SECUNDARIO).color(c_muted()));
        });
        linha_pilha(ui, l, "Formato da hora", "Sistema segue o relógio do Windows.", |ui| {
            if !trava(ui, travadas, "formato_hora") {
                if let Some(v) = escolher(ui, &p.extras.formato_hora, &[("locale", "Sistema"), ("12-hour", "12 horas"), ("24-hour", "24 horas")]) {
                    p.extras.formato_hora = v;
                }
            }
            ui.label(RichText::new(format!("Exemplo: {}", nucleo::formatar_hora(15, 5, &p.extras.formato_hora, false))).size(tipo::SECUNDARIO).color(c_muted()));
        });
    });

    section_title(ui, "Barra lateral", "Como os projetos se agrupam e se ordenam.");
    grupo(ui, |ui, l| {
        let mut ligado = p.extras.agrupar_projetos != "separate";
        linha_chave_padrao(ui, l, "Agrupar projetos", "Junta repositórios iguais.", "Agrupar projetos", &mut ligado, Padroes::default().extras.agrupar_projetos != "separate");
        if ligado != (p.extras.agrupar_projetos != "separate") && nucleo::pode_alterar(travadas, "agrupar_projetos") {
            if !ligado && p.extras.agrupar_projetos != "separate" {
                p.extras.ultimo_agrupamento = p.extras.agrupar_projetos.clone();
            }
            p.extras.agrupar_projetos = nucleo::agrupamento_ao_ligar(ligado, &p.extras.ultimo_agrupamento).to_owned();
        }
        linha_pilha(ui, l, "Ordem dos projetos", "Na barra e na paleta de comandos.", |ui| {
            if let Some(v) = escolher(ui, &p.extras.ordem_projetos, &[("activity", "Atividade"), ("name", "Nome"), ("path", "Caminho")]) {
                p.extras.ordem_projetos = v;
            }
        });
        linha_chave_padrao(ui, l, "Seção Trabalhando", "Conversas em andamento saem da caixa de entrada até precisarem de você.", "Seção Trabalhando", &mut p.extras.prateleira, Padroes::default().extras.prateleira);
    });

    section_title(ui, "Confirmações", "Um segundo passo antes de soltar, arquivar, apagar ou fechar.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Confirmar ao desafixar", "Pergunta antes de tirar a conversa dos fixados.", "Confirmar ao desafixar", &mut p.extras.confirmar_desafixar, Padroes::default().extras.confirmar_desafixar);
        linha_chave_padrao(ui, l, "Confirmar ao arquivar", "O arquivar da linha pede um segundo clique.", "Confirmar ao arquivar", &mut p.extras.confirmar_arquivar, Padroes::default().extras.confirmar_arquivar);
        linha_chave_padrao(ui, l, "Confirmar ao apagar", "Pergunta antes de apagar a conversa e o histórico.", "Confirmar ao apagar", &mut p.extras.confirmar_apagar, Padroes::default().extras.confirmar_apagar);
        linha_chave_padrao(ui, l, "Confirmar ao fechar o terminal", "Pergunta antes de encerrar o processo.", "Confirmar ao fechar o terminal", &mut p.extras.confirmar_terminal, Padroes::default().extras.confirmar_terminal);
        linha_pilha(ui, l, "Sair do Rizoma", "Segurar também sai com dois toques rápidos.", |ui| {
            if let Some(v) = escolher(ui, &p.extras.confirmar_sair, &[("direct", "Direto"), ("hold", "Segurar"), ("double-click", "Dois cliques")]) {
                p.extras.confirmar_sair = v;
            }
        });
    });
    super::adiar::secao_adiar(ui, p, crate::desktop::t3::stamp_ms(&crate::local::now_stamp())); // ENCAIXE paridade-c: opções de adiar (T3 #33279)
    // A página inicial continua mostrando o ditado: os testes de voz abrem Configurações sem clicar em Voz.
    app.secao_voz(ui, p);
}

fn aparencia(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes, travadas: &[String]) {
    section_title(ui, "Cores e temas", "Escuro é o padrão. Importar um tema do VS Code não troca o preto, o branco e o cinza.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Tema", "Sistema acompanha o claro ou escuro do Windows.", |ui| {
            if !trava(ui, travadas, "theme") {
                ui.horizontal_wrapped(|ui| {
                    for mode in crate::tema::MODOS {
                        if chip(ui, crate::tema::rotulo(mode), p.theme == mode).clicked() {
                            p.theme = mode.to_owned();
                        }
                    }
                });
            }
        });
        linha_chave_padrao(ui, l, "Reduzir movimento", "Painéis, páginas, botões e rolagem vão direto ao lugar, sem animar.", "Reduzir movimento", &mut p.reduzir_movimento, Padroes::default().reduzir_movimento);
        linha_pilha(ui, l, "Largura da conversa", "Confortável, larga ou a tela toda. Não muda o tamanho da fonte.", |ui| {
            if let Some(v) = escolher(ui, &p.extras.largura_chat, &[("comfortable", "Confortável"), ("wide", "Larga"), ("full", "Tela toda")]) {
                p.extras.largura_chat = v;
            }
        });
        linha_pilha(ui, l, "Mostrar esforço", "Palavra ou barras, como no seletor do T3.", |ui| {
            if let Some(v) = escolher(ui, &p.extras.esforco_exibicao, &[("label", "Palavra"), ("bars", "Barras")]) {
                p.extras.esforco_exibicao = v;
            }
        });
        linha_pilha(ui, l, "Contraste", "Guardado para a paleta. Não altera o tamanho nem o desenho da fonte.", |ui| {
            ui.add(egui::Slider::new(&mut p.extras.contraste, 50..=150).suffix("%"));
        });
    });
    tema_vscode(ui, p);
    let _ = app;
}

fn tema_vscode(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Tema do VS Code", "Cole o JSON do tema. O Rizoma guarda os papéis e continua na paleta padrão.");
    grupo(ui, |ui, l| {
        let id = egui::Id::new("tema-vscode-rascunho");
        let mut rascunho: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| p.extras.tema_importado_json.clone());
        // T3 #40965: arquivo de tema lido fora da janela; a escolha mais nova vence (tema_arquivo::Leituras).
        type Leituras = std::sync::Arc<std::sync::Mutex<crate::contratos::tema_arquivo::Leituras>>;
        let leituras: Leituras = ui.data_mut(|d| d.get_temp_mut_or_default::<Leituras>(egui::Id::new("tema-vscode-leituras")).clone());
        match leituras.lock().unwrap_or_else(|e| e.into_inner()).tomar() {
            Some(crate::contratos::tema_arquivo::Resultado::Texto { json, .. }) => {
                rascunho = json;
                ui.data_mut(|d| d.insert_temp(egui::Id::new("tema-vscode-erro"), String::new()));
            }
            Some(crate::contratos::tema_arquivo::Resultado::Erro(erro)) => ui.data_mut(|d| d.insert_temp(egui::Id::new("tema-vscode-erro"), erro)),
            None => {}
        }
        let lendo = leituras.lock().unwrap_or_else(|e| e.into_inner()).lendo();
        linha_pilha(ui, l, "JSON do tema", "Precisa de editor.background.", |ui| {
            ui.add(egui::TextEdit::multiline(&mut rascunho).hint_text(dica("{ \"type\": \"dark\", \"colors\": { … } }")).desired_width(f32::INFINITY).desired_rows(4));
            ui.horizontal_wrapped(|ui| {
                if secondary(ui, "Importar tema").clicked() {
                    match crate::tema_importado::importar_json(&rascunho) {
                        Ok(tema) => {
                            p.extras.tema_importado_json = rascunho.clone();
                            p.extras.usar_tema_importado = true;
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("tema-vscode-erro"), String::new()));
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("tema-vscode-nome"), tema.nome.clone()));
                            let _ = tema;
                        }
                        Err(erro) => {
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("tema-vscode-erro"), erro));
                        }
                    }
                }
                let rotulo = if lendo { crate::contratos::tema_arquivo::ROTULO_LENDO } else { crate::contratos::tema_arquivo::ROTULO_ESCOLHER };
                if ui.add_enabled_ui(!lendo, |ui| secondary(ui, rotulo)).inner.clicked() {
                    let (leituras, ctx) = (leituras.clone(), ui.ctx().clone());
                    std::thread::spawn(move || {
                        if let Some(caminho) = crate::pick::pick_file() {
                            crate::contratos::tema_arquivo::ler(&leituras, std::path::Path::new(&caminho));
                        }
                        ctx.request_repaint();
                    });
                }
                if p.extras.usar_tema_importado && secondary(ui, "Guardar sem usar").clicked() {
                    p.extras.usar_tema_importado = false;
                }
            });
            let erro: String = ui.data(|d| d.get_temp(egui::Id::new("tema-vscode-erro"))).unwrap_or_default();
            if !erro.is_empty() {
                ui.label(RichText::new(erro).size(tipo::SECUNDARIO).color(c_perigo()));
            }
        });
        ui.data_mut(|d| d.insert_temp(id, rascunho));
        if let Ok(tema) = crate::tema_importado::importar_json(&p.extras.tema_importado_json) {
            let estado = if p.extras.usar_tema_importado { "guardado e marcado" } else { "guardado, paleta padrão em uso" };
            linha_pilha(ui, l, &tema.nome, &format!("{estado} · aparência {}", if tema.aparencia == "light" { "clara" } else { "escura" }), |ui| {
                ui.horizontal(|ui| {
                    for (rotulo, cor) in [("Papel", tema.papel), ("Tinta", tema.tinta), ("Cartão", tema.cartao), ("Destaque", tema.destaque)] {
                        ui.vertical(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(28.0, 18.0), Sense::hover());
                            ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(cor.r, cor.g, cor.b));
                            ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0_f32, c_line()), egui::StrokeKind::Inside);
                            ui.label(RichText::new(rotulo).size(tipo::SELO).color(c_muted()));
                        });
                    }
                });
                ui.label(RichText::new("A paleta preto, branco e cinza do Rizoma não muda aqui.").size(tipo::SECUNDARIO).color(c_muted()));
            });
        }
    });
}

fn conversas(ui: &mut Ui, p: &mut Padroes, _travadas: &[String]) {
    section_title(ui, "Padrões das conversas novas", "Valem para toda conversa nova e mudam quando você escolhe outra coisa no Início.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Modo", "O que o agente faz por padrão.", |ui| {
            let modos = crate::padroes::MODES.map(|id| (id, super::mode_label(id)));
            if let Some(v) = escolher(ui, &p.mode, &modos) {
                p.mode = v;
            }
        });
        linha_pilha(ui, l, "Acesso", "O que o agente pode tocar na sua pasta.", |ui| {
            let acessos = crate::padroes::ACCESS.map(|id| (id, super::access_label(id)));
            if let Some(v) = escolher(ui, &p.access, &acessos) {
                p.access = v;
            }
        });
        linha_pilha(ui, l, "Esforço", "Quanto o modelo raciocina antes de responder.", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (id, label) in EFFORTS {
                    if chip(ui, label, p.effort == id).on_hover_text(effort_hint(id)).clicked() {
                        p.effort = id.to_owned();
                    }
                }
            });
        });
        linha_pilha(ui, l, "Atalho de enviar", "Enter envia. As outras opções guardam o atalho do compositor.", |ui| {
            if let Some(v) = escolher(ui, &p.extras.atalho_envio, &[("enter", "Enter"), ("mod-enter", "Ctrl+Enter"), ("mod-enter-multiline", "Ctrl+Enter quebra a linha")]) {
                p.extras.atalho_envio = v;
            }
        });
    });
}

fn diffs(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Diffs", "Como o painel de mudanças se apresenta.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Lado a lado", "O antes e o depois na mesma linha, quando couber.", "Diff lado a lado", &mut p.extras.diff_lado_a_lado, Padroes::default().extras.diff_lado_a_lado);
        linha_chave_padrao(ui, l, "Quebrar linhas longas", "O diff quebra em vez de cortar na borda.", "Quebrar linhas do diff", &mut p.extras.diff_quebrar, Padroes::default().extras.diff_quebrar);
    });
    // ENCAIXE paridade-c: painéis proativos (proactivePanelsEnabled do T3, seção Pull requests).
    section_title(ui, "Pull requests", "");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Painéis proativos", "Abre primeiro o pull request ligado. Senão, abre Alterações quando a resposta mexe em 3 arquivos ou 50 linhas.", "Abrir os painéis de pull request e de alterações sozinho", &mut p.extras.paineis_proativos, Padroes::default().extras.paineis_proativos);
    });
}

fn atalhos(app: &mut Desktop, ui: &mut Ui) {
    section_title(ui, "Atalhos de teclado", "Os mesmos comandos do T3 Code. Troque a tecla na janela de atalhos.");
    let chaves = app.t3.keys.clone();
    grupo(ui, |ui, l| {
        for (comando, rotulo) in crate::t3::atalhos::CONFIGURABLE {
            let tecla = chaves.label_for(comando);
            let conflito = chaves.conflict(comando, &chaves.key_for(comando));
            let nota = nucleo::aviso_de_conflito(conflito).unwrap_or_default();
            linha_controle(ui, l, rotulo, &nota, 140.0, |ui| {
                ui.label(RichText::new(tecla).size(tipo::CORPO).color(c_ink()));
            });
        }
        linha_controle(ui, l, "Editar", "A janela lista cada comando e a tecla.", 160.0, |ui| {
            if secondary(ui, "Editar atalhos…").clicked() {
                app.t3.keys_open = true;
            }
        });
    });
    if let Some(local) = &app.local {
        let caminho = local.data_path("atalhos.json");
        ui.label(RichText::new(format!("Arquivo: {}", caminho.display())).size(tipo::SECUNDARIO).color(c_muted()));
    }
}

fn voz(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes) {
    app.secao_voz(ui, p);
}

/// Configurações › Provedores no desenho do vídeo (q_093/q_095): um cartão com uma linha por CLI — logo em cinza, nome
/// e conta, a chave "Usar nas conversas novas" e o selo do estado ("Em uso" na pílula branca quando pronto) — e, no pé,
/// o "Modo rápido". Clicar na linha abre os detalhes (executável e versão anunciada), que antes ficavam sempre abertos,
/// um cartão por CLI. As contas do Claude vêm logo abaixo, no cartão delas.
fn provedores(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes, travadas: &[String]) {
    section_title(ui, "Provedores", "Cada CLI: instalação, login, versão e atualização. Tudo local, sem conta na nuvem.");
    app.read_provider_versions(ui.ctx());
    let versions = app.provedores_versao.clone().unwrap_or_default();
    let aberto_id = egui::Id::new("ajustes-provedor-aberto");
    let mut aberto: Option<String> = ui.data(|d| d.get_temp(aberto_id)).flatten();
    let mut avisos = Vec::new();
    let destino_atual: Option<String> = match &app.target {
        Some(crate::threads::Target::Cli { label }) => Some(label.clone()),
        Some(crate::threads::Target::Agent { cli, .. }) => Some(cli.clone()),
        _ => None,
    };
    grupo(ui, |ui, l| {
        for cli in harness::CLIS {
            let found = app.harnesses.iter().find(|h| h.label == cli).and_then(|h| match &h.delivery {
                harness::Delivery::Cli { exe, .. } => Some(exe.display().to_string()),
                _ => None,
            });
            let account = app.provider_account(cli);
            let instalado = found.is_some();
            let autenticado = account == "conta lida neste computador";
            let ligado = !p.extras.provedores_desligados.iter().any(|n| n == cli);
            let vista = nucleo::VistaProvedor { ligado, instalado, autenticado, driver: cli, conta: &account };
            let (titulo_status, detalhe_status) = nucleo::resumo_do_provedor(&vista);
            let versao = versions.get(cli).map(|s| s.as_str()).unwrap_or(if instalado { "lendo a versão…" } else { "" });
            let anunciada = p.extras.versoes_anunciadas.get(cli).cloned().unwrap_or_default();
            if let Some(texto) = nucleo::texto_de_atualizacao(cli, versao, &anunciada) {
                avisos.push(texto);
            }
            let detalhe = if versao.is_empty() { detalhe_status } else { format!("{detalhe_status} · {versao}") };
            // "Em uso" (a pílula branca do vídeo) é o CLI das conversas novas, pronto para rodar; os outros dizem o estado.
            let em_uso = ligado && instalado && autenticado && destino_atual.as_deref() == Some(cli);
            let selo = if em_uso { "Em uso" } else { titulo_status };
            let mut ativo = ligado;
            let esta_aberto = aberto.as_deref() == Some(cli);
            if linha_de_provedor(ui, l, cli, &detalhe, selo, em_uso, esta_aberto, &mut ativo) {
                aberto = if esta_aberto { None } else { Some(cli.to_owned()) };
            }
            if ativo != ligado && nucleo::pode_alterar(travadas, "provedores") {
                if ativo {
                    p.extras.provedores_desligados.retain(|n| n != cli);
                } else if !p.extras.provedores_desligados.iter().any(|n| n == cli) {
                    p.extras.provedores_desligados.push(cli.to_owned());
                }
            }
            if !esta_aberto {
                continue;
            }
            let caminho = found.clone().unwrap_or_else(|| "Sem executável. Informe o caminho abaixo.".into());
            linha_pilha(ui, l, "Executável", &caminho, |ui| {
                let id = egui::Id::new(("provedor-caminho", cli));
                let mut draft: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| p.exe_paths.get(cli).cloned().unwrap_or_default());
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut draft).hint_text(dica("caminho do executável")).desired_width(380.0));
                    if secondary(ui, "Usar este caminho").clicked() && !draft.trim().is_empty() {
                        p.exe_paths.insert(cli.to_owned(), draft.trim().to_owned());
                    }
                    if p.exe_paths.contains_key(cli) && secondary(ui, "Voltar ao encontrado").clicked() {
                        p.exe_paths.remove(cli);
                        draft.clear();
                    }
                });
                if let Some(path) = p.exe_paths.get(cli) {
                    let existe = std::path::Path::new(path).is_file();
                    let note = if existe { "Caminho escolhido por você." } else { "Esse arquivo não existe; o Rizoma ignora o caminho." };
                    ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(if existe { c_muted() } else { c_perigo() }));
                }
                ui.data_mut(|d| d.insert_temp(id, draft));
            });
            let anuncio_id = egui::Id::new(("provedor-anuncio", cli));
            let mut anuncio: String = ui.data_mut(|d| d.get_temp(anuncio_id)).unwrap_or_else(|| anunciada.clone());
            linha_pilha(ui, l, "Versão anunciada", "Cole a versão nova para o Rizoma avisar. Sem rede.", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut anuncio).hint_text(dica("ex.: 1.4.0")).desired_width(160.0));
                    if secondary(ui, "Comparar versão").clicked() {
                        if anuncio.trim().is_empty() {
                            p.extras.versoes_anunciadas.remove(cli);
                        } else {
                            p.extras.versoes_anunciadas.insert(cli.to_owned(), anuncio.trim().to_owned());
                        }
                    }
                });
            });
            ui.data_mut(|d| d.insert_temp(anuncio_id, anuncio));
        }
        // O "Modo rápido" do vídeo: o mesmo ajuste do seletor de modelo (`modo_rapido_ui`), aqui à vista.
        linha_modo_rapido(ui, l, &mut p.extras.modo_rapido);
    });
    ui.data_mut(|d| d.insert_temp(aberto_id, aberto));
    // v0.2.1: as contas do Claude moraram na gaveta de Uso; agora ficam aqui, como as contas do T3 em Provedores.
    grupo(ui, |ui, _| {
        Frame::new().inner_margin(margem(espaco::L + espaco::XS, espaco::M)).show(ui, |ui| {
            let selecionada = app.current_account();
            app.accounts_list(ui, &selecionada);
        });
    });
    if !avisos.is_empty() {
        section_title(ui, "Atualizações", "Um CLI instalado está atrás da versão que você anotou.");
        for texto in avisos {
            ui.label(RichText::new(texto).size(tipo::SECUNDARIO).color(c_ink()));
        }
    }
}

/// Uma linha de provedor (q_095): logo cinza de 26, nome 15/500 e a conta em texto 2; à direita o selo do estado, a
/// chave "Usar nas conversas novas" (rótulo `Usar {cli}`) e a seta dos detalhes. Devolve `true` quando a linha foi
/// clicada (abrir ou fechar os detalhes).
#[allow(clippy::too_many_arguments)]
fn linha_de_provedor(ui: &mut Ui, l: &mut super::Linhas, cli: &str, detalhe: &str, selo: &str, em_uso: bool, aberto: bool, ativo: &mut bool) -> bool {
    super::linha_corpo(ui, l, |ui| {
        let v = crate::tema::c_visual();
        let (rect, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
        let resposta = resposta.on_hover_cursor(egui::CursorIcon::PointingHand);
        resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, cli));
        let logo = crate::ecosystem::harness_logo(cli);
        visual::logo_cinza(ui.painter(), logo, Rect::from_min_size(pos2(rect.left(), rect.center().y - 13.0), Vec2::splat(26.0)), 1.0);
        // A direita: seta, chave e selo, da borda para dentro.
        let mut direita = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
        direita.spacing_mut().item_spacing.x = espaco::M;
        let (seta, _) = direita.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        let giro = motion::toggle(ui.ctx(), resposta.id.with("seta"), aberto, estado::TRANSICAO);
        icon(direita.painter(), seta, if giro > 0.5 { Icon::ChevronDown } else { Icon::ChevronRight }, v.texto_3);
        super::chave(&mut direita, ativo, &format!("Usar {cli}")).on_hover_text("Usar nas conversas novas");
        visual::selo(&mut direita, selo, em_uso);
        let limite = direita.min_rect().left() - espaco::L;
        let x = rect.left() + 26.0 + 14.0;
        let largura = (limite - x).max(60.0);
        let nome = ui.painter().layout_no_wrap(cli.to_owned(), font(tipo::LEITURA, "medio"), v.texto);
        let conta = ui.painter().layout(detalhe.to_owned(), font(tipo::CONTROLE, "dm"), v.texto_2, largura);
        let alto = nome.size().y + 2.0 + conta.size().y.min(18.0);
        let topo = rect.center().y - alto / 2.0;
        let pintor = ui.painter().with_clip_rect(Rect::from_min_max(pos2(x, rect.top()), pos2(limite, rect.bottom())));
        pintor.galley(pos2(x, topo), nome.clone(), v.texto);
        pintor.galley(pos2(x, topo + nome.size().y + 2.0), conta, v.texto_2);
        resposta.clicked()
    })
}

/// A linha "Modo rápido" do vídeo: ícone de medidor, título e a frase, e o interruptor.
fn linha_modo_rapido(ui: &mut Ui, l: &mut super::Linhas, ligado: &mut bool) {
    super::linha_corpo(ui, l, |ui| {
        let v = crate::tema::c_visual();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let (r, _) = ui.allocate_exact_size(vec2(26.0, 40.0), Sense::hover());
            icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(19.0)), Icon::Gauge, v.texto);
            let texto = (ui.available_width() - super::CHAVE.x - espaco::XXL).max(120.0);
            ui.vertical(|ui| {
                ui.set_width(texto);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("Modo rápido").font(font(tipo::LEITURA, "medio")).color(v.texto));
                ui.add(egui::Label::new(RichText::new("Vale para todo o Rizoma, nos modelos do Claude que oferecem.").size(tipo::CONTROLE).color(v.texto_2)).wrap());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                super::chave(ui, ligado, "Modo rápido");
            });
        });
    });
}

fn modelos(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Modelos", "Ordem, favoritos, modelos escondidos e um modelo seu. O seletor da conversa usa esta ordem.");
    let cli_names: Vec<String> = app.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
    grupo(ui, |ui, l| {
        let mut clis: Vec<String> = cli_names.clone();
        for k in p.models.keys() {
            if !clis.contains(k) {
                clis.push(k.clone());
            }
        }
        clis.sort();
        if clis.is_empty() {
            linha_pilha(ui, l, "Modelo por CLI", "Os modelos aparecem depois que o Início lê cada CLI.", |_| {});
        }
        for cli in clis {
            let ids: Vec<String> = app.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
            let current = p.models.get(&cli).cloned().unwrap_or_default();
            linha_controle(ui, l, &format!("Modelo · {cli}"), "", 220.0, |ui| {
                let shown = if current.is_empty() { "Padrão do CLI".to_owned() } else { crate::ecosystem::pretty(&current) };
                egui::ComboBox::from_id_salt(("ajuste-modelo", &cli)).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                    if ui.selectable_label(current.is_empty(), "Padrão do CLI").clicked() {
                        p.models.remove(&cli);
                    }
                    for id in &ids {
                        if ui.selectable_label(&current == id, crate::ecosystem::pretty(id)).clicked() {
                            p.models.insert(cli.clone(), id.clone());
                        }
                    }
                    for id in &p.extras.modelos_custom {
                        if ui.selectable_label(&current == id, crate::ecosystem::pretty(id)).clicked() {
                            p.models.insert(cli.clone(), id.clone());
                        }
                    }
                });
            });
        }
    });

    section_title(ui, "Ordem e favoritos", "Favoritos sobem. Subir e descer valem no seletor.");
    let mut mutacoes: Vec<(String, String, bool)> = Vec::new();
    let mut favoritar: Vec<String> = Vec::new();
    grupo(ui, |ui, l| {
        let mut any = false;
        for cli in &cli_names {
            let Some(catalog) = app.t3.catalog(cli) else { continue };
            let ordem = p.extras.ordem_modelos.get(cli).cloned().unwrap_or_else(|| catalog.models.iter().map(|m| m.id.clone()).collect());
            let ordenados = nucleo::agrupar_ids(&ordem, &ordem, &p.extras.favoritos, true);
            for id in ordenados {
                let Some(model) = catalog.models.iter().find(|m| m.id == id) else { continue };
                any = true;
                let fav = p.extras.favoritos.iter().any(|f| f == &model.id);
                let nome = format!("{} · {}", cli, model.label);
                let nota = if fav { "Favorito" } else { "" };
                linha_controle(ui, l, &nome, nota, 210.0, |ui| {
                    if small_btn(ui, "Subir").clicked() {
                        mutacoes.push((cli.clone(), model.id.clone(), true));
                    }
                    if small_btn(ui, "Descer").clicked() {
                        mutacoes.push((cli.clone(), model.id.clone(), false));
                    }
                    if small_btn(ui, if fav { "Tirar" } else { "Fixar" }).clicked() {
                        favoritar.push(model.id.clone());
                    }
                });
            }
        }
        if !any {
            linha_pilha(ui, l, "Nenhum modelo lido ainda", "Abra o Início para o Rizoma ler cada CLI.", |_| {});
        }
    });
    for (cli, id, subir) in mutacoes {
        let catalog_ids: Vec<String> = app.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
        let ordem = p.extras.ordem_modelos.entry(cli).or_default();
        if ordem.is_empty() {
            ordem.extend(catalog_ids);
        }
        nucleo::mover_na_ordem(ordem, &id, subir);
    }
    for id in favoritar {
        if let Some(i) = p.extras.favoritos.iter().position(|f| f == &id) {
            p.extras.favoritos.remove(i);
        } else {
            p.extras.favoritos.push(id);
        }
    }

    section_title(ui, "No seletor", "Desligar esconde o modelo. O que a conversa já usa continua aparecendo.");
    grupo(ui, |ui, l| {
        let mut any = false;
        for cli in &cli_names {
            let Some(catalog) = app.t3.catalog(cli) else { continue };
            for model in &catalog.models {
                any = true;
                let mut shown = !p.hidden_models.contains(&model.id);
                let nome = format!("{} · {}", cli, model.label);
                linha_chave(ui, l, &nome, "", &nome, &mut shown);
                if shown == p.hidden_models.contains(&model.id) {
                    if shown {
                        p.hidden_models.retain(|m| m != &model.id);
                    } else {
                        p.hidden_models.push(model.id.clone());
                    }
                }
            }
        }
        if !any {
            linha_pilha(ui, l, "Nenhum modelo lido ainda", "Os modelos aparecem aqui depois que o Início lê cada CLI.", |_| {});
        }
    });

    section_title(ui, "Modelo seu", "Um id que o CLI aceita e o catálogo ainda não listou.");
    grupo(ui, |ui, l| {
        let id = egui::Id::new("modelo-custom");
        let mut draft: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        linha_pilha(ui, l, "Adicionar", "Entra na lista de padrões e no seletor.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut draft).hint_text(dica("ex.: claude-opus-5")).desired_width(240.0));
                if secondary(ui, "Adicionar modelo").clicked() && !draft.trim().is_empty() {
                    let nome = draft.trim().to_owned();
                    if !p.extras.modelos_custom.iter().any(|m| m == &nome) {
                        p.extras.modelos_custom.push(nome);
                    }
                    draft.clear();
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(id, draft));
        let mut remover = None;
        for modelo in &p.extras.modelos_custom {
            linha_controle(ui, l, modelo, "Modelo informado por você.", 100.0, |ui| {
                if small_btn(ui, "Remover").clicked() {
                    remover = Some(modelo.clone());
                }
            });
        }
        if let Some(modelo) = remover {
            p.extras.modelos_custom.retain(|m| m != &modelo);
        }
    });
}

fn threads(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Threads", "Título e arquivo das conversas.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Título automático", "O Rizoma sugere um título quando a conversa ainda não tem o seu.", "Título automático", &mut p.extras.titulo_automatico, Padroes::default().extras.titulo_automatico);
        linha_chave_padrao(ui, l, "Arquivar ao fechar", "Fechar a conversa também arquiva.", "Arquivar ao fechar", &mut p.extras.arquivar_ao_fechar, Padroes::default().extras.arquivar_ao_fechar);
    });
}

fn navegador(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Navegador", "Zoom da prévia local. Sem conta nem página remota.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Zoom", "100% é o tamanho da página.", |ui| {
            ui.add(egui::Slider::new(&mut p.extras.navegador_zoom, 50..=200).suffix("%"));
        });
    });
}

fn tarefas(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Tarefas agendadas", "Rode um prompt automaticamente num intervalo, num horário fixo ou uma vez numa data.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Rodar tarefas", "Desligar pausa o que esta máquina dispararia.", "Rodar tarefas agendadas", &mut p.extras.tarefas_ligadas, Padroes::default().extras.tarefas_ligadas);
        linha_chave(ui, l, "Automações na conversa", "Mostra as automações ligadas à conversa no cabeçalho dela.", "Automações nos detalhes da conversa", &mut p.extras.detalhes_automacoes);
    });
}

fn mcp(ui: &mut Ui, p: &mut Padroes) {
    let portao = nucleo::portao_mcp_local(p.mcp);
    let nota = match portao {
        nucleo::PortaoMcpLocal::Aberto => "Os servidores MCP deste computador entram no turno.",
        nucleo::PortaoMcpLocal::Desligado => "Nenhum servidor MCP entra no turno.",
    };
    section_title(ui, "MCP", nota);
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Servidores MCP do usuário", "Entram em cada turno do Claude, também nas contas extras.", "Servidores MCP", &mut p.mcp, Padroes::default().mcp);
        let id = egui::Id::new("mcp-extra");
        let mut draft: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        linha_pilha(ui, l, "Servidor a mais", "O nome de um servidor local que você quer lembrar aqui.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut draft).hint_text(dica("nome do servidor")).desired_width(220.0));
                if secondary(ui, "Adicionar servidor").clicked() && !draft.trim().is_empty() {
                    let nome = draft.trim().to_owned();
                    if !p.extras.mcp_extra.iter().any(|n| n == &nome) {
                        p.extras.mcp_extra.push(nome);
                    }
                    draft.clear();
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(id, draft));
        let mut remover = None;
        for nome in &p.extras.mcp_extra {
            linha_controle(ui, l, nome, "Lista local. Não abre túnel.", 100.0, |ui| {
                if small_btn(ui, "Remover").clicked() {
                    remover = Some(nome.clone());
                }
            });
        }
        if let Some(nome) = remover {
            p.extras.mcp_extra.retain(|n| n != &nome);
        }
    });
}

fn projetos(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Destino padrão", "Para onde vai a conversa nova. O Início continua deixando trocar a cada conversa.");
    grupo(ui, |ui, l| {
        let mut labels: Vec<String> = app.harnesses.iter().filter(|h| inicio::provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
        labels.sort();
        linha_pilha(ui, l, "Conversa nova", "O primeiro CLI instalado ou um CLI fixo.", |ui| {
            ui.horizontal_wrapped(|ui| {
                if chip(ui, "Primeiro instalado", p.default_target.is_empty()).clicked() {
                    p.default_target.clear();
                }
                for label in &labels {
                    if p.extras.provedores_desligados.iter().any(|n| n == label) {
                        continue;
                    }
                    if chip(ui, label, &p.default_target == label).clicked() {
                        p.default_target = label.clone();
                    }
                }
            });
        });
    });
}

fn fonte(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Commits e pull requests", "Como o Rizoma escreve no git deste repositório.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Buscar o remoto", "Intervalo em segundos. Zero desliga.", |ui| {
            ui.add(egui::DragValue::new(&mut p.extras.git_busca_seg).range(0..=86_400).suffix(" s"));
        });
        linha_chave_padrao(ui, l, "Assinar commits", "Pede assinatura quando o git deste computador assina.", "Assinar commits", &mut p.extras.git_assinar, Padroes::default().extras.git_assinar);
        linha_chave_padrao(ui, l, "Seguir o modelo de pull request", "Usa o modelo do repositório quando ele existe.", "Seguir o modelo de pull request", &mut p.extras.git_seguir_modelo_pr, Padroes::default().extras.git_seguir_modelo_pr);
        linha_pilha(ui, l, "Instruções", "Texto que a escrita de commit e de pull request deve obedecer.", |ui| {
            ui.add(egui::TextEdit::multiline(&mut p.extras.git_instrucoes).hint_text(dica("ex.: frases curtas, em português")).desired_width(f32::INFINITY).desired_rows(3));
        });
    });
}

fn worktrees(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Worktrees", "Pasta de trabalho separada para a conversa.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Criar worktree ao começar", "A conversa nova pode ganhar uma pasta própria.", "Worktree automático", &mut p.extras.worktree_automatico, Padroes::default().extras.worktree_automatico);
    });
}

fn editor(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Editor", "Onde o Rizoma abre um arquivo. A família da fonte fica registrada; o tamanho não muda, para o texto não borrar.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Editor preferido", "Se ele não estiver instalado, vale o primeiro da lista.", |ui| {
            let mut opcoes = vec![("", "O que estiver instalado")];
            opcoes.extend(nucleo::EDITORES.iter().copied());
            if let Some(v) = escolher(ui, &p.extras.editor, &opcoes) {
                p.extras.editor = v;
            }
            let efetivo = nucleo::editor_efetivo(&p.extras.editor, &["vscode", "cursor", "zed", "notepad"]);
            ui.label(RichText::new(format!("Nesta máquina: {}", efetivo.as_deref().map(nucleo::rotulo_editor).unwrap_or("nenhum"))).size(tipo::SECUNDARIO).color(c_muted()));
        });
        linha_chave_padrao(ui, l, "Quebrar linha", "O editor visual quebra a linha longa.", "Quebrar linha no editor", &mut p.extras.quebra_linha, Padroes::default().extras.quebra_linha);
        linha_pilha(ui, l, "Tabulação", "Largura do tab em espaços.", |ui| {
            let atual = p.extras.tabulacao.to_string();
            if let Some(v) = escolher(ui, &atual, &[("2", "2"), ("4", "4"), ("8", "8")]) {
                p.extras.tabulacao = v.parse().unwrap_or(4);
            }
        });
        linha_pilha(ui, l, "Fonte da interface", "Só o nome. O tamanho continua o da tela, sem escala extra.", |ui| {
            ui.add(egui::TextEdit::singleline(&mut p.extras.fonte_interface).hint_text(dica("DM Sans")).desired_width(220.0));
        });
        linha_pilha(ui, l, "Fonte do código", "Só o nome. Sem mudar o corpo do texto.", |ui| {
            ui.add(egui::TextEdit::singleline(&mut p.extras.fonte_codigo).hint_text(dica("DM Sans")).desired_width(220.0));
        });
    });
}

fn uso(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Uso", "Preços em US$ por milhão de tokens. O cache vazio usa a taxa de entrada; zero é de graça.");
    grupo(ui, |ui, l| {
        let mut remove = None;
        for (model, [input, output]) in p.prices.iter_mut() {
            linha_controle(ui, l, model, "Preço personalizado, US$ por milhão de tokens.", 340.0, |ui| {
                if small_btn(ui, "Remover").clicked() {
                    remove = Some(model.clone());
                }
                ui.add(egui::DragValue::new(output).speed(0.05).range(0.0..=10_000.0).prefix("saída US$ "));
                ui.add(egui::DragValue::new(input).speed(0.05).range(0.0..=10_000.0).prefix("entrada US$ "));
            });
        }
        if let Some(model) = remove {
            p.prices.remove(&model);
            p.extras.precos_cache.remove(&model);
        }
        let draft_id = egui::Id::new("preco-novo");
        let mut draft: (String, String, String, String, String) = ui.data_mut(|d| d.get_temp(draft_id).unwrap_or_default());
        linha_pilha(ui, l, "Novo preço", "Entrada e saída são obrigatórias. Cache de leitura e de escrita são opcionais.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut draft.0).hint_text(dica("modelo")).desired_width(180.0));
                ui.add(egui::TextEdit::singleline(&mut draft.1).hint_text(dica("entrada")).desired_width(80.0));
                ui.add(egui::TextEdit::singleline(&mut draft.2).hint_text(dica("saída")).desired_width(80.0));
                ui.add(egui::TextEdit::singleline(&mut draft.3).hint_text(dica("cache leitura")).desired_width(100.0));
                ui.add(egui::TextEdit::singleline(&mut draft.4).hint_text(dica("cache escrita")).desired_width(100.0));
                if secondary(ui, "Adicionar preço").clicked() {
                    if let Some(preco) = nucleo::ler_preco(&draft.0, &draft.1, &draft.2, &draft.3, &draft.4) {
                        p.prices.insert(preco.modelo.clone(), [preco.entrada, preco.saida]);
                        if let (Some(leitura), Some(escrita)) = (preco.cache_leitura, preco.cache_escrita) {
                            p.extras.precos_cache.insert(preco.modelo, [leitura, escrita]);
                        } else {
                            p.extras.precos_cache.remove(&preco.modelo);
                        }
                        draft = Default::default();
                    }
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(draft_id, draft));
    });
}

fn notificacoes(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Notificações", "Aviso do Windows quando um turno termina, falha ou pede aprovação.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Modo", "Som sozinho não abre a central do Windows.", |ui| {
            if let Some(v) = escolher(ui, &p.extras.modo_notificacao, &[
                ("off", "Desligadas"),
                ("notifications", "Aviso do sistema"),
                ("sound", "Só som"),
                ("notifications-and-sound", "Aviso e som"),
            ]) {
                p.extras.modo_notificacao = v;
            }
            let modo = nucleo::rotulo_modo_notificacao(&p.extras.modo_notificacao);
            let extra = if nucleo::tem_notificacao_do_sistema(&p.extras.modo_notificacao) {
                "A central do Windows recebe o aviso."
            } else if nucleo::tem_som(&p.extras.modo_notificacao) {
                "Só o som. A central fica quieta."
            } else {
                "Nenhum aviso sai."
            };
            ui.label(RichText::new(format!("{modo}. {extra}")).size(tipo::SECUNDARIO).color(c_muted()));
        });
        linha_chave_padrao(ui, l, "Aviso dentro do app", "Um aviso na própria janela quando outra conversa precisa de você.", "Aviso dentro do app", &mut p.extras.avisos_no_app, Padroes::default().extras.avisos_no_app);
        linha_chave_padrao(ui, l, "Quando um turno terminar", "", "Quando um turno terminar", &mut p.notify.terminou, Padroes::default().notify.terminou);
        linha_chave_padrao(ui, l, "Quando uma conversa pedir aprovação", "", "Quando uma conversa pedir aprovação", &mut p.notify.aprovacao, Padroes::default().notify.aprovacao);
        linha_chave_padrao(ui, l, "Quando um turno falhar", "", "Quando um turno falhar", &mut p.notify.falhou, Padroes::default().notify.falhou);
        linha_chave_padrao(ui, l, "Só com o app em segundo plano", "", "Só com o app em segundo plano", &mut p.notify.so_em_segundo_plano, Padroes::default().notify.so_em_segundo_plano);
    });
}

fn manutencao(app: &Desktop, ui: &mut Ui) {
    section_title(ui, "Esta máquina", "Onde ficam os arquivos que esta tela grava. Sem telemetria.");
    grupo(ui, |ui, l| {
        let dir = app.local.as_ref().map(|l| l.data_path("padroes.json").display().to_string()).unwrap_or_else(|| "sem pasta local nesta sessão".into());
        linha_pilha(ui, l, "Padrões e aparência", &dir, |_| {});
        linha_pilha(ui, l, "Versão do Rizoma", env!("CARGO_PKG_VERSION"), |_| {});
    });
}

fn laboratorio(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Laboratório", "Experiências locais. A barra simples esconde a seção Trabalhando.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Barra simples", "Sem a seção Trabalhando, mesmo com ela ligada em Geral.", "Barra simples", &mut p.extras.laboratorio_barra_simples, Padroes::default().extras.laboratorio_barra_simples);
        { use crate::t3::paridade_b::sugestao_pedido as s; linha_chave(ui, l, s::TITULO, s::DESCRICAO, s::TITULO, &mut p.extras.laboratorio_sugestao_pedido); } // ENCAIXE paridade-b
    });
}

fn sobre(ui: &mut Ui) {
    section_title(ui, "Sobre", "Rizoma, com a estrutura de telas do T3 Code.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Versão", &format!("Rizoma {}", env!("CARGO_PKG_VERSION")), |_| {});
        linha_pilha(ui, l, "Licenças", "DM Sans, Space Grotesk e a serifa do Rizoma estão em OFL. Os ícones seguem a licença Lucide. Partes da lógica vêm do T3 Code, licença MIT, arquivo LICENSE-T3-CODE.", |_| {});
    });
}

fn arquivadas(app: &Desktop, ui: &mut Ui) {
    section_title(ui, "Arquivadas", "As conversas arquivadas, da mais recente para a mais antiga. A barra também as mostra.");
    let idxs = crate::threads::archived_list(&app.threads);
    grupo(ui, |ui, l| {
        if idxs.is_empty() {
            linha_pilha(ui, l, "Nenhuma", "Arquivar uma conversa faz ela aparecer aqui.", |_| {});
            return;
        }
        for i in idxs {
            let t = &app.threads[i];
            let titulo = if t.title.trim().is_empty() { "Conversa sem título" } else { t.title.as_str() };
            linha_pilha(ui, l, titulo, crate::threads::rotulo_do_projeto(&t.project), |_| {});
        }
    });
}

fn avancado(ui: &mut Ui, p: &mut Padroes, travadas: &[String]) {
    section_title(ui, "Avançado", "Geradores de texto e o que a política da organização trava.");
    let aberto_id = egui::Id::new("ajustes-avancado-aberto");
    let mut aberto: bool = ui.data(|d| d.get_temp(aberto_id)).unwrap_or(false);
    if ui.selectable_label(aberto, "Mostrar ajustes avançados").clicked() {
        aberto = !aberto;
    }
    ui.data_mut(|d| d.insert_temp(aberto_id, aberto));
    if !aberto {
        return;
    }
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Gerador de títulos", "Id do modelo que sugere o título. Vazio usa o da conversa.", |ui| {
            ui.add(egui::TextEdit::singleline(&mut p.extras.gerador_titulo).hint_text(dica("id do modelo")).desired_width(240.0));
        });
        linha_pilha(ui, l, "Gerador de commits", "Id do modelo que escreve a mensagem de commit.", |ui| {
            ui.add(egui::TextEdit::singleline(&mut p.extras.gerador_commit).hint_text(dica("id do modelo")).desired_width(240.0));
        });
        let ocupados = [p.extras.gerador_titulo.as_str(), p.extras.gerador_commit.as_str()];
        let proximo = nucleo::proximo_id_de_gerador("texto", &ocupados);
        linha_pilha(ui, l, "Próximo id livre", &proximo, |_| {});
        if travadas.is_empty() {
            linha_pilha(ui, l, "Política", "Nenhuma chave travada. Um arquivo politica.json ao lado dos padrões pode travar theme ou idioma.", |_| {});
        } else {
            linha_pilha(ui, l, "Política", &format!("Travadas: {}", travadas.join(", ")), |_| {});
        }
    });
}
