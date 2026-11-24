// A sugestão do próximo pedido do Claude chega depois do `result` e é lida antes do fim do turno (T3 #28047, #39488).
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::sessions::{self, build_args, parse_claude_line, Access, Event, Provider, Request};
use crate::t3::paridade_b::sugestao_pedido::{self as sp, Campo};

fn pasta(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-sugestao-{nome}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Um `claude.cmd` falso: abre a sessão, conclui o turno e, um segundo depois, manda a sugestão (como o CLI real).
fn falso_claude(dir: &PathBuf, depois: &str) -> PathBuf {
    let cmd = dir.join("claude.cmd");
    let corpo = format!(
        "@echo off\r\necho {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s-sug\"}}\r\n\
echo {{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"feito\",\"session_id\":\"s-sug\"}}\r\n\
ping -n 2 127.0.0.1 >nul\r\n{depois}"
    );
    fs::write(&cmd, corpo).unwrap();
    cmd
}

fn pedido(cmd: PathBuf, dir: PathBuf, sugestao: bool) -> Request {
    let mut req = Request::new(Provider::ClaudeCode, cmd, "oi", dir);
    req.interactive = true;
    req.isolated = true;
    req.access = Access::EditFiles;
    req.prompt_suggestions = sugestao;
    req
}

/// Os eventos até o `Done` (teto de 60 s: com a suíte inteira e outros workers compilando, o Windows demora a subir o .cmd).
fn ate_o_fim(session: &sessions::Session) -> (Vec<Event>, Duration) {
    let inicio = Instant::now();
    let mut eventos = Vec::new();
    while inicio.elapsed() < Duration::from_secs(60) {
        if let Ok(e) = session.events.recv_timeout(Duration::from_millis(100)) {
            let fim = matches!(e, Event::Done { .. });
            eventos.push(e);
            if fim {
                break;
            }
        }
    }
    (eventos, inicio.elapsed())
}

#[test]
fn linha_prompt_suggestion_vira_evento_aparado() {
    let ev = parse_claude_line(r#"{"type":"prompt_suggestion","suggestion":"  Vamos criar o arquivo de notas \n","uuid":"u","session_id":"s"}"#);
    assert_eq!(ev, vec![Event::PromptSuggestion("Vamos criar o arquivo de notas".into())]);
    assert!(parse_claude_line(r#"{"type":"prompt_suggestion","suggestion":"   "}"#).is_empty(), "sugestão vazia não vira evento");
}

#[test]
fn flag_so_no_claude_ao_vivo_com_o_laboratorio_ligado() {
    let dir = std::env::temp_dir();
    let tem = |req: &Request| build_args(req).iter().any(|a| a == "--prompt-suggestions");
    let mut req = pedido(PathBuf::from("claude"), dir.clone(), true);
    assert!(tem(&req));
    let pos = build_args(&req).iter().position(|a| a == "--prompt-suggestions").unwrap();
    assert_eq!(build_args(&req)[pos + 1], "true");
    req.prompt_suggestions = false;
    assert!(!tem(&req), "desligado no Laboratório");
    let mut uma_rodada = pedido(PathBuf::from("claude"), dir.clone(), true);
    uma_rodada.interactive = false;
    assert!(!tem(&uma_rodada), "o CLI de uma rodada (integrações) não pede sugestão");
}

#[test]
fn sugestao_que_chega_depois_do_result_entra_antes_do_fim() {
    let dir = pasta("chega");
    let cmd = falso_claude(&dir, "echo {\"type\":\"prompt_suggestion\",\"suggestion\":\"  Rode os testes  \"}\r\n");
    let session = sessions::spawn(pedido(cmd, dir.clone(), true), || {}).expect("abre o falso claude");
    let (eventos, _) = ate_o_fim(&session);
    let pos_sugestao = eventos.iter().position(|e| *e == Event::PromptSuggestion("Rode os testes".into()));
    let pos_fim = eventos.iter().position(|e| matches!(e, Event::Done { ok: true, .. }));
    assert!(pos_sugestao.is_some(), "a sugestão foi lida: {eventos:?}");
    assert!(pos_fim.is_some() && pos_sugestao < pos_fim, "a sugestão vem antes do Done: {eventos:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sem_o_laboratorio_o_turno_fecha_no_result() {
    let dir = pasta("desligada");
    let cmd = falso_claude(&dir, "echo {\"type\":\"prompt_suggestion\",\"suggestion\":\"Rode os testes\"}\r\n");
    let session = sessions::spawn(pedido(cmd, dir.clone(), false), || {}).expect("abre o falso claude");
    let (eventos, _) = ate_o_fim(&session);
    assert!(eventos.iter().any(|e| matches!(e, Event::Done { ok: true, .. })), "{eventos:?}");
    assert!(!eventos.iter().any(|e| matches!(e, Event::PromptSuggestion(_))), "desligada, nada de sugestão");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn processo_que_nao_sai_depois_do_result_nao_segura_o_turno() {
    let dir = pasta("presa");
    let cmd = falso_claude(&dir, ":laco\r\nping -n 2 127.0.0.1 >nul\r\ngoto laco\r\n");
    let session = sessions::spawn(pedido(cmd, dir.clone(), true), || {}).expect("abre o falso claude");
    let (eventos, _) = ate_o_fim(&session);
    assert!(eventos.iter().any(|e| matches!(e, Event::Done { ok: true, .. })), "o vigia encerrou o processo: {eventos:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn oferecida_so_onde_a_dica_padrao_apareceria() {
    let livre = Campo { ligada: true, ultima_do_agente_ok: true, ..Default::default() };
    let s = || Some("Rode os testes".to_string());
    assert_eq!(sp::oferecida(livre, s()).as_deref(), Some("Rode os testes"));
    for bloqueio in [
        Campo { ligada: false, ..livre },
        Campo { rodando: true, ..livre },
        Campo { ditado_congela: true, ..livre },
        Campo { fichas: 1, ..livre },
        Campo { pergunta_pendente: true, ..livre },
        Campo { sessao_nova: true, ..livre },
        Campo { ultima_do_agente_ok: false, ..livre },
    ] {
        assert_eq!(sp::oferecida(bloqueio, s()), None, "{bloqueio:?}");
    }
}

#[test]
fn aceite_tardio_nao_prefixa_rascunho_com_texto() {
    // promptSuggestionToAccept (T3 #39488).
    assert_eq!(sp::para_aceitar(Some("Rode os testes"), "").as_deref(), Some("Rode os testes"));
    assert_eq!(sp::para_aceitar(Some("Rode os testes"), "o"), None);
    assert_eq!(sp::para_aceitar(None, ""), None);
}

#[test]
fn sugestao_vale_so_para_o_turno_que_a_produziu() {
    let id = "sugestao-turno-unico";
    sp::guardar(id, "Rode os testes", 4);
    assert_eq!(sp::do_turno(id, 4).as_deref(), Some("Rode os testes"));
    assert_eq!(sp::do_turno(id, 6), None, "outro turno já foi enviado");
    sp::dispensar(id);
    assert_eq!(sp::do_turno(id, 4), None, "Esc dispensa");
    sp::guardar(id, "Abra o PR", 6);
    assert_eq!(sp::do_turno(id, 6).as_deref(), Some("Abra o PR"), "o turno seguinte traz a dele");
    sp::esquecer(id);
    assert_eq!(sp::do_turno(id, 6), None, "um turno novo começou");
}

#[test]
fn linhas_cobrem_a_dica_quebrada() {
    assert_eq!(sp::linhas_para_dica(20.0, 20.0, 2), 2);
    assert_eq!(sp::linhas_para_dica(60.0, 20.0, 2), 3);
    assert_eq!(sp::linhas_para_dica(61.0, 20.0, 2), 4);
    assert_eq!(sp::linhas_para_dica(f32::NAN, 20.0, 2), 2);
}
