//! Versionierte SQLite-Migrationen auf Basis von `PRAGMA user_version`.
//!
//! Ablauf:
//! 1. Das Basisschema (Version 0) wird weiterhin über `create_schema`
//!    (`CREATE TABLE IF NOT EXISTS`) angelegt.
//! 2. Liegt `user_version` unter [`LATEST_VERSION`] und enthält die Datenbank
//!    bereits Daten, wird **vorher** mit `VACUUM INTO` eine konsistente
//!    Sicherung im Ordner `backups` angelegt. Schlägt die Sicherung fehl,
//!    wird keine Migration ausgeführt.
//! 3. Jede Migration läuft in einer eigenen Transaktion und setzt dort auch
//!    `user_version`. Bei einem Fehler wird zurückgerollt.
//! 4. Alle Migrationen sind rein additiv und idempotent.

use rusqlite::{params, Connection, Transaction};
use std::fs;
use std::path::{Path, PathBuf};

/// Höchste von dieser Programmversion unterstützte Schemaversion.
pub const LATEST_VERSION: i64 = 1;

pub fn user_version(connection: &Connection) -> Result<i64, String> {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| format!("Schemaversion konnte nicht gelesen werden: {error}"))
}

/// Prüft, ob in den Basistabellen bereits Daten vorhanden sind.
fn has_user_data(connection: &Connection) -> Result<bool, String> {
    let count: i64 = connection
        .query_row(
            r#"
            SELECT
                (SELECT COUNT(*) FROM employees)
              + (SELECT COUNT(*) FROM free_requests)
              + (SELECT COUNT(*) FROM shifts)
            "#,
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Datenbestand konnte nicht geprüft werden: {error}"))?;

    Ok(count > 0)
}

/// Legt eine konsistente Kopie der Datenbank an und prüft sie.
pub fn backup_database(
    connection: &Connection,
    backup_dir: &Path,
    from_version: i64,
) -> Result<PathBuf, String> {
    fs::create_dir_all(backup_dir).map_err(|error| {
        format!(
            "Sicherungsverzeichnis konnte nicht erstellt werden ({}): {error}",
            backup_dir.display()
        )
    })?;

    let timestamp: String = connection
        .query_row(
            "SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Zeitstempel konnte nicht ermittelt werden: {error}"))?;

    let mut backup_path = backup_dir.join(format!("dienstplan-v{from_version}-{timestamp}.db"));
    let mut suffix = 1;
    while backup_path.exists() {
        backup_path =
            backup_dir.join(format!("dienstplan-v{from_version}-{timestamp}-{suffix}.db"));
        suffix += 1;
    }

    let target = backup_path.to_string_lossy().to_string();
    connection
        .execute("VACUUM INTO ?1", params![target])
        .map_err(|error| format!("Datenbanksicherung fehlgeschlagen ({target}): {error}"))?;

    let backup = Connection::open(&backup_path)
        .map_err(|error| format!("Sicherung konnte nicht geöffnet werden ({target}): {error}"))?;
    let check: String = backup
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|error| format!("Sicherung konnte nicht geprüft werden ({target}): {error}"))?;
    if check != "ok" {
        return Err(format!("Sicherung ist fehlerhaft ({target}): {check}"));
    }

    Ok(backup_path)
}

/// Führt alle ausstehenden Migrationen aus.
///
/// Gibt den Pfad der angelegten Sicherung zurück, falls eine erstellt wurde.
pub fn run_migrations(
    connection: &mut Connection,
    backup_dir: &Path,
) -> Result<Option<PathBuf>, String> {
    let current = user_version(connection)?;

    if current > LATEST_VERSION {
        return Err(format!(
            "Die Datenbank hat Schemaversion {current}, diese Programmversion unterstützt \
             höchstens Version {LATEST_VERSION}. Bitte eine aktuelle Programmversion verwenden."
        ));
    }

    if current == LATEST_VERSION {
        return Ok(None);
    }

    let backup = if has_user_data(connection)? {
        Some(backup_database(connection, backup_dir, current)?)
    } else {
        None
    };

    for version in (current + 1)..=LATEST_VERSION {
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Migration {version}: Transaktion fehlgeschlagen: {error}"))?;

        apply_migration(&transaction, version)
            .map_err(|error| format!("Migration {version} fehlgeschlagen: {error}"))?;

        transaction
            .pragma_update(None, "user_version", version)
            .map_err(|error| format!("Migration {version}: Version nicht gesetzt: {error}"))?;

        transaction
            .commit()
            .map_err(|error| format!("Migration {version}: Commit fehlgeschlagen: {error}"))?;
    }

    Ok(backup)
}

fn apply_migration(transaction: &Transaction, version: i64) -> rusqlite::Result<()> {
    match version {
        1 => migration_v1(transaction),
        _ => Err(rusqlite::Error::InvalidParameterName(format!(
            "Unbekannte Migration {version}"
        ))),
    }
}

