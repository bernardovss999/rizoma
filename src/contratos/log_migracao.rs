//! O desktop lê estas frases no fim da saída do processo local.
//! Espelha `packages/shared/src/databaseMigrationLog.ts`.

pub const MIGRATIONS_STARTED: &str = "Running database migrations";
pub const MIGRATION_PROGRESS: &str = "Upgrading database";
pub const MIGRATIONS_FINISHED: &str = "Migrations ran successfully";

pub fn is_running_database_migrations(output: &str) -> bool {
    last(output, MIGRATIONS_STARTED).max(last(output, MIGRATION_PROGRESS)) > last(output, MIGRATIONS_FINISHED)
}

fn last(output: &str, needle: &str) -> isize {
    output.rfind(needle).map(|index| index as isize).unwrap_or(-1)
}
