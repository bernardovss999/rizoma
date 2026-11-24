// Reagir ao PR e aos comentários (pílulas que alternam, seletor, volta atrás se o GitHub recusar) e resolver conversas de revisão (T3 PullRequestReactions/ResolveThreadButton).
use crate::contratos::reacoes_pr::{ConteudoReacao, ReacaoPr};
use crate::desktop::paineis::{EstadoPr, desenhar_pr};
use crate::desktop::pr_graphql::{Conversa, Vivo, args_consulta, args_reagir, comandos_gravados, ler_vivo, responder_com, semear};
use crate::t3::paineis::pr_detalhe::{Aba, Detalhe, Evento, TipoEvento};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const RESPOSTA: &str = r#"{"data":{"repository":{"pullRequest":{"id":"PR_kw1",
 "reactionGroups":[{"content":"HEART","viewerHasReacted":true,"reactors":{"totalCount":2,"nodes":[{"login":"ana"}]}},
                   {"content":"THUMBS_UP","viewerHasReacted":false,"reactors":{"totalCount":1,"nodes":[{"login":"bia"}]}},
                   {"content":"EYES","viewerHasReacted":false,"reactors":{"totalCount":0,"nodes":[]}}],
 "comments":{"nodes":[{"id":"IC_9","author":{"login":"ana"},"createdAt":"2026-11-03T10:00:00Z","reactionGroups":[]}]},
 "reviewThreads":{"nodes":[{"id":"PRRT_1","isResolved":false,"viewerCanResolve":true,"viewerCanUnresolve":false,"path":"src/a.rs","line":4,
   "comments":{"nodes":[{"author":{"login":"bia"},"body":"Troque isto\nporque sim"}]}}]}}}}}"#;

