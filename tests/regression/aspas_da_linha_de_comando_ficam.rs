// Linha de comando: aspas e barra invertida não comem o valor, e `--` encerra as flags.
use crate::contratos::linha_comando::{parse_cli_args, tokenize_cli_args, CliArgs};

#[test]
fn aspas_e_espaco_escapado_sobrevivem() {
    assert_eq!(
        tokenize_cli_args(r#"--config model=\"gpt-6.1-sol\" --strict-config"#),
        vec!["--config", "model=\"gpt-6.1-sol\"", "--strict-config"]
    );
    assert_eq!(tokenize_cli_args(r"--append-system-prompt don\'t --verbose"), vec!["--append-system-prompt", "don't", "--verbose"]);
    assert_eq!(
        tokenize_cli_args(r#"--config model="gpt 5" --enable foo\ bar --config=profile='work profile'"#),
        vec!["--config", "model=gpt 5", "--enable", "foo bar", "--config=profile=work profile"]
    );
    assert_eq!(tokenize_cli_args(" \t\n"), Vec::<String>::new());
    assert_eq!(
        tokenize_cli_args("--config cacheDir=C:\\Users\\me --config \"quoted=C:\\Users\\me\""),
        vec!["--config", r"cacheDir=C:\Users\me", "--config", r"quoted=C:\Users\me"]
    );
}

#[test]
fn traco_duplo_encerra_as_flags() {
    let parsed = parse_cli_args(CliArgs::Text("--effort low -- --effort high --chrome"), &[], &[]);
    assert_eq!(parsed.flags, vec![("effort".into(), Some("low".into()))]);
    assert_eq!(parsed.positionals, vec!["--effort", "high", "--chrome"]);
    let parsed = parse_cli_args(CliArgs::Tokens(&["--chrome", "--", "--verbose"]), &["chrome"], &[]);
    assert_eq!(parsed.flags, vec![("chrome".into(), None)]);
    assert_eq!(parsed.positionals, vec!["--verbose"]);
    let parsed = parse_cli_args(
        CliArgs::Tokens(&["--append-system-prompt", "-- text", "--chrome"]),
        &[],
        &["append-system-prompt"],
    );
    assert_eq!(parsed.flags[0], ("append-system-prompt".into(), Some("-- text".into())));
}
