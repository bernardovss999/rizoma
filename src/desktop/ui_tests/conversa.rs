//! Testes de interface com cliques de verdade: conversa, compositor e painel de diff.

use super::*;

#[test]
fn clique_nas_permissoes_desliga_o_mcp_so_desta_conversa() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa MCP"));
        app.open_thread("t-ui");
    });
    // v0.1.4 (pedido do Bernardo): os MCP do usuário vêm ligados; antes o padrão era o modo enxuto.
    assert!(h.state().t3.mcp, "os MCP do usuário vêm ligados");
    h.get_by_label("Só leitura").click();
    h.run_steps(4);
    h.get_by_label("Usar os MCP do Claude").click();
    h.run_steps(4);
    assert!(!h.state().t3.mcp);
    assert!(!h.state().threads[0].mcp, "gravado na conversa");
}

#[test]
fn clique_passa_a_conversa_para_outro_provedor_levando_o_historico() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa para passar");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Fiz a primeira parte.".into(), ok: Some(true), ..Default::default() });
        t.session = Some("sessao-claude".into());
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    let other = h.state().harnesses.iter().map(|x| x.label.clone()).find(|l| l != "Claude Code" && super::inicio::provider_of(l).is_some());
    let Some(other) = other else {
        eprintln!("sem outro CLI instalado: teste de troca não se aplica");
        return;
    };
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Claude Code").click();
    h.run_steps(4);
    h.get_by_label(&other).click();
    h.run_steps(4);
    let t = &h.state().threads[0];
    assert_eq!(t.target.label(), other);
    assert_eq!(t.session, None, "a sessão do provedor anterior não é retomada");
    assert!(t.notice_next.contains("[Pessoa]\npedido de teste") && t.notice_next.contains("Fiz a primeira parte."), "{}", t.notice_next);
    assert!(t.messages.last().is_some_and(|m| m.text.starts_with("Conversa passada de Claude Code")));
}

#[test]
fn sugestao_de_guardar_aparece_depois_de_entrega_e_some_com_agora_nao() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa com entrega");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Mudei o menu.".into(), ok: Some(true), files: vec!["menu.css".into()], ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    assert!(h.query_by_label("Guardar o resultado desta conversa na memória do projeto?").is_some());
    h.get_by_label("Agora não").click();
    h.run_steps(4);
    assert!(h.query_by_label("Guardar o resultado desta conversa na memória do projeto?").is_none());
}

#[test]
fn notas_relacionadas_aparecem_ao_digitar_e_o_clique_anexa() {
    let root = std::env::temp_dir().join(format!("rizoma-ui-busca-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(root.join("vault")).unwrap();
    std::fs::create_dir_all(root.join("mem")).unwrap();
    std::fs::write(root.join("vault/padaria.md"), "# Padaria Sabor\nSite da padaria com pedidos pelo WhatsApp e integração com WhatsApp Business.").unwrap();
    std::fs::write(root.join("vault/oficina.md"), "# Oficina\nRevisões e peças.").unwrap();
    let index = crate::busca::Index::build(None, &[(crate::busca::Origin::Obsidian, root.join("vault")), (crate::busca::Origin::Memory, root.join("mem"))], &mut |_, _| {});
    let mut h = app(|app| {
        app.cb.index = Some(std::sync::Arc::new(index));
        app.composer = "Melhore a integração do WhatsApp no site da padaria".into();
    });
    h.run_steps(60);
    let chip = h.get_by_label("+ Padaria Sabor");
    chip.click();
    // A nota é lida em segundo plano: o contexto chega alguns quadros depois do clique.
    until(&mut h, "a nota virar contexto", |h| !h.state().contexts.is_empty());
    assert!(h.state().contexts.iter().any(|c| c.title == "Padaria Sabor" && c.text.contains("WhatsApp Business")), "a nota virou contexto do pedido");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clique_em_bifurcar_abre_conversa_nova_com_o_historico_ate_a_mensagem() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa para bifurcar");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Primeira entrega.".into(), ok: Some(true), ..Default::default() });
        t.messages.push(crate::threads::Message { role: crate::threads::Role::User, text: "segundo pedido".into(), ok: Some(true), ..Default::default() });
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Segunda entrega.".into(), ok: Some(true), ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    // Os botões "Bifurcar" aparecem um por resposta; o primeiro é o da "Primeira entrega".
    h.get_all_by_label("Bifurcar").next().unwrap().click();
    h.run_steps(4);
    assert_eq!(h.state().threads.len(), 2, "a original fica e nasce uma nova");
    let fork = &h.state().threads[1];
    assert_eq!(h.state().current.as_deref(), Some(fork.id.as_str()), "a nova conversa fica aberta");
    assert_eq!(fork.forked_from, "t-ui");
    assert!(fork.notice_next.contains("Primeira entrega.") && !fork.notice_next.contains("Segunda entrega."));
    assert_eq!(h.state().threads[0].messages.len(), 4, "a original não muda");
}

