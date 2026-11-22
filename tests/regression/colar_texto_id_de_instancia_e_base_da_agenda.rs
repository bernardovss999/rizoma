// Atalho de colar como texto, id de instância e base da worktree da agenda, como no client-runtime.
use serde_json::json;

use crate::contratos::cliente::{
    derive_available_instance_id, descriptor_string_value, is_paste_as_text_shortcut,
    schedule_time_zone_label, scheduled_task_worktree_base_ref, traits_trigger_label, RefName,
};

fn reference(name: &str, is_default: bool) -> RefName {
    RefName { name: name.to_owned(), is_default }
}

#[test]
fn colar_como_texto_segue_a_letra_no_teclado_latino() {
    assert!(is_paste_as_text_shortcut("М", Some("KeyV"), false, true, false, true, false));
    assert!(!is_paste_as_text_shortcut("k", Some("KeyV"), false, true, false, true, false));
    assert!(is_paste_as_text_shortcut("V", Some("Period"), false, true, false, true, false));
}

#[test]
fn id_de_instancia_nao_passa_de_64_e_base_da_agenda_cai_em_main() {
    let existing = ["acpRegistry_gemini", "acpRegistry_gemini_2"];
    assert_eq!(derive_available_instance_id("acpRegistry_gemini", &existing), "acpRegistry_gemini_3");
    let long_base = format!("acpRegistry_{}", "a".repeat(48));
    assert_eq!(derive_available_instance_id(&long_base, &[&long_base]).chars().count(), 62);

    let refs = [reference("master", true)];
    assert_eq!(scheduled_task_worktree_base_ref(" release ", &refs), "release");
    assert_eq!(
        scheduled_task_worktree_base_ref("", &[reference("feature", false), reference("master", true)]),
        "master"
    );
    assert_eq!(scheduled_task_worktree_base_ref(" ", &[reference("origin/develop", true)]), "origin/develop");
    assert_eq!(
        scheduled_task_worktree_base_ref("", &[reference("feature", false), reference("master", false)]),
        "master"
    );
    assert_eq!(scheduled_task_worktree_base_ref("", &[reference("origin/master", false)]), "origin/master");
    assert_eq!(
        scheduled_task_worktree_base_ref("", &[reference("master", false), reference("main", false)]),
        "main"
    );
    assert_eq!(scheduled_task_worktree_base_ref("", &[]), "main");
}

#[test]
fn fuso_curto_e_rotulo_de_pensando_sem_inventar_valor() {
    assert_eq!(schedule_time_zone_label(None, None), None);
    assert_eq!(schedule_time_zone_label(Some("Unsupported/Zone"), None), None);
    assert_eq!(schedule_time_zone_label(Some("Etc/UTC"), None).as_deref(), Some("UTC"));
    assert_eq!(schedule_time_zone_label(Some("America/Los_Angeles"), None).as_deref(), Some("PT"));
    assert_eq!(
        schedule_time_zone_label(Some("America/Los_Angeles"), Some("2027-01-15T17:00:00Z")).as_deref(),
        Some("PST")
    );
    assert_eq!(
        schedule_time_zone_label(Some("America/Los_Angeles"), Some("2027-07-15T16:00:00Z")).as_deref(),
        Some("PDT")
    );

    let thinking = json!({
        "id": "thinking",
        "label": "Thinking",
        "type": "select",
        "options": [
            { "id": "low", "label": "Low" },
            { "id": "high", "label": "High" },
            { "id": "max", "label": "Max" }
        ]
    });
    assert_eq!(traits_trigger_label(&thinking), "Thinking");
    assert_eq!(descriptor_string_value(&thinking), None);
    let mut with_default = thinking.clone();
    with_default["options"][1]["isDefault"] = json!(true);
    assert_eq!(traits_trigger_label(&with_default), "High");
    assert_eq!(descriptor_string_value(&with_default).as_deref(), Some("high"));
    let mut low = thinking.clone();
    low["currentValue"] = json!("low");
    assert_eq!(traits_trigger_label(&low), "Low");
    let mut effort = thinking.clone();
    effort["id"] = json!("effort");
    assert_eq!(traits_trigger_label(&effort), "");
    assert_eq!(descriptor_string_value(&effort), None);
}
