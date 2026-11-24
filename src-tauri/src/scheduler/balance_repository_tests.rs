//! Regression der ausgewogenen Dienstverteilung auf Datenbankebene
//! (Phase 7 / Schritt 1). Ausschließlich temporäre Datenbanken.

use super::calendar::MonthContext;
use super::catalog::PLANNING_MODEL_POSITIONS;
use super::repository::*;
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
        "dienstplan-balance-{name}-{}-{nanos}",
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
                 VALUES (?1, 'Test', ?1, ?2, 'Alle Dienste', 40)",
                params![format!("e{n:02}"), if n <= 14 { 1 } else { 0 }],
            )
            .unwrap();
    }
    // Berechtigungen nur in dieser temporären Datenbank: 14 aktive Mitarbeiter
    // für alle Positionen außer den Nachtpositionen bei den letzten vier.
    connection
        .execute(
            "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) \
             SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p \
             WHERE e.active = 1 AND NOT (e.id > 'e10' AND p.code IN ('LN', 'IK1N'))",
            [],
        )
        .unwrap();
    connection
}

fn shifts_snapshot(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare(
            "SELECT id || '|' || employee_id || '|' || shift_date || '|' || shift_type || '|' || \
             IFNULL(position_id, '-') || '|' || IFNULL(snapshot_start_min, '-') FROM shifts ORDER BY id",
        )
        .unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn add_fixed_data(connection: &Connection) {
    let lf: String = connection
        .query_row("SELECT id FROM positions WHERE code = 'LF'", [], |row| {
            row.get(0)
        })
        .unwrap();
    insert_shift(
        connection,
        Shift {
            id: "d1".into(),
            employee_id: "e02".into(),
            date: "2026-12-08".into(),
            shift_type: String::new(),
            note: String::new(),
            position_id: Some(lf),
        },
    )
    .unwrap();
    for (id, date, kind) in [
        ("a1", "2026-12-07", "Urlaub"),
        ("a2", "2026-12-09", "Krank"),
    ] {
        insert_shift(
            connection,
            Shift {
                id: id.into(),
                employee_id: "e01".into(),
                date: date.into(),
                shift_type: kind.into(),
                note: String::new(),
                position_id: None,
            },
        )
        .unwrap();
    }
}

fn progress() -> impl FnMut(super::model::Progress) {
    |_| {}
}

#[test]
fn model_two_report_contains_the_distribution_overview() {
    let mut connection = database("report");
    add_fixed_data(&connection);
    let detail = generate_position_draft(&mut connection, 2026, 12, 3, &mut progress()).unwrap();
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_POSITIONS);
    assert_eq!(
        detail.draft.generator_version,
        super::POSITION_GENERATOR_VERSION
    );
    let distribution = detail.report.distribution.expect("Verteilungsübersicht");
    // Aktive Mitarbeiter (14) erscheinen mit ihren Kennzahlen.
    assert_eq!(distribution.employees.len(), 14);
    assert_eq!(distribution.summary.hours.members, 14);
    // Nachtgruppe: nur Berechtigte (10 Mitarbeiter mit Nachtberechtigung).
    assert_eq!(distribution.summary.nights.members, 10);
    assert!(distribution
        .notes
        .iter()
        .any(|n| n.contains("Nachtdienste")));
    // Die Kennzahlen stimmen mit der unabhängigen Validierung überein.
    let report = detail.report.position.expect("Positionsbericht");
    for row in &distribution.employees {
        let stats = report
            .employees
            .iter()
            .find(|s| s.employee_id == row.employee_id)
            .unwrap();
        assert_eq!(row.total_hours, stats.total_hours);
        assert_eq!(row.difference_h, stats.deviation_hours);
        assert_eq!(stats.target.monthly_target_h, 176.0);
    }
    // Erneutes Laden liefert denselben gespeicherten Bericht.
    let again = get_draft(&connection, &detail.draft.id).unwrap();
    assert_eq!(again.report.distribution, Some(distribution));
}

