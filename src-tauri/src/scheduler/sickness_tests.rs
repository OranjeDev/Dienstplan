//! Krankmeldung über einen Zeitraum. Ausschließlich temporäre Datenbanken.

use super::sickness::{record_sickness, ConflictEffect, SicknessConflict, SicknessResult};
use crate::database::{create_schema, insert_shift, Shift};
use crate::migrations::run_migrations;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-sickness-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    connection
        .execute(
            "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
             VALUES ('e1', 'Test', 'e1', 1, 'Alle Dienste', 40)",
            [],
        )
        .unwrap();
    connection
}

fn absence(connection: &Connection, id: &str, date: &str, kind: &str) {
    insert_shift(
        connection,
        Shift {
            id: id.into(),
            employee_id: "e1".into(),
            date: date.into(),
            shift_type: kind.into(),
            note: "Notiz".into(),
            position_id: None,
        },
    )
    .unwrap();
}

fn vacation(connection: &Connection, status: &str, start: &str, end: &str) {
    connection
        .execute(
            "INSERT INTO vacation_entries (id, employee_id, start_date, end_date, status, note, counted_days) \
             VALUES ('v1', 'e1', ?1, ?2, ?3, '', NULL)",
            params![start, end, status],
        )
        .unwrap();
}

/// (Datum, Art, Notiz) aller Einträge.
fn rows(connection: &Connection) -> Vec<(String, String, String)> {
    let mut statement = connection
        .prepare("SELECT shift_date, shift_type, note FROM shifts ORDER BY shift_date")
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn dates(connection: &Connection) -> Vec<String> {
    rows(connection).into_iter().map(|row| row.0).collect()
}

fn record(connection: &Connection, start: &str, end: &str) -> Result<SicknessResult, String> {
    record_sickness(connection, "e1", start, end, None)
}

fn conflicts_of(result: SicknessResult) -> Vec<SicknessConflict> {
    match result {
        SicknessResult::NeedsConfirmation { conflicts } => conflicts,
        other => panic!("Bestätigung erwartet, erhalten: {other:?}"),
    }
}

#[test]
fn fills_every_calendar_day_including_weekend_start_and_end() {
    let connection = database("range");
    // Do 31.12.2026 bis Di 05.01.2027: Wochenende, Feiertag und Jahreswechsel.
    assert_eq!(
        record(&connection, "2026-12-31", "2027-01-05").unwrap(),
        SicknessResult::Saved
    );
    assert_eq!(
        dates(&connection),
        [
            "2026-12-31",
            "2027-01-01",
            "2027-01-02",
            "2027-01-03",
            "2027-01-04",
            "2027-01-05"
        ]
    );
    assert!(rows(&connection).iter().all(|row| row.1 == "Krank"));
}

#[test]
fn single_day_and_repeat_create_no_duplicates() {
    let connection = database("single");
    record(&connection, "2026-12-07", "2026-12-07").unwrap();
    assert_eq!(dates(&connection), ["2026-12-07"]);
    // Vorhandene Krankheitstage sind kein Konflikt und werden nicht verdoppelt.
    assert_eq!(
        record(&connection, "2026-12-07", "2026-12-08").unwrap(),
        SicknessResult::Saved
    );
    assert_eq!(dates(&connection), ["2026-12-07", "2026-12-08"]);
}

#[test]
fn conflict_without_confirmation_changes_nothing() {
    let connection = database("cancel");
    absence(&connection, "a", "2026-12-08", "Urlaub");
    absence(&connection, "b", "2026-12-09", "Frei");
    let before = rows(&connection);
    let conflicts = conflicts_of(record(&connection, "2026-12-07", "2026-12-10").unwrap());
    let shown: Vec<_> = conflicts
        .iter()
        .map(|c| (c.date.as_str(), c.label.as_str(), c.effect))
        .collect();
    assert_eq!(
        shown,
        [
            ("2026-12-08", "Urlaub", ConflictEffect::Replace),
            ("2026-12-09", "Frei", ConflictEffect::Replace)
        ]
    );
    assert_eq!(rows(&connection), before);
}

#[test]
fn confirmation_replaces_entries_and_fills_the_whole_range() {
    let connection = database("confirm");
    absence(&connection, "a", "2026-12-08", "Urlaub");
    let conflicts = conflicts_of(record(&connection, "2026-12-07", "2026-12-09").unwrap());
    let result = record_sickness(
        &connection,
        "e1",
        "2026-12-07",
        "2026-12-09",
        Some(&conflicts),
    )
    .unwrap();
    assert_eq!(result, SicknessResult::Saved);
    let saved = rows(&connection);
    assert_eq!(saved.len(), 3);
    assert!(saved.iter().all(|row| row.1 == "Krank"));
    assert_eq!(saved[1].2, "Notiz");
}

#[test]
fn outdated_confirmation_asks_again() {
    let connection = database("stale");
    absence(&connection, "a", "2026-12-07", "Frei");
    let shown = conflicts_of(record(&connection, "2026-12-07", "2026-12-09").unwrap());
    absence(&connection, "b", "2026-12-09", "Urlaub");
    let before = rows(&connection);
    let result = record_sickness(&connection, "e1", "2026-12-07", "2026-12-09", Some(&shown));
    assert_eq!(conflicts_of(result.unwrap()).len(), 2);
    assert_eq!(rows(&connection), before);
}

#[test]
fn planned_vacation_needs_confirmation_and_stays() {
    let connection = database("planned");
    vacation(&connection, "vorgemerkt", "2026-12-08", "2026-12-08");
    let conflicts = conflicts_of(record(&connection, "2026-12-07", "2026-12-09").unwrap());
    assert_eq!(conflicts[0].effect, ConflictEffect::Keep);
    assert!(rows(&connection).is_empty());
    record_sickness(
        &connection,
        "e1",
        "2026-12-07",
        "2026-12-09",
        Some(&conflicts),
    )
    .unwrap();
    assert_eq!(rows(&connection).len(), 3);
    let status: String = connection
        .query_row("SELECT status FROM vacation_entries", [], |row| row.get(0))
        .unwrap();
    assert_eq!(status, "vorgemerkt");
}

#[test]
fn approved_vacation_blocks_the_whole_range_even_when_confirmed() {
    let connection = database("approved");
    vacation(&connection, "genehmigt", "2026-12-09", "2026-12-10");
    let result = record(&connection, "2026-12-07", "2026-12-10").unwrap();
    let SicknessResult::Blocked { conflicts } = result else {
        panic!("Sperre erwartet, erhalten: {result:?}");
    };
    assert_eq!(conflicts.len(), 2);
    let again = record_sickness(
        &connection,
        "e1",
        "2026-12-07",
        "2026-12-10",
        Some(&conflicts),
    )
    .unwrap();
    assert!(matches!(again, SicknessResult::Blocked { .. }));
    assert!(rows(&connection).is_empty());
}

#[test]
fn failure_midway_rolls_everything_back() {
    let connection = database("rollback");
    absence(&connection, "a", "2026-12-07", "Frei");
    connection
        .execute_batch(
            "CREATE TRIGGER fail_day BEFORE INSERT ON shifts WHEN NEW.shift_date = '2026-12-09' \
             BEGIN SELECT RAISE(ABORT, 'Testfehler'); END;",
        )
        .unwrap();
    let before = rows(&connection);
    let conflicts = conflicts_of(record(&connection, "2026-12-07", "2026-12-10").unwrap());
    let result = record_sickness(
        &connection,
        "e1",
        "2026-12-07",
        "2026-12-10",
        Some(&conflicts),
    );
    assert!(result.unwrap_err().contains("Testfehler"));
    assert_eq!(rows(&connection), before);
}

#[test]
fn invalid_input_is_rejected() {
    let connection = database("invalid");
    assert!(record(&connection, "2026-12-09", "2026-12-07")
        .unwrap_err()
        .contains("Enddatum"));
    assert!(record(&connection, "", "2026-12-07").is_err());
    assert!(record(&connection, "2026-02-30", "2026-03-02").is_err());
    assert!(record(&connection, "2026-01-01", "2206-01-01").is_err());
    assert!(record_sickness(&connection, "fehlt", "2026-12-07", "2026-12-07", None).is_err());
    assert!(rows(&connection).is_empty());
}
