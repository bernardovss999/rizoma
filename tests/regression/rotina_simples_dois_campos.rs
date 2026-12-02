// v0.2.7: "está muito complicado, tem muita informação". Criar rotina agora é "O que fazer" + "Quando" + "Criar rotina";
// o resto fica em "Opções avançadas" (recolhidas) com os mesmos padrões de antes. Estes testes cobrem o fluxo pela
// entrada real (egui_kittest) e que as rotinas antigas continuam abrindo e salvando iguais.
use super::*;
use egui_kittest::{Harness, kittest::Queryable};

fn conversa(id: &str, title: &str) -> Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": title, "project": "rizoma",
        "target": {"kind": "cli", "label": "CLI de teste inexistente"}, "cwd": "", "access": "read",
        "messages": [{"role": "user", "text": "pedido", "ok": true}, {"role": "agent", "text": "feito", "ok": true}],
    }))
    .unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-rotina-simples-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn app(dir: &std::path::Path) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    {
        let app = h.state_mut();
        app.agenda.dir_override = Some(dir.to_path_buf());
        app.page = Page::Auto;
        app.threads.push(conversa("t1", "Conversa"));
    }
    let ctx = h.ctx.clone();
    h.state_mut().abrir_tarefas_agendadas(&ctx, None);
    h.run_steps(6);
    h
}

fn ler(dir: &std::path::Path) -> Vec<Agendado> {
    agenda::load(&dir.join(agenda::FILE))
}

fn abrir_nova(h: &mut Harness<'static, Desktop>) {
    h.get_by_label("Nova tarefa").click();
    h.run_steps(8); // a janela do editor acha a altura nos primeiros quadros
}

