//! Bank-/Versicherungsfeiertage: eine eigene Kategorie des Betriebs, getrennt
//! von den gesetzlichen Feiertagen (`holidays.rs`).
//!
//! Für **Besetzung und Fairness** gelten an einem solchen Tag die Regeln eines
//! Sonntags ([`rule_date`]). Das Datum selbst bleibt unverändert; Urlaubszählung
//! und die Wochenendpaarung (Sa/So) richten sich weiter nach dem Kalender.
//! Fällt ein Tag auf einen gesetzlichen Feiertag, hat dieser Vorrang.

use super::vacation_repository::{list_special_days, load_calendar};
use crate::database::open_connection;
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::AppHandle;

const KEY: &str = "bank_holidays";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankHoliday {
    pub date: NaiveDate,
    pub name: String,
}

/// Standard: alles aus – ohne Eintrag ändert sich nichts.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BankHolidaySettings {
    /// 24.12. jedes Jahres.
    pub christmas_eve: bool,
    /// 31.12. jedes Jahres.
    pub new_years_eve: bool,
    /// Betriebliche Sondertage, die zusätzlich in diese Kategorie fallen.
    pub special_day_ids: Vec<String>,
}

/// Datum, dessen **Wochentagsregeln** für `date` gelten: an einem
/// Bank-/Versicherungsfeiertag der Sonntag derselben Woche davor.
pub fn rule_date(date: NaiveDate, is_bank_holiday: bool) -> NaiveDate {
    if is_bank_holiday {
        date - Duration::days(i64::from(date.weekday().num_days_from_sunday()))
    } else {
        date
    }
}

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
    mut settings: BankHolidaySettings,
) -> Result<BankHolidaySettings, String> {
    let known = list_special_days(connection)?;
    settings
        .special_day_ids
        .retain(|id| known.iter().any(|day| &day.id == id));
    settings.special_day_ids.sort();
    settings.special_day_ids.dedup();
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
    let mut days = BTreeMap::new();
    for year in from.year()..=to.year() {
        for (active, day, name) in [
            (settings.christmas_eve, 24, "Heiligabend"),
            (settings.new_years_eve, 31, "Silvester"),
        ] {
            if let Some(date) = NaiveDate::from_ymd_opt(year, 12, day).filter(|_| active) {
                days.insert(date, name.to_string());
            }
        }
    }
    for day in list_special_days(connection)? {
        if settings.special_day_ids.contains(&day.id) {
            days.insert(day.date, day.name);
        }
    }
    for holiday in load_calendar(connection)?.between(from, to) {
        days.remove(&holiday.date);
    }
    Ok(days
        .into_iter()
        .filter(|(date, _)| *date >= from && *date <= to)
        .map(|(date, name)| BankHoliday { date, name })
        .collect())
}

#[tauri::command]
pub fn get_bank_holiday_settings_command(app: AppHandle) -> Result<BankHolidaySettings, String> {
    get_settings(&open_connection(&app)?)
}

#[tauri::command]
pub fn set_bank_holiday_settings_command(
    app: AppHandle,
    settings: BankHolidaySettings,
) -> Result<BankHolidaySettings, String> {
    set_settings(&open_connection(&app)?, settings)
}
