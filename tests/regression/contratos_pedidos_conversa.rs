// Pull requests ligados à conversa: identidade, cadeias, atual, selo, busca, modo e plano de ligação (porte de threadPullRequests.test.ts e threadPullRequestCompatibility.test.ts do T3).
use crate::contratos::pedidos_conversa::*;
use serde_json::json;

fn foto(state: &str, head: &str, base: &str) -> FotoPedido {
    FotoPedido {
        state: state.into(),
        title: "Change".into(),
        head_branch: head.into(),
        base_branch: base.into(),
        is_draft: false,
        updated_at: Some("2026-01-01T00:00:00.000Z".into()),
        synced_at: "2026-01-01T00:00:00.000Z".into(),
        ..Default::default()
    }
}

fn snap() -> FotoPedido {
    foto("open", "feature", "main")
}

fn link(number: u64) -> LinkPedidoConversa {
    LinkPedidoConversa {
        host: "github.com".into(),
        repository: "pingdotgg/t3code".into(),
        number,
        url: format!("https://github.com/pingdotgg/t3code/pull/{number}"),
        repository_web_url: None,
        source: "manual".into(),
        linked_at: format!("2026-01-01T00:00:{number:02}.000Z"),
        snapshot: None,
        stack: None,
        watch: None,
        ended_watch: None,
    }
}

fn com_foto(number: u64, f: FotoPedido) -> LinkPedidoConversa {
    LinkPedidoConversa { snapshot: Some(f), ..link(number) }
}

fn pilha(id: &str, camadas: &[(u64, &str)]) -> PilhaPedido {
    PilhaPedido {
        kind: "native".into(),
        id: id.into(),
        number: 1,
        url: "https://github.com/pingdotgg/t3code/stacks/1".into(),
        base: "main".into(),
        layers: camadas.iter().map(|(n, s)| CamadaPilha { number: *n, head_branch: format!("pr-{n}"), state: s.to_string() }).collect(),
    }
}

fn numeros(v: &[LinkPedidoConversa]) -> Vec<u64> {
    v.iter().map(|l| l.number).collect()
}

fn cadeias(links: &[LinkPedidoConversa]) -> Vec<(&'static str, Vec<u64>)> {
    pedidos_cliente().resolve_thread_pull_request_chains(links).into_iter().map(|c| (c.kind, numeros(&c.layers))).collect()
}

fn atual(links: &[LinkPedidoConversa]) -> PedidoAtual {
    pedidos_cliente().resolve_thread_current_pull_request(links).unwrap()
}

fn abertos(a: &PedidoAtual) -> Vec<u64> {
    match a {
        PedidoAtual::Stack { open, .. } => numeros(open),
        PedidoAtual::Single(_) => panic!("esperava pilha"),
    }
}

fn unico(a: &PedidoAtual) -> u64 {
    match a {
        PedidoAtual::Single(l) => l.number,
        PedidoAtual::Stack { .. } => panic!("esperava um só"),
    }
}

fn selo(links: &[LinkPedidoConversa]) -> Option<SeloPedido> {
    pedidos_cliente().resolve_thread_pull_request_badge(Some(links))
}

#[test]
fn recupera_a_porta_do_forgejo_de_url_antiga_e_separa_servidores() {
    let p = pedidos_cliente();
    let old = LinkPedidoConversa {
        host: "forge.example".into(),
        repository: "team/repo".into(),
        url: "http://forge.example:3000/team/repo/pulls/1".into(),
        ..link(1)
    };
    let mesmo = LinkPedidoConversa { host: "forge.example:3000".into(), ..old.clone() };
    assert!(p.thread_pull_request_keys_equal(&FonteChave::from(&old), &FonteChave::from(&mesmo)));
    let chave = ChavePedido { host: "forge.example:3000".into(), repository: "team/repo".into(), number: 1 };
    assert!(p.thread_pull_request_keys_equal(&FonteChave::from(&old), &FonteChave::from(&chave)));
    let outro = LinkPedidoConversa { url: "http://forge.example:4000/team/repo/pulls/1".into(), ..old.clone() };
    assert!(!p.thread_pull_request_keys_equal(&FonteChave::from(&old), &FonteChave::from(&outro)));
}

