//! SQLite-Zugriff auf die Planungseinstellungen von Modell 2 und die
//! Übersicht für die Einstellungsseite.
//!
//! Gespeichert wird ein JSON-Wert unter [`SETTINGS_KEY`] in der bestehenden
//! Tabelle `app_settings` (seit Migration v3) – keine Schemaänderung. Fehlt der
//! Wert oder entspricht er den Standardwerten, wird keine Zeile gespeichert;
//! es gelten die bisherigen festen Werte.

use super::catalog_repository;
use super::employee_repository::load_employees;
use super::planning_settings::PlanningSettings;
use super::settings_overview::build_overview;
#[cfg(test)]
pub use super::settings_overview::eligibility_hint;
pub use super::settings_overview::PlanningSettingsOverview;
use rusqlite::{params, Connection, OptionalExtension};

pub const SETTINGS_KEY: &str = "planning_settings_model2";

fn db_error(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

/// Liest die gespeicherten Einstellungen; ohne Eintrag die Standardwerte.
/// Ein beschädigter Wert wird nicht still ersetzt, sondern als Fehler gemeldet.
pub fn load_planning_settings(connection: &Connection) -> Result<PlanningSettings, String> {
    let stored: Option<String> = connection
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![SETTINGS_KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error(
            "Planungseinstellungen konnten nicht gelesen werden",
        ))?;
    match stored {
        None => Ok(PlanningSettings::default()),
        Some(json) => serde_json::from_str::<PlanningSettings>(&json)
            .map(|settings| settings.normalized())
            .map_err(|error| {
                format!("Gespeicherte Planungseinstellungen sind fehlerhaft: {error}")
            }),
    }
}

/// Prüft und speichert die Einstellungen. Standardwerte entfernen den Eintrag.
/// Einträge für nicht (mehr) vorhandene Positionen werden verworfen. Freigegebene Dienstpläne und
/// bestehende Dienste bleiben unberührt; offene Modell-2-Entwürfe veralten
/// über den Fingerprint.
pub fn save_planning_settings(
    connection: &Connection,
    settings: &PlanningSettings,
) -> Result<PlanningSettings, String> {
    settings.check()?;
    let mut settings = settings.normalized();
    // Nur Positionen des Katalogs (z. B. nach dem Löschen einer Position).
    let catalog = catalog_repository::load_catalog(connection)?;
    settings
        .staffing
        .retain(|entry| catalog.position(&entry.position_id).is_some());
    if settings.is_default() {
        connection
            .execute(
                "DELETE FROM app_settings WHERE key = ?1",
                params![SETTINGS_KEY],
            )
            .map_err(db_error(
                "Planungseinstellungen konnten nicht gespeichert werden",
            ))?;
    } else {
        let json = serde_json::to_string(&settings).map_err(|error| error.to_string())?;
        connection
            .execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
                params![SETTINGS_KEY, json],
            )
            .map_err(db_error("Planungseinstellungen konnten nicht gespeichert werden"))?;
    }
    load_planning_settings(connection)
}

pub fn planning_settings_overview(
    connection: &Connection,
) -> Result<PlanningSettingsOverview, String> {
    let settings = load_planning_settings(connection)?;
    let catalog = catalog_repository::load_catalog(connection)?;
    let permissions = catalog_repository::load_permissions(connection)?;
    let employees = load_employees(connection)?;
    let holidays_configured = super::vacation_repository::get_holiday_settings(connection)?
        .state
        .is_some();

    Ok(build_overview(
        settings,
        &catalog,
        &permissions,
        &employees,
        holidays_configured,
    ))
}
