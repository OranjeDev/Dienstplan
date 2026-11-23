//! Übergangsbetrieb (planning_model = 3) auf Schema v2 – Entscheidungen T1–T5.
//! Nur temporäre SQLite-Dateien mit erfundenen Testdaten.

use super::model::{ConflictCode, Severity, ShiftKind};
use super::repository::*;
use super::validate::PlanStatus;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn d(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn is_weekend(date: NaiveDate) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

/// Nachbildung der realen Ausgangslage mit erfundenen Daten: 16 aktive
/// Mitarbeiter (u. a. „Nur Nacht“ und „Individuell“ Früh+Spät), keine
/// Ausschlüsse, eine gesetzte Positionsberechtigung, ein historischer
/// Positionsdienst im Vormonat und ein alter Entwurf (Modell 1) im November.
fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-transitional-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();

    let insert = |id: &str, profile: &str| {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, 'Test', ?1, 1, ?2, 40)",
                params![id, profile],
            )
            .unwrap();
    };
    for n in 1..=14 {
        insert(&format!("e{n:02}"), "Alle Dienste");
    }
    insert("night", "Nur Nacht");
    insert("indiv", "Individuell");

    let setup = r#"
            UPDATE employees SET individual_early = 1, individual_day = 0, individual_late = 1,
                individual_night = 0 WHERE id = 'indiv';
            INSERT INTO employee_position_permissions (employee_id, position_id, allowed)
                SELECT 'e01', id, 1 FROM positions WHERE code = 'LF';
            INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, position_id,
                snapshot_code, snapshot_start_min, snapshot_duration_min, snapshot_night_rules)
                SELECT 'hist', 'e02', '2026-11-20', 'LF', 'historisch', id, 'LF', 360, 480, 0
                FROM positions WHERE code = 'LF';
            INSERT INTO schedule_drafts (id, plan_year, plan_month, generator_version, seed,
                config_json, base_fingerprint, planning_model)
            VALUES ('alt', 2026, 11, '1.0.0', 1, '@CONFIG@', 'fp', 1);
            INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type)
            VALUES ('alt-a1', 'alt', 'e03', '2026-11-03', 'Tag');
            "#
        .replace("@CONFIG@", &legacy_config_json());
    connection.execute_batch(&setup).unwrap();
    connection
}

/// Konfiguration im Format vor dieser Änderung (ohne Feld `workdays`).
fn legacy_config_json() -> String {
    let mut value = serde_json::to_value(super::model::PlannerConfig::default()).unwrap();
    for shift in value["shifts"].as_array_mut().unwrap() {
        shift.as_object_mut().unwrap().remove("workdays");
    }
    value.to_string()
}

