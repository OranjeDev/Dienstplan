//! Persistenz und Auswertung der Urlaubs- und Feiertagsverwaltung
//! (Phase 7 / Schritt 3). Rechenlogik steckt in `vacation` und `holidays`;
//! hier werden nur Daten geladen, geprüft und gespeichert.
//!
//! Es gibt keine Standardwerte: Bundesland, Arbeitstage, Urlaubsanspruch und
//! Übertrag bleiben leer, bis sie eingetragen werden.

use super::holidays::{FederalState, Holiday, HolidayCalendar, HolidayOptions};
use super::vacation::{
    balance, calculate, overlapping_pairs, DayDecision, VacationBalance, VacationCalculation,
    VacationEntry, VacationStatus, WorkWeek,
};
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

fn db_error(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

fn parse_date(value: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| format!("Ungültiges Datum: {value}"))
}

fn new_id(prefix: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{prefix}{nanos:x}{:x}",
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

// ---------------------------------------------------------------------------
// Feiertagseinstellungen
// ---------------------------------------------------------------------------

const KEY_STATE: &str = "holiday_state";
const KEY_OPTIONS: &str = "holiday_options";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HolidaySettings {
    /// Kürzel des Bundeslandes; `None` = nicht festgelegt (keine Feiertage).
    pub state: Option<String>,
    pub state_name: Option<String>,
    pub options: HolidayOptions,
}

fn setting(connection: &Connection, key: &str) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error("Einstellung konnte nicht gelesen werden"))
}

pub fn get_holiday_settings(connection: &Connection) -> Result<HolidaySettings, String> {
    let state = setting(connection, KEY_STATE)?
        .as_deref()
        .and_then(FederalState::from_code);
    let options = setting(connection, KEY_OPTIONS)?
        .and_then(|json| serde_json::from_str::<HolidayOptions>(&json).ok())
        .unwrap_or_default();
    Ok(HolidaySettings {
        state: state.map(|s| s.code().to_string()),
        state_name: state.map(|s| s.name().to_string()),
        options,
    })
}

pub fn set_holiday_settings(
    connection: &Connection,
    state: Option<&str>,
    options: HolidayOptions,
) -> Result<HolidaySettings, String> {
    match state.map(str::trim).filter(|s| !s.is_empty()) {
        Some(code) => {
            let parsed = FederalState::from_code(code)
                .ok_or_else(|| format!("Unbekanntes Bundesland „{code}“."))?;
            connection
                .execute(
                    "INSERT INTO app_settings (key, value) VALUES (?1, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
                    params![KEY_STATE, parsed.code()],
                )
                .map_err(db_error("Bundesland konnte nicht gespeichert werden"))?;
        }
        None => {
            connection
                .execute(
                    "DELETE FROM app_settings WHERE key = ?1",
                    params![KEY_STATE],
                )
                .map_err(db_error("Bundesland konnte nicht entfernt werden"))?;
        }
    }
    connection
        .execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
            params![
                KEY_OPTIONS,
                serde_json::to_string(&options).map_err(|e| e.to_string())?
            ],
        )
        .map_err(db_error(
            "Feiertagsoptionen konnten nicht gespeichert werden",
        ))?;
    get_holiday_settings(connection)
}

/// Feiertagskalender des Betriebs (ohne Bundesland: leer).
pub fn load_calendar(connection: &Connection) -> Result<HolidayCalendar, String> {
    let settings = get_holiday_settings(connection)?;
    Ok(HolidayCalendar::new(
        settings.state.as_deref().and_then(FederalState::from_code),
        settings.options,
    ))
}

// ---------------------------------------------------------------------------
// Betriebliche Sondertage (getrennt von gesetzlichen Feiertagen)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialDay {
    pub id: String,
    pub date: NaiveDate,
    pub name: String,
    pub note: String,
}