#[test]
fn recupera_a_chave_do_azure_pela_url_guardada() {
    let p = pedidos_cliente();
    let own = LinkPedidoConversa {
        host: "dev.azure.com".into(),
        repository: "org-a/project/_git/web".into(),
        url: "https://dev.azure.com/org-a/project/_git/web/pullrequest/7".into(),
        ..link(7)
    };
    assert_eq!(
        p.legacy_thread_pull_request_key("web", 7, &own.url, None),
        ChavePedido { host: "dev.azure.com".into(), repository: "org-a/project/_git/web".into(), number: 7 }
    );
    let vs = ChavePedido { host: "org-a.visualstudio.com".into(), repository: "DefaultCollection/project/_git/web".into(), number: 7 };
    assert!(p.thread_pull_request_keys_equal(&FonteChave::from(&own), &FonteChave::from(&vs)));
}

#[test]
fn chave_antiga_sem_url_reconhecida_usa_o_host_da_url_ou_unknown() {
    let p = pedidos_cliente();
    assert_eq!(
        p.legacy_thread_pull_request_key(" Team/Repo ", 3, "https://Example.org/x/3", None),
        ChavePedido { host: "example.org".into(), repository: "team/repo".into(), number: 3 }
    );
    assert_eq!(p.legacy_thread_pull_request_key("r", 3, "não é url", None).host, "unknown");
    assert_eq!(p.legacy_thread_pull_request_key("r", 3, "não é url", Some("  ")).host, "unknown");
}

#[test]
fn escolhe_o_mesmo_link_terminal_que_a_ordenacao_estavel_em_qualquer_ordem() {
    let datas = ["invalid", "1969-01-01T00:00:00.000Z", "2026-01-01T00:00:00.000Z"];
    for offset in 0..datas.len() {
        let links: Vec<_> = (0..12)
            .map(|i| {
                let mut f = foto("merged", "feature", "main");
                f.updated_at = Some(datas[(i + offset) % datas.len()].into());
                com_foto(i as u64 + 1, f)
            })
            .collect();
        let mut invertidos = links.clone();
        invertidos.sort_by(|a, b| b.number.cmp(&a.number));
        for entrada in [links.clone(), invertidos] {
            let mut esperado = entrada.clone();
            esperado.sort_by_key(|l| std::cmp::Reverse(thread_pull_request_updated_at_ms(l)));
            assert_eq!(atual(&entrada), PedidoAtual::Single(esperado[0].clone()));
        }
    }
}

#[test]
fn preserva_a_ordem_de_entrada_quando_as_datas_empatam() {
    let mut v = vec![link(3), link(1), link(2)];
    for l in &mut v {
        l.linked_at = "2026-01-01T00:00:00.000Z".into();
    }
    assert_eq!(abertos(&atual(&v)), vec![3, 1, 2]);
}

#[test]
fn empate_terminal_fica_com_o_primeiro_e_data_invalida_vale_zero() {
    let mut f1 = foto("merged", "feature", "main");
    f1.updated_at = Some("invalid".into());
    let first = com_foto(3, f1);
    let mut f2 = foto("closed", "feature", "main");
    f2.updated_at = Some("1970-01-01T00:00:00.000Z".into());
    let second = com_foto(1, f2);
    assert_eq!(atual(&[first.clone(), second.clone()]), PedidoAtual::Single(first.clone()));
    assert_eq!(atual(&[second.clone(), first]), PedidoAtual::Single(second));
}

#[test]
fn prefere_o_unico_aberto_aos_terminais() {
    let v = [com_foto(1, foto("merged", "feature", "main")), com_foto(2, snap()), com_foto(3, foto("closed", "feature", "main"))];
    assert_eq!(unico(&atual(&v)), 2);
}

