#[cfg(windows)]
#[test]
fn conpty_responde_consulta_de_cursor_e_mantem_shell_interativo() {
    use crate::term::start_session_with;
    use std::time::{Duration, Instant};

    let session = start_session_with(Some("cmd.exe".into()), &std::env::temp_dir(), || {}).unwrap();
    assert!(session.send_line("set RIZOMA_TESTE=ola"));
    assert!(session.send_line("echo oi %RIZOMA_TESTE%"));

    // Confere a tela, que é o que o app desenha. Os eventos `Out` só saem quando o ConPTY manda `\n`, e há versões do
    // Windows (a do runner do CI) que quebram a linha posicionando o cursor.
    // A linha tem de ser só a resposta: o comando digitado também contém o texto e não prova que rodou.
    let wait_for_line = |expected: &str| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let frame = session.screen_frame();
            let screen: Vec<String> = frame.cells.chunks(usize::from(frame.cols))
                .map(|row| row.iter().map(|cell| cell.text.as_str()).collect::<String>().trim_end().to_owned())
                .collect();
            if screen.iter().any(|line| line == expected) {
                return;
            }
            assert!(Instant::now() < deadline, "sem a linha {expected:?}: screen={screen:?}, exit={:?}", session.exit_status());
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait_for_line("oi ola");

    assert!(session.resize(96, 32));
    let resize_deadline = Instant::now() + Duration::from_secs(20); // espera pelo estado; sob carga o redimensionamento passa de 2 s
    while Instant::now() < resize_deadline && session.screen_frame().rows != 32 {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!((session.screen_frame().cols, session.screen_frame().rows), (96, 32));

    assert!(session.interrupt());
    assert!(session.send_line("echo terminal ativo"));
    wait_for_line("terminal ativo"); // o Ctrl+C interrompeu a entrada sem fechar o shell
    session.kill();
}