#[test]
fn generation_keeps_existing_duties_absences_and_the_fingerprint() {
    let mut connection = database("keep");
    add_fixed_data(&connection);
    let context = MonthContext::new(2026, 12).unwrap();
    let shifts_before = shifts_snapshot(&connection);
    let fingerprint_before =
        fingerprint_for_model(&connection, &context, PLANNING_MODEL_POSITIONS).unwrap();
    let permissions_before: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM employee_position_permissions WHERE allowed = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();

    let detail = generate_position_draft(&mut connection, 2026, 12, 1, &mut progress()).unwrap();

    assert_eq!(
        shifts_snapshot(&connection),
        shifts_before,
        "produktive Dienste unverändert"
    );
    assert_eq!(shifts_before.len(), 3);
    assert_eq!(
        fingerprint_for_model(&connection, &context, PLANNING_MODEL_POSITIONS).unwrap(),
        fingerprint_before,
        "Fingerprint unverändert – Entwürfe bleiben gültig"
    );
    assert!(!detail.draft.is_stale);
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM employee_position_permissions WHERE allowed = 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0i64),
        permissions_before
    );
    // Feste Einträge blieben im Entwurf gesperrt und wurden nicht überplant.
    assert!(detail
        .position_assignments
        .iter()
        .all(|a| !(a.employee_id == "e01"
            && ["2026-12-07", "2026-12-09"].contains(&a.date.to_string().as_str()))));
    assert!(detail
        .position_assignments
        .iter()
        .all(|a| !(a.employee_id == "e02" && a.date.to_string() == "2026-12-08")));
}

#[test]
fn stale_logic_still_reacts_to_changes() {
    let mut connection = database("stale");
    let detail = generate_position_draft(&mut connection, 2026, 12, 2, &mut progress()).unwrap();
    assert!(!detail.draft.is_stale);
    // Eine Berechtigung ändern → der Entwurf veraltet (wie bisher).
    connection
        .execute(
            "UPDATE employee_position_permissions SET allowed = 0 WHERE employee_id = 'e01' AND position_id = \
             (SELECT id FROM positions WHERE code = 'LF')",
            [],
        )
        .unwrap();
    assert!(
        get_draft(&connection, &detail.draft.id)
            .unwrap()
            .draft
            .is_stale
    );
}

#[test]
fn transitional_model_is_unchanged() {
    let mut connection = database("model3");
    let context = MonthContext::new(2026, 12).unwrap();
    // Modell 3: Fingerprint ohne Positionsanteile, Bericht ohne Verteilung.
    assert_eq!(
        fingerprint_for_model(&connection, &context, PLANNING_MODEL_TRANSITIONAL).unwrap(),
        fingerprint(&connection, &context).unwrap()
    );
    let detail = generate_draft(&mut connection, 2026, 12, 4, &mut progress()).unwrap();
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_TRANSITIONAL);
    assert!(detail.report.distribution.is_none());
    assert!(detail.report.position.is_none());
    assert_eq!(detail.draft.generator_version, super::GENERATOR_VERSION);
}

#[test]
fn reports_without_distribution_from_older_drafts_still_load() {
    let mut connection = database("old");
    let detail = generate_position_draft(&mut connection, 2026, 12, 5, &mut progress()).unwrap();
    let mut value = serde_json::to_value(&detail.report).unwrap();
    value.as_object_mut().unwrap().remove("distribution");
    let old: DraftReport = serde_json::from_value(value).unwrap();
    assert!(old.distribution.is_none());
    assert!(old.position.is_some());
    // „Erneut prüfen“ füllt die Übersicht (gleiche Fingerprint-Basis).
    connection
        .execute(
            "UPDATE schedule_drafts SET report_json = ?1 WHERE id = ?2",
            params![serde_json::to_string(&old).unwrap(), detail.draft.id],
        )
        .unwrap();
    let revalidated = revalidate_draft(&mut connection, &detail.draft.id).unwrap();
    assert!(revalidated.report.distribution.is_some());
}
