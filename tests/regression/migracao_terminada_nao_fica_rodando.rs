// Uma migração só continua aberta se o aviso mais recente não é o de fim.
use crate::contratos::log_migracao::{is_running_database_migrations, MIGRATION_PROGRESS, MIGRATIONS_FINISHED, MIGRATIONS_STARTED};

#[test]
fn o_fim_mais_novo_encerra() {
    assert!(is_running_database_migrations(MIGRATIONS_STARTED));
    assert!(is_running_database_migrations(&format!("{MIGRATIONS_FINISHED}\n{MIGRATION_PROGRESS}")));
    assert!(!is_running_database_migrations(&format!("{MIGRATIONS_STARTED}\n{MIGRATIONS_FINISHED}")));
    assert!(!is_running_database_migrations(""));
}
