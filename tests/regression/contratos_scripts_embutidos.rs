// Scripts embutidos em comandos de shell: wrapper de login com script dentro, heredoc para interpretador, escapes mapeados aos dois caracteres, flags de cada interpretador, linguagem do heredoc, casos sem script, aspas quebradas e a pintura por gramática (porte de embeddedScripts.test.ts).
use crate::contratos::scripts_embutidos::*;

fn fatia(s: &str, a: usize, b: usize) -> String {
    s.chars().skip(a).take(b - a).collect()
}

fn scripts_of(command: &str) -> Vec<(String, String, String)> {
    embedded_scripts(command)
        .into_iter()
        .map(|s| {
            for (i, st) in s.starts.iter().enumerate() {
                assert!(*st < s.ends[i]);
                if i > 0 {
                    assert!(*st >= s.ends[i - 1]);
                }
            }
            let orig = fatia(command, s.starts[0], *s.ends.last().unwrap());
            (s.language, s.text, orig)
        })
        .collect()
}

fn t(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}

const PYTHON_SCRIPT: &str = "from pathlib import Path\nimport json\n\n# print every package.json name and version\nfor p in sorted(Path('.').glob('**/package.json')):\n    data = json.loads(p.read_text())\n    print(f\"{data['name']:16} {data.get('version', '?')}\")\n";