#[test]
fn le_a_consulta_do_github_na_ordem_do_seletor() {
    let v = ler_vivo(RESPOSTA).unwrap();
    assert_eq!(v.pr_id, "PR_kw1");
    assert_eq!(v.pr.len(), 2, "contagem zero não vira pílula");
    assert_eq!(v.pr[0], ReacaoPr { content: ConteudoReacao::ThumbsUp, count: 1, actors: vec!["bia".into()], viewer_has_reacted: false }, "joinha vem antes do coração");
    assert!(v.pr[1].viewer_has_reacted);
    assert_eq!(v.comentarios["ana|2026-11-03T10:00:00Z"].0, "IC_9");
    assert_eq!(v.conversas, vec![Conversa { id: "PRRT_1".into(), resolvida: false, pode_resolver: true, pode_reabrir: false, caminho: "src/a.rs".into(), linha: Some(4), autor: "bia".into(), texto: "Troque isto\nporque sim".into() }]);
    assert_eq!(ler_vivo(r#"{"errors":[{"message":"Bad credentials"}]}"#), Err("Bad credentials".into()));
    assert!(args_consulta(7).iter().any(|a| a == "owner={owner}") && args_consulta(7).iter().any(|a| a == "n=7"));
    let a = args_reagir("IC_9", ConteudoReacao::Rocket, false);
    assert!(a[3].contains("removeReaction") && a.contains(&"id=IC_9".to_owned()) && a.contains(&"c=ROCKET".to_owned()));
}

fn ultimo(h: &Harness<'static>) -> String {
    comandos_gravados(&h.ctx).last().map(|c| c.join(" ")).unwrap_or_default()
}

#[test]
fn pilulas_alternam_a_reacao_e_conversa_resolve_pelo_botao() {
    let cwd = std::env::temp_dir().join(format!("rz-pr-reacoes-{}", std::process::id())).to_string_lossy().into_owned();
    let estado = Arc::new(Mutex::new(EstadoPr { cwd: cwd.clone(), pedido: cwd.clone(), carregado_do_disco: true, ..Default::default() }));
    {
        let mut e = estado.lock().unwrap();
        e.selecionado = Some(3);
        e.detalhe_em = 1.0e9;
        e.gravar_comandos = Some(Vec::new());
        e.aba = Some(Aba::Resumo);
        e.detalhe = Some(Detalhe {
            numero: 3,
            titulo: "Três".into(),
            estado: "OPEN".into(),
            reacoes: vec![("👍".into(), 2)],
            eventos: vec![Evento { tipo: TipoEvento::Comentario, autor: "ana".into(), texto: "oi".into(), data: "2026-11-03T10:00:00Z".into(), reacoes: vec![("❤️".into(), 1)] }],
            ..Default::default()
        });
    }
    let vivo = Vivo {
        pr_id: "PR_1".into(),
        pr: vec![ReacaoPr { content: ConteudoReacao::ThumbsUp, count: 2, actors: vec![], viewer_has_reacted: false }],
        comentarios: HashMap::from([("ana|2026-11-03T10:00:00Z".to_owned(), ("IC_9".to_owned(), vec![ReacaoPr { content: ConteudoReacao::Heart, count: 1, actors: vec![], viewer_has_reacted: true }]))]),
        conversas: vec![Conversa { id: "PRRT_1".into(), pode_resolver: true, caminho: "src/a.rs".into(), linha: Some(4), autor: "bia".into(), texto: "Troque isto".into(), ..Default::default() }],
    };
    let (e2, c2) = (estado.clone(), cwd.clone());
    let mut h = Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            semear(ui.ctx(), &c2, 3, vivo.clone());
            return;
        }
        desenhar_pr(ui, &e2, &c2, false)
    });
    h.run();
    // Resumo: a pílula do PR acrescenta a sua reação na hora.
    h.get_by_label("joinha, 2").click();
    h.run();
    assert!(ultimo(&h).contains("addReaction") && ultimo(&h).contains("id=PR_1") && ultimo(&h).contains("c=THUMBS_UP"), "{}", ultimo(&h));
    assert!(h.query_by_label("joinha, 3").is_some());
    // Pelo seletor, uma reação nova.
    h.get_by_label("Adicionar uma reação").click();
    h.run();
    h.get_by_label("foguete").click();
    h.run();
    assert!(ultimo(&h).contains("c=ROCKET"));
    assert!(h.query_by_label("foguete, 1").is_some());
    // O GitHub recusa: a pílula volta e aparece o aviso.
    responder_com(&h.ctx, Err("403".into()));
    h.get_by_label("joinha, 3").click();
    h.run();
    assert!(ultimo(&h).contains("removeReaction"));
    assert!(h.query_by_label("joinha, 3").is_some(), "a troca recusada volta atrás");
    assert!(h.query_by_label("Não deu para salvar a reação.").is_some());
    h.get_by_label("Fechar aviso").click();
    h.run();
    // Linha do tempo: a reação do comentário sai e a conversa de revisão resolve.
    h.get_by_label("Linha do tempo").click();
    h.run();
    h.get_by_label("coração, 1").click();
    h.run();
    assert!(ultimo(&h).contains("removeReaction") && ultimo(&h).contains("id=IC_9") && ultimo(&h).contains("c=HEART"));
    assert!(h.query_by_label_contains("coração").is_none(), "contagem zero some");
    assert!(h.query_by_label("Conversas de revisão · 1 de 1 abertas").is_some());
    assert!(h.query_by_label("src/a.rs:4").is_some());
    h.get_by_label("Resolver").click();
    h.run();
    assert!(ultimo(&h).contains("resolveReviewThread") && ultimo(&h).contains("id=PRRT_1"), "{}", ultimo(&h));
    assert!(h.query_by_label("Resolvida").is_some());
    assert!(h.query_by_label("Conversas de revisão · 0 de 1 abertas").is_some());
    assert!(h.query_by_label("Resolver").is_none() && h.query_by_label("Reabrir").is_some());
}
