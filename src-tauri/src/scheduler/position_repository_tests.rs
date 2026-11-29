//! Entwürfe im positionsbasierten Modell (2) auf Datenbankebene:
//! Veralten, „Erneut prüfen“, Übernahme – und Modell 3 bleibt unverändert.
//! Entwürfe werden von Hand in SQLite angelegt (kein Generator).

use super::calendar::MonthContext;
use super::catalog::{PositionPermission, PLANNING_MODEL_POSITIONS};
use super::catalog_repository::{self as catalog_repo};
use super::model::{ConflictCode, PlannerConfig, Severity};
use super::repository::*;
use super::validate::PlanStatus;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-position-repo-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    for n in 1..=16 {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, 'Test', ?1, 1, 'Alle Dienste', 40)",
                params![format!("e{n:02}")],
            )
            .unwrap();
    }
    connection
}

fn position_id(connection: &Connection, code: &str) -> String {
    connection
        .query_row(
            "SELECT id FROM positions WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .unwrap()
}

fn permit(connection: &Connection, employee: &str, code: &str) {
    catalog_repo::set_permission(
        connection,
        &PositionPermission {
            employee_id: employee.into(),
            position_id: position_id(connection, code),
            allowed: true,
        },
    )
    .unwrap();
}

/// Legt einen Modell-2-Entwurf für 12/2026 mit den angegebenen Diensten an.
fn insert_position_draft(connection: &Connection, id: &str, assignments: &[(&str, &str, &str)]) {
    let context = MonthContext::new(2026, 12).unwrap();
    let fingerprint =
        fingerprint_for_model(connection, &context, PLANNING_MODEL_POSITIONS).unwrap();
    connection
        .execute(
            "INSERT INTO schedule_drafts (id, plan_year, plan_month, generator_version, seed, config_json, \
             base_fingerprint, planning_model) VALUES (?1, 2026, 12, 'test', 1, ?2, ?3, 2)",
            params![id, serde_json::to_string(&PlannerConfig::default()).unwrap(), fingerprint],
        )
        .unwrap();
    for (index, (employee, date, code)) in assignments.iter().enumerate() {
        let position: Option<String> = connection
            .query_row(
                "SELECT id FROM positions WHERE code = ?1",
                params![code],
                |row| row.get(0),
            )
            .ok();
        connection
            .execute(
                "INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, source, position_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'manuell', ?6)",
                params![format!("{id}-{index}"), id, employee, date, code, position],
            )
            .unwrap();
    }
}

fn shifts_count(connection: &Connection) -> i64 {
    connection
        .query_row("SELECT COUNT(*) FROM shifts", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn position_draft_is_validated_with_position_rules() {
    let connection = database("validate");
    permit(&connection, "e01", "LF");
    insert_position_draft(
        &connection,
        "p",
        &[("e01", "2026-12-07", "LF"), ("e02", "2026-12-07", "LS")],
    );

    let detail = get_draft(&connection, "p").unwrap();
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_POSITIONS);
    assert!(
        detail.assignments.is_empty(),
        "keine Schichttyp-Zuweisungen"
    );
    assert_eq!(detail.position_assignments.len(), 2);
    let report = detail.report.position.expect("positionsbasierter Bericht");
    assert!(report
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::PositionNotPermitted
            && c.employee_id.as_deref() == Some("e02")));
    assert_eq!(detail.report.plan.status, PlanStatus::Invalid);
    // Dezember 2026: 8 Positionen × 31 + IK3 an 23 Werktagen.
    assert_eq!(report.summary.required_slots, 8 * 31 + 23);

    // Bearbeiten über die alte Schichttyp-Funktion ist für Modell 2 gesperrt.
    assert!(update_draft_assignment(
        &connection,
        "p",
        "e01",
        chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        None
    )
    .unwrap_err()
    .contains("Positionsauswahl"));
}

#[test]
fn catalog_permission_and_employee_changes_make_position_drafts_stale() {
    let mut connection = database("stale");
    permit(&connection, "e01", "LF");
    insert_position_draft(&connection, "p", &[("e01", "2026-12-07", "LF")]);
    assert!(!get_draft(&connection, "p").unwrap().draft.is_stale);

    // Berechtigungsänderung.
    permit(&connection, "e05", "IK3");
    assert!(get_draft(&connection, "p").unwrap().draft.is_stale);
    assert_eq!(
        apply_draft(&mut connection, "p", true).unwrap().outcome,
        ApplyOutcome::Stale
    );

    // „Erneut prüfen“ → aktuell.
    let rechecked = revalidate_draft(&mut connection, "p").unwrap();
    assert!(!rechecked.draft.is_stale);
    assert!(rechecked.report.position.is_some());

    // Gespeicherte Wochenstunden ändern nichts mehr.
    connection
        .execute(
            "UPDATE employees SET weekly_hours = 30 WHERE id = 'e03'",
            [],
        )
        .unwrap();
    assert!(!get_draft(&connection, "p").unwrap().draft.is_stale);

    // Mitarbeiteränderung (Ausschluss von der automatischen Planung).
    connection
        .execute(
            "UPDATE employees SET exclude_from_auto_planning = 1 WHERE id = 'e03'",
            [],
        )
        .unwrap();
    assert!(get_draft(&connection, "p").unwrap().draft.is_stale);
    revalidate_draft(&mut connection, "p").unwrap();

    // Katalogänderung (Schichtzeit).
    let mut night = catalog_repo::load_shifts(&connection)
        .unwrap()
        .into_iter()
        .find(|s| s.name == "Nacht")
        .unwrap();
    night.end_min = 7 * 60;
    catalog_repo::update_shift(&connection, night).unwrap();
    assert!(get_draft(&connection, "p").unwrap().draft.is_stale);
}

#[test]
fn transitional_draft_follows_effective_shift_permissions() {
    let mut connection = database("model3");
    super::grant_all_positions(&connection);
    let transitional = generate_draft(&mut connection, 2026, 12, 9, &mut |_| {}).unwrap();
    assert_eq!(
        transitional.draft.planning_model,
        PLANNING_MODEL_TRANSITIONAL
    );
    let context = MonthContext::new(2026, 12).unwrap();
    assert_ne!(
        fingerprint_for_model(&connection, &context, PLANNING_MODEL_TRANSITIONAL).unwrap(),
        fingerprint(&connection, &context).unwrap(),
        "Modell 3: Fingerprint enthält die Schichttyp-Freigaben"
    );

    // Wochenstunden und unwirksame Freigabeänderungen (weitere Früh-Position
    // bleibt erlaubt) → Modell-3-Entwurf bleibt aktuell.
    connection
        .execute(
            "UPDATE employee_position_permissions SET allowed = 0 WHERE employee_id = 'e01' \
             AND position_id = (SELECT id FROM positions WHERE code = 'LF')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "UPDATE employees SET weekly_hours = 39 WHERE id = 'e02'",
            [],
        )
        .unwrap();
    let reopened = get_draft(&connection, &transitional.draft.id).unwrap();
    assert!(!reopened.draft.is_stale);
    assert!(reopened.report.position.is_none());
    assert_eq!(reopened.report.plan.status, PlanStatus::Complete);

    // Übernahme im Übergangsmodell funktioniert unverändert.
    let result = apply_draft(&mut connection, &transitional.draft.id, false).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Applied, "{}", result.message);
    assert_eq!(result.inserted, 271);

    // Wirksame Änderung (keine Früh-Freigabe mehr) → offene Entwürfe veralten.
    let open = generate_draft(&mut connection, 2027, 3, 9, &mut |_| {}).unwrap();
    connection
        .execute(
            "UPDATE employee_position_permissions SET allowed = 0 WHERE employee_id = 'e01'",
            [],
        )
        .unwrap();
    assert!(
        get_draft(&connection, &open.draft.id)
            .unwrap()
            .draft
            .is_stale
    );
}