pub fn list_special_days(connection: &Connection) -> Result<Vec<SpecialDay>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, special_date, name, note FROM company_special_days ORDER BY special_date",
        )
        .map_err(db_error("Sondertage konnten nicht geladen werden"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(db_error("Sondertage konnten nicht geladen werden"))?;
    let mut result = Vec::new();
    for row in rows {
        let (id, date, name, note) = row.map_err(db_error("Sondertag unlesbar"))?;
        result.push(SpecialDay {
            id,
            date: parse_date(&date)?,
            name,
            note,
        });
    }
    Ok(result)
}

pub fn add_special_day(
    connection: &Connection,
    date: NaiveDate,
    name: &str,
    note: &str,
) -> Result<Vec<SpecialDay>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Ein Sondertag braucht einen Namen.".to_string());
    }
    connection
        .execute(
            "INSERT INTO company_special_days (id, special_date, name, note) VALUES (?1, ?2, ?3, ?4)",
            params![new_id("sd"), date.to_string(), name, note.trim()],
        )
        .map_err(|error| {
            if error.to_string().contains("UNIQUE") {
                format!("Für den {} ist bereits ein Sondertag eingetragen.", date.format("%d.%m.%Y"))
            } else {
                format!("Sondertag konnte nicht gespeichert werden: {error}")
            }
        })?;
    list_special_days(connection)
}

pub fn delete_special_day(connection: &Connection, id: &str) -> Result<Vec<SpecialDay>, String> {
    connection
        .execute(
            "DELETE FROM company_special_days WHERE id = ?1",
            params![id],
        )
        .map_err(db_error("Sondertag konnte nicht gelöscht werden"))?;
    list_special_days(connection)
}

// ---------------------------------------------------------------------------
// Arbeitstage und Ansprüche
// ---------------------------------------------------------------------------

pub fn load_work_weeks(connection: &Connection) -> Result<BTreeMap<String, WorkWeek>, String> {
    let mut statement = connection
        .prepare("SELECT employee_id, weekdays FROM employee_work_week")
        .map_err(db_error("Arbeitstage konnten nicht geladen werden"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(db_error("Arbeitstage konnten nicht geladen werden"))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (id, mask) = row.map_err(db_error("Arbeitstage unlesbar"))?;
        map.insert(id, WorkWeek(mask as u8));
    }
    Ok(map)
}

/// Setzt die vertraglichen Arbeitstage (`None` entfernt die Angabe).
pub fn set_work_week(
    connection: &Connection,
    employee_id: &str,
    weekdays: Option<u8>,
) -> Result<(), String> {
    ensure_employee(connection, employee_id)?;
    match weekdays {
        Some(mask) => {
            if mask == 0 || mask > 0b111_1111 {
                return Err("Mindestens ein Arbeitstag pro Woche ist nötig.".to_string());
            }
            connection
                .execute(
                    "INSERT INTO employee_work_week (employee_id, weekdays) VALUES (?1, ?2) \
                     ON CONFLICT(employee_id) DO UPDATE SET weekdays = excluded.weekdays, updated_at = CURRENT_TIMESTAMP",
                    params![employee_id, mask],
                )
                .map_err(db_error("Arbeitstage konnten nicht gespeichert werden"))?;
        }
        None => {
            let active: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM vacation_entries WHERE employee_id = ?1 AND status IN ('vorgemerkt', 'genehmigt')",
                    params![employee_id],
                    |row| row.get(0),
                )
                .map_err(db_error("Urlaubseinträge konnten nicht geprüft werden"))?;
            if active > 0 {
                return Err("Die Arbeitstage können nicht entfernt werden, solange vorgemerkter oder genehmigter Urlaub eingetragen ist: Ohne Arbeitstage ließe sich der Urlaub nicht mehr berechnen. Bitte zuerst den Urlaub stornieren oder die Arbeitstage ändern.".to_string());
            }
            connection
                .execute(
                    "DELETE FROM employee_work_week WHERE employee_id = ?1",
                    params![employee_id],
                )
                .map_err(db_error("Arbeitstage konnten nicht entfernt werden"))?;
        }
    }
    Ok(())
}

fn ensure_employee(connection: &Connection, employee_id: &str) -> Result<(), String> {
    let exists: bool = connection
        .query_row(
            "SELECT COUNT(*) FROM employees WHERE id = ?1",
            params![employee_id],
            |row| Ok(row.get::<_, i64>(0)? > 0),
        )
        .map_err(db_error("Mitarbeiter konnte nicht geprüft werden"))?;
    if exists {
        Ok(())
    } else {
        Err(format!("Unbekannter Mitarbeiter „{employee_id}“."))
    }
}

