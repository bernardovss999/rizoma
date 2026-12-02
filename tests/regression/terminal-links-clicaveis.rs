//! Recurso v0.1.7: links clicáveis no terminal (portado de `terminal-links.test.ts` do T3 v0.1.11).

use super::*;

fn path(text: &str, start: usize, end: usize) -> Link {
    Link { kind: LinkKind::Path, text: text.into(), start, end }
}

fn url(text: &str, start: usize, end: usize) -> Link {
    Link { kind: LinkKind::Url, text: text.into(), start, end }
}

#[test]
fn caminho_do_prompt_do_powershell_fica_inteiro() {
    for p in [r"C:\dev\ai-test\dir 1", r"C:\dev\ai-test\dir 1\test", r"C:\", r"\\server\my share\dir 1", "/home/Jane Doe/project", r"C:\dev\folder (draft)\name!"] {
        let n = p.chars().count();
        assert_eq!(extract_links(&format!("PS {p}> ")), vec![path(p, 3, 3 + n)], "{p}");
    }
}

#[test]
fn link_do_comando_fica_separado_do_prompt() {
    let p = r"C:\dev\dir 1\test";
    let prompt = format!("PS {p}> ");
    let n = p.chars().count();
    let l = prompt.chars().count();
    assert_eq!(extract_links(&format!("{prompt}echo https://example.com")), vec![path(p, 3, 3 + n), url("https://example.com", l + 5, l + 5 + 19)]);
}

#[test]
fn caminho_de_saida_nao_engole_a_prosa() {
    assert_eq!(extract_links(r"see C:\dev\project for details"), vec![path(r"C:\dev\project", 4, 18)]);
}

#[test]
fn caminhos_do_windows_com_linha() {
    for t in [r"src\index.ts:12", r".\src\index.ts:12:7", r"..\src\index.ts:12", r"C:\Users\Jane\project\index.ts:12", r"\\server\share\index.ts:12"] {
        let n = t.chars().count();
        assert_eq!(extract_links(&format!("error at {t}: failed")), vec![path(t, 9, 9 + n)], "{t}");
    }
}

#[test]
fn caminho_com_espaco_entre_aspas() {
    for q in ['"', '\'', '`'] {
        let t = r"C:\Users\Jane Doe\project\index.ts:12:7";
        let n = t.chars().count();
        assert_eq!(extract_links(&format!("see {q}{t}{q}.")), vec![path(t, 5, 5 + n)]);
    }
}

#[test]
fn posicao_fora_das_aspas_entra_no_caminho() {
    for p in [r"src\my folder\index.ts", "./my folder/index.ts", "/home/Jane Doe/index.ts", r"\\server\my share\index.ts"] {
        let n = p.chars().count();
        assert_eq!(extract_links(&format!("\"{p}\":12:7: error")), vec![path(&format!("{p}:12:7"), 1, n + 7)], "{p}");
    }
}

#[test]
fn prosa_e_enderecos_de_rede_nao_viram_caminho() {
    for line in [
        "error: \"something went wrong\"",
        "error: \"something went wrong.\"",
        "see README.md, Node.js v22 on 127.0.0.1:3000",
        "README.md(42,7): see details",
        "main.cs(42,7): error CS1002: expected semicolon",
        "Connecting to api.example.com:443...",
        "dial tcp: lookup db.internal:5432: no such host",
        "redis.local:6379> PING",
        "postgres@db.internal:5432",
    ] {
        assert_eq!(extract_links(line), vec![], "{line}");
    }
}

#[test]
fn aspas_url_e_caminho_solto_na_mesma_linha() {
    let p = r"C:\Jane Doe\index.ts:12";
    let n = p.chars().count();
    let line = format!("\"{p}\" https://example.com/docs src/index.ts");
    let total = line.chars().count();
    assert_eq!(extract_links(&line), vec![path(p, 1, 1 + n), url("https://example.com/docs", n + 3, n + 3 + 24), path("src/index.ts", total - 12, total)]);
}

#[test]
fn esquema_em_maiusculas_e_url() {
    assert!(is_url("HTTPS://example.com/docs"));
    assert!(is_url("Http://example.com"));
    assert!(!is_url("src/components/main.ts"));
    assert!(!is_url("httpsdocs/readme.md"));
}

#[test]
fn pontuacao_final_sai_do_link() {
    assert_eq!(extract_links("(https://example.com/docs), ./src/main.ts:12."), vec![url("https://example.com/docs", 1, 25), path("./src/main.ts:12", 28, 44)]);
}

#[test]
fn fechamentos_sem_par_saem_da_url() {
    for (line, expected) in [
        ("https://example.com/a(b)c)", "https://example.com/a(b)c"),
        ("https://example.com/(docs)", "https://example.com/(docs)"),
        ("https://example.com/docs)}])", "https://example.com/docs"), // T3 02/12/2026: os fechamentos saem de fora para dentro
    ] {
        let links = extract_links(line);
        assert_eq!(links.len(), 1, "{line}");
        assert_eq!(links[0].text, expected, "{line}");
    }
}

#[test]
fn local_de_erro_do_typescript_vira_linha_e_coluna() {
    let links = extract_links("src/app.ts(42,7): error TS2304: Cannot find name 'x'.");
    assert_eq!(links[0].text, "src/app.ts:42:7");
}

#[test]
fn cauda_de_url_com_esquema_e_remoto_scp_nao_sao_caminhos() {
    assert_eq!(extract_links("connect redis://localhost/0 ok"), vec![]);
    assert_eq!(extract_links("origin git@github.com:acme/widgets.git (fetch)"), vec![]);
    assert_eq!(extract_links("GET /api/users?id=1 200"), vec![]);
}

#[test]
fn alvo_separa_caminho_linha_e_coluna() {
    assert_eq!(parse_target("src/a.ts:12:7"), Alvo { path: "src/a.ts".into(), line: Some(12), column: Some(7) });
    assert_eq!(parse_target("src/a.ts:12"), Alvo { path: "src/a.ts".into(), line: Some(12), column: None });
    assert_eq!(parse_target(r"C:\a\b.ts"), Alvo { path: r"C:\a\b.ts".into(), line: None, column: None });
    assert_eq!(resolve_path("./src/a.ts", r"C:\proj\"), "C:/proj/src/a.ts");
    assert_eq!(resolve_path("/etc/x", "/p"), "/etc/x");
}

#[test]
fn ativacao_do_link_exige_ctrl_no_windows_e_cmd_no_mac() {
    assert!(is_activation(true, false, false));
    assert!(!is_activation(true, true, false));
    assert!(is_activation(false, true, true));
    assert!(!is_activation(false, false, false));
}
