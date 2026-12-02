//! Páginas de Configurações no desenho do T3: navegação à esquerda e uma página por vez.
//! Preto, branco e cinza. O tema importado só mostra os valores; não troca a paleta padrão.

use super::nucleo::{self, nome_pagina};
use super::super::paineis::section_title;
use super::{EFFORTS, dica, grupo, linha_chave, linha_controle, linha_pilha};
use super::redefinir::linha_chave_padrao; // ENCAIXE paridade-c: botão de redefinir por ajuste (T3 #30925)
use super::super::*;
use crate::padroes::Padroes;

#[path = "paginas/provedores_modelos.rs"]
mod provedores_modelos;
#[path = "paginas/secoes_menores.rs"]
mod secoes_menores;
use self::{provedores_modelos::*, secoes_menores::*};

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


