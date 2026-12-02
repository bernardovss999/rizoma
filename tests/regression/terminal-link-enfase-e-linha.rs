//! Paridade com o T3 (terminal-links, 02/12/2026): `**https://x**` e `**/etc/hosts**` não levam os asteriscos no link,
//! e `File "x.py", line 12`, `run.sh: line 3` e `index.php on line 12` abrem o arquivo na linha citada.

use super::*;

fn link(kind: LinkKind, text: &str, start: usize) -> Link {
    Link { kind, text: text.into(), start, end: start + text.chars().count() }
}

#[test]
fn url_termina_antes_dos_asteriscos_de_enfase() {
    for (linha, texto, inicio) in [
        ("**https://example.com/docs**", "https://example.com/docs", 2),
        ("see **https://example.com/docs**.", "https://example.com/docs", 6),
        ("https://example.com/search?q=*", "https://example.com/search?q=*", 0),
        ("**https://example.com/files/***", "https://example.com/files/*", 2),
        ("(**https://example.com/docs**)", "https://example.com/docs", 3),
        ("**https://example.com/search?q=**)**", "https://example.com/search?q=**", 2),
        ("**(https://example.com/docs)**", "https://example.com/docs", 3),
        ("**[https://example.com/docs]**.", "https://example.com/docs", 3),
        ("**see (https://example.com/docs)**", "https://example.com/docs", 7),
        ("https://example.com/search?q=)*", "https://example.com/search?q=)*", 0),
        ("**see** (https://example.com/q=)*", "https://example.com/q=)*", 9),
        ("**see**: https://example.com/search?q=)**", "https://example.com/search?q=)**", 9),
        ("`**`: https://example.com/search?q=)**", "https://example.com/search?q=)**", 6),
        ("2*3 https://example.com/search?q=)*", "https://example.com/search?q=)*", 4),
        ("a*b (https://example.com/q=)*", "https://example.com/q=)*", 5),
    ] {
        assert_eq!(extract_links(linha), vec![link(LinkKind::Url, texto, inicio)], "{linha}");
    }
}

#[test]
fn caminho_termina_antes_dos_asteriscos_de_enfase() {
    for (linha, texto, inicio) in [("see **/etc/hosts** now", "/etc/hosts", 6), ("(**./src/main.ts:12:3**)", "./src/main.ts:12:3", 3), ("**~/notes/todo.md**.", "~/notes/todo.md", 2)] {
        assert_eq!(extract_links(linha), vec![link(LinkKind::Path, texto, inicio)], "{linha}");
    }
}

#[test]
fn delimitadores_aninhados_saem_de_fora_para_dentro() {
    for (linha, texto, inicio) in [
        ("[(https://example.com/path)]", "https://example.com/path", 2),
        ("[(https://example.com/wiki/Dune_(2021))]", "https://example.com/wiki/Dune_(2021)", 2),
        ("{[(/tmp/docs)]}", "/tmp/docs", 3),
        ("https://example.com/docs.)", "https://example.com/docs", 0),
        ("./src/index.ts:12.)", "./src/index.ts:12", 0),
    ] {
        let tipo = if is_url(texto) { LinkKind::Url } else { LinkKind::Path };
        assert_eq!(extract_links(linha), vec![link(tipo, texto, inicio)], "{linha}");
    }
}

#[test]
fn caminho_entre_aspas_abre_na_linha_que_vem_depois() {
    for (linha, caminho) in [
        ("  File \"/home/dev/app/x.py\", line 12, in f", "/home/dev/app/x.py"),
        (r#"  File "C:\app\x.py", line 12, in <module>"#, r"C:\app\x.py"),
        ("Build file '/home/dev/app/build.gradle' line: 12", "/home/dev/app/build.gradle"),
    ] {
        let inicio = linha.chars().position(|c| c == caminho.chars().next().unwrap()).unwrap();
        let inicio = linha.find(caminho).map(|b| linha[..b].chars().count()).unwrap_or(inicio);
        assert_eq!(extract_links(linha), vec![Link { kind: LinkKind::Path, text: format!("{caminho}:12"), start: inicio, end: inicio + caminho.chars().count() }], "{linha}");
    }
}

#[test]
fn caminho_solto_abre_na_linha_das_palavras_que_vem_depois() {
    for (linha, caminho, n) in [
        ("/home/dev/app/run.sh: line 3: foo: command not found", "/home/dev/app/run.sh", 3),
        ("PHP Warning:  x in /home/dev/app/index.php on line 12", "/home/dev/app/index.php", 12),
        ("syntax error at /home/dev/app/job.pl line 7, near \"}\"", "/home/dev/app/job.pl", 7),
    ] {
        let inicio = linha[..linha.find(caminho).unwrap()].chars().count();
        assert_eq!(extract_links(linha), vec![Link { kind: LinkKind::Path, text: format!("{caminho}:{n}"), start: inicio, end: inicio + caminho.chars().count() }], "{linha}");
    }
}

#[test]
fn posicao_que_o_caminho_ja_traz_nao_e_trocada() {
    assert_eq!(extract_links("  File \"/home/dev/app/x.py:5\", line 12"), vec![link(LinkKind::Path, "/home/dev/app/x.py:5", 8)]);
    assert_eq!(extract_links("/home/dev/app/a.rs:7: line 3 of notes"), vec![link(LinkKind::Path, "/home/dev/app/a.rs:7", 0)]);
}

#[test]
fn erro_do_msbuild_com_linha_e_coluna_vira_posicao() {
    assert_eq!(extract_links("src/Program.cs(12,5): error CS1002: ; expected"), vec![link(LinkKind::Path, "src/Program.cs:12:5", 0).with_end(20)]);
}

trait ComFim {
    fn with_end(self, end: usize) -> Self;
}
impl ComFim for Link {
    fn with_end(mut self, end: usize) -> Self {
        self.end = end;
        self
    }
}
