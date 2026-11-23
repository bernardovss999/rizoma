// Links de conversa t3-thread v1/v2 e hospedado: leitura, candidatos, palpite, formatação, troca só fora de código e reescrita com título (porte de threadLinks.test.ts).
use crate::contratos::links_conversa::*;

fn r(env: &str, thread: &str) -> ScopedThreadRef {
    ScopedThreadRef::new(env, thread)
}
fn v1(thread: &str) -> ThreadLink {
    ThreadLink::v1(thread)
}
fn v2(env: &str, thread: &str) -> ThreadLink {
    ThreadLink::v2(env, thread)
}
const LOCAL: &str = "local";

fn titles_in<'a>(map: &'a [(&'a str, &'a str, &'a str)]) -> impl Fn(&ScopedThreadRef) -> Option<String> + 'a {
    move |x: &ScopedThreadRef| map.iter().find(|(e, t, _)| *e == x.environment_id && *t == x.thread_id).map(|(_, _, v)| v.to_string())
}
fn none(_: &ScopedThreadRef) -> Option<String> {
    None
}
fn relabel(md: &str, title: impl Fn(&ScopedThreadRef) -> Option<String>) -> String {
    relabel_thread_links(md, LOCAL, title, &resolver_padrao)
}

#[test]
fn v1_nomeia_a_conversa_no_ambiente_da_mensagem_como_escrito_e_decodificado() {
    assert_eq!(thread_link_candidates(&v1("provider%3A1"), LOCAL), vec![r("local", "provider%3A1"), r("local", "provider:1")]);
}

#[test]
fn v1_abre_o_unico_candidato_em_outro_ambiente() {
    let destino = r("remote", "chat-1");
    assert_eq!(guess_thread_link_ref(&v1("chat-1"), &[r("local", "other-chat"), destino.clone()]), Some(destino));
}

#[test]
fn v2_so_abre_no_proprio_ambiente() {
    let la = v2("there", "a%3A1");
    assert_eq!(thread_link_candidates(&la, LOCAL), vec![r("there", "a%3A1"), r("there", "a:1")]);
    assert_eq!(guess_thread_link_ref(&la, &[r("elsewhere", "a%3A1"), r("elsewhere", "a:1")]), None);
}

#[test]
fn destino_ambiguo_ou_ausente_fica_sem_resolver() {
    let link = v1("provider%3A1");
    let literal = r("remote", "provider%3A1");
    let decoded = r("remote", "provider:1");
    assert_eq!(guess_thread_link_ref(&link, &[literal.clone(), r("other-remote", "provider%3A1"), decoded.clone()]), None);
    assert_eq!(guess_thread_link_ref(&link, &[decoded, r("other-remote", "provider:1")]), None);
    assert_eq!(guess_thread_link_ref(&link, &[r("remote", "other-chat")]), None);
}

#[test]
fn le_os_ids_como_escritos_com_escapes() {
    assert_eq!(parse_thread_link_href("t3-thread://v1/mcp:1234"), Some(v1("mcp:1234")));
    assert_eq!(parse_thread_link_href("t3-thread://v1/thread:delegated-task:mcp%3A1"), Some(v1("thread:delegated-task:mcp%3A1")));
    assert_eq!(parse_thread_link_href("t3-thread://v2/env-1/thread:a/b%3A1"), Some(v2("env-1", "thread:a/b%3A1")));
}

#[test]
fn recusa_outros_links_e_id_vazio() {
    for bad in ["https://t3.codes", "t3-thread://v1/", "t3-thread://v1/ ", "t3-thread://v2/env-1", "t3-thread://v2/env-1/", "t3-thread://v2//chat-1"] {
        assert_eq!(parse_thread_link_href(bad), None, "{bad}");
    }
}

#[test]
fn resolve_id_decodificado_quando_o_escrito_nao_existe() {
    let t = [("local", "thread:project:1", "Decoded"), ("local", "provider%3A1", "Literal")];
    assert_eq!(
        relabel("[a](t3-thread://v1/thread%3Aproject%3A1) [b](t3-thread://v1/provider%3A1)", titles_in(&t)),
        "[Decoded](t3-thread://v1/thread:project:1) [Literal](t3-thread://v1/provider%3A1)"
    );
    let untitled = [("local", "a%3A1", ""), ("local", "a:1", "Other")];
    assert_eq!(relabel("[Kept](t3-thread://v1/a%3A1)", titles_in(&untitled)), "[Kept](t3-thread://v1/a%3A1)");
}

#[test]
fn v2_ganha_o_titulo_do_proprio_ambiente() {
    let t = [("local", "t1", "Here"), ("there", "t1", "There")];
    assert_eq!(
        relabel("<t3-thread://v2/there/t1> and [old](t3-thread://v2/local/t1)", titles_in(&t)),
        "[There](t3-thread://v2/there/t1) and [Here](t3-thread://v2/local/t1)"
    );
}

#[test]
fn destino_entre_angulos_e_o_link_rotulado() {
    let t = [("local", "t1", "Here"), ("there", "t1", "There")];
    assert_eq!(
        relabel("[old](<t3-thread://v2/there/t1>) and [older](<t3-thread://v2/local/t1>)", titles_in(&t)),
        "[There](t3-thread://v2/there/t1) and [Here](t3-thread://v2/local/t1)"
    );
    assert_eq!(relabel("[Kept label](<t3-thread://v2/local/t1>)", none), "Kept label");
    assert_eq!(thread_link_refs("[a](<t3-thread://v2/there/t2>)", LOCAL), vec![r("there", "t2")]);
    for thread_id in ["mcp:launch:qa(1)", "mcp:launch:qa)"] {
        let link = format_thread_link(&v2("there", thread_id), Some("Original"));
        assert_eq!(link, format!("[Original](<t3-thread://v2/there/{thread_id}>)"));
        assert_eq!(thread_link_refs(&link, LOCAL), vec![r("there", thread_id)]);
        assert_eq!(relabel(&link, |_| Some("Renamed".to_string())), format!("[Renamed](<t3-thread://v2/there/{thread_id}>)"));
        assert_eq!(relabel(&link, none), "Original");
    }
}

#[test]
fn v2_sem_resolver_vira_texto_nunca_o_link_cru() {
    assert_eq!(
        relabel("<t3-thread://v2/there/t1>, <t3-thread://v2/local/t1>, [Old title](t3-thread://v2/there/t1)", none),
        "Thread on another machine, Thread no longer available, Old title"
    );
    assert_eq!(relabel("[Old](t3-thread://v1/t1)", none), "[Old](t3-thread://v1/t1)");
    assert_eq!(relabel_thread_links("See <t3-thread://v1/gone>", LOCAL, none, &resolver_pt_br), "See Conversa não está mais disponível");
}

#[test]
fn links_em_codigo_ficam_como_escritos() {
    let md = [
        "Live [old](t3-thread://v1/t1), literal `[old](t3-thread://v1/t1)`.",
        "```md",
        "<t3-thread://v2/local/t1>",
        "```",
        "After <t3-thread://v2/local/t1>",
    ]
    .join("\n");
    let esperado = [
        "Live [New](t3-thread://v1/t1), literal `[old](t3-thread://v1/t1)`.",
        "```md",
        "<t3-thread://v2/local/t1>",
        "```",
        "After [New](t3-thread://v2/local/t1)",
    ]
    .join("\n");
    assert_eq!(relabel(&md, |_| Some("New".to_string())), esperado);
}

#[test]
fn lista_as_conversas_dos_links_fora_de_codigo() {
    assert_eq!(
        thread_link_refs("<t3-thread://v2/there/t1> [a](t3-thread://v1/t%3A2) `<t3-thread://v2/code/t3>`", LOCAL),
        vec![r("there", "t1"), r("local", "t%3A2"), r("local", "t:2")]
    );
    assert_eq!(thread_link_refs("<t3-thread://v2/local/t1> [a](t3-thread://v2/there/t2)", LOCAL), vec![r("local", "t1"), r("there", "t2")]);
}

#[test]
fn autolink_sem_titulo_abre_a_conversa_exata() {
    let link = format_thread_link(&v2("env-1", "thread:delegated-task:mcp%3A1"), None);
    assert_eq!(link, "<t3-thread://v2/env-1/thread:delegated-task:mcp%3A1>");
    assert_eq!(parse_thread_link_href(&link[1..link.len() - 1]), Some(v2("env-1", "thread:delegated-task:mcp%3A1")));
}

#[test]
fn rotulo_que_quebraria_o_link_e_limpo() {
    assert_eq!(format_thread_link(&v2("e", "t1"), Some("Fix [ci] \\ build")), "[Fix ci build](t3-thread://v2/e/t1)");
    assert_eq!(format_thread_link(&v2("e", "t1"), Some(" ] ")), "<t3-thread://v2/e/t1>");
}

#[test]
fn link_hospedado_escapa_e_le_de_volta() {
    let thread = r("env.1", "thread:delegated/mcp%3A1.");
    let link = hosted_thread_link(&thread, None);
    assert_eq!(link, "https://app.t3.codes/threads/env%2E1/thread%3Adelegated%2Fmcp%253A1%2E");
    assert_eq!(parse_thread_link_href(&link), Some(v2("env.1", "thread:delegated/mcp%3A1.")));
    assert!(hosted_thread_link(&thread, Some("https://preview.t3.codes/")).starts_with("https://preview.t3.codes/threads/"));
}

#[test]
fn hospedado_so_o_caminho_exato() {
    assert_eq!(parse_thread_link_href("https://app.t3.codes/threads/env-1/thread-1"), Some(v2("env-1", "thread-1")));
    for bad in [
        "https://app.t3.codes/threads/env-1/thread-1?prompt=go",
        "https://app.t3.codes/threads/env-1/thread-1/extra",
        "https://app.t3.codes/threads/env-1",
        "https://app.t3.codes/env-1/thread-1",
        "https://evil.test/threads/env-1/thread-1",
    ] {
        assert_eq!(parse_thread_link_href(bad), None, "{bad}");
    }
}

#[test]
fn link_copiado_rotulado_quando_ha_titulo() {
    assert_eq!(format_hosted_thread_link(&r("e", "t1"), "Fix [ci]", None), "[Fix ci](https://app.t3.codes/threads/e/t1)");
    assert_eq!(format_hosted_thread_link(&r("e", "t1"), " ", None), "https://app.t3.codes/threads/e/t1");
}

#[test]
fn hospedado_em_toda_forma_vira_v2() {
    let t = [("there", "t1", "There")];
    let md = [
        "See https://app.t3.codes/threads/there/t1.",
        "[old](https://app.t3.codes/threads/there/t1)",
        "<https://app.t3.codes/threads/there/t1>",
        "`https://app.t3.codes/threads/there/t1`",
        "https://app.t3.codes/threads/there/t1?prompt=go",
    ]
    .join("\n");
    let esperado = [
        "See [There](t3-thread://v2/there/t1).",
        "[There](t3-thread://v2/there/t1)",
        "[There](t3-thread://v2/there/t1)",
        "`https://app.t3.codes/threads/there/t1`",
        "https://app.t3.codes/threads/there/t1?prompt=go",
    ]
    .join("\n");
    assert_eq!(relabel(&md, titles_in(&t)), esperado);
    assert_eq!(relabel("https://app.t3.codes/threads/there/t1", none), "Thread on another machine");
    assert_eq!(thread_link_refs("Open https://app.t3.codes/threads/there/t%3A1", LOCAL), vec![r("there", "t:1")]);
}

#[test]
fn hospedado_dentro_de_outro_link_fica_como_escrito() {
    let hosted = "https://app.t3.codes/threads/there/t1";
    let rel = "[There](t3-thread://v2/there/t1)";
    let t = [("there", "t1", "There")];
    let casos: Vec<(String, Option<String>)> = vec![
        (format!("https://example.com/?next={hosted}"), None),
        (format!("[Example](https://example.com/?next={hosted})"), None),
        (format!("[ {hosted} ](https://example.com)"), None),
        (format!("[{hosted}](<https://example.com/a b> \"Title\")"), None),
        (format!("[a](https://example.com/x_(y)) {hosted}"), Some(format!("[a](https://example.com/x_(y)) {rel}"))),
        (format!("({hosted}) **{hosted}**"), Some(format!("({rel}) **{rel}**"))),
        (format!("[[[ [old]({hosted})"), Some(format!("[[[ {rel}"))),
        (format!("\\\\[old]({hosted})"), Some(format!("\\\\{rel}"))),
        (format!("\\\\\\\\[old]({hosted})"), Some(format!("\\\\\\\\{rel}"))),
        (format!("\\[old]({hosted})"), Some(format!("\\[old]({rel})"))),
        (format!("\\[ {hosted} ](https://example.com)"), Some(format!("\\[ {rel} ](https://example.com)"))),
        ("\\[old](t3-thread://v2/there/t1) \\<t3-thread://v2/there/t1>".to_string(), None),
    ];
    for (md, esperado) in casos {
        assert_eq!(relabel(&md, titles_in(&t)), esperado.clone().unwrap_or_else(|| md.clone()), "{md}");
        let refs = thread_link_refs(&md, LOCAL);
        if esperado.is_none() {
            assert!(refs.is_empty(), "{md}");
        } else {
            assert_eq!(refs, vec![r("there", "t1")], "{md}");
        }
    }
}