#[test]
fn invalid_and_incomplete_position_drafts_are_handled_on_apply() {
    let mut connection = database("apply");
    // Ungültig: keine Berechtigung.
    insert_position_draft(&connection, "invalid", &[("e01", "2026-12-07", "LF")]);
    let before = shifts_count(&connection);
    let result = apply_draft(&mut connection, "invalid", true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Invalid);
    assert_eq!(shifts_count(&connection), before);
    connection
        .execute("DELETE FROM schedule_drafts WHERE id = 'invalid'", [])
        .unwrap();

    // Unvollständig: gültige Einzeldienste.
    permit(&connection, "e01", "LF");
    permit(&connection, "e02", "IK3");
    permit(&connection, "e03", "LN");
    // 2026-12-07 Montag (IK3 erlaubt), 2026-12-08 Dienstag
    insert_position_draft(
        &connection,
        "incomplete",
        &[
            ("e01", "2026-12-07", "LF"),
            ("e02", "2026-12-07", "IK3"),
            ("e03", "2026-12-08", "LN"),
        ],
    );
    let result = apply_draft(&mut connection, "incomplete", false).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::IncompleteNotAcknowledged);
    assert_eq!(shifts_count(&connection), before);

    let result = apply_draft(&mut connection, "incomplete", true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Applied, "{}", result.message);
    assert_eq!(result.inserted, 3);

    // Übernommene Dienste: Position, Kürzel und historische Zeiten.
    let rows: Vec<(String, String, i64, i64, bool)> = connection
        .prepare(
            "SELECT s.shift_type, p.code, s.snapshot_start_min, s.snapshot_duration_min, s.snapshot_night_rules \
             FROM shifts s JOIN positions p ON p.id = s.position_id ORDER BY s.shift_date, p.code",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        rows,
        vec![
            ("IK3".into(), "IK3".into(), 480, 480, false),
            ("LF".into(), "LF".into(), 360, 480, false),
            ("LN".into(), "LN".into(), 1320, 480, true),
        ]
    );
}

