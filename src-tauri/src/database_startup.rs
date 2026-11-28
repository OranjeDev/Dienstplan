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