#[test]
fn trocar_o_modo_das_chamadas_de_ferramenta_mantem_a_resposta() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_with_steps(&cwd));
        app.open_thread("t-ui");
    });
    // O grupo é desenhado com o pincel (sem rótulo de acessibilidade): aqui se confere que cada modo desenha a
    // conversa inteira sem quebrar e que a resposta final continua na tela; quem decide o grupo é `shows_group`.
    for mode in crate::t3::atividade::ToolCalls::ALL {
        h.state_mut().t3.rec.tools = mode;
        h.run_steps(4);
        assert!(h.query_by_label_contains("Resposta final pronta").is_some(), "a resposta continua no modo {mode:?}");
    }
}

#[test]
fn link_de_prompt_colado_no_compositor_vira_rascunho_sem_enviar() {
    let mut h = app(|app| {
        app.composer = "rizoma://novo?prompt=Corrija%20o%20bot%C3%A3o%20de%20envio".into();
    });
    h.run_steps(4);
    assert_eq!(h.state().composer, "Corrija o botão de envio");
    assert!(h.state().threads.is_empty(), "o link nunca envia");
}

#[test]
fn passar_de_120_mil_caracteres_avisa_no_compositor() {
    let mut h = app(|_| {});
    h.state_mut().composer = "x".repeat(crate::t3::rascunho::MAX_MESSAGE_CHARS + 5);
    h.run_steps(4);
    assert!(h.query_by_label_contains("a mais que o limite").is_some());
}

#[test]
fn clique_em_citar_poe_a_resposta_como_citacao_no_compositor() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_with_steps(&cwd));
        app.open_thread("t-ui");
    });
    h.get_by_label("Citar").click();
    h.run_steps(4);
    assert_eq!(h.state().composer, "> Resposta final pronta.\n\n");
}

/// Defeito visto nas capturas: na janela de 860x620 (e com o diff aberto) os botões da conversa passavam por cima
/// do título e saíam da janela. Agora descem para uma linha própria, todos dentro da janela e sem cobrir o título.
#[test]
fn cabecalho_da_conversa_cabe_em_860_com_e_sem_diff() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    for diff in [false, true] {
        let mut h = app_sized(vec2(860.0, 620.0), |app| {
            app.threads.push(thread_in(&cwd, "Conversa estreita"));
            app.open_thread("t-ui");
            app.t3.diff_open = diff;
        });
        h.run_steps(6);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(860.0, 620.0));
        // O mesmo texto também aparece na barra lateral: o título é o que está mais à direita.
        let title = h.get_all_by_label("Conversa estreita").map(|n| n.rect()).max_by(|a, b| a.min.x.total_cmp(&b.min.x)).unwrap();
        // Desde a rodada de 19/11 as ações secundárias (Prévia, Guardar, …) ficam no menu "…", como no T3; aqui valem as
        // que estão à mostra e o próprio "…".
        for label in ["Abrir em", "Commit e PR", "Terminal", "Diff", "Mais ações"] {
            let Some(node) = h.query_by_label(label) else { continue };
            let rect = node.rect();
            assert!(window.contains_rect(rect), "{label} fora da janela (diff={diff}): {rect:?}");
            assert!(!rect.intersects(title), "{label} cobre o título (diff={diff}): {rect:?} x {title:?}");
        }
    }
}

/// Pedido do Bernardo (19/11): a conversa nova nasce em Criar, Acesso total e esforço Médio.
#[test]
fn conversa_nova_nasce_em_criar_com_acesso_total() {
    let h = app(|_| {});
    assert_eq!(h.state().t3.mode, "create");
    assert_eq!(h.state().access, "full");
    assert!(h.state().edit);
    assert_eq!(h.state().t3.effort, "medium");
}