#[test]
fn manipulated_position_draft_rows_are_rejected() {
    let mut connection = database("manipulated");
    permit(&connection, "e01", "LF");
    insert_position_draft(&connection, "m", &[("e01", "2026-12-07", "LF")]);
    // Nachträglich manipulierte Zeilen: ohne Position und mit fremder ID.
    connection
        .execute_batch(
            "INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, source) \
             VALUES ('x1', 'm', 'e02', '2026-12-08', 'Früh', 'manuell'); \
             PRAGMA foreign_keys = OFF; \
             INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, source, position_id) \
             VALUES ('x2', 'm', 'e03', '2026-12-09', 'LF', 'manuell', 'gefälscht'); \
             PRAGMA foreign_keys = ON;",
        )
        .unwrap();
    let report = validate_draft(&connection, "m").unwrap();
    let position = report.position.unwrap();
    let unknown = position
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::UnknownPosition && c.severity == Severity::Error)
        .count();
    assert_eq!(unknown, 2);
    let before = shifts_count(&connection);
    revalidate_draft(&mut connection, "m").unwrap();
    assert_eq!(
        apply_draft(&mut connection, "m", true).unwrap().outcome,
        ApplyOutcome::Invalid
    );
    assert_eq!(shifts_count(&connection), before);
}

#[test]
fn legacy_production_entries_are_flagged_in_position_drafts() {
    let connection = database("legacy");
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, snapshot_code, snapshot_start_min, \
             snapshot_duration_min, snapshot_night_rules) VALUES ('alt', 'e04', '2026-12-07', 'Früh', '', 'Früh', 360, 480, 0)",
            [],
        )
        .unwrap();
    // Manuell angelegter Altdienst ohne historische Angaben.
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES ('alt2', 'e05', '2026-12-07', 'Nacht', '')",
            [],
        )
        .unwrap();
    insert_position_draft(&connection, "p", &[]);
    let report = get_draft(&connection, "p")
        .unwrap()
        .report
        .position
        .unwrap();
    let legacy = report
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::LegacyEntryWithoutPosition)
        .count();
    assert_eq!(legacy, 2);
    let lf = report
        .coverage
        .iter()
        .find(|c| c.date.to_string() == "2026-12-07" && c.code == "LF")
        .unwrap();
    assert_eq!(lf.assigned, 0, "Altdienst zählt nicht zur Position");
    let e05 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e05")
        .unwrap();
    assert_eq!(e05.target.fixed_work_h, 8.0, "Zeiten des alten Schichttyps");
}