fn table(connection: &Connection, sql: &str) -> Vec<String> {
    let mut statement = connection.prepare(sql).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| {
            let mut values = Vec::new();
            for index in 0..columns {
                let value: rusqlite::types::Value = row.get(index)?;
                values.push(format!("{value:?}"));
            }
            Ok(values.join("|"))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

/// Daten, die der Übergangsgenerator nie verändern darf.
fn protected_state(connection: &Connection) -> Vec<Vec<String>> {
    [
        "SELECT * FROM shift_definitions ORDER BY id",
        "SELECT * FROM positions ORDER BY id",
        "SELECT * FROM employee_position_permissions ORDER BY employee_id, position_id",
        "SELECT * FROM employees ORDER BY id",
        "SELECT * FROM free_requests ORDER BY id",
        "SELECT * FROM schedule_drafts WHERE id = 'alt'",
        "SELECT * FROM schedule_draft_assignments WHERE draft_id = 'alt'",
        "SELECT * FROM shifts WHERE id = 'hist'",
    ]
    .iter()
    .map(|sql| table(connection, sql))
    .collect()
}

fn generate(connection: &mut Connection, seed: u64) -> DraftDetail {
    generate_draft(connection, 2026, 12, seed, &mut |_| {}).unwrap()
}

#[test]
fn transitional_model_generate_edit_validate_apply_on_schema_v2() {
    let mut connection = database("full");
    let protected = protected_state(&connection);
    let shifts_before = table(&connection, "SELECT * FROM shifts ORDER BY id");

    // Generieren: Modell 3, nur Schichttypen, Tag nur Mo–Fr, keine Positionen.
    let detail = generate(&mut connection, 21);
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_TRANSITIONAL);
    assert_eq!(
        detail.report.plan.status,
        PlanStatus::Complete,
        "{:?}",
        detail.report.plan.open_slots
    );
    assert_eq!(detail.report.plan.summary.required_slots, 271);
    assert_eq!(
        detail.report.plan.summary.excluded_employees, 0,
        "keine automatischen Ausschlüsse"
    );
    assert_eq!(detail.report.plan.summary.plannable_employees, 16);
    assert!(detail
        .assignments
        .iter()
        .all(|a| ShiftKind::ALL.contains(&a.shift)));
    assert!(
        !detail
            .assignments
            .iter()
            .any(|a| a.shift == ShiftKind::Day && is_weekend(a.date)),
        "Tag nur Mo–Fr"
    );
    let weekdays = (1..=31)
        .map(|day| d(2026, 12, day))
        .filter(|date| !is_weekend(*date))
        .count();
    assert_eq!(
        detail
            .assignments
            .iter()
            .filter(|a| a.shift == ShiftKind::Day)
            .count(),
        weekdays
    );
    let positioned: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM schedule_draft_assignments WHERE draft_id = ?1 AND position_id IS NOT NULL",
            params![detail.draft.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        positioned, 0,
        "keine Positionszuordnung – IK3 wird nicht eingeplant"
    );

    // Individuelle Berechtigungen der Schichtprofile werden berücksichtigt.
    assert!(detail
        .assignments
        .iter()
        .filter(|a| a.employee_id == "night")
        .all(|a| a.shift == ShiftKind::Night));
    assert!(detail
        .assignments
        .iter()
        .filter(|a| a.employee_id == "indiv")
        .all(|a| matches!(a.shift, ShiftKind::Early | ShiftKind::Late)));
    // Alle aktiven Mitarbeiter sind verfügbar und werden eingeplant.
    for id in (1..=14)
        .map(|n| format!("e{n:02}"))
        .chain(["night".into(), "indiv".into()])
    {
        assert!(
            detail.assignments.iter().any(|a| a.employee_id == id),
            "{id} wird eingeplant"
        );
    }

    assert_eq!(
        protected_state(&connection),
        protected,
        "Katalog/Berechtigungen/Mitarbeiter/alter Entwurf unverändert"
    );
    assert_eq!(
        table(&connection, "SELECT * FROM shifts ORDER BY id"),
        shifts_before,
        "Generieren ändert keine Dienste"
    );

    // Bearbeiten und Prüfen.
    let first = detail.assignments[0].clone();
    let edited = update_draft_assignment(
        &connection,
        &detail.draft.id,
        &first.employee_id,
        first.date,
        None,
    )
    .unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Incomplete);
    let edited = update_draft_assignment(
        &connection,
        &detail.draft.id,
        &first.employee_id,
        first.date,
        Some(first.shift),
    )
    .unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Complete);
    validate_draft(&connection, &detail.draft.id).unwrap();
    let rechecked = revalidate_draft(&mut connection, &detail.draft.id).unwrap();
    assert!(!rechecked.draft.is_stale);

    // Übernehmen: historische Angaben, keine Positions-ID.
    let result = apply_draft(&mut connection, &detail.draft.id, false).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Applied, "{}", result.message);
    assert_eq!(result.inserted, 271);
    let applied = table(
        &connection,
        "SELECT shift_type, snapshot_code, snapshot_start_min, snapshot_duration_min, snapshot_night_rules, \
         position_id IS NULL FROM shifts WHERE id <> 'hist' GROUP BY 1, 2, 3, 4, 5, 6 ORDER BY 1",
    );
    assert_eq!(
        applied,
        vec![
            "Text(\"Früh\")|Text(\"Früh\")|Integer(360)|Integer(480)|Integer(0)|Integer(1)",
            "Text(\"Nacht\")|Text(\"Nacht\")|Integer(1320)|Integer(480)|Integer(1)|Integer(1)",
            "Text(\"Spät\")|Text(\"Spät\")|Integer(840)|Integer(480)|Integer(0)|Integer(1)",
            "Text(\"Tag\")|Text(\"Tag\")|Integer(480)|Integer(480)|Integer(0)|Integer(1)",
        ]
    );
    assert_eq!(
        protected_state(&connection),
        protected,
        "auch nach der Übernahme unverändert"
    );
}

#[test]
fn legacy_model_1_stays_locked_next_to_transitional_drafts() {
    let mut connection = database("legacy");
    let protected = protected_state(&connection);
    let transitional = generate(&mut connection, 22);
    assert_eq!(
        transitional.draft.planning_model,
        PLANNING_MODEL_TRANSITIONAL
    );

    assert_eq!(
        apply_draft(&mut connection, "alt", true).unwrap().outcome,
        ApplyOutcome::LegacyModel
    );
    assert!(revalidate_draft(&mut connection, "alt").is_err());
    assert!(validate_draft(&connection, "alt").is_err());
    assert!(update_draft_assignment(&connection, "alt", "e03", d(2026, 11, 3), None).is_err());
    assert_eq!(protected_state(&connection), protected);
}

#[test]
fn manual_day_shift_on_weekend_is_invalid_in_transitional_draft() {
    let mut connection = database("weekend");
    let detail = generate(&mut connection, 23);
    let saturday = d(2026, 12, 12);
    let free = (1..=14)
        .map(|n| format!("e{n:02}"))
        .find(|id| {
            !detail
                .assignments
                .iter()
                .any(|a| &a.employee_id == id && a.date == saturday)
        })
        .unwrap();

    let edited = update_draft_assignment(
        &connection,
        &detail.draft.id,
        &free,
        saturday,
        Some(ShiftKind::Day),
    )
    .unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Invalid);
    assert!(edited
        .report
        .plan
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::ShiftNotOnWorkday && c.severity == Severity::Error));
    assert_eq!(
        apply_draft(&mut connection, &detail.draft.id, true)
            .unwrap()
            .outcome,
        ApplyOutcome::Invalid
    );
}

#[test]
fn stored_configs_without_workdays_remain_readable() {
    let connection = database("config");
    let detail = get_draft(&connection, "alt").unwrap();
    assert_eq!(
        detail.draft.planning_model,
        super::catalog::PLANNING_MODEL_LEGACY
    );
    assert_eq!(detail.assignments.len(), 1);
}