#[test]
fn varios_abertos_viram_pilha_com_a_camada_mais_alta_no_topo() {
    let s = pilha("s1", &[(10, "open"), (11, "open")]);
    let v = [
        LinkPedidoConversa { stack: Some(s.clone()), ..com_foto(11, snap()) },
        LinkPedidoConversa { stack: Some(s), ..com_foto(10, snap()) },
    ];
    let a = atual(&v);
    assert_eq!(abertos(&a), vec![11, 10]);
    assert_eq!(pedidos_cliente().resolve_thread_current_pull_request_link(&v).unwrap().number, 11);
}

#[test]
fn abertos_sem_pilha_ordenam_pelo_link_mais_recente() {
    let a = atual(&[link(1), link(2)]);
    match a {
        PedidoAtual::Stack { top, .. } => assert_eq!(top.number, 2),
        _ => panic!(),
    }
}

#[test]
fn encadeia_base_e_cabeca_no_repositorio_de_baixo_para_cima() {
    let v = [
        com_foto(3, foto("open", "c", "b")),
        com_foto(1, foto("open", "a", "main")),
        com_foto(2, foto("open", "b", "a")),
        com_foto(9, foto("open", "solo", "main")),
    ];
    assert_eq!(cadeias(&v), vec![("derived", vec![1, 2, 3]), ("derived", vec![9])]);
}

#[test]
fn irmaos_ficam_sob_o_mesmo_pai_com_profundidades() {
    let v = vec![
        com_foto(3, foto("open", "c", "a")),
        com_foto(5, foto("open", "p", "main")),
        com_foto(6, foto("open", "q", "p")),
        com_foto(1, foto("open", "a", "p")),
        com_foto(2, foto("open", "b", "a")),
        com_foto(9, foto("open", "solo", "main")),
    ];
    let c = pedidos_cliente().resolve_thread_pull_request_chains(&v);
    let r: Vec<(Vec<u64>, Vec<usize>)> = c.iter().map(|c| (numeros(&c.layers), c.depths.clone())).collect();
    assert_eq!(r, vec![(vec![5, 6, 1, 3, 2], vec![0, 1, 1, 2, 2]), (vec![9], vec![0])]);
    assert_eq!(selo(&v[..5]), Some(SeloPedido::Stack { layers: 5, state: "open" }));
}

#[test]
fn aponta_a_camada_mais_alta_de_uma_pilha_ramificada() {
    let ramificada = |s: &str| {
        vec![
            com_foto(1, foto(s, "a", "main")),
            com_foto(2, foto(s, "b", "a")),
            com_foto(3, foto(s, "c", "b")),
            com_foto(4, foto(s, "d", "a")),
        ]
    };
    assert_eq!(abertos(&atual(&ramificada("open"))), vec![3, 4, 2, 1]);
    assert_eq!(unico(&atual(&ramificada("merged"))), 3);
}

#[test]
fn usa_a_foto_nativa_mais_completa_para_a_ordem_e_o_atual() {
    let v: Vec<_> = [18u64, 20, 83, 84]
        .iter()
        .map(|&n| {
            let camadas: Vec<u64> = if n < 83 { vec![79, 37, 38, 39, 76, 18, 20] } else { vec![79, 37, 38, 39, 76, 18, 20, 83, 84] };
            let pares: Vec<(u64, &str)> = camadas.iter().map(|&c| (c, "open")).collect();
            LinkPedidoConversa { linked_at: "2026-01-01T00:00:00.000Z".into(), stack: Some(pilha("80", &pares)), ..com_foto(n, snap()) }
        })
        .collect();
    assert_eq!(cadeias(&v), vec![("native", vec![18, 20, 83, 84])]);
    assert_eq!(abertos(&atual(&v)), vec![84, 83, 20, 18]);
}