// Sem pedido, o aviso aparece ali mesmo, no campo, e nada é salvo nem as opções avançadas se abrem.
#[test]
fn pedido_vazio_avisa_no_campo_e_nao_salva() {
    let dir = temp_dir("vazio");
    let mut h = app(&dir);
    abrir_nova(&mut h);
    h.get_by_label("Criar rotina").click();
    h.run_steps(3);
    h.get_by_label_contains("Escreva a instrução: o que a rotina deve fazer.");
    let form = h.state().agenda.form.as_ref().expect("o editor continua aberto");
    assert!(!form.avancado, "um pedido vazio não precisa abrir as opções avançadas");
    assert!(ler(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// A tela de criar mostra só o pedido, o "Quando" e o botão; o resto está recolhido e abre num clique.
#[test]
fn opcoes_avancadas_comecam_recolhidas_e_abrem_num_clique() {
    let dir = temp_dir("recolhidas");
    let mut h = app(&dir);
    abrir_nova(&mut h);
    h.get_by_label("Nova rotina");
    h.get_by_label("O que fazer");
    h.get_by_label("Quando");
    for opcao in ["Todo dia", "Dias úteis", "Toda semana", "A cada X horas", "Só uma vez"] {
        h.get_by_label(opcao);
    }
    h.get_by_label("Opções avançadas");
    for escondido in ["Título", "Destino", "Projeto", "Espaço de trabalho", "Modelo", "Agenda detalhada", "Ativada"] {
        assert_eq!(h.query_all_by_label(escondido).count(), 0, "{escondido} só aparece nas opções avançadas");
    }
    // Sem jargão na tela principal.
    for jargao in ["Cron", "cron", "Gatilho", "Regra"] {
        assert_eq!(h.query_all_by_label_contains(jargao).count(), 0, "{jargao} não aparece na tela principal");
    }
    h.get_by_label("Opções avançadas").click();
    h.run_steps(3);
    for aberto in ["Título", "Projeto", "Espaço de trabalho", "Modelo", "Agenda detalhada"] {
        h.get_by_label(aberto);
    }
    assert!(h.get_all_by_label("Ativada").count() >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// Só o pedido e o "Quando" já criam; todo o resto sai com os padrões de antes.
#[test]
fn cria_rotina_so_com_pedido_e_quando_com_os_padroes_de_antes() {
    let dir = temp_dir("padroes");
    let mut h = app(&dir);
    abrir_nova(&mut h);
    h.get_by_label_contains("Roda de segunda a sexta, às 09:00");
    h.state_mut().agenda.form.as_mut().unwrap().item.prompt = "Rode os testes do projeto. Se algo falhar, me conte.".into();
    h.run_steps(3);
    h.get_by_label("Criar rotina").click();
    h.run_steps(4);
    assert!(h.state().agenda.form.is_none(), "{:?}", h.state().agenda.form.as_ref().map(|f| f.error.clone()));
    let salvo = &ler(&dir)[0];
    assert_eq!(salvo.name, "Rode os testes do projeto", "o título sai do começo do pedido");
    assert_eq!(salvo.prompt, "Rode os testes do projeto. Se algo falhar, me conte.");
    assert_eq!((salvo.thread.as_str(), salvo.project.as_str(), salvo.modo(), salvo.espaco(), salvo.from_origin), ("", "rizoma", agenda::ModoConversa::NovaConversa, agenda::Espaco::Worktree, true));
    assert_eq!((salvo.freq(), salvo.hour, salvo.minute), (Freq::Semanal(vec![1, 2, 3, 4, 5]), 9, 0));
    assert!(salvo.enabled && !salvo.catch_up && !salvo.closed_too, "ativada, sem recuperar e sem rodar com o app fechado, como antes");
    assert!(salvo.cli.is_empty() && salvo.cron.is_empty() && salvo.once_ms == 0);
    assert!(salvo.created_ms > 0 && salvo.last_status == agenda::Estado::Never);
    let _ = std::fs::remove_dir_all(&dir);
}

// Cada opção do "Quando" grava o mesmo que o editor completo gravava.
#[test]
fn quando_todo_dia_e_a_cada_horas_gravam_a_agenda_certa() {
    let dir = temp_dir("quando");
    let mut h = app(&dir);
    abrir_nova(&mut h);
    h.state_mut().agenda.form.as_mut().unwrap().item.prompt = "Resuma o dia".into();
    h.get_by_label("Todo dia").click();
    h.run_steps(3);
    h.get_by_label_contains("Roda todo dia às 09:00");
    h.get_by_label("Criar rotina").click();
    h.run_steps(4);
    assert_eq!(ler(&dir)[0].freq(), Freq::Diaria);

    abrir_nova(&mut h);
    h.state_mut().agenda.form.as_mut().unwrap().item.prompt = "Veja as issues".into();
    h.get_by_label("A cada X horas").click();
    h.run_steps(3);
    h.get_by_label_contains("Roda a cada hora.");
    h.state_mut().agenda.form.as_mut().unwrap().horas = "2".into();
    simples::gravar_horas(h.state_mut().agenda.form.as_mut().unwrap());
    h.run_steps(3);
    h.get_by_label_contains("Roda a cada 2 horas.");
    h.get_by_label("Criar rotina").click();
    h.run_steps(4);
    let lista = ler(&dir);
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[1].interval_ms(), 2 * 3_600_000);
    assert_eq!(lista[1].freq(), Freq::Intervalo(120));
    let _ = std::fs::remove_dir_all(&dir);
}

// Horário inválido: o aviso aparece na própria linha do "Quando" e a frase de uma linha vira o erro.
#[test]
fn horario_invalido_avisa_na_linha_do_quando() {
    let dir = temp_dir("horario");
    let mut h = app(&dir);
    abrir_nova(&mut h);
    h.state_mut().agenda.form.as_mut().unwrap().time = "banana".into();
    h.run_steps(3);
    h.get_by_label_contains("Escolha um horário no formato 09:00.");
    let _ = std::fs::remove_dir_all(&dir);
}

// Uma rotina antiga com agenda que as cinco opções não dizem (aqui um cron) abre como "Personalizada" e salva igual.
#[test]
fn editar_rotina_antiga_com_cron_abre_como_personalizada_e_salva_igual() {
    let dir = temp_dir("antiga");
    let antiga = Agendado { id: "a1".into(), name: "Revisão".into(), project: "rizoma".into(), new_thread: true, prompt: "revise".into(), cron: "0 9 * * 1,3".into(), hour: 9, enabled: true, last_ms: now_ms(), created_ms: 1, ..Default::default() };
    agenda::save(&dir.join(agenda::FILE), std::slice::from_ref(&antiga)).unwrap();
    let mut h = app(&dir);
    h.state_mut().agenda.form = Some(Form::from_item(ler(&dir)[0].clone(), true));
    h.run_steps(8);
    h.get_by_label("Editar rotina");
    h.get_by_label("Personalizada");
    h.get_by_label("Salvar rotina").click();
    h.run_steps(4);
    assert!(h.state().agenda.form.is_none());
    let salva = &ler(&dir)[0];
    assert_eq!((salva.name.as_str(), salva.cron.as_str(), salva.prompt.as_str()), ("Revisão", "0 9 * * 1,3", "revise"));
    assert_eq!(salva.freq(), antiga.freq());
    let _ = std::fs::remove_dir_all(&dir);
}

// Editar uma rotina antiga num horário: as opções refletem a agenda e o horário muda pelo campo simples.
#[test]
fn editar_rotina_antiga_diaria_mostra_todo_dia_e_troca_o_horario() {
    let dir = temp_dir("diaria");
    let antiga = Agendado { id: "a1".into(), name: "Manhã".into(), thread: "t1".into(), project: "rizoma".into(), prompt: "rode".into(), hour: 7, enabled: true, last_ms: now_ms(), created_ms: 1, ..Default::default() };
    agenda::save(&dir.join(agenda::FILE), &[antiga]).unwrap();
    let mut h = app(&dir);
    h.state_mut().agenda.form = Some(Form::from_item(ler(&dir)[0].clone(), true));
    h.run_steps(8);
    h.get_by_label_contains("Roda todo dia às 07:00");
    h.state_mut().agenda.form.as_mut().unwrap().time = "08:30".into();
    h.run_steps(3);
    h.get_by_label_contains("Roda todo dia às 08:30");
    h.get_by_label("Salvar rotina").click();
    h.run_steps(4);
    let salva = &ler(&dir)[0];
    assert_eq!((salva.freq(), salva.hour, salva.minute, salva.name.as_str(), salva.thread.as_str()), (Freq::Diaria, 8, 30, "Manhã", "t1"));
    let _ = std::fs::remove_dir_all(&dir);
}
