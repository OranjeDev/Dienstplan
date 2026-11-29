//! Krankmeldung über einen Zeitraum. Je Kalendertag (auch Wochenenden und freie
//! Tage) entsteht ein normaler `Krank`-Eintrag in `shifts`; geschrieben wird
//! ausschließlich über `insert_shift`/`save_shift`, damit deren Regeln gelten.

use super::vacation::MAX_ENTRY_DAYS;
use super::vacation_repository::{has_approved_vacation, load_entries, new_id};
use crate::database::{ensure_month_unlocked, insert_shift, open_connection, save_shift, Shift};
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

const SICK: &str = "Krank";

/// Was beim Bestätigen mit dem vorhandenen Eintrag eines Tages geschieht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictEffect {
    /// Der Dienstplaneintrag wird durch „Krank“ ersetzt.
    Replace,
    /// Vorgemerkter Urlaub (nur Anzeige) bleibt unverändert bestehen.
    Keep,
    /// Genehmigter Urlaub: Eintragen ist nicht möglich.
    Block,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SicknessConflict {
    pub date: String,
    pub label: String,
    pub effect: ConflictEffect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum SicknessResult {
    /// Zeitraum vollständig eingetragen.
    Saved,
    /// Nichts geändert: Bestätigung dieser Konflikte erforderlich.
    NeedsConfirmation { conflicts: Vec<SicknessConflict> },
    /// Nichts geändert: genehmigter Urlaub im Zeitraum.
    Blocked { conflicts: Vec<SicknessConflict> },
}

fn db_error(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

fn parse_date(value: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| format!("Ungültiges Datum: {value}"))
}

fn existing_shift(
    connection: &Connection,
    employee_id: &str,
    date: &str,
) -> Result<Option<Shift>, String> {
    connection
        .query_row(
            "SELECT id, shift_type, note, position_id FROM shifts WHERE employee_id = ?1 AND shift_date = ?2",
            params![employee_id, date],
            |row| {
                Ok(Shift {
                    id: row.get(0)?,
                    employee_id: employee_id.to_string(),
                    date: date.to_string(),
                    shift_type: row.get(1)?,
                    note: row.get(2)?,
                    position_id: row.get(3)?,
                })
            },
        )
        .optional()
        .map_err(db_error("Dienst konnte nicht geprüft werden"))
}

/// Trägt `start` bis `end` (beide einschließlich) als krank ein – ganz oder gar
/// nicht. `confirmed` ist die dem Benutzer angezeigte Konfliktliste; weicht der
/// aktuelle Stand davon ab, wird erneut nachgefragt statt geschrieben.
pub fn record_sickness(
    connection: &Connection,
    employee_id: &str,
    start: &str,
    end: &str,
    confirmed: Option<&[SicknessConflict]>,
) -> Result<SicknessResult, String> {
    let start = parse_date(start)?;
    let end = parse_date(end)?;
    if end < start {
        return Err("Das Enddatum liegt vor dem Startdatum.".to_string());
    }
    if (end - start).num_days() + 1 > MAX_ENTRY_DAYS {
        return Err(format!(
            "Eine Krankmeldung darf höchstens {MAX_ENTRY_DAYS} Kalendertage umfassen."
        ));
    }

    // Prüfen und Schreiben in derselben Transaktion; ohne `commit` wird alles verworfen.
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(db_error("Krankmeldung konnte nicht begonnen werden"))?;
    let known: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM employees WHERE id = ?1",
            params![employee_id],
            |row| row.get(0),
        )
        .map_err(db_error("Mitarbeiter konnte nicht geprüft werden"))?;
    if known == 0 {
        return Err(format!("Unbekannter Mitarbeiter „{employee_id}“."));
    }

    let vacations = load_entries(&transaction)?;
    let mut conflicts = Vec::new();
    let mut writes = Vec::new();
    for day in start.iter_days().take_while(|day| *day <= end) {
        let date = day.to_string();
        ensure_month_unlocked(&transaction, &date)?;
        let existing = existing_shift(&transaction, employee_id, &date)?;
        let mut add = |label: String, effect| {
            conflicts.push(SicknessConflict {
                date: date.clone(),
                label,
                effect,
            })
        };

        if has_approved_vacation(&transaction, employee_id, day)? {
            add("Urlaub (genehmigt)".to_string(), ConflictEffect::Block);
            continue;
        }
        if vacations.iter().any(|(entry, _)| {
            entry.employee_id == employee_id
                && entry.status == super::vacation::VacationStatus::Planned
                && entry.start <= day
                && day <= entry.end
        }) {
            add("Urlaub (vorgemerkt)".to_string(), ConflictEffect::Keep);
        }
        match existing {
            // Bereits krank: unverändert lassen, kein doppelter Eintrag.
            Some(shift) if shift.shift_type == SICK => {}
            Some(shift) => {
                let label = match shift.shift_type.as_str() {
                    "Frei" | "Urlaub" => shift.shift_type.clone(),
                    other => format!("Dienst {other}"),
                };
                add(label, ConflictEffect::Replace);
                writes.push((date, Some(shift)));
            }
            None => writes.push((date, None)),
        }
    }

    if conflicts.iter().any(|c| c.effect == ConflictEffect::Block) {
        return Ok(SicknessResult::Blocked { conflicts });
    }
    if !conflicts.is_empty() && confirmed != Some(conflicts.as_slice()) {
        return Ok(SicknessResult::NeedsConfirmation { conflicts });
    }

    for (date, existing) in writes {
        match existing {
            // Wie im Zelldialog: Notiz bleibt, Position und Zeiten entfallen.
            Some(mut shift) => {
                shift.shift_type = SICK.to_string();
                shift.position_id = None;
                save_shift(&transaction, shift)?;
            }
            None => {
                insert_shift(
                    &transaction,
                    Shift {
                        id: new_id("k"),
                        employee_id: employee_id.to_string(),
                        date,
                        shift_type: SICK.to_string(),
                        note: String::new(),
                        position_id: None,
                    },
                )?;
            }
        }
    }
    transaction
        .commit()
        .map_err(db_error("Krankmeldung konnte nicht gespeichert werden"))?;
    Ok(SicknessResult::Saved)
}

#[tauri::command]
pub fn record_sickness_command(
    app: AppHandle,
    employee_id: String,
    start: String,
    end: String,
    confirmed: Option<Vec<SicknessConflict>>,
) -> Result<SicknessResult, String> {
    record_sickness(
        &open_connection(&app)?,
        &employee_id,
        &start,
        &end,
        confirmed.as_deref(),
    )
}