#[test]
fn foto_parcial_mais_longa_e_mais_antiga_e_membros_faltantes_na_ordem_guardada() {
    let fotos: [&[u64]; 4] = [&[3, 2], &[9, 2, 3], &[9, 3, 2], &[9, 3, 2]];
    let v: Vec<_> = fotos
        .iter()
        .enumerate()
        .map(|(i, ns)| {
            let pares: Vec<(u64, &str)> = ns.iter().map(|&n| (n, "open")).collect();
            LinkPedidoConversa { stack: Some(pilha("s1", &pares)), ..link(i as u64 + 1) }
        })
        .collect();
    assert_eq!(cadeias(&v), vec![("native", vec![2, 3, 1, 4])]);
}

#[test]
fn usa_a_ordem_da_pilha_nativa_quando_o_host_tem() {
    let s = pilha("s1", &[(5, "merged"), (6, "open")]);
    let v = [
        LinkPedidoConversa { stack: Some(s.clone()), ..com_foto(6, foto("open", "b", "main")) },
        LinkPedidoConversa { stack: Some(s), ..com_foto(5, foto("merged", "a", "main")) },
        link(8),
    ];
    assert_eq!(cadeias(&v), vec![("native", vec![5, 6]), ("derived", vec![8])]);
}

#[test]
fn mira_o_topo_da_cadeia_derivada_apesar_da_base_mais_nova() {
    for estado in ["open", "merged", "closed"] {
        let mut fb = foto(estado, "base", "main");
        fb.updated_at = Some("2026-02-01T00:00:00.000Z".into());
        let bottom = com_foto(2, fb);
        let top = com_foto(1, foto(estado, "top", "base"));
        let a = atual(&[bottom.clone(), top.clone()]);
        if estado == "open" {
            assert_eq!(a, PedidoAtual::Stack { open: vec![top.clone(), bottom.clone()], top: top.clone() });
        } else {
            assert_eq!(unico(&a), 1);
        }
        let st: &str = estado;
        assert_eq!(selo(&[bottom, top]), Some(SeloPedido::Stack { layers: 2, state: match st { "open" => "open", "merged" => "merged", _ => "closed" } }));
    }
}

#[test]
fn mantem_o_topo_nativo_depois_de_concluida_e_sem_foto_conta_como_aberto() {
    let s = PilhaPedido {
        id: "native-1".into(),
        layers: vec![
            CamadaPilha { number: 2, head_branch: "base".into(), state: "merged".into() },
            CamadaPilha { number: 1, head_branch: "top".into(), state: "merged".into() },
        ],
        ..pilha("x", &[])
    };
    let mut fb = foto("merged", "feature", "main");
    fb.updated_at = Some("2026-02-01T00:00:00.000Z".into());
    let bottom = LinkPedidoConversa { stack: Some(s.clone()), ..com_foto(2, fb) };
    let top = LinkPedidoConversa { stack: Some(s), ..com_foto(1, foto("merged", "feature", "main")) };
    assert_eq!(unico(&atual(&[bottom.clone(), top.clone()])), 1);
    let sem_foto = LinkPedidoConversa { snapshot: None, ..top };
    assert_eq!(selo(&[bottom, sem_foto]), Some(SeloPedido::Stack { layers: 2, state: "open" }));
}

#[test]
fn estado_agregado_e_trabalho_sem_relacao_nao_e_pilha() {
    let bottom = com_foto(1, foto("merged", "base", "main"));
    let top = com_foto(2, foto("closed", "feature", "base"));
    assert_eq!(selo(&[bottom.clone(), top.clone()]), Some(SeloPedido::Stack { layers: 2, state: "closed" }));
    assert_eq!(selo(&[bottom, top, link(3)]), Some(SeloPedido::PullRequest { others: 2, state: "open" }));
    assert_eq!(selo(&[LinkPedidoConversa { source: "stack-dismissed".into(), ..link(3) }]), None);
    assert_eq!(pedidos_cliente().resolve_thread_pull_request_badge(None), None);
    let mut rascunho = snap();
    rascunho.is_draft = true;
    assert_eq!(selo(&[com_foto(4, rascunho)]), Some(SeloPedido::PullRequest { others: 0, state: "draft" }));
}

