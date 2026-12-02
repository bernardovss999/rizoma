// Bug: "Várias IAs" com o t3.json em leitura apagava a escolha, o anexo só ia para a primeira IA e um /comando gastava a escolha.
use super::*;

fn varias(texto: &str) -> Harness<'static, Desktop> {
    let texto = texto.to_owned();
    app(move |app| {
        app.harnesses = vec![cli_falso("Claude Code"), cli_falso("Codex CLI")];
        app.target = Some(Target::Cli { label: "Claude Code".into() });
        app.t3.varias = vec!["Claude Code".into(), "Codex CLI".into()];
        app.t3.mode = "talk".into();
        app.access = "read".into();
        app.composer = texto;
    })
}

#[test]
fn leitura_do_t3_json_pendente_nao_apaga_a_escolha() {
    let mut h = varias("Explique o projeto");
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let (cwd, worktree) = (app.cwd.clone(), app.t3.new_worktree);
    app.cb.bg.t3_json.abrir(&cwd, worktree);
    assert!(app.send_many(&ctx));
    assert!(app.threads.is_empty());
    assert_eq!(app.t3.varias.len(), 2, "a escolha das IAs sumiu enquanto o t3.json era lido");
    assert!(app.cb.bg.t3_json.enviar_ao_concluir);
}

// v0.2.7: as IAs dividem UMA conversa. O anexo vai na mensagem da pessoa (primeira IA) e fica guardado na cadeia, de onde
// a passagem o entrega às outras: todas as IAs continuam recebendo o mesmo anexo.
#[test]
fn anexo_vai_para_todas_as_ias() {
    let mut h = varias("Explique o anexo");
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.comp.arquivos.push(crate::anexos::Anexo {
        id: "a1".into(),
        nome: "nota.txt".into(),
        mime: "text/plain".into(),
        bytes: 3,
        caminho: std::env::temp_dir().join("rizoma-nota-de-teste.txt").to_string_lossy().into_owned(),
        classe: crate::anexos::classificar("nota.txt", "text/plain"),
    });
    assert!(app.send_many(&ctx));
    assert_eq!(app.threads.len(), 1, "uma conversa só");
    assert_eq!(app.threads[0].participants, ["Claude Code", "Codex CLI"]);
    let pedido = &app.threads[0].messages.iter().find(|m| m.role == crate::threads::Role::User).unwrap().text;
    assert!(pedido.contains("nota.txt"), "a mensagem ficou sem o anexo: {pedido}");
    let cadeia = app.t3.cadeias.get(&app.threads[0].id).expect("a cadeia guarda o pedido para as outras IAs");
    assert!(cadeia.pedido.contains("nota.txt"), "a outra IA ficaria sem o anexo: {}", cadeia.pedido);
}

#[test]
fn comando_de_barra_nao_gasta_a_escolha() {
    let mut h = varias("/planejar");
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    assert!(app.send_many(&ctx));
    assert!(app.threads.is_empty() && app.composer.is_empty());
    assert_eq!(app.t3.mode, "plan");
    assert_eq!(app.t3.varias.len(), 2, "o comando gastou a escolha das IAs");
}
