//! Gespeicherte Freigaben lesen und die Sperre freigegebener Monate prüfen.
//!
//! Bewusst unterhalb von Entwurfs-, Urlaubs- und Freigabelogik: Dieses Modul
//! verwendet keines davon und kann deshalb von allen verwendet werden.

pub use super::release_rules::locked_message;
use super::release_rules::{month_label, ReleaseRecord, ReleaseSource};
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};

/// Aktive (freigegebene) Version des Monats.
pub fn active_release(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<Option<ReleaseRecord>, String> {
    Ok(load_releases(connection, year, month)?
        .into_iter()
        .find(|record| record.status == "freigegeben"))
}

/// Fehler, wenn der Kalendermonat des Datums freigegeben ist.
pub fn ensure_date_unlocked(connection: &Connection, date: NaiveDate) -> Result<(), String> {
    match active_release(connection, date.year(), date.month())? {
        Some(release) => Err(locked_message(&release)),
        None => Ok(()),
    }
}

/// Fehler, wenn einer der Monate der Spanne freigegeben ist.
pub fn ensure_span_unlocked(
    connection: &Connection,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<(), String> {
    let mut cursor =
        NaiveDate::from_ymd_opt(start.year(), start.month(), 1).ok_or("Ungültiges Datum")?;
    while cursor <= end {
        if let Some(release) = active_release(connection, cursor.year(), cursor.month())? {
            return Err(format!(
                "{} Genehmigter Urlaub in diesem Zeitraum würde den freigegebenen Plan verändern.",
                locked_message(&release)
            ));
        }
        cursor = if cursor.month() == 12 {
            NaiveDate::from_ymd_opt(cursor.year() + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(cursor.year(), cursor.month() + 1, 1)
        }
        .ok_or("Ungültiges Datum")?;
    }
    Ok(())
}

pub fn ensure_generation_allowed(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<(), String> {
    match active_release(connection, year, month)? {
        Some(release) => Err(format!(
            "{} Es wird nicht automatisch neu generiert.",
            locked_message(&release)
        )),
        None => Ok(()),
    }
}

/// Mitarbeiter mit Diensten in einem freigegebenen Monat dürfen nicht gelöscht
/// werden (das Löschen würde ihre Dienste mitlöschen).
pub fn ensure_employee_deletable(connection: &Connection, employee_id: &str) -> Result<(), String> {
    let months: Vec<(i32, u32)> = {
        let mut statement = connection
            .prepare(
                "SELECT DISTINCT r.plan_year, r.plan_month FROM schedule_releases r \
                 JOIN shifts s ON substr(s.shift_date, 1, 7) = printf('%04d-%02d', r.plan_year, r.plan_month) \
                 WHERE r.status = 'freigegeben' AND s.employee_id = ?1",
            )
            .map_err(db("Freigaben konnten nicht geprüft werden"))?;
        let rows = statement
            .query_map(params![employee_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(db("Freigaben konnten nicht geprüft werden"))?;
        rows.collect::<Result<_, _>>()
            .map_err(db("Freigaben konnten nicht geprüft werden"))?
    };
    if let Some((year, month)) = months.first() {
        return Err(format!(
            "Der Mitarbeiter hat Dienste im freigegebenen Dienstplan {}. Beim Löschen würden diese Dienste entfernt – bitte den Plan zuerst zurückziehen.",
            month_label(*year, *month)
        ));
    }
    Ok(())
}

pub(super) fn db(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

pub(super) fn record_from_row(row: &rusqlite::Row) -> rusqlite::Result<ReleaseRecord> {
    let check_json: String = row.get("check_json")?;
    let source: String = row.get("source")?;
    Ok(ReleaseRecord {
        id: row.get("id")?,
        year: row.get("plan_year")?,
        month: row.get("plan_month")?,
        version: row.get("version")?,
        status: row.get("status")?,
        source: ReleaseSource::from_db(&source),
        draft_id: row.get("draft_id")?,
        planning_model: row.get("planning_model")?,
        fingerprint: row.get("fingerprint")?,
        content_hash: row.get("content_hash")?,
        previous_release_id: row.get("previous_release_id")?,
        approved_by: row.get("approved_by")?,
        approved_at: row.get("approved_at")?,
        withdrawn_by: row.get("withdrawn_by")?,
        approved_by_role: row.get("approved_by_role")?,
        withdrawn_by_role: row.get("withdrawn_by_role")?,
        identity_verified: row.get::<_, i64>("identity_verified")? != 0,
        withdrawn_at: row.get("withdrawn_at")?,
        withdraw_reason: row.get("withdraw_reason")?,
        duties: row.get::<_, i64>("duties")? as u32,
        check: serde_json::from_str(&check_json).ok(),
    })
}

pub(super) const RECORD_SELECT: &str = "SELECT r.*, (SELECT COUNT(*) FROM schedule_release_items i WHERE i.release_id = r.id) AS duties FROM schedule_releases r";

/// Alle Versionen eines Monats, neueste zuerst.
pub fn load_releases(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<Vec<ReleaseRecord>, String> {
    let mut statement = connection
        .prepare(&format!(
            "{RECORD_SELECT} WHERE r.plan_year = ?1 AND r.plan_month = ?2 ORDER BY r.version DESC"
        ))
        .map_err(db("Freigaben konnten nicht geladen werden"))?;
    let rows = statement
        .query_map(params![year, month], record_from_row)
        .map_err(db("Freigaben konnten nicht geladen werden"))?;
    rows.collect::<Result<_, _>>()
        .map_err(db("Freigaben konnten nicht gelesen werden"))
}

pub(super) fn release_by_id(connection: &Connection, id: &str) -> Result<ReleaseRecord, String> {
    connection
        .query_row(
            &format!("{RECORD_SELECT} WHERE r.id = ?1"),
            params![id],
            record_from_row,
        )
        .optional()
        .map_err(db("Freigabe konnte nicht geladen werden"))?
        .ok_or_else(|| format!("Freigabe „{id}“ wurde nicht gefunden."))
}