#[test]
fn ramo_diferencia_caixa_mas_repositorio_nao() {
    let bottom = LinkPedidoConversa { repository: "PingDotGG/T3code".into(), ..com_foto(1, foto("open", "Base", "main")) };
    let top = com_foto(2, foto("open", "top", "base"));
    assert_eq!(pedidos_cliente().resolve_thread_pull_request_chains(&[bottom.clone(), top]).len(), 2);
    let top2 = com_foto(2, foto("open", "top", "Base"));
    let c = pedidos_cliente().resolve_thread_pull_request_chains(&[bottom.clone(), top2.clone()]);
    assert_eq!(c[0].layers, vec![bottom, top2]);
}

#[test]
fn ciclo_fica_solto_sem_ordem_adivinhada() {
    let v = [com_foto(1, foto("open", "a", "b")), com_foto(2, foto("open", "b", "a"))];
    assert_eq!(cadeias(&v), vec![("derived", vec![1]), ("derived", vec![2])]);
    match atual(&v) {
        PedidoAtual::Stack { top, .. } => assert_eq!(top.number, 2),
        _ => panic!(),
    }
    assert_eq!(selo(&v), Some(SeloPedido::PullRequest { others: 1, state: "open" }));
}

#[test]
fn mesma_identidade_aparece_uma_vez() {
    let v = [com_foto(1, foto("open", "a", "main")), com_foto(1, foto("open", "b", "a")), com_foto(1, foto("open", "c", "main"))];
    let c = pedidos_cliente().resolve_thread_pull_request_chains(&v);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].layers, vec![v[0].clone()]);
}

#[test]
fn cabeca_reusada_nao_adivinha_pai() {
    let v = [com_foto(1, foto("merged", "reused", "main")), com_foto(2, foto("open", "reused", "main")), com_foto(3, foto("open", "top", "reused"))];
    assert_eq!(cadeias(&v), vec![("derived", vec![1]), ("derived", vec![2]), ("derived", vec![3])]);
}

#[test]
fn busca_inclui_concluidos_e_sem_foto_mas_nao_os_dispensados() {
    let mut f = foto("merged", "feature", "main");
    f.title = "Fix login".into();
    let termos = thread_pull_request_search_terms(&PedidosDaConversa {
        pull_requests: Some(vec![com_foto(12, f), link(34), LinkPedidoConversa { source: "stack-dismissed".into(), ..link(56) }]),
        ..Default::default()
    });
    for t in ["#12", "pingdotgg/t3code#12", "https://github.com/pingdotgg/t3code/pull/12", "Fix login", "#34"] {
        assert!(termos.contains(&t.to_string()), "{t}");
    }
    assert!(!termos.join(" ").contains("56"));
}

#[test]
fn busca_usa_a_projecao_antiga_quando_a_lista_vem_vazia() {
    let antigo = PedidoLigadoLegado {
        project_id: "project".into(),
        repository: "pingdotgg/t3code".into(),
        number: 12,
        url: "https://github.com/pingdotgg/t3code/pull/12".into(),
    };
    let t = thread_pull_request_search_terms(&PedidosDaConversa { pull_requests: Some(vec![]), linked_pull_request: Some(antigo.clone()), ..Default::default() });
    assert!(t.contains(&"#12".to_string()));
    let t = thread_pull_request_search_terms(&PedidosDaConversa { pull_requests: Some(vec![link(34)]), linked_pull_request: Some(antigo), ..Default::default() });
    assert!(!t.contains(&"#12".to_string()));
}

#[test]
fn so_os_tres_mais_novos_casam_pelo_titulo() {
    let v: Vec<_> = (1..=5)
        .map(|n| {
            let mut f = snap();
            f.title = format!("T{n}");
            f.updated_at = Some(format!("2026-01-0{n}T00:00:00.000Z"));
            com_foto(n, f)
        })
        .collect();
    let b = thread_search_pull_requests(&PedidosDaConversa { pull_requests: Some(v), ..Default::default() });
    let titulos: Vec<Option<String>> = b.iter().map(|p| p.title.clone()).collect();
    assert_eq!(titulos, vec![Some("T5".into()), Some("T4".into()), Some("T3".into()), None, None]);
}

