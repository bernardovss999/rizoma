// Navegação do T3 ausente no Rizoma: voltar/avançar, reabrir visão fechada, seleção múltipla, salto por número, adiar.
use super::super::navegacao::*;
use std::collections::BTreeSet;

fn s(v: &str) -> Place {
    Some(v.to_owned())
}

#[test]
fn historico_volta_avanca_e_corta_o_avancar_ao_abrir_algo_novo() {
    let mut h = NavHistory::default();
    assert!(!h.can_back() && !h.can_forward());
    h.visit(s("a"));
    h.visit(s("a"));
    h.visit(s("b"));
    h.visit(None);
    assert!(h.can_back());
    assert_eq!(h.back(|_| true), Some(s("b")));
    assert_eq!(h.back(|_| true), Some(s("a")));
    assert_eq!(h.back(|_| true), None);
    assert_eq!(h.forward(|_| true), Some(s("b")));
    h.visit(s("c"));
    assert!(!h.can_forward(), "abrir algo novo corta o avançar");
    assert_eq!(h.back(|_| true), Some(s("b")));
}

#[test]
fn historico_pula_threads_que_nao_existem_mais() {
    let mut h = NavHistory::default();
    for p in ["a", "b", "c"] {
        h.visit(s(p));
    }
    assert_eq!(h.back(|id| id != "b"), Some(s("a")));
    assert_eq!(h.forward(|id| id != "b"), Some(s("c")));
}

#[test]
fn reabrir_visao_fechada_traz_a_mais_nova_e_descarta_as_invalidas() {
    let mut c = ClosedViews::default();
    c.remember(ClosedView::Diff);
    c.remember(ClosedView::Thread("x".into()));
    c.remember(ClosedView::Terminal);
    c.remember(ClosedView::Diff);
    assert_eq!(c.len(), 3, "fechar de novo a mesma não duplica");
    assert_eq!(c.pop(|_| true), Some(ClosedView::Diff));
    assert_eq!(c.pop(|v| *v != ClosedView::Terminal), Some(ClosedView::Thread("x".into())));
    assert!(c.pop(|_| true).is_none(), "o terminal inválido saiu da pilha");
    for n in 0..30 {
        c.remember(ClosedView::Thread(n.to_string()));
    }
    assert_eq!(c.len(), 20);
}

#[test]
fn selecao_alterna_e_seleciona_intervalo_a_partir_da_ancora() {
    let order: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|x| x.to_string()).collect();
    let mut sel = Selection::default();
    sel.toggle("b");
    sel.range_to("d", &order);
    assert_eq!(sel.keys.iter().cloned().collect::<Vec<_>>(), ["b", "c", "d"]);
    sel.toggle("c");
    assert!(!sel.contains("c"));
    sel.remove(&["b".to_owned()]);
    assert_eq!(sel.len(), 1);
    sel.clear();
    assert!(sel.is_empty() && sel.anchor.is_none());
    sel.range_to("e", &order);
    assert!(sel.contains("e"), "sem âncora, o Shift+clique só seleciona a própria linha");
    let deleted: BTreeSet<String> = ["e".to_owned()].into();
    assert_eq!(keys_to_deselect_after_delete(&["e".into(), "a".into(), "zz".into()], &deleted, |k| k != "zz"), ["e", "zz"]);
}

#[test]
fn salto_por_numero_so_vai_de_1_a_9() {
    assert_eq!(jump_index("thread.jump.1"), Some(0));
    assert_eq!(jump_index("thread.jump.9"), Some(8));
    assert_eq!(jump_index("thread.jump.0"), None);
    assert_eq!(jump_index("thread.jump.10"), None);
    assert_eq!(jump_index("chat.new"), None);
    for (i, c) in JUMP_COMMANDS.iter().enumerate() {
        assert_eq!(jump_index(c), Some(i));
    }
}

#[test]
fn secao_da_thread_adiada_vence_concluida_que_vence_fixada() {
    assert_eq!(section_of(true, true, true), Section::Snoozed);
    assert_eq!(section_of(false, true, true), Section::Settled);
    assert_eq!(section_of(false, false, true), Section::Pinned);
    assert_eq!(section_of(false, false, false), Section::Active);
}