fn column_exists(transaction: &Transaction, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut statement = transaction.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn add_column_if_missing(
    transaction: &Transaction,
    table: &str,
    column: &str,
    definition: &str,
) -> rusqlite::Result<()> {
    if !column_exists(transaction, table, column)? {
        transaction.execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {definition};"
        ))?;
    }
    Ok(())
}

/// Migration v1:
/// - Tagdienst-Berechtigung für individuelle Profile
/// - Ausschluss von der automatischen Dienstplanung (inkl. Grund)
/// - Tabellen für gespeicherte Generator-Entwürfe
fn migration_v1(transaction: &Transaction) -> rusqlite::Result<()> {
    add_column_if_missing(transaction, "employees", "individual_day", "INTEGER NOT NULL DEFAULT 0")?;
    add_column_if_missing(
        transaction,
        "employees",
        "exclude_from_auto_planning",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    add_column_if_missing(transaction, "employees", "auto_planning_note", "TEXT NOT NULL DEFAULT ''")?;

    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schedule_drafts (
            id TEXT PRIMARY KEY NOT NULL,
            plan_year INTEGER NOT NULL,
            plan_month INTEGER NOT NULL CHECK (plan_month BETWEEN 1 AND 12),
            status TEXT NOT NULL DEFAULT 'Entwurf'
                CHECK (status IN ('Entwurf', 'Übernommen', 'Verworfen')),
            title TEXT NOT NULL DEFAULT '',
            generator_version TEXT NOT NULL,
            seed INTEGER NOT NULL,
            config_json TEXT NOT NULL,
            report_json TEXT NOT NULL DEFAULT '{}',
            base_fingerprint TEXT NOT NULL,
            is_stale INTEGER NOT NULL DEFAULT 0,
            stale_since TEXT,
            validated_at TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            applied_at TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_schedule_drafts_month
            ON schedule_drafts(plan_year, plan_month, status);

        CREATE TABLE IF NOT EXISTS schedule_draft_assignments (
            id TEXT PRIMARY KEY NOT NULL,
            draft_id TEXT NOT NULL,
            employee_id TEXT NOT NULL,
            shift_date TEXT NOT NULL,
            shift_type TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'generiert'
                CHECK (source IN ('generiert', 'manuell')),
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            FOREIGN KEY (draft_id)
                REFERENCES schedule_drafts(id)
                ON DELETE CASCADE,

            FOREIGN KEY (employee_id)
                REFERENCES employees(id)
                ON DELETE CASCADE,

            UNIQUE (draft_id, employee_id, shift_date)
        );

        CREATE INDEX IF NOT EXISTS idx_draft_assignments_draft
            ON schedule_draft_assignments(draft_id);
        "#,
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::create_schema;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Eindeutiges temporäres Verzeichnis je Test (keine echten Daten).
    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "dienstplan-migration-test-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn v0_database(dir: &Path) -> Connection {
        let connection = Connection::open(dir.join("test.db")).unwrap();
        connection.pragma_update(None, "foreign_keys", "ON").unwrap();
        create_schema(&connection).unwrap();
        connection
    }

    fn insert_test_data(connection: &Connection) {
        connection
            .execute_batch(
                r#"
                INSERT INTO employees (id, first_name, last_name, personnel_number, active,
                    shift_profile, individual_early, individual_late, individual_night,
                    weekly_hours, contract_type, note)
                VALUES ('t1', 'Test', 'Eins', 'P1', 1, 'Individuell', 1, 0, 1, 30.5, 'Teilzeit', 'Notiz'),
                       ('t2', 'Test', 'Zwei', '', 0, 'Nur Spät', 1, 1, 1, 40, 'Vollzeit', '');
                INSERT INTO free_requests (id, employee_id, request_date, request_type, priority, note)
                VALUES ('w1', 't1', '2026-12-24', 'Frei', 'Fest', 'Heiligabend');
                INSERT INTO shifts (id, employee_id, shift_date, shift_type, note)
                VALUES ('s1', 't1', '2026-12-01', 'Früh', ''),
                       ('s2', 't2', '2026-12-01', 'Urlaub', 'x');
                "#,
            )
            .unwrap();
    }

    fn snapshot(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).unwrap();
        let column_count = statement.column_count();
        statement
            .query_map([], |row| {
                let mut values = Vec::new();
                for index in 0..column_count {
                    let value: rusqlite::types::Value = row.get(index)?;
                    values.push(format!("{value:?}"));
                }
                Ok(values.join("|"))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    }

    const EMPLOYEE_BASE_COLUMNS: &str = "SELECT id, first_name, last_name, personnel_number, \
        active, shift_profile, individual_early, individual_late, individual_night, \
        weekly_hours, contract_type, note FROM employees ORDER BY id";

    #[test]
    fn migration_preserves_existing_data_and_sets_defaults() {
        let dir = temp_dir("preserve");
        let mut connection = v0_database(&dir);
        insert_test_data(&connection);

        let employees_before = snapshot(&connection, EMPLOYEE_BASE_COLUMNS);
        let requests_before = snapshot(&connection, "SELECT * FROM free_requests ORDER BY id");
        let shifts_before = snapshot(&connection, "SELECT * FROM shifts ORDER BY id");

        let backup = run_migrations(&mut connection, &dir.join("backups")).unwrap();

        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
        assert_eq!(snapshot(&connection, EMPLOYEE_BASE_COLUMNS), employees_before);
        assert_eq!(snapshot(&connection, "SELECT * FROM free_requests ORDER BY id"), requests_before);
        assert_eq!(snapshot(&connection, "SELECT * FROM shifts ORDER BY id"), shifts_before);

        let defaults = snapshot(
            &connection,
            "SELECT individual_day, exclude_from_auto_planning, auto_planning_note \
             FROM employees ORDER BY id",
        );
        assert_eq!(
            defaults,
            vec![
                "Integer(0)|Integer(0)|Text(\"\")".to_string(),
                "Integer(0)|Integer(0)|Text(\"\")".to_string()
            ]
        );

        // Sicherung existiert und enthält den Stand vor der Migration.
        let backup = backup.expect("Sicherung muss angelegt werden");
        let backup_connection = Connection::open(&backup).unwrap();
        assert_eq!(user_version(&backup_connection).unwrap(), 0);
        assert_eq!(snapshot(&backup_connection, EMPLOYEE_BASE_COLUMNS), employees_before);
        assert_eq!(snapshot(&backup_connection, "SELECT * FROM shifts ORDER BY id"), shifts_before);

        // Neue Tabellen sind vorhanden.
        let tables = snapshot(
            &connection,
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name LIKE 'schedule_draft%' ORDER BY name",
        );
        assert_eq!(
            tables,
            vec![
                "Text(\"schedule_draft_assignments\")".to_string(),
                "Text(\"schedule_drafts\")".to_string()
            ]
        );
    }

    #[test]
    fn migration_is_idempotent() {
        let dir = temp_dir("idempotent");
        let mut connection = v0_database(&dir);
        insert_test_data(&connection);

        assert!(run_migrations(&mut connection, &dir.join("backups")).unwrap().is_some());
        // Zweiter Lauf: nichts zu tun, keine weitere Sicherung.
        assert!(run_migrations(&mut connection, &dir.join("backups")).unwrap().is_none());
        assert_eq!(fs::read_dir(dir.join("backups")).unwrap().count(), 1);

        // Auch ein erneutes Anwenden von v1 auf eine bereits migrierte DB schlägt nicht fehl.
        let transaction = connection.transaction().unwrap();
        migration_v1(&transaction).unwrap();
        transaction.commit().unwrap();
    }

    #[test]
    fn empty_database_is_migrated_without_backup() {
        let dir = temp_dir("empty");
        let mut connection = v0_database(&dir);

        let backup = run_migrations(&mut connection, &dir.join("backups")).unwrap();

        assert!(backup.is_none());
        assert!(!dir.join("backups").exists());
        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
    }

    #[test]
    fn partially_present_columns_are_tolerated() {
        let dir = temp_dir("partial");
        let mut connection = v0_database(&dir);
        connection
            .execute_batch("ALTER TABLE employees ADD COLUMN individual_day INTEGER NOT NULL DEFAULT 0;")
            .unwrap();

        run_migrations(&mut connection, &dir.join("backups")).unwrap();
        assert_eq!(user_version(&connection).unwrap(), LATEST_VERSION);
    }

    #[test]
    fn newer_schema_version_is_rejected() {
        let dir = temp_dir("newer");
        let mut connection = v0_database(&dir);
        connection
            .pragma_update(None, "user_version", LATEST_VERSION + 1)
            .unwrap();

        assert!(run_migrations(&mut connection, &dir.join("backups")).is_err());
    }

    #[test]
    fn deleting_a_draft_cascades_to_assignments() {
        let dir = temp_dir("cascade");
        let mut connection = v0_database(&dir);
        insert_test_data(&connection);
        run_migrations(&mut connection, &dir.join("backups")).unwrap();

        connection
            .execute_batch(
                r#"
                INSERT INTO schedule_drafts (id, plan_year, plan_month, generator_version, seed,
                    config_json, base_fingerprint)
                VALUES ('d1', 2026, 12, 'test', 1, '{}', 'fp');
                INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type)
                VALUES ('a1', 'd1', 't1', '2026-12-02', 'Spät');
                DELETE FROM schedule_drafts WHERE id = 'd1';
                "#,
            )
            .unwrap();

        let remaining: i64 = connection
            .query_row("SELECT COUNT(*) FROM schedule_draft_assignments", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
        // Produktive Dienste bleiben unberührt.
        let shifts: i64 = connection
            .query_row("SELECT COUNT(*) FROM shifts", [], |row| row.get(0))
            .unwrap();
        assert_eq!(shifts, 2);
    }
}