#[test]
fn lista_antiga_vira_link_manual_e_atualizacao_troca_pela_identidade() {
    let p = pedidos_cliente();
    let antigo = PedidoLigadoLegado { project_id: "p".into(), repository: "PingDotGG/T3code".into(), number: 7, url: "https://github.com/pingdotgg/t3code/pull/7".into() };
    let v = p.thread_pull_requests_of(None, Some(&antigo));
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].host.as_str(), v[0].repository.as_str(), v[0].source.as_str()), ("github.com", "pingdotgg/t3code", "manual"));
    assert_eq!(v[0].linked_at, "1970-01-01T00:00:00.000Z");
    assert!(p.thread_pull_requests_of(Some(&[]), Some(&antigo)).is_empty());
    let novo = com_foto(7, snap());
    let r = p.apply_thread_pull_request_link_update(None, Some(&antigo), &novo);
    assert_eq!(r, vec![novo.clone()]);
    let r = p.apply_thread_pull_request_link_update(Some(&[link(1), link(7)]), None, &novo);
    assert_eq!(r, vec![link(1), novo]);
}

#[test]
fn linhas_da_lista_por_cadeia_mais_recente() {
    let p = pedidos_cliente();
    let mut velho = foto("open", "solo", "main");
    velho.updated_at = Some("2025-01-01T00:00:00.000Z".into());
    let v = [com_foto(9, velho), com_foto(1, foto("open", "a", "main")), com_foto(2, foto("open", "b", "a"))];
    let linhas = pull_request_list_lines(&p.resolve_thread_pull_request_chains(&v));
    let r: Vec<(u64, usize, String, Option<(&str, usize)>)> = linhas.iter().map(|l| (l.link.number, l.depth, l.chain_key.clone(), l.stack)).collect();
    assert_eq!(
        r,
        vec![
            (1, 0, "github.com/pingdotgg/t3code#1".into(), Some(("derived", 2))),
            (2, 1, "github.com/pingdotgg/t3code#1".into(), None),
            (9, 0, "github.com/pingdotgg/t3code#9".into(), None),
        ]
    );
}

#[test]
fn contrato_decodifica_e_valida_como_o_schema() {
    let l = decodificar_link(&json!({
        "host": "github.com", "repository": "a/b", "number": 3, "url": "https://github.com/a/b/pull/3",
        "source": "agent", "linkedAt": "2026-01-01T00:00:00.000Z",
        "snapshot": {"state": "open", "title": "X", "headBranch": "h", "baseBranch": "main", "isDraft": false, "updatedAt": null, "syncedAt": "2026-01-01T00:00:00.000Z"},
        "stack": null,
        "watch": {"startedAt": "2026-01-01T00:00:00.000Z", "headSha": null, "failedChecks": [], "passed": false, "remarksThrough": "2026-01-01T00:00:00.000Z", "remarkIds": [], "conflicting": false, "wakes": 0, "until": "merged"}
    }))
    .unwrap();
    assert_eq!(l.watch.as_ref().unwrap().passed_checks, Vec::<String>::new());
    let volta = serde_json::to_value(&l).unwrap();
    assert_eq!(volta["watch"]["passedChecks"], json!([]));
    assert_eq!(volta["snapshot"]["headBranch"], json!("h"));
    let ruim = |campo: &str, valor: serde_json::Value| {
        let mut v = serde_json::to_value(&l).unwrap();
        v[campo] = valor;
        decodificar_link(&v).is_err()
    };
    assert!(ruim("source", json!("outra")));
    assert!(ruim("number", json!(0)));
    assert!(ruim("host", json!(" github.com")));
    assert!(ruim("linkedAt", json!("ontem")));
    assert!(ruim("stack", json!({"kind": "derived", "id": "1", "number": 1, "url": "u", "base": "main", "layers": []})));
}

const CAP: bool = true;

