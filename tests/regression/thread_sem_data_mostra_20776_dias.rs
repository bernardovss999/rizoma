use crate::desktop::barra_logica::age_label;

// Thread sem data aparecia como "20776d" na barra lateral (dias desde 1970); agora não mostra idade.
#[test]
fn thread_sem_data_nao_mostra_idade_absurda() {
    for stamp in ["", "   ", "sem data"] {
        assert_eq!(age_label(1_800_000_000_000, stamp), None, "{stamp:?}");
    }
}
