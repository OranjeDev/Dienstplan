//! Prüfungen beim Start: Eine fehlende oder beschädigte Datenbank wird **nie**
//! durch eine leere ersetzt, wenn es Spuren einer bestehenden Installation gibt.

use rusqlite::{Connection, OpenFlags};
use std::path::Path;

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

/// Ergebnis der Startprüfung. Bei einem Fehler sind Anmeldung und Erstzugang gesperrt.
pub struct StartupState {
    error: Option<String>,
}

impl StartupState {
    pub fn new(error: Option<String>) -> StartupState {
        StartupState { error }
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn ensure_ok(&self) -> Result<(), String> {
        match &self.error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}