#[test]
fn preserva_a_porta_do_forgejo_ao_ligar_e_desligar() {
    for ligar in [true, false] {
        let r = ChavePedido { host: "forge.example".into(), repository: "team/repo".into(), number: 7 };
        let m = pedidos_cliente().plan_thread_pull_request_mutation(CAP, "thread", &r, "http://forge.example:3000/team/repo/pulls/7", ligar).unwrap();
        let key = match m {
            MutacaoPedido::Ligar { key, .. } | MutacaoPedido::Desligar { key, .. } => key,
        };
        assert_eq!((key.host.as_str(), key.number), ("forge.example:3000", 7));
    }
}

#[test]
fn nao_despacha_antes_da_configuracao_carregar_e_planeja_ligar_e_desligar() {
    let p = pedidos_cliente();
    let r = ChavePedido { host: "github.example".into(), repository: "team/repo".into(), number: 7 };
    let url = "https://github.example/team/repo/pull/7";
    assert_eq!(thread_pull_request_link_mode(false), "unsupported");
    assert_eq!(p.plan_thread_pull_request_mutation(false, "thread", &r, url, true), None);
    assert_eq!(
        p.plan_thread_pull_request_mutation(CAP, "thread", &r, url, true),
        Some(MutacaoPedido::Ligar { thread_id: "thread".into(), key: r.clone(), url: url.into(), source: "manual" })
    );
    assert_eq!(p.plan_thread_pull_request_mutation(CAP, "thread", &r, url, false), Some(MutacaoPedido::Desligar { thread_id: "thread".into(), key: r }));
}

#[test]
fn so_oferece_vigia_onde_o_servidor_aceita() {
    assert!(can_start_thread_pull_request_watch(None, None, None, None));
    assert!(can_start_thread_pull_request_watch(None, None, Some("active"), None));
    assert!(!can_start_thread_pull_request_watch(None, None, Some("settled"), None));
    assert!(!can_start_thread_pull_request_watch(None, Some("2026-01-01T00:00:00Z"), None, None));
    assert!(!can_start_thread_pull_request_watch(Some("2026-01-01T00:00:00Z"), None, None, None));
    assert!(!can_start_thread_pull_request_watch(None, None, None, Some("subagent")));
}

#[test]
fn gancho_de_ligacao_pode_ligar_esta_ligado_e_muda_o_link() {
    let g = LigacaoPedidos { pedidos: pedidos_cliente(), environment_id: Some("env".into()), capacidades_carregadas: true };
    let url = "https://github.com/pingdotgg/t3code/pull/7";
    assert_eq!(g.mode(), "multiple");
    assert!(g.can_link(url));
    assert!(!g.can_link("https://example.org/nada"));
    let lista = [link(7)];
    assert!(g.is_linked(Some(&lista), url));
    assert!(g.is_linked(Some(&lista), "https://github.com/PingDotGG/T3code/pull/7"));
    assert!(!g.is_linked(Some(&[LinkPedidoConversa { source: "stack-dismissed".into(), ..link(7) }]), url));
    assert!(!g.is_linked(None, url));
    assert!(matches!(g.change_link("env", "t1", url, true), Ok(MutacaoPedido::Ligar { .. })));
    assert!(matches!(g.change_link("env", "t1", url, false), Ok(MutacaoPedido::Desligar { .. })));
    assert_eq!(g.change_link("outro", "t1", url, true), Err(ERRO_INDISPONIVEL.into()));
    assert_eq!(g.change_link("env", "t1", "https://example.org/nada", true), Err(ERRO_INDISPONIVEL.into()));

    let sem = LigacaoPedidos { capacidades_carregadas: false, ..g };
    assert_eq!(sem.mode(), "unsupported");
    assert!(!sem.can_link(url));
    assert!(!sem.is_linked(Some(&lista), url));
    assert_eq!(sem.change_link("env", "t1", url, true), Err(ERRO_INDISPONIVEL.into()));
    assert_eq!(sem.change_link("env", "t1", url, false), Err(ERRO_SEM_SUPORTE.into()));
}