/// v0.2.7: "Várias IAs" abre UMA conversa com as IAs marcadas como participantes (antes: uma conversa por agente, em
/// grupo, e as abas). O pedido vai para a primeira; a outra entra pela cadeia de passagens. Os executáveis não
/// existem: o turno falha sem rodar nada de verdade.
#[test]
fn perguntar_a_varias_ias_cria_uma_conversa_com_todas_as_ias_como_participantes() {
    let fake = |label: &str| crate::harness::Harness {
        label: label.into(),
        delivery: crate::harness::Delivery::Cli { exe: std::env::temp_dir().join("rizoma-nao-existe.exe"), style: crate::harness::Style::Claude },
    };
    let mut h = app(|app| {
        app.harnesses = vec![fake("Agente A"), fake("Agente B")];
        app.target = Some(Target::Cli { label: "Agente A".into() });
        app.t3.varias = vec!["Agente A".into(), "Agente B".into()];
        app.composer = "Explique o projeto".into();
    });
    h.run_steps(2);
    let names: Vec<String> = h.state().harnesses.iter().map(|x| x.label.clone()).collect();
    // v0.2.2: o chip do vídeo diz "Várias IAs · 2" (antes "2 IAs").
    assert!(h.query_by_label("Várias IAs · 2").is_some(), "botão não achado; harnesses={names:?} current={:?}", h.state().current);
    h.get_by_label("Enviar").click();
    h.run_steps(6);
    let threads = &h.state().threads;
    assert_eq!(threads.len(), 1, "uma conversa só, com as duas IAs");
    assert_eq!(threads[0].participants, ["Agente A", "Agente B"]);
    assert!(threads[0].group.is_empty(), "não é mais um grupo de conversas separadas");
    assert_eq!(threads[0].participantes(), ["Agente A", "Agente B"]);
    assert_eq!(threads[0].target.label(), "Agente A", "o pedido vai para a primeira IA");
    assert!(threads[0].messages.first().is_some_and(|m| m.text.contains("Explique o projeto")));
    assert_eq!(threads[0].messages.iter().filter(|m| m.role == crate::threads::Role::User).count(), 1);
    assert!(threads[0].messages.iter().any(|m| m.role == crate::threads::Role::Agent && m.author == "Agente A"), "a fala leva o autor");
    assert!(h.state().t3.varias.is_empty(), "a escolha vale só para este pedido");
    assert_eq!(h.state().current.as_deref(), Some(h.state().threads[0].id.as_str()), "a conversa abre");
}

/// P3 (t3code): "Editar" num pedido anterior põe o texto no compositor; ao enviar, a conversa volta para antes dele
/// (as respostas seguintes saem) e o pedido editado vai como mensagem nova. O agente é falso: nada roda de verdade.
#[test]
fn editar_um_pedido_anterior_refaz_a_conversa_dali() {
    let raw = serde_json::json!({
        "id": "t-edit", "title": "Editar", "project": "rizoma", "target": {"kind": "cli", "label": "Agente falso"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "primeiro pedido", "ok": true},
            {"role": "agent", "text": "resposta um", "ok": true},
            {"role": "user", "text": "segundo pedido", "ok": true},
            {"role": "agent", "text": "resposta dois", "ok": true},
        ],
    });
    let mut h = app(|app| {
        app.harnesses = vec![crate::harness::Harness {
            label: "Agente falso".into(),
            delivery: crate::harness::Delivery::Cli { exe: std::env::temp_dir().join("rizoma-nao-existe.exe"), style: crate::harness::Style::Claude },
        }];
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-edit");
    });
    h.run_steps(2);
    let edits: Vec<_> = h.get_all_by_label("Editar este pedido").map(|n| n.rect()).collect();
    assert_eq!(edits.len(), 2, "um Editar por pedido");
    let second = edits.iter().max_by(|a, b| a.top().total_cmp(&b.top())).unwrap().center();
    h.input_mut().events.push(egui::Event::PointerMoved(second));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos: second, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(h.state().composer, "segundo pedido");
    h.get_by_label_contains("Editando o pedido 3");
    h.state_mut().composer = "segundo pedido, agora melhor".into();
    h.run_steps(1);
    h.get_by_label("Enviar").click();
    h.run_steps(4);
    let texts: Vec<String> = h.state().threads[0].messages.iter().map(|m| m.text.clone()).collect();
    assert!(!texts.iter().any(|t| t == "resposta dois" || t == "segundo pedido"), "o que vinha depois saiu: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("resposta um")), "o que vinha antes ficou: {texts:?}");
    assert!(texts.iter().any(|t| t.contains("segundo pedido, agora melhor")), "o pedido editado foi enviado: {texts:?}");
    assert!(h.state().t3.editing.is_none());
}