#[test]
fn acha_o_script_no_wrapper_de_login_e_o_de_dentro() {
    let inner = "console.log('interrupt fixture tool started'); setTimeout(() => {}, 30000)";
    let command = format!(r#"/bin/bash -lc "node -e \"{inner}\"""#);
    assert_eq!(scripts_of(&command), vec![t("shellscript", &format!(r#"node -e "{inner}""#), &format!(r#"node -e \"{inner}\""#)), t("javascript", inner, inner)]);
}

#[test]
fn heredoc_para_interpretador_na_linguagem_dele() {
    let command = format!("python3 - <<'PY'\n{PYTHON_SCRIPT}PY");
    assert_eq!(scripts_of(&command), vec![t("python", PYTHON_SCRIPT, PYTHON_SCRIPT)]);
}

#[test]
fn escape_mapeia_aos_dois_caracteres_da_fonte() {
    let command = "/bin/zsh -lc \"python3 - <<'PY'\nprint(\\\"\\$HOME\\\")\nPY\"";
    let r = scripts_of(command);
    assert_eq!(r[0].1, "python3 - <<'PY'\nprint(\"$HOME\")\nPY");
    assert_eq!(r[1], t("python", "print(\"$HOME\")\n", "print(\\\"\\$HOME\\\")\n"));
}

#[test]
fn acha_o_script_inline_de_cada_interpretador() {
    for (command, language, script) in [
        ("python3 -c 'print(1)'", "python", "print(1)"),
        ("py -3 -c 'print(1)'", "python", "print(1)"),
        (r#""C:\Program Files\Python312\python.exe" -c 'print(1)'"#, "python", "print(1)"),
        (r#"node --eval "process.exit(0)""#, "javascript", "process.exit(0)"),
        ("bun -e 'console.log(Bun.version)'", "typescript", "console.log(Bun.version)"),
        ("deno eval 'console.log(1)'", "typescript", "console.log(1)"),
        ("deno eval --config deno.json 'console.log(1)'", "typescript", "console.log(1)"),
        ("psql -f schema.sql -c 'select 1'", "sql", "select 1"),
        ("node -C development -e 'console.log(1)'", "javascript", "console.log(1)"),
        ("ruby -e 'puts 1'", "ruby", "puts 1"),
        ("ruby -I lib -e 'puts 1'", "ruby", "puts 1"),
        ("perl -E 'say 1'", "perl", "say 1"),
        (r#"sqlite3 app.db "select * from users""#, "sql", "select * from users"),
        (r#"pwsh -NoProfile -Command "Get-ChildItem""#, "powershell", "Get-ChildItem"),
        ("env FOO=1 sudo -u bob python3 -c 'print(1)'", "python", "print(1)"),
        ("env -- FOO=1 python3 -c 'print(1)'", "python", "print(1)"),
        (r#"node --eval="process.exit(0)""#, "javascript", "process.exit(0)"),
        ("psql --command='select 1'", "sql", "select 1"),
        ("mysql -c -e 'select 1'", "sql", "select 1"),
        ("psql app <<'EOF'\nselect 1;\nEOF", "sql", "select 1;\n"),
        (r#"echo "$(node -e 'console.log(1)')""#, "javascript", "console.log(1)"),
        ("python3 <<< 'print(1)'", "python", "print(1)"),
    ] {
        let r = scripts_of(command);
        assert_eq!(r.len(), 1, "{command}: {r:?}");
        assert_eq!((r[0].0.as_str(), r[0].1.as_str()), (language, script), "{command}");
    }
}

#[test]
fn acha_cada_instrucao_que_um_shell_sql_roda() {
    for command in ["psql -c 'select 1' -c 'select 2'", r#"sqlite3 app.db "select 1" "select 2""#] {
        let r: Vec<(String, String)> = scripts_of(command).into_iter().map(|(l, s, _)| (l, s)).collect();
        assert_eq!(r, vec![("sql".to_string(), "select 1".to_string()), ("sql".into(), "select 2".into())], "{command}");
    }
}

#[test]
fn linguagem_do_heredoc_pelo_arquivo_pelo_delimitador_ou_pelo_shell() {
    for (command, language) in [
        ("cat > src/app.ts <<'EOF'\nconst a = 1;\nEOF", "typescript"),
        ("tee -a config.json <<EOF\n{}\nEOF", "json"),
        ("kubectl apply -f - <<'YAML'\nkind: Pod\nYAML", "yaml"),
        ("bash <<'EOF'\necho hi\nEOF", "shellscript"),
    ] {
        assert_eq!(scripts_of(command).into_iter().map(|x| x.0).collect::<Vec<_>>(), vec![language.to_string()], "{command}");
    }
}

#[test]
fn nada_para_arquivo_modulo_comandos_comuns_e_vazios() {
    for command in [
        "python3 build.py <<EOF\ndata\nEOF",
        "python3 -m json.tool <<EOF\n{}\nEOF",
        "psql -f migrate.sql <<EOF\ny\nEOF",
        "psql --file=migrate.sql <<EOF\ny\nEOF",
        r#"rg -n "foo" src && git status"#,
        "git commit -F - <<'EOF'\nfix: x\nEOF",
        "bash -lc '   '",
        "cat 2>log.ts <<'EOF'\nx\nEOF",
    ] {
        assert!(scripts_of(command).is_empty(), "{command}");
    }
}

#[test]
fn nao_confia_em_comando_com_aspas_quebradas() {
    // A redação de segredo tirou a contrabarra de uma aspa escapada e quebrou o argumento do -lc.
    let command = r#"/bin/zsh -lc "python3 -c 'token=[REDACTED_SECRET]"apiToken\"]; print(token)'""#;
    assert!(scripts_of(command).is_empty());
}

fn tokenize(text: &str, language: &str) -> Result<Vec<Vec<TokenSintaxe>>, String> {
    if language == "unknown" {
        return Err("Language not found".into());
    }
    let chars: Vec<char> = text.chars().collect();
    let mut linhas = vec![];
    let mut inicio = 0;
    loop {
        let mut fim = inicio;
        while fim < chars.len() && chars[fim] != '\n' && !(chars[fim] == '\r' && chars.get(fim + 1) == Some(&'\n')) {
            fim += 1;
        }
        let mut tokens = vec![];
        let mut k = inicio;
        while k < fim {
            let branco = chars[k].is_whitespace();
            let mut j = k + 1;
            while j < fim && chars[j].is_whitespace() == branco {
                j += 1;
            }
            tokens.push(TokenSintaxe { content: chars[k..j].iter().collect(), offset: k, color: Some(language.into()), font_style: None });
            k = j;
        }
        linhas.push(tokens);
        if fim >= chars.len() {
            break;
        }
        inicio = fim + if chars[fim] == '\r' { 2 } else { 1 };
    }
    Ok(linhas)
}

fn cores(code: &str, scripts: &[ScriptEmbutido]) -> Vec<(String, Option<String>)> {
    let linhas = with_embedded_scripts(code, &tokenize(code, "shellscript").unwrap(), scripts, &tokenize);
    let junto: Vec<String> = linhas.iter().map(|l| l.iter().map(|t| t.content.clone()).collect::<String>()).collect();
    assert_eq!(junto.join("\n"), code.replace("\r\n", "\n"));
    linhas.into_iter().flatten().map(|t| (t.content, t.color)).collect()
}

#[test]
fn pinta_cada_script_aninhado_com_a_sua_gramatica() {
    let code = r#"bash -lc "python3 -c 'print(1)'""#;
    assert_eq!(
        cores(code, &embedded_scripts(code)),
        vec![(r#"bash -lc "python3 -c '"#.to_string(), Some("shellscript".to_string())), ("print(1)".into(), Some("python".into())), (r#"'""#.into(), Some("shellscript".into()))]
    );
}

#[test]
fn pinta_o_escape_como_o_caractere_que_ele_escreve() {
    let code = r#"bash -c "python3 -c 'print(\"x\")'""#;
    assert!(cores(code, &embedded_scripts(code)).contains(&(r#"print(\"x\")"#.to_string(), Some("python".to_string()))));
}

#[test]
fn mantem_as_cores_de_fora_quando_falta_gramatica() {
    let code = "cat > x.ts <<'EOF'\r\nbody\r\nEOF";
    let script = embedded_scripts(code).remove(0);
    assert_eq!(script.language, "typescript");
    let por_caractere = |scripts: &[ScriptEmbutido]| cores(code, scripts).into_iter().flat_map(|(c, cor)| c.chars().map(move |_| cor.clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
    let desconhecido = ScriptEmbutido { language: "unknown".into(), ..script };
    assert_eq!(por_caractere(&[desconhecido]), por_caractere(&[]));
}

#[test]
fn linguagem_pela_extensao() {
    assert_eq!(linguagem_do_arquivo("a/b.tsx"), "tsx");
    assert_eq!(linguagem_do_arquivo("notas.txt"), "text");
    assert_eq!(linguagem_do_arquivo("Makefile"), "text");
}
