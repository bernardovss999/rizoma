//! Testes de `keys`.

use super::*;

fn ctx(items: &[&'static str]) -> HashSet<&'static str> {
    items.iter().copied().collect()
}

fn tecla(key: &str, ctrl: bool, shift: bool) -> Pressed {
    Pressed { ctrl, shift, key: key.into(), ..Default::default() }
}

#[test]
fn todos_os_atalhos_padrao_sao_validos_e_sem_comando_repetido_na_mesma_condicao() {
    let mut vistos = HashSet::new();
    for binding in DEFAULTS {
        assert!(parse_shortcut(binding.key).is_some(), "{}", binding.key);
        assert!(vistos.insert((binding.key, binding.when)), "repetido: {} {}", binding.key, binding.when);
        assert!(!binding.label.is_empty());
    }
}

// keybindings.test.ts: parseKeybindingShortcut
#[test]
fn le_atalhos_com_mod_tecla_mais_esc_e_espaco() {
    assert_eq!(parse_shortcut("mod+shift+k"), Some(Shortcut { modifier: true, shift: true, key: "k".into(), ..Default::default() }));
    assert_eq!(parse_shortcut("mod++").map(|s| s.key), Some("+".into()));
    assert_eq!(parse_shortcut("esc").map(|s| s.key), Some("escape".into()));
    assert_eq!(parse_shortcut("ctrl+space").map(|s| (s.ctrl, s.key)), Some((true, " ".into())));
    assert_eq!(parse_shortcut("mod+shift+["), Some(Shortcut { modifier: true, shift: true, key: "[".into(), ..Default::default() }));
    assert_eq!(parse_shortcut(""), None);
    assert_eq!(parse_shortcut("hyper+k"), None);
    assert_eq!(parse_shortcut("mod++k"), None);
}

#[test]
fn condicoes_com_nao_e_ou_e_parenteses() {
    let c = ctx(&["composerFocus", "turnRunning"]);
    assert!(when_matches("", &c));
    assert!(when_matches("!terminalFocus", &c));
    assert!(when_matches("composerFocus && turnRunning", &c));
    assert!(!when_matches("composerFocus && !turnRunning", &c));
    assert!(when_matches("terminalFocus || turnRunning", &c));
    assert!(when_matches("!(terminalFocus || previewFocus) && composerFocus", &c));
    assert!(!when_matches("!(composerFocus || previewFocus)", &c));
}

#[test]
fn mesma_tecla_muda_de_comando_com_o_foco_no_terminal() {
    let nada = ctx(&[]);
    let terminal = ctx(&["terminalFocus"]);
    assert_eq!(resolve(DEFAULTS, &tecla("d", true, false), &nada, false), Some("diff.toggle"));
    assert_eq!(resolve(DEFAULTS, &tecla("d", true, false), &terminal, false), Some("terminal.split"));
    assert_eq!(resolve(DEFAULTS, &tecla("n", true, false), &nada, false), Some("chat.new"));
    assert_eq!(resolve(DEFAULTS, &tecla("n", true, false), &terminal, false), Some("terminal.new"));
    assert_eq!(resolve(DEFAULTS, &tecla("k", true, false), &terminal, false), None, "a paleta não abre de dentro do terminal");
    assert_eq!(resolve(DEFAULTS, &tecla("j", true, false), &terminal, false), Some("terminal.toggle"));
    assert_eq!(resolve(DEFAULTS, &tecla("[", true, true), &nada, false), Some("thread.previous"));
    assert_eq!(resolve(DEFAULTS, &tecla("3", true, false), &nada, false), Some("thread.jump.3"));
    assert_eq!(resolve(DEFAULTS, &tecla("k", false, false), &nada, false), None, "sem Ctrl não é atalho");
}

#[test]
fn mod_e_cmd_no_mac_e_ctrl_no_windows() {
    let cmd_k = Pressed { meta: true, key: "k".into(), ..Default::default() };
    assert_eq!(resolve(DEFAULTS, &cmd_k, &ctx(&[]), true), Some("commandPalette.toggle"));
    assert_eq!(resolve(DEFAULTS, &cmd_k, &ctx(&[]), false), None);
}

#[test]
fn rotulo_do_atalho_no_windows_e_no_mac() {
    let s = parse_shortcut("mod+shift+k").unwrap();
    assert_eq!(shortcut_label(&s, false), "Ctrl+Shift+K");
    assert_eq!(shortcut_label(&s, true), "⇧⌘K");
    assert_eq!(shortcut_label(&parse_shortcut("mod+enter").unwrap(), false), "Ctrl+Enter");
    assert_eq!(shortcut_label(&parse_shortcut("alt+arrowup").unwrap(), false), "Alt+↑");
}

#[test]
fn atalho_efetivo_do_comando_respeita_o_contexto() {
    assert_eq!(shortcut_for(DEFAULTS, "chat.new", &ctx(&[])).map(|s| shortcut_label(&s, false)), Some("Ctrl+Shift+O".into()));
    assert_eq!(shortcut_for(DEFAULTS, "diff.toggle", &ctx(&["terminalFocus"])), None);
    assert_eq!(shortcut_for(DEFAULTS, "terminal.split", &ctx(&["terminalFocus"])).map(|s| s.key), Some("d".into()));
}

fn inicios(texto: &str, busca: &str) -> Vec<(usize, usize)> {
    let f = field(texto);
    let t: Vec<char> = fold_query(busca).chars().collect();
    match_token(&f, &t).map(|m| m.ranges).unwrap_or_default()
}

// paletteSearch.test.ts: "treats camelCase, kebab, path, and digit boundaries as word starts"
#[test]
fn camelcase_hifen_caminho_e_numero_comecam_palavra() {
    assert_eq!(inicios("useThreadSearch hook", "search"), vec![(9, 15)]);
    assert_eq!(inicios("fix/sidebar-perf", "perf"), vec![(12, 16)]);
    assert_eq!(inicios("Upgrade to pnpm12", "12"), vec![(15, 17)]);
    assert_eq!(inicios("Fix JSONSchema parsing", "sch"), vec![(8, 11)]);
    assert_eq!(inicios("Fix HTTPServer crash", "ser"), vec![(8, 11)]);
    assert_eq!(inicios("Rename index.ts", ".ts"), vec![(12, 15)]);
}

// paletteSearch.test.ts: "ranks whole words over prefixes over newer mid-word matches" e o ".ts"
#[test]
fn palavra_inteira_vence_comeco_que_vence_meio_de_palavra() {
    let ordem = rank("deploy", &["Redeployment notes", "Deployment checklist", "Deploy timeout"]);
    assert_eq!(ordem.iter().map(|r| r.0).collect::<Vec<_>>(), vec![2, 1, 0]);
    let ts = rank(".ts", &["Fix parser.tsx", "Rename index.ts"]);
    assert_eq!(ts.iter().map(|r| r.0).collect::<Vec<_>>(), vec![1, 0]);
}

// paletteSearch.test.ts: "ci" não acha "Decision log" (meio de palavra precisa de 4 letras)
#[test]
fn busca_curta_nao_casa_no_meio_da_palavra() {
    assert_eq!(score("ci", "Decision log"), None);
    assert!(score("cisi", "Decision log").is_some());
}

#[test]
fn erro_de_digitacao_e_palavras_juntas() {
    let (pontos, pos) = score("githbu", "GitHub actions").unwrap();
    assert_eq!(pontos, 45);
    assert_eq!(pos, (0..6).collect::<Vec<_>>());
    assert!(score("vscode", "Open in VS Code").map(|s| s.0) == Some(60));
    assert_eq!(score("1234", "PR 1243"), None, "números não perdoam erro");
    assert_eq!(score("xithub", "GitHub"), None, "a primeira letra tem de bater");
}

#[test]
fn todas_as_palavras_da_busca_tem_de_casar_sem_acento_nem_maiuscula() {
    assert!(score("nova thr", "Nova thread").is_some());
    assert_eq!(score("nova xyz", "Nova thread"), None);
    let (_, pos) = score("acao", "Configurar Ação").unwrap();
    assert_eq!(pos, (11..15).collect::<Vec<_>>());
    assert_eq!(score("  ", "qualquer"), None);
    assert_eq!(score("\"diff\"", "Mostrar diff").map(|s| s.0), Some(100));
}

#[test]
fn nome_igual_a_busca_vence_palavra_inteira() {
    let ordem = rank("deploy", &["Deploy timeout on Railway", "Deploy"]);
    assert_eq!(ordem[0].0, 1);
    assert_eq!(ordem[0].1, 150);
}

#[test]
fn f6_anda_pelas_areas_visiveis_e_da_a_volta() {
    use Area::*;
    let todas = [Sidebar, Conversation, Composer, Diff, Terminal];
    assert_eq!(next_area(Some(Sidebar), &todas, false), Some(Conversation));
    assert_eq!(next_area(Some(Terminal), &todas, false), Some(Sidebar));
    assert_eq!(next_area(Some(Sidebar), &todas, true), Some(Terminal));
    // Área escondida é pulada.
    let sem_painel = [Sidebar, Conversation, Composer];
    assert_eq!(next_area(Some(Composer), &sem_painel, false), Some(Sidebar));
    assert_eq!(next_area(Some(Diff), &sem_painel, false), Some(Sidebar), "a área atual sumiu: recomeça");
    assert_eq!(next_area(None, &sem_painel, true), Some(Composer));
    assert_eq!(next_area(Some(Composer), &[], false), None);
    assert_eq!(next_area(Some(Composer), &[Composer], false), Some(Composer));
}

#[test]
fn cursor_da_lista_de_threads_nao_da_a_volta() {
    assert_eq!(step_cursor(0, None, true), None);
    assert_eq!(step_cursor(3, None, true), Some(0));
    assert_eq!(step_cursor(3, None, false), Some(2));
    assert_eq!(step_cursor(3, Some(2), true), Some(2));
    assert_eq!(step_cursor(3, Some(0), false), Some(0));
    assert_eq!(step_cursor(3, Some(1), true), Some(2));
    assert_eq!(step_cursor(2, Some(9), true), Some(1), "cursor velho depois de apagar threads");
}
