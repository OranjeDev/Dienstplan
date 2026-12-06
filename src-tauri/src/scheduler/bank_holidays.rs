//! Bank-/Versicherungsfeiertage: eine eigene Kategorie des Betriebs, getrennt
//! von den gesetzlichen Feiertagen (`holidays.rs`).
//!
//! Dieses Modul lädt und speichert; die Regeln stehen ohne Datenbankbezug in
//! [`super::bank_holiday_rules`].

use super::bank_holiday_rules::{effective_days, normalize};
pub use super::bank_holiday_rules::{rule_date, BankHoliday, BankHolidaySettings};
use super::vacation_repository::{list_special_days, load_calendar};
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};

const KEY: &str = "bank_holidays";

pub fn get_settings(connection: &Connection) -> Result<BankHolidaySettings, String> {
    let json: Option<String> = connection
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("Einstellung konnte nicht gelesen werden: {error}"))?;
    match json {
        Some(json) => serde_json::from_str(&json)
            .map_err(|error| format!("Bank-/Versicherungsfeiertage sind unlesbar: {error}")),
        None => Ok(BankHolidaySettings::default()),
    }
}

pub fn set_settings(
    connection: &Connection,
    settings: BankHolidaySettings,
) -> Result<BankHolidaySettings, String> {
    let settings = normalize(settings, &list_special_days(connection)?);
    if settings == BankHolidaySettings::default() {
        connection.execute("DELETE FROM app_settings WHERE key = ?1", params![KEY])
    } else {
        connection.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
            params![
                KEY,
                serde_json::to_string(&settings).map_err(|e| e.to_string())?
            ],
        )
    }
    .map_err(|error| {
        format!("Bank-/Versicherungsfeiertage konnten nicht gespeichert werden: {error}")
    })?;
    get_settings(connection)
}

/// Wirksame Bank-/Versicherungsfeiertage im Zeitraum (einschließlich), nach
/// Datum sortiert; gesetzliche Feiertage sind ausgenommen.
pub fn between(
    connection: &Connection,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<BankHoliday>, String> {
    let settings = get_settings(connection)?;
    if settings == BankHolidaySettings::default() {
        return Ok(Vec::new());
    }
    Ok(effective_days(
        &settings,
        list_special_days(connection)?,
        &load_calendar(connection)?,
        from,
        to,
    ))
}
