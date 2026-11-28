//! Datenbankprüfungen beim Start; eine bestehende Installation wird nicht durch
//! eine leere Datenbank ersetzt.

use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use tauri::State;

/// Neu angelegt werden darf nur, wenn weder Datenbank noch Schlüsseldateien
/// noch Sicherungen vorhanden sind (echte Erstinstallation).
pub fn check_database(path: &Path) -> Result<(), String> {
    if !path.exists() {
        let traces = path.with_extension("keystore").exists()
            || path.with_extension("cardkey").exists()
            || path
                .parent()
                .map(|dir| dir.join("backups"))
                .and_then(|dir| std::fs::read_dir(dir).ok())
                .is_some_and(|mut entries| entries.next().is_some());
        if traces {
            return Err(format!(
                "Die Datenbank fehlt ({}), es gibt aber Schlüsseldateien oder Sicherungen einer bestehenden Installation. Es wurde nichts neu angelegt. Bitte die Datenbank aus einer Sicherung wiederherstellen.",
                path.display()
            ));
        }
        return Ok(());
    }
    let damaged = || {
        format!(
            "Die Datenbank ist beschädigt oder nicht lesbar ({}). Es wurde nichts verändert. Bitte aus einer Sicherung wiederherstellen.",
            path.display()
        )
    };
    let length = std::fs::metadata(path).map_err(|_| damaged())?.len();
    if length == 0 {
        return Err(damaged());
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|_| damaged())?;
    let result: String = connection
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|_| damaged())?;
    if result != "ok" {
        return Err(damaged());
    }
    Ok(())
}

/// Ergebnis der Datenbankinitialisierung, damit die Oberfläche Startfehler anzeigen kann.
pub struct DatabaseStartupState {
    error: Option<String>,
}

impl DatabaseStartupState {
    pub fn new(error: Option<String>) -> DatabaseStartupState {
        DatabaseStartupState { error }
    }
}

#[tauri::command]
pub fn database_startup_error_command(state: State<'_, DatabaseStartupState>) -> Option<String> {
    state.error.clone()
}

#[cfg(test)]
mod tests {
    //! Startprüfung: Eine fehlende, leere oder beschädigte Datenbank wird nie
    //! still durch eine leere ersetzt. Nur temporäre Verzeichnisse, nie die
    //! echte Datenbank. `check_database` selbst legt nichts an und ändert nichts.

    use super::*;
    use crate::database::create_schema;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Eindeutiges temporäres Verzeichnis je Test (keine echten Daten).
    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "dienstplan-startup-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Gültige Datenbank mit Schema und einer Testzeile.
    fn valid_database(dir: &Path) -> PathBuf {
        let path = dir.join("dienstplan.db");
        let connection = Connection::open(&path).unwrap();
        create_schema(&connection).unwrap();
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name) VALUES ('e1', 'Test', 'Person')",
                [],
            )
            .unwrap();
        drop(connection);
        path
    }

    #[test]
    fn a_true_first_installation_is_allowed_and_nothing_is_created() {
        let dir = temp_dir("fresh");
        let path = dir.join("dienstplan.db");
        assert!(check_database(&path).is_ok(), "echte Erstinstallation");
        assert!(!path.exists(), "die Prüfung legt keine Datei an");
        // Ein leerer Sicherungsordner ist noch keine bestehende Installation.
        std::fs::create_dir_all(dir.join("backups")).unwrap();
        assert!(check_database(&path).is_ok());
        assert!(!path.exists());
    }

    #[test]
    fn a_valid_database_passes_unchanged() {
        let dir = temp_dir("valid");
        let path = valid_database(&dir);
        let before = std::fs::read(&path).unwrap();
        assert!(check_database(&path).is_ok());
        assert_eq!(std::fs::read(&path).unwrap(), before, "Datei unverändert");
    }

    #[test]
    fn a_missing_database_with_backups_is_not_recreated() {
        let dir = temp_dir("missing-backup");
        let backups = dir.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(
            backups.join("dienstplan-v5-20261101-000000.db"),
            b"sicherung",
        )
        .unwrap();
        let path = dir.join("dienstplan.db");
        let error = check_database(&path).unwrap_err();
        assert!(error.contains("fehlt"), "{error}");
        assert!(error.contains("Sicherung"), "{error}");
        assert!(!path.exists(), "keine neue leere Datenbank");
    }

    #[test]
    fn a_missing_database_with_leftover_key_files_is_not_recreated() {
        for extension in ["keystore", "cardkey"] {
            let dir = temp_dir(extension);
            let path = dir.join("dienstplan.db");
            std::fs::write(path.with_extension(extension), b"alt").unwrap();
            let error = check_database(&path).unwrap_err();
            assert!(error.contains("fehlt"), "{extension}: {error}");
            assert!(!path.exists(), "{extension}: keine neue leere Datenbank");
        }
    }

    #[test]
    fn an_empty_database_file_is_reported_and_left_alone() {
        let dir = temp_dir("empty");
        let path = dir.join("dienstplan.db");
        std::fs::write(&path, b"").unwrap();
        let error = check_database(&path).unwrap_err();
        assert!(error.contains("beschädigt"), "{error}");
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            0,
            "bleibt leer, wird nicht befüllt"
        );
    }

    #[test]
    fn a_file_that_is_not_a_database_is_reported_and_left_alone() {
        let dir = temp_dir("garbage");
        let path = dir.join("dienstplan.db");
        let garbage = b"das ist keine Datenbank, aber auch nicht leer".repeat(100);
        std::fs::write(&path, &garbage).unwrap();
        let error = check_database(&path).unwrap_err();
        assert!(error.contains("beschädigt"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), garbage, "Datei unverändert");
    }

    #[test]
    fn a_database_with_damaged_pages_is_reported_and_left_alone() {
        let dir = temp_dir("damaged");
        let path = valid_database(&dir);
        // Kopf bleibt gültig, die Seiten dahinter werden überschrieben.
        let mut bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 8192, "mehrere Seiten");
        for byte in &mut bytes[4096..] {
            *byte = 0xA5;
        }
        std::fs::write(&path, &bytes).unwrap();
        let error = check_database(&path).unwrap_err();
        assert!(error.contains("beschädigt"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "Datei unverändert");
    }
}
