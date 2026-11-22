#[cfg(windows)]
#[test]
fn conpty_responde_consulta_de_cursor_e_mantem_shell_interativo() {
    use crate::term::{Event, start_session_with};
    use std::time::{Duration, Instant};

    let session = start_session_with(Some("cmd.exe".into()), &std::env::temp_dir(), || {}).unwrap();
    assert!(session.send_line("set RIZOMA_TESTE=ola"));
    assert!(session.send_line("echo oi %RIZOMA_TESTE%"));

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut output = String::new();
    let mut observed = Vec::new();
    while Instant::now() < deadline && !output.to_lowercase().contains("oi ola") {
        if let Ok(event) = session.events.recv_timeout(Duration::from_millis(100)) {
            if let Event::Out(line) = &event { output.push_str(line); }
            observed.push(event);
        }
    }
    let frame = session.screen_frame();
    let screen: Vec<_> = (0..frame.rows).map(|row| frame.cells[
        usize::from(row) * usize::from(frame.cols)..usize::from(row + 1) * usize::from(frame.cols)
    ].iter().map(|cell| cell.text.as_str()).collect::<String>()).collect();
    assert!(output.to_lowercase().contains("oi ola"), "output={output:?}, screen={screen:?}, events={observed:?}, exit={:?}", session.exit_status());

    assert!(session.resize(96, 32));
    let resize_deadline = Instant::now() + Duration::from_secs(20); // espera pelo estado; sob carga o redimensionamento passa de 2 s
    while Instant::now() < resize_deadline && session.screen_frame().rows != 32 {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!((session.screen_frame().cols, session.screen_frame().rows), (96, 32));

    assert!(session.interrupt());
    assert!(session.send_line("echo terminal ativo"));
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut output = String::new();
    while Instant::now() < deadline && !output.contains("terminal ativo") {
        if let Ok(Event::Out(line)) = session.events.recv_timeout(Duration::from_millis(100)) { output.push_str(&line); }
    }
    assert!(output.contains("terminal ativo"), "Ctrl+C deve interromper a entrada sem fechar o shell: {output:?}");
    session.kill();
}
