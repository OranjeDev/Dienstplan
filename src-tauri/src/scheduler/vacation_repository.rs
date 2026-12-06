//! Persistenz und Auswertung der Urlaubs- und Feiertagsverwaltung
//! (Phase 7 / Schritt 3). Rechenlogik steckt in `vacation` und `holidays`;
//! hier werden nur Daten geladen, geprüft und gespeichert.
//!
//! Es gibt keine Standardwerte: Bundesland, Arbeitstage, Urlaubsanspruch und
//! Übertrag bleiben leer, bis sie eingetragen werden.

#[cfg(test)]
use super::holidays::Holiday;
use super::holidays::{FederalState, HolidayCalendar, HolidayOptions};
use super::release_lock::ensure_span_unlocked;
use super::vacation::{calculate, VacationCalculation, VacationEntry, VacationStatus, WorkWeek};
use super::vacation_overview::{
    add_overlap_issues, approved_days_of, blocks_vacation, check_entry, conflict_issue,
    conflict_text, employee_overview, overlapping_active, planned_days_of, StaffRow,
};
pub use super::vacation_overview::{
    ApprovedDay, HolidaySettings, VacationOverview, VacationPreview,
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

pub(crate) fn new_id(prefix: &str) -> String {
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

pub use super::vacation::SpecialDay;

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
        if !blocks_vacation(&kind) {
            continue;
        }
        list.push(conflict_text(parse_date(&date)?, &kind));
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
    let overlaps = overlapping_active(load_entries(connection)?, &probe, exclude_id);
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
    check_entry(input.status, &preview)?;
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
        ensure_span_unlocked(connection, input.start, input.end)?;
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
        ensure_span_unlocked(connection, existing.start, existing.end)?;
    }
    if input.status == VacationStatus::Approved {
        ensure_span_unlocked(connection, input.start, input.end)?;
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
        ensure_span_unlocked(connection, existing.start, existing.end)?;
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
            "SELECT id, TRIM(first_name || ' ' || last_name), active, contract_type FROM employees \
             ORDER BY active DESC, last_name COLLATE NOCASE, first_name COLLATE NOCASE",
        )
        .map_err(db_error("Mitarbeiter konnten nicht geladen werden"))?;
    let staff: Vec<(String, String, bool, String)> = statement
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get::<_, i64>(2)? != 0,
                row.get(3)?,
            ))
        })
        .map_err(db_error("Mitarbeiter konnten nicht geladen werden"))?
        .collect::<Result<_, _>>()
        .map_err(db_error("Mitarbeiter unlesbar"))?;

    let mut employees = Vec::new();
    let mut issues = Vec::new();
    for (id, name, active, contract_type) in staff {
        let row = StaffRow {
            id,
            name,
            active,
            contract_type,
        };
        employees.push(employee_overview(
            row,
            &weeks,
            &entries,
            &calendar,
            year,
            today,
            |id| get_entitlement(connection, id, year),
            &mut issues,
        )?);
    }

    // Überschneidungen und Dienste im genehmigten Urlaub.
    let plain: Vec<VacationEntry> = entries.iter().map(|(e, _)| e.clone()).collect();
    add_overlap_issues(&employees, &plain, &mut issues);
    for entry in plain
        .iter()
        .filter(|e| e.status == VacationStatus::Approved)
    {
        for conflict in
            production_conflicts(connection, &entry.employee_id, entry.start, entry.end)?
        {
            issues.push(conflict_issue(&employees, entry, &conflict));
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
    let entries = load_entries(connection)?;
    Ok(approved_days_of(entries, &weeks, &calendar, from, to))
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
    Ok(planned_days_of(load_entries(connection)?, from, to))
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