#[test]
fn adiar_oferece_presets_futuros_e_recusa_horario_que_passou() {
    // 2026-11-22 (domingo = 6) às 15h.
    let day = 20_779u64 * 86_400_000;
    let now = day + 15 * 3_600_000;
    assert_eq!(weekday_of(now), 6);
    let presets = snooze_presets(now, weekday_of(now));
    assert_eq!(presets.len(), 4);
    assert_eq!(presets[0].wake_ms, now + 3_600_000);
    assert_eq!(presets[2].wake_ms, day + 86_400_000 + 9 * 3_600_000, "amanhã às 9h");
    assert_eq!(presets[3].wake_ms, day + 86_400_000 + 9 * 3_600_000, "domingo: segunda é amanhã");
    assert!(pick_snooze(&presets, "1h", now).is_some());
    assert!(pick_snooze(&presets, "1h", now + 2 * 3_600_000).is_none(), "o horário já passou");
    assert!(pick_snooze(&presets, "nada", now).is_none());
    assert!(is_snoozed(now + 1, now) && !is_snoozed(now, now));
}

#[test]
fn aviso_de_desfazer_conta_no_plural_e_expira() {
    let one = UndoNotice::new(UndoKind::Archived, vec!["a".into()], 10.0);
    assert_eq!(one.text(), "Thread arquivada");
    let many = UndoNotice::new(UndoKind::Snoozed, vec!["a".into(), "b".into()], 10.0);
    assert_eq!(many.text(), "2 threads adiadas");
    assert!(!many.expired(12.0) && many.expired(19.0));
    assert!(delete_confirmation(3, "x").contains("3 threads"));
    assert!(delete_confirmation(1, "Casa").contains("\"Casa\""));
}

#[test]
fn projetos_fixados_sobem_e_a_ordem_manual_vale_depois() {
    let mut prefs = Prefs::default();
    let all: Vec<String> = ["a", "b", "c", "d"].iter().map(|x| x.to_string()).collect();
    assert_eq!(order_projects(all.clone(), &prefs), all);
    prefs.toggle_pin("c");
    assert_eq!(order_projects(all.clone(), &prefs), ["c", "a", "b", "d"]);
    prefs.move_project(&all, "d", "a");
    assert_eq!(order_projects(all.clone(), &prefs), ["c", "d", "a", "b"]);
    prefs.toggle_pin("c");
    assert!(!prefs.is_pinned("c"));
    let raw = prefs.to_json();
    assert_eq!(Prefs::parse(&raw), prefs);
    assert_eq!(Prefs::parse("lixo"), Prefs::default());
}

// Ctrl+P (filePicker.toggle) estava definido mas sem ação: lista arquivos da pasta, sem as pastas pesadas.
#[test]
fn lista_arquivos_pula_pastas_pesadas() {
    let dir = std::env::temp_dir().join(format!("rizoma-arquivos-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join("src/main.rs"), "x").unwrap();
    std::fs::write(dir.join("README.md"), "x").unwrap();
    std::fs::write(dir.join("node_modules/x/i.js"), "x").unwrap();
    std::fs::write(dir.join(".git/HEAD"), "x").unwrap();
    let mut files = list_files(&dir, 100);
    files.sort();
    assert_eq!(files, vec!["README.md".to_owned(), "src/main.rs".to_owned()]);
    assert_eq!(list_files(&dir, 1).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// A barra não tinha visões salvas (T3: SavedViewsMenu): salvar, substituir pelo mesmo nome, apagar e ler do arquivo.
#[test]
fn visoes_salvas_substituem_apagam_e_voltam_do_arquivo() {
    let mut prefs = Prefs::default();
    let a = SavedView { name: view_name("Atividade", "rizoma", ""), sort: 1, scope: "rizoma".into(), query: String::new() };
    prefs.save_view(a.clone());
    prefs.save_view(SavedView { sort: 0, ..a.clone() });
    assert_eq!(prefs.views.len(), 1);
    assert_eq!(prefs.views[0].sort, 0);
    assert_eq!(view_name("Criação", "", "ola"), "Criação · “ola”");
    let again = Prefs::parse(&prefs.to_json());
    assert_eq!(again, prefs);
    prefs.delete_view(&a.name);
    assert!(prefs.views.is_empty());
}

// A tela de boas-vindas não achava projetos já existentes no PC (T3: projectImport).
#[test]
fn varredura_acha_repositorios_git_sem_entrar_neles() {
    let dir = std::env::temp_dir().join(format!("rizoma-varredura-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a/.git")).unwrap();
    std::fs::create_dir_all(dir.join("a/interno/.git")).unwrap();
    std::fs::create_dir_all(dir.join("grupo/b/.git")).unwrap();
    std::fs::create_dir_all(dir.join("grupo/node_modules/c/.git")).unwrap();
    std::fs::create_dir_all(dir.join("solta")).unwrap();
    let found = crate::t3::boas_vindas::scan_git_projects(&[dir.clone()], 3, 10);
    let names: Vec<String> = found.iter().map(|p| std::path::Path::new(p).strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
    assert_eq!(names, vec!["a".to_owned(), "grupo/b".to_owned()]);
    assert_eq!(crate::t3::boas_vindas::scan_git_projects(&[dir.clone()], 3, 1).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