pub fn get_entitlement(
    connection: &Connection,
    employee_id: &str,
    year: i32,
) -> Result<(Option<f64>, Option<f64>), String> {
    Ok(connection
        .query_row(
            "SELECT entitlement_days, carry_over_days FROM vacation_entitlements WHERE employee_id = ?1 AND year = ?2",
            params![employee_id, year],
            |row| Ok((row.get::<_, Option<f64>>(0)?, row.get::<_, Option<f64>>(1)?)),
        )
        .optional()
        .map_err(db_error("Urlaubsanspruch konnte nicht gelesen werden"))?
        .unwrap_or((None, None)))
}

pub fn set_entitlement(
    connection: &Connection,
    employee_id: &str,
    year: i32,
    entitlement: Option<f64>,
    carry_over: Option<f64>,
) -> Result<(), String> {
    ensure_employee(connection, employee_id)?;
    for (label, value) in [("Jahresanspruch", entitlement), ("Übertrag", carry_over)] {
        if let Some(value) = value {
            if !(0.0..=366.0).contains(&value) || !value.is_finite() {
                return Err(format!("{label} muss zwischen 0 und 366 Tagen liegen."));
            }
        }
    }
    if entitlement.is_none() && carry_over.is_none() {
        connection
            .execute(
                "DELETE FROM vacation_entitlements WHERE employee_id = ?1 AND year = ?2",
                params![employee_id, year],
            )
            .map_err(db_error("Urlaubsanspruch konnte nicht entfernt werden"))?;
        return Ok(());
    }
    connection
        .execute(
            "INSERT INTO vacation_entitlements (employee_id, year, entitlement_days, carry_over_days) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(employee_id, year) DO UPDATE SET entitlement_days = excluded.entitlement_days, \
             carry_over_days = excluded.carry_over_days, updated_at = CURRENT_TIMESTAMP",
            params![employee_id, year, entitlement, carry_over],
        )
        .map_err(db_error("Urlaubsanspruch konnte nicht gespeichert werden"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Urlaubseinträge
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInput {
    #[serde(default)]
    pub id: String,
    pub employee_id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub status: VacationStatus,
    #[serde(default)]
    pub note: String,
}

pub fn load_entries(connection: &Connection) -> Result<Vec<(VacationEntry, Option<u32>)>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, employee_id, start_date, end_date, status, note, counted_days \
             FROM vacation_entries ORDER BY employee_id, start_date, id",
        )
        .map_err(db_error("Urlaubseinträge konnten nicht geladen werden"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<i64>>(6)?,
            ))
        })
        .map_err(db_error("Urlaubseinträge konnten nicht geladen werden"))?;
    let mut result = Vec::new();
    for row in rows {
        let (id, employee_id, start, end, status, note, counted) =
            row.map_err(db_error("Urlaubseintrag unlesbar"))?;
        let status = VacationStatus::from_db(&status)
            .ok_or_else(|| format!("Unbekannter Urlaubsstatus „{status}“."))?;
        result.push((
            VacationEntry {
                id,
                employee_id,
                start: parse_date(&start)?,
                end: parse_date(&end)?,
                status,
                note,
            },
            counted.map(|c| c as u32),
        ));
    }
    Ok(result)
}

fn work_week_of(connection: &Connection, employee_id: &str) -> Result<WorkWeek, String> {
    Ok(load_work_weeks(connection)?
        .get(employee_id)
        .copied()
        .unwrap_or(WorkWeek::UNSET))
}

/// Vorschau einer Urlaubsberechnung inklusive Überschneidungen und
/// Konflikten mit bestehenden Einträgen. Schreibt nichts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationPreview {
    pub calculation: VacationCalculation,
    pub work_week_label: String,
    pub holidays_configured: bool,
    /// Aktive Einträge desselben Mitarbeiters, die sich überschneiden.
    pub overlaps: Vec<VacationEntry>,
    /// Bestehende Dienste/Abwesenheiten im Zeitraum (Datum, Beschreibung).
    pub conflicts: Vec<String>,
}