/// X3 (T3 question-attachments): a pergunta do agente aparece com as opções, só pergunta de resposta livre oferece
/// anexos, e a resposta só pode ser enviada depois de respondida.
#[test]
fn pergunta_do_agente_oferece_anexos_so_quando_aceita_resposta_livre() {
    let mut h = app(|app| {
        let mut t = thread_in("", "Conversa com pergunta");
        let perguntas = serde_json::json!([
            {"id": "q1", "header": "Banco", "question": "Qual banco usar?", "options": [{"label": "SQLite", "description": "local"}]},
            {"id": "q2", "header": "Modo", "question": "Qual modo?", "options": [{"label": "Rápido"}], "allow_custom_answer": false}
        ]);
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Preciso saber:".into(), ok: Some(true), questions: serde_json::from_value(perguntas).unwrap(), ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    h.get_by_label("Qual banco usar?");
    assert!(h.query_by_label("Anexar arquivos").is_some(), "pergunta de resposta livre oferece anexos");
    assert!(h.query_by_label_contains("Enviar respostas").is_some());
    h.get_by_label_contains("SQLite").click();
    h.run_steps(3);
    h.get_by_label("Próxima").click();
    h.run_steps(3);
    h.get_by_label("Qual modo?");
    assert!(h.query_by_label("Anexar arquivos").is_none(), "pergunta só de opções não oferece anexos");
}

/// P5 (t3code, timeline virtualizada): uma conversa longa desenhava todas as mensagens (e copiava a thread inteira)
/// a cada quadro. Agora só as perto da área visível são desenhadas, e a última continua na tela.
#[test]
fn conversa_longa_so_desenha_o_que_esta_perto_da_tela() {
    let messages: Vec<serde_json::Value> = (0..300)
        .map(|i| {
            let role = if i % 2 == 0 { "user" } else { "agent" };
            serde_json::json!({"role": role, "text": format!("mensagem {i}: {}", "texto comprido ".repeat(20)), "ok": true})
        })
        .collect();
    let raw = serde_json::json!({
        "id": "t-longa", "title": "Longa", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": messages,
    });
    let mut h = app(|app| {
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-longa");
    });
    h.run_steps(20);
    let drawn = h.state().t3.drawn;
    assert!(drawn < 60, "desenhou {drawn} de 300 mensagens num quadro");
    assert!(h.query_by_label_contains("mensagem 299:").is_some(), "a última mensagem continua visível");
}

/// P6: o painel de diff lia o diff guardado (`parse_unified`), o total e a árvore na thread da janela a cada quadro.
/// Agora lê em segundo plano, uma vez por versão; o painel mostra os arquivos e o total quando a leitura chega.
#[test]
fn painel_de_diff_le_o_diff_guardado_em_segundo_plano() {
    let diff = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,1 +1,2 @@\n linha\n+nova\n";
    let raw = serde_json::json!({
        "id": "t-diff", "title": "Diff", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "edite", "ok": true},
            {"role": "agent", "text": "feito", "ok": true, "diff": diff},
        ],
    });
    let mut h = app(|app| {
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-diff");
        app.t3.diff_open = true;
    });
    // v0.2.2: o arquivo aparece na árvore e na aba do cartão do diff (desenho do vídeo); basta achar um.
    until(&mut h, "o arquivo do diff no painel", |h| h.query_all_by_label_contains("a.rs").next().is_some() && h.state().t3.diff_total().additions == 1);
}

#[test]
fn seletor_de_projeto_da_conversa_nova_tem_adicionar_projeto() {
    let mut h = app(|app| {
        app.project = "rizoma".into();
    });
    h.get_by_role_and_label(egui::accesskit::Role::Button, "rizoma").click();
    h.run_steps(4);
    assert!(h.query_by_label("Configurar este projeto…").is_some(), "o seletor abriu");
    assert!(h.query_by_label("Adicionar projeto…").is_some(), "o seletor oferece Adicionar projeto…");
}

#[test]
fn conversa_com_varios_pedidos_nao_tem_barra_de_turno_anterior_e_proximo() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        let mut t = thread_in(&cwd, "Conversa longa");
        for texto in ["resposta um", "segundo pedido", "resposta dois"] {
            let role = if texto.starts_with("resposta") { crate::threads::Role::Agent } else { crate::threads::Role::User };
            t.messages.push(crate::threads::Message { role, text: texto.into(), ok: Some(true), ..Default::default() });
        }
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    h.run_steps(4);
    assert!(h.query_by_label("pedido de teste").is_some() || h.query_by_label("segundo pedido").is_some(), "a conversa está na tela");
    assert!(h.query_by_label("Turno anterior").is_none(), "a barra flutuante de turnos saiu");
    assert!(h.query_by_label("Próximo turno").is_none(), "a barra flutuante de turnos saiu");
}
