// Nome de ramo mantém o espaço Unicode do começo e do fim; só o espaço ASCII é aparado (T3 #41274).
use crate::gitops::{branches, git_output, parse_branches, trim_ascii_whitespace};

#[test]
fn apara_so_o_espaco_ascii() {
    assert_eq!(trim_ascii_whitespace(" \t\u{3000}ramo\u{2003}\r\n"), "\u{3000}ramo\u{2003}");
    let lidos = parse_branches("\u{2003}feat|*|origin/feat\u{3000}\nmain| |\n");
    assert_eq!(lidos[0].name, "\u{2003}feat");
    assert!(lidos[0].current);
    assert_eq!(lidos[0].upstream.as_deref(), Some("origin/feat\u{3000}"));
    assert_eq!(lidos[1].name, "main");
}

#[test]
fn ramo_real_com_espaco_unicode_no_fim() {
    let dir = std::env::temp_dir().join(format!("rz-ramo-unicode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git_output(&dir, &["init", "-q", "-b", "main"]).unwrap();
    git_output(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "x"]).unwrap();
    git_output(&dir, &["branch", "ramo\u{2003}"]).unwrap();
    let nomes: Vec<String> = branches(&dir).unwrap().into_iter().map(|b| b.name).collect();
    assert!(nomes.contains(&"ramo\u{2003}".to_string()), "{nomes:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
