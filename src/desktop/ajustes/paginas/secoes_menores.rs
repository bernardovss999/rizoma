//! Ajustes › as páginas menores: threads, navegador, tarefas, MCP, projetos, fonte, worktrees, editor, uso, notificações, manutenção, laboratório, sobre, arquivadas e avançado.

use super::*;

pub(super) fn threads(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Threads", "Título e arquivo das conversas.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Título automático", "O Rizoma sugere um título quando a conversa ainda não tem o seu.", "Título automático", &mut p.extras.titulo_automatico, Padroes::default().extras.titulo_automatico);
        linha_chave_padrao(ui, l, "Arquivar ao fechar", "Fechar a conversa também arquiva.", "Arquivar ao fechar", &mut p.extras.arquivar_ao_fechar, Padroes::default().extras.arquivar_ao_fechar);
    });
}

pub(super) fn navegador(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Navegador", "Zoom da prévia local. Sem conta nem página remota.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Zoom", "100% é o tamanho da página.", |ui| {
            ui.add(egui::Slider::new(&mut p.extras.navegador_zoom, 50..=200).suffix("%"));
        });
    });
}

pub(super) fn tarefas(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Tarefas agendadas", "Rode um prompt automaticamente num intervalo, num horário fixo ou uma vez numa data.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Rodar tarefas", "Desligar pausa o que esta máquina dispararia.", "Rodar tarefas agendadas", &mut p.extras.tarefas_ligadas, Padroes::default().extras.tarefas_ligadas);
        linha_chave(ui, l, "Automações na conversa", "Mostra as automações ligadas à conversa no cabeçalho dela.", "Automações nos detalhes da conversa", &mut p.extras.detalhes_automacoes);
    });
}

pub(super) fn mcp(ui: &mut Ui, p: &mut Padroes) {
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

pub(super) fn projetos(app: &mut Desktop, ui: &mut Ui, p: &mut Padroes) {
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

pub(super) fn fonte(ui: &mut Ui, p: &mut Padroes) {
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

pub(super) fn worktrees(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Worktrees", "Pasta de trabalho separada para a conversa.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Criar worktree ao começar", "A conversa nova pode ganhar uma pasta própria.", "Worktree automático", &mut p.extras.worktree_automatico, Padroes::default().extras.worktree_automatico);
    });
}

pub(super) fn editor(ui: &mut Ui, p: &mut Padroes) {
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

pub(super) fn uso(ui: &mut Ui, p: &mut Padroes) {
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

pub(super) fn notificacoes(ui: &mut Ui, p: &mut Padroes) {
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

pub(super) fn manutencao(app: &Desktop, ui: &mut Ui) {
    section_title(ui, "Esta máquina", "Onde ficam os arquivos que esta tela grava. Sem telemetria.");
    grupo(ui, |ui, l| {
        let dir = app.local.as_ref().map(|l| l.data_path("padroes.json").display().to_string()).unwrap_or_else(|| "sem pasta local nesta sessão".into());
        linha_pilha(ui, l, "Padrões e aparência", &dir, |_| {});
        linha_pilha(ui, l, "Versão do Rizoma", env!("CARGO_PKG_VERSION"), |_| {});
    });
}

pub(super) fn laboratorio(ui: &mut Ui, p: &mut Padroes) {
    section_title(ui, "Laboratório", "Experiências locais. A barra simples esconde a seção Trabalhando.");
    grupo(ui, |ui, l| {
        linha_chave_padrao(ui, l, "Barra simples", "Sem a seção Trabalhando, mesmo com ela ligada em Geral.", "Barra simples", &mut p.extras.laboratorio_barra_simples, Padroes::default().extras.laboratorio_barra_simples);
        { use crate::t3::paridade_b::sugestao_pedido as s; linha_chave(ui, l, s::TITULO, s::DESCRICAO, s::TITULO, &mut p.extras.laboratorio_sugestao_pedido); } // ENCAIXE paridade-b
    });
}

pub(super) fn sobre(ui: &mut Ui) {
    section_title(ui, "Sobre", "Rizoma, com a estrutura de telas do T3 Code.");
    grupo(ui, |ui, l| {
        linha_pilha(ui, l, "Versão", &format!("Rizoma {}", env!("CARGO_PKG_VERSION")), |_| {});
        linha_pilha(ui, l, "Licenças", "DM Sans, Space Grotesk e a serifa do Rizoma estão em OFL. Os ícones seguem a licença Lucide. Partes da lógica vêm do T3 Code, licença MIT, arquivo LICENSE-T3-CODE.", |_| {});
    });
}

pub(super) fn arquivadas(app: &Desktop, ui: &mut Ui) {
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

pub(super) fn avancado(ui: &mut Ui, p: &mut Padroes, travadas: &[String]) {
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