fn production_conflicts(
    connection: &Connection,
    employee_id: &str,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare(
            "SELECT shift_date, shift_type FROM shifts WHERE employee_id = ?1 AND shift_date BETWEEN ?2 AND ?3 ORDER BY shift_date",
        )
        .map_err(db_error("Dienste konnten nicht geprüft werden"))?;
    let rows = statement
        .query_map(
            params![employee_id, start.to_string(), end.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(db_error("Dienste konnten nicht geprüft werden"))?;
    let mut list = Vec::new();
    for row in rows {
        let (date, kind) = row.map_err(db_error("Dienst unlesbar"))?;
        // Urlaub (gleiche Abwesenheit) und „Frei“ (weicht dem Urlaub) sind kein Konflikt.
        if kind == "Urlaub" || kind == "Frei" {
            continue;
        }
        let date = parse_date(&date)?;
        list.push(format!(
            "{}: bereits „{kind}“ eingetragen",
            date.format("%d.%m.%Y")
        ));
    }
    Ok(list)
}

pub fn preview(
    connection: &Connection,
    employee_id: &str,
    start: NaiveDate,
    end: NaiveDate,
    exclude_id: Option<&str>,
) -> Result<VacationPreview, String> {
    ensure_employee(connection, employee_id)?;
    let calendar = load_calendar(connection)?;
    let week = work_week_of(connection, employee_id)?;
    let calculation = calculate(start, end, week, &calendar)?;
    let probe = VacationEntry {
        id: String::new(),
        employee_id: employee_id.to_string(),
        start,
        end,
        status: VacationStatus::Planned,
        note: String::new(),
    };
    let overlaps = load_entries(connection)?
        .into_iter()
        .map(|(entry, _)| entry)
        .filter(|entry| {
            entry.employee_id == employee_id
                && entry.is_active()
                && Some(entry.id.as_str()) != exclude_id
                && entry.overlaps(&probe)
        })
        .collect();
    Ok(VacationPreview {
        calculation,
        work_week_label: week.label(),
        holidays_configured: calendar.state.is_some(),
        overlaps,
        conflicts: production_conflicts(connection, employee_id, start, end)?,
    })
}

fn validate_entry(
    connection: &Connection,
    input: &EntryInput,
    exclude_id: Option<&str>,
) -> Result<VacationCalculation, String> {
    let (active,): (bool,) = connection
        .query_row(
            "SELECT active FROM employees WHERE id = ?1",
            params![input.employee_id],
            |row| Ok((row.get::<_, i64>(0)? != 0,)),
        )
        .optional()
        .map_err(db_error("Mitarbeiter konnte nicht geprüft werden"))?
        .ok_or_else(|| format!("Unbekannter Mitarbeiter „{}“.", input.employee_id))?;
    if !active {
        return Err(
            "Für inaktive Mitarbeiter können keine Urlaubseinträge angelegt werden.".to_string(),
        );
    }
    let preview = preview(
        connection,
        &input.employee_id,
        input.start,
        input.end,
        exclude_id,
    )?;
    if input.status != VacationStatus::Cancelled {
        if let Some(overlap) = preview.overlaps.first() {
            return Err(format!(
                "Der Zeitraum überschneidet sich mit einem bestehenden Urlaub ({} – {}).",
                overlap.start.format("%d.%m.%Y"),
                overlap.end.format("%d.%m.%Y")
            ));
        }
    }
    // Genehmigter Urlaub darf nie stillschweigend Dienste verdrängen: Bei
    // Kollisionen wird nichts gespeichert und nichts gelöscht.
    if input.status == VacationStatus::Approved && !preview.conflicts.is_empty() {
        let shown: Vec<&str> = preview
            .conflicts
            .iter()
            .take(5)
            .map(String::as_str)
            .collect();
        let more = preview.conflicts.len().saturating_sub(shown.len());
        return Err(format!(
            "Der Urlaub kann nicht genehmigt werden, weil im Zeitraum bereits Dienste oder Abwesenheiten eingetragen sind: {}{}. Bitte diese Einträge zuerst im Dienstplan ändern oder löschen – es wird nichts automatisch gelöscht oder verschoben. Als „vorgemerkt“ kann der Urlaub gespeichert werden.",
            shown.join("; "),
            if more > 0 { format!(" (und {more} weitere)") } else { String::new() }
        ));
    }
    Ok(preview.calculation)
}

pub fn create_entry(
    connection: &Connection,
    mut input: EntryInput,
) -> Result<VacationEntry, String> {
    if input.id.trim().is_empty() {
        input.id = new_id("v");
    }
    if input.status == VacationStatus::Cancelled {
        return Err(
            "Ein neuer Urlaubseintrag kann nicht direkt storniert angelegt werden.".to_string(),
        );
    }
    if input.status == VacationStatus::Approved {
        super::release::ensure_span_unlocked(connection, input.start, input.end)?;
    }
    let calculation = validate_entry(connection, &input, None)?;
    connection
        .execute(
            "INSERT INTO vacation_entries (id, employee_id, start_date, end_date, status, note, counted_days) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![input.id, input.employee_id, input.start.to_string(), input.end.to_string(), input.status.as_db(), input.note.trim(), calculation.counted],
        )
        .map_err(db_error("Urlaubseintrag konnte nicht gespeichert werden"))?;
    entry_by_id(connection, &input.id)
}

pub fn update_entry(connection: &Connection, input: EntryInput) -> Result<VacationEntry, String> {
    let existing = entry_by_id(connection, &input.id)?;
    if existing.status == VacationStatus::Cancelled {
        return Err("Ein stornierter Urlaubseintrag kann nicht mehr geändert werden.".to_string());
    }
    if input.employee_id != existing.employee_id {
        return Err(
            "Der Mitarbeiter eines Urlaubseintrags kann nicht gewechselt werden.".to_string(),
        );
    }
    // Genehmigter Urlaub (alt oder neu) darf einen freigegebenen Plan nicht still verändern.
    if existing.status == VacationStatus::Approved {
        super::release::ensure_span_unlocked(connection, existing.start, existing.end)?;
    }
    if input.status == VacationStatus::Approved {
        super::release::ensure_span_unlocked(connection, input.start, input.end)?;
    }
    let calculation = validate_entry(connection, &input, Some(&input.id))?;
    connection
        .execute(
            "UPDATE vacation_entries SET start_date = ?2, end_date = ?3, status = ?4, note = ?5, counted_days = ?6, \
             updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![input.id, input.start.to_string(), input.end.to_string(), input.status.as_db(), input.note.trim(), calculation.counted],
        )
        .map_err(db_error("Urlaubseintrag konnte nicht gespeichert werden"))?;
    entry_by_id(connection, &input.id)
}

/// Storniert einen Eintrag (bleibt als Verlauf erhalten, wirkt nirgends mehr).
pub fn cancel_entry(connection: &Connection, id: &str) -> Result<VacationEntry, String> {
    let existing = entry_by_id(connection, id)?;
    if existing.status == VacationStatus::Approved {
        super::release::ensure_span_unlocked(connection, existing.start, existing.end)?;
    }
    connection
        .execute("UPDATE vacation_entries SET status = 'storniert', updated_at = CURRENT_TIMESTAMP WHERE id = ?1", params![id])
        .map_err(db_error("Urlaubseintrag konnte nicht storniert werden"))?;
    entry_by_id(connection, id)
}

fn entry_by_id(connection: &Connection, id: &str) -> Result<VacationEntry, String> {
    load_entries(connection)?
        .into_iter()
        .map(|(entry, _)| entry)
        .find(|entry| entry.id == id)
        .ok_or_else(|| format!("Urlaubseintrag „{id}“ wurde nicht gefunden."))
}

// ---------------------------------------------------------------------------
// Jahresübersicht
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub entry: VacationEntry,
    /// Aktuell berechnete Tage (nach Arbeitstagen und Feiertagskalender).
    pub counted: Option<u32>,
    /// Beim Speichern berechnete Tage.
    pub stored_counted: Option<u32>,
    pub days: Vec<DayDecision>,
    /// Fehlermeldung, falls die Berechnung nicht möglich ist (z. B. Arbeitstage fehlen).
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeVacation {
    pub employee_id: String,
    pub name: String,
    pub active: bool,
    pub contract_type: String,
    pub weekly_hours: f64,
    pub work_week: u8,
    pub work_week_label: String,
    pub work_week_set: bool,
    pub balance: VacationBalance,
    pub entries: Vec<EntryView>,
    /// Fehlende Stammdaten (nur aktive Mitarbeiter): `workWeek`, `entitlement`,
    /// `carryOver` (Übertrag für das Jahr noch nicht eingetragen/geprüft).
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationIssue {
    pub employee_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationOverview {
    pub year: i32,
    pub settings: HolidaySettings,
    pub holidays: Vec<Holiday>,
    pub special_days: Vec<SpecialDay>,
    pub employees: Vec<EmployeeVacation>,
    /// Konsistenzprüfung (Überschneidungen, Dienste im genehmigten Urlaub, …).
    pub issues: Vec<VacationIssue>,
}

pub fn overview(
    connection: &Connection,
    year: i32,
    today: NaiveDate,
) -> Result<VacationOverview, String> {
    let settings = get_holiday_settings(connection)?;
    let calendar = load_calendar(connection)?;
    let weeks = load_work_weeks(connection)?;
    let entries = load_entries(connection)?;
    let first = NaiveDate::from_ymd_opt(year, 1, 1).ok_or("Ungültiges Jahr")?;
    let last = NaiveDate::from_ymd_opt(year, 12, 31).ok_or("Ungültiges Jahr")?;

    let mut statement = connection
        .prepare(
            "SELECT id, TRIM(first_name || ' ' || last_name), active, contract_type, weekly_hours FROM employees \
             ORDER BY active DESC, last_name COLLATE NOCASE, first_name COLLATE NOCASE",
        )
        .map_err(db_error("Mitarbeiter konnten nicht geladen werden"))?;
    let staff: Vec<(String, String, bool, String, f64)> = statement
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get::<_, i64>(2)? != 0,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .map_err(db_error("Mitarbeiter konnten nicht geladen werden"))?
        .collect::<Result<_, _>>()
        .map_err(db_error("Mitarbeiter unlesbar"))?;

    let mut employees = Vec::new();
    let mut issues = Vec::new();
    for (id, name, active, contract_type, weekly_hours) in staff {
        let week = weeks.get(&id).copied().unwrap_or(WorkWeek::UNSET);
        let mut views = Vec::new();
        let mut calculated: Vec<(VacationEntry, VacationCalculation)> = Vec::new();
        for (entry, stored) in entries.iter().filter(|(e, _)| e.employee_id == id) {
            match calculate(entry.start, entry.end, week, &calendar) {
                Ok(calculation) => {
                    views.push(EntryView {
                        entry: entry.clone(),
                        counted: Some(calculation.counted),
                        stored_counted: *stored,
                        days: calculation.days.clone(),
                        error: None,
                    });
                    if entry.is_active() && stored.is_some() && *stored != Some(calculation.counted)
                    {
                        issues.push(VacationIssue {
                            employee_id: id.clone(),
                            message: format!(
                                "{name}: Urlaub {}–{} wurde mit {} Tagen gespeichert, nach den aktuellen Arbeitstagen/Feiertagen sind es {}.",
                                entry.start.format("%d.%m."),
                                entry.end.format("%d.%m.%Y"),
                                stored.unwrap_or(0),
                                calculation.counted
                            ),
                        });
                    }
                    calculated.push((entry.clone(), calculation));
                }
                Err(error) => {
                    views.push(EntryView {
                        entry: entry.clone(),
                        counted: None,
                        stored_counted: *stored,
                        days: Vec::new(),
                        error: Some(error.clone()),
                    });
                    if entry.is_active() {
                        issues.push(VacationIssue {
                            employee_id: id.clone(),
                            message: format!("{name}: {error}"),
                        });
                    }
                }
            }
        }
        // Nur Einträge, die das Jahr berühren, in der Jahresansicht.
        views.retain(|v| v.entry.start <= last && v.entry.end >= first);
        let (entitlement, carry) = get_entitlement(connection, &id, year)?;
        employees.push(EmployeeVacation {
            employee_id: id,
            name,
            active,
            contract_type,
            weekly_hours,
            work_week: week.0,
            work_week_label: week.label(),
            work_week_set: week.is_set(),
            balance: balance(year, entitlement, carry, today, &calculated),
            entries: views,
            missing: if active {
                let mut missing = Vec::new();
                if !week.is_set() {
                    missing.push("workWeek".to_string());
                }
                if entitlement.is_none() {
                    missing.push("entitlement".to_string());
                }
                if carry.is_none() {
                    missing.push("carryOver".to_string());
                }
                missing
            } else {
                Vec::new()
            },
        });
    }

    // Überschneidungen und Dienste im genehmigten Urlaub.
    let name_of = |employee_id: &str| {
        employees
            .iter()
            .find(|e| e.employee_id == employee_id)
            .map(|e| e.name.clone())
            .unwrap_or_default()
    };
    let plain: Vec<VacationEntry> = entries.iter().map(|(e, _)| e.clone()).collect();
    for (a, b) in overlapping_pairs(&plain) {
        if let (Some(x), Some(y)) = (
            plain.iter().find(|e| e.id == a),
            plain.iter().find(|e| e.id == b),
        ) {
            issues.push(VacationIssue {
                employee_id: x.employee_id.clone(),
                message: format!(
                    "{}: Urlaubseinträge {}–{} und {}–{} überschneiden sich.",
                    name_of(&x.employee_id),
                    x.start.format("%d.%m."),
                    x.end.format("%d.%m.%Y"),
                    y.start.format("%d.%m."),
                    y.end.format("%d.%m.%Y")
                ),
            });
        }
    }
    for entry in plain
        .iter()
        .filter(|e| e.status == VacationStatus::Approved)
    {
        for conflict in
            production_conflicts(connection, &entry.employee_id, entry.start, entry.end)?
        {
            issues.push(VacationIssue {
                employee_id: entry.employee_id.clone(),
                message: format!(
                    "{}: im genehmigten Urlaub ({}–{}) – {conflict}",
                    name_of(&entry.employee_id),
                    entry.start.format("%d.%m."),
                    entry.end.format("%d.%m.%Y")
                ),
            });
        }
    }

    Ok(VacationOverview {
        year,
        settings,
        holidays: calendar.between(first, last),
        special_days: list_special_days(connection)?,
        employees,
        issues,
    })
}

// ---------------------------------------------------------------------------
// Anbindung an die Planung
// ---------------------------------------------------------------------------

/// Ein Tag genehmigten Urlaubs für die Planung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedDay {
    pub employee_id: String,
    pub date: NaiveDate,
    /// Gezählter Urlaubstag (8 h Gutschrift) – sonst Tag der Spanne ohne
    /// Abzug und Gutschrift (frei, Feiertag).
    pub counted: bool,
}

/// Alle Tage genehmigter Urlaubseinträge im Zeitraum (ganze Spanne). Einträge,
/// deren Arbeitstage fehlen, liefern keine Tage (Berechnung nicht möglich);
/// sie erscheinen in der Konsistenzprüfung der Urlaubsplanung.
pub fn approved_days(
    connection: &Connection,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<ApprovedDay>, String> {
    let calendar = load_calendar(connection)?;
    let weeks = load_work_weeks(connection)?;
    let mut result = Vec::new();
    for (entry, _) in load_entries(connection)? {
        if entry.status != VacationStatus::Approved || entry.end < from || entry.start > to {
            continue;
        }
        let week = weeks
            .get(&entry.employee_id)
            .copied()
            .unwrap_or(WorkWeek::UNSET);
        let Ok(calculation) = calculate(entry.start, entry.end, week, &calendar) else {
            continue;
        };
        for day in calculation
            .days
            .into_iter()
            .filter(|d| d.date >= from && d.date <= to)
        {
            result.push(ApprovedDay {
                employee_id: entry.employee_id.clone(),
                date: day.date,
                counted: day.counted,
            });
        }
    }
    Ok(result)
}

/// Liegt der Tag in einer genehmigten Urlaubsspanne des Mitarbeiters? Prüft die
/// ganze Spanne (auch vertraglich freie Tage und Feiertage), unabhängig davon,
/// ob die Arbeitstage bereits festgelegt sind.
pub fn has_approved_vacation(
    connection: &Connection,
    employee_id: &str,
    date: NaiveDate,
) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM vacation_entries WHERE employee_id = ?1 AND status = 'genehmigt' \
             AND start_date <= ?2 AND end_date >= ?2",
            params![employee_id, date.to_string()],
            |row| Ok(row.get::<_, i64>(0)? > 0),
        )
        .map_err(db_error("Urlaub konnte nicht geprüft werden"))
}

/// Vorgemerkter Urlaub (noch keine feste Abwesenheit) im Zeitraum – nur für die
/// Anzeige in der Monatsansicht.
pub fn planned_days(
    connection: &Connection,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<(String, NaiveDate)>, String> {
    let mut result = Vec::new();
    for (entry, _) in load_entries(connection)? {
        if entry.status != VacationStatus::Planned || entry.end < from || entry.start > to {
            continue;
        }
        let mut date = entry.start.max(from);
        while date <= entry.end.min(to) {
            result.push((entry.employee_id.clone(), date));
            date += chrono::Duration::days(1);
        }
    }
    Ok(result)
}

/// Feiertage eines Monats (Kalender des Betriebs).
#[cfg(test)]
pub fn holidays_in_month(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<Vec<Holiday>, String> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).ok_or("Ungültiger Monat")?;
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .ok_or("Ungültiger Monat")?;
    Ok(load_calendar(connection)?.between(first, next - chrono::Duration::days(1)))
}

#[allow(dead_code)]
fn year_of(date: NaiveDate) -> i32 {
    date.year()
}
