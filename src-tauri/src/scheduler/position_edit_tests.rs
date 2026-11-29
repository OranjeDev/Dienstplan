//! Positionsbasierte Entwürfe auf Datenbankebene: Generieren, manuelle
//! Bearbeitung (mit Prüfung vor dem Speichern), Übernahme, Veralten und
//! Abgrenzung zum Übergangsmodell. Temporäre Datenbanken, erfundene Daten.

use super::catalog::{PositionPermission, PLANNING_MODEL_POSITIONS};
use super::catalog_repository as catalog_repo;
use super::repository::*;
use super::validate::PlanStatus;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

/// Migrierte Datenbank (Ausgangskatalog) mit 16 Mitarbeitern.
/// `all_permissions`: alle Mitarbeiter für alle Positionen freigegeben.
fn database(name: &str, all_permissions: bool) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-position-edit-{name}-{}-{nanos}",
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
    if all_permissions {
        connection
            .execute(
                "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) \
                 SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p",
                [],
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

fn generate(connection: &mut Connection, seed: u64) -> DraftDetail {
    generate_position_draft(connection, 2026, 12, seed, &mut |_| {}).unwrap()
}

fn shifts_count(connection: &Connection) -> i64 {
    connection
        .query_row("SELECT COUNT(*) FROM shifts", [], |row| row.get(0))
        .unwrap()
}

fn draft_rows(connection: &Connection, draft_id: &str) -> Vec<(String, String, String, String)> {
    connection
        .prepare(
            "SELECT employee_id, shift_date, COALESCE(position_id, ''), source FROM schedule_draft_assignments \
             WHERE draft_id = ?1 ORDER BY shift_date, employee_id",
        )
        .unwrap()
        .query_map(params![draft_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn change(employee: &str, day: u32, position: Option<String>) -> PositionDraftChange {
    PositionDraftChange {
        employee_id: employee.into(),
        date: d(day),
        position_id: position,
    }
}

// ---------------------------------------------------------------------------
// Generieren
// ---------------------------------------------------------------------------

#[test]
fn generate_complete_position_draft_from_catalog() {
    let mut connection = database("generate", true);
    let shifts_before = shifts_count(&connection);
    let detail = generate(&mut connection, 1);

    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_POSITIONS);
    assert!(detail.assignments.is_empty());
    let report = detail.report.position.as_ref().unwrap();
    assert_eq!(
        report.status,
        PlanStatus::Complete,
        "{:?}",
        detail
            .report
            .position_unfilled
            .iter()
            .take(3)
            .collect::<Vec<_>>()
    );
    assert_eq!(report.summary.required_slots, 8 * 31 + 23);
    assert_eq!(
        detail.position_assignments.len() as u32,
        report.summary.required_slots
    );
    assert!(detail.report.position_unfilled.is_empty());
    assert_eq!(
        shifts_count(&connection),
        shifts_before,
        "Generieren verändert keine Dienste"
    );
    // Gespeicherte Zeilen tragen Position und Kürzel.
    let codes: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM schedule_draft_assignments a JOIN positions p ON p.id = a.position_id \
             WHERE a.draft_id = ?1 AND a.shift_type = p.code",
            params![detail.draft.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(codes as usize, detail.position_assignments.len());
}

#[test]
fn partial_permissions_give_rule_compliant_incomplete_draft() {
    let mut connection = database("partial", false);
    // Nur wenige Freigaben für IK3 und LN – wie in der Praxis.
    let grants: [(&str, &[&str]); 9] = [
        ("IK3", &["e01", "e02", "e03"]),
        ("LN", &["e04", "e05"]),
        ("IK1N", &["e06", "e07", "e08", "e09"]),
        ("LF", &["e10", "e11", "e12"]),
        ("IK1F", &["e10", "e11", "e12", "e13", "e14"]),
        ("IK2F", &["e13", "e14", "e15", "e16"]),
        ("LS", &["e01", "e02", "e15"]),
        ("IK1S", &["e03", "e16", "e09"]),
        ("IK2S", &["e05", "e06", "e07", "e08"]),
    ];
    for (code, employees) in grants {
        for employee in employees {
            catalog_repo::set_permission(
                &connection,
                &PositionPermission {
                    employee_id: (*employee).into(),
                    position_id: position_id(&connection, code),
                    allowed: true,
                },
            )
            .unwrap();
        }
    }
    let detail = generate(&mut connection, 2);
    let report = detail.report.position.as_ref().unwrap();
    assert_eq!(
        report.summary.errors,
        0,
        "{:?}",
        report
            .conflicts
            .iter()
            .filter(|c| c.severity == super::model::Severity::Error)
            .collect::<Vec<_>>()
    );
    assert_ne!(report.status, PlanStatus::Invalid);
    if report.status == PlanStatus::Incomplete {
        assert!(!detail.report.position_unfilled.is_empty());
        assert!(detail
            .report
            .position_unfilled
            .iter()
            .all(|slot| !slot.message.is_empty()));
    }
}

// ---------------------------------------------------------------------------
// Manuelle Bearbeitung
// ---------------------------------------------------------------------------

#[test]
fn manual_position_and_employee_changes_are_revalidated() {
    let mut connection = database("edit", true);
    let detail = generate(&mut connection, 3);
    let id = detail.draft.id.clone();
    let first = detail
        .position_assignments
        .iter()
        .find(|a| a.date == d(10))
        .unwrap()
        .clone();

    // Dienst entfernen → offene Position mit Begründung.
    let edited = apply_position_draft_changes(
        &mut connection,
        &id,
        &[change(&first.employee_id, 10, None)],
    )
    .unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Incomplete);
    assert!(edited
        .report
        .position_unfilled
        .iter()
        .any(|slot| slot.date == d(10) && slot.position_id == first.position_id));

    // Offene Position manuell besetzen (derselbe Mitarbeiter, gleiche Position) → wieder vollständig.
    let edited = apply_position_draft_changes(
        &mut connection,
        &id,
        &[change(
            &first.employee_id,
            10,
            Some(first.position_id.clone()),
        )],
    )
    .unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Complete);
    let row = draft_rows(&connection, &id)
        .into_iter()
        .find(|r| r.0 == first.employee_id && r.1 == "2026-12-10")
        .unwrap();
    assert_eq!(row.3, "manuell");

    // Positionswechsel innerhalb derselben Schicht mit dem Kollegen (Tausch) → zulässig.
    let colleague = edited
        .position_assignments
        .iter()
        .find(|a| {
            a.date == d(10)
                && a.employee_id != first.employee_id
                && a.position_id != first.position_id
        })
        .unwrap()
        .clone();
    let swapped = apply_position_draft_changes(
        &mut connection,
        &id,
        &[
            change(&first.employee_id, 10, Some(colleague.position_id.clone())),
            change(&colleague.employee_id, 10, Some(first.position_id.clone())),
        ],
    );
    // Der Tausch ist zulässig, sofern beide Schichtzeiten regelkonform sind; sonst sauber abgewiesen.
    match swapped {
        Ok(detail) => assert_eq!(detail.report.position.unwrap().summary.errors, 0),
        Err(message) => assert!(message.starts_with("Änderung abgelehnt"), "{message}"),
    }
}

#[test]
fn invalid_manual_changes_are_rejected_and_rolled_back() {
    let mut connection = database("reject", true);
    let detail = generate(&mut connection, 4);
    let id = detail.draft.id.clone();
    let rows_before = draft_rows(&connection, &id);

    // Fehlende Berechtigung.
    let lf = position_id(&connection, "LF");
    catalog_repo::set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e16".into(),
            position_id: lf.clone(),
            allowed: false,
        },
    )
    .unwrap();
    revalidate_draft(&mut connection, &id).unwrap();
    let free_day = (1..=31)
        .find(|&day| {
            !detail
                .position_assignments
                .iter()
                .any(|a| a.employee_id == "e16" && a.date == d(day))
        })
        .unwrap();
    let error =
        apply_position_draft_changes(&mut connection, &id, &[change("e16", free_day, Some(lf))])
            .unwrap_err();
    assert!(
        error.contains("Änderung abgelehnt") && error.contains("Einsatzberechtigung"),
        "{error}"
    );
    assert_eq!(
        draft_rows(&connection, &id),
        rows_before,
        "nichts gespeichert"
    );

    // Ruhezeit: Spät am Vortag, dann Früh am Folgetag.
    let late = detail
        .position_assignments
        .iter()
        .find(|a| {
            let code: String = connection
                .query_row(
                    "SELECT code FROM positions WHERE id = ?1",
                    params![a.position_id],
                    |row| row.get(0),
                )
                .unwrap();
            code == "LS" && a.date < d(30) && a.employee_id != "e16"
        })
        .unwrap()
        .clone();
    let next_day = late.date.succ_opt().unwrap();
    let ik1f = position_id(&connection, "IK1F");
    let error = apply_position_draft_changes(
        &mut connection,
        &id,
        &[PositionDraftChange {
            employee_id: late.employee_id.clone(),
            date: next_day,
            position_id: Some(ik1f),
        }],
    )
    .unwrap_err();
    assert!(error.contains("Änderung abgelehnt"), "{error}");
    assert_eq!(draft_rows(&connection, &id), rows_before);

    // Unbekannte Position, Datum außerhalb des Monats.
    assert!(apply_position_draft_changes(
        &mut connection,
        &id,
        &[change("e01", 5, Some("gibt-es-nicht".into()))]
    )
    .is_err());
    assert!(apply_position_draft_changes(
        &mut connection,
        &id,
        &[PositionDraftChange {
            employee_id: "e01".into(),
            date: NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(),
            position_id: None
        }]
    )
    .is_err());
    assert_eq!(draft_rows(&connection, &id), rows_before);
}

#[test]
fn fixed_entries_and_excluded_employees_cannot_be_edited() {
    let mut connection = database("fixed", true);
    connection
        .execute("INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES ('u', 'e01', '2026-12-04', 'Urlaub', '')", [])
        .unwrap();
    connection
        .execute(
            "UPDATE employees SET exclude_from_auto_planning = 1 WHERE id = 'e02'",
            [],
        )
        .unwrap();
    let detail = generate(&mut connection, 5);
    assert!(!detail
        .position_assignments
        .iter()
        .any(|a| a.employee_id == "e01" && a.date == d(4)));
    assert!(!detail
        .position_assignments
        .iter()
        .any(|a| a.employee_id == "e02"));
    let lf = position_id(&connection, "LF");

    let error = apply_position_draft_changes(
        &mut connection,
        &detail.draft.id,
        &[change("e01", 4, Some(lf.clone()))],
    )
    .unwrap_err();
    assert!(error.contains("fester Eintrag"), "{error}");
    let error =
        apply_position_draft_changes(&mut connection, &detail.draft.id, &[change("e01", 4, None)])
            .unwrap_err();
    assert!(error.contains("fester Eintrag"), "{error}");
    let error = apply_position_draft_changes(
        &mut connection,
        &detail.draft.id,
        &[change("e02", 9, Some(lf))],
    )
    .unwrap_err();
    assert!(error.contains("ausgeschlossen"), "{error}");
    // Der Urlaub bleibt unverändert.
    let vacation: String = connection
        .query_row("SELECT shift_type FROM shifts WHERE id = 'u'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(vacation, "Urlaub");
}

// ---------------------------------------------------------------------------
// Übernahme, Veralten, Modell 3
// ---------------------------------------------------------------------------

#[test]
fn apply_requires_confirmation_for_incomplete_and_blocks_invalid() {
    let mut connection = database("apply", true);
    let detail = generate(&mut connection, 6);
    let id = detail.draft.id.clone();
    let first = detail.position_assignments[0].clone();
    apply_position_draft_changes(
        &mut connection,
        &id,
        &[PositionDraftChange {
            employee_id: first.employee_id.clone(),
            date: first.date,
            position_id: None,
        }],
    )
    .unwrap();

    let before = shifts_count(&connection);
    assert_eq!(
        apply_draft(&mut connection, &id, false).unwrap().outcome,
        ApplyOutcome::IncompleteNotAcknowledged
    );
    assert_eq!(shifts_count(&connection), before);

    // Berechtigung nachträglich entziehen → veraltet → erneut prüfen → ungültig.
    let second = detail
        .position_assignments
        .iter()
        .find(|a| a.employee_id != first.employee_id)
        .unwrap()
        .clone();
    catalog_repo::set_permission(
        &connection,
        &PositionPermission {
            employee_id: second.employee_id.clone(),
            position_id: second.position_id.clone(),
            allowed: false,
        },
    )
    .unwrap();
    assert!(get_draft(&connection, &id).unwrap().draft.is_stale);
    assert_eq!(
        apply_draft(&mut connection, &id, true).unwrap().outcome,
        ApplyOutcome::Stale
    );
    let rechecked = revalidate_draft(&mut connection, &id).unwrap();
    assert_eq!(rechecked.report.plan.status, PlanStatus::Invalid);
    assert_eq!(
        apply_draft(&mut connection, &id, true).unwrap().outcome,
        ApplyOutcome::Invalid
    );
    assert_eq!(shifts_count(&connection), before);

    // Berechtigung wiederherstellen → mit Bestätigung übernehmbar.
    catalog_repo::set_permission(
        &connection,
        &PositionPermission {
            employee_id: second.employee_id,
            position_id: second.position_id,
            allowed: true,
        },
    )
    .unwrap();
    revalidate_draft(&mut connection, &id).unwrap();
    let result = apply_draft(&mut connection, &id, true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Applied, "{}", result.message);
    let positioned: i64 = connection
        .query_row("SELECT COUNT(*) FROM shifts WHERE position_id IS NOT NULL AND snapshot_code IS NOT NULL", [], |row| row.get(0))
        .unwrap();
    assert_eq!(positioned as u32, result.inserted);
}

#[test]
fn catalog_change_makes_generated_position_draft_stale() {
    let mut connection = database("stale", true);
    let detail = generate(&mut connection, 7);
    let mut position =
        catalog_repo::find_position(&connection, &position_id(&connection, "IK1N")).unwrap();
    position.demand = 2;
    catalog_repo::update_position(&connection, position).unwrap();
    assert!(
        get_draft(&connection, &detail.draft.id)
            .unwrap()
            .draft
            .is_stale
    );
}

#[test]
fn transitional_model_is_unaffected_by_position_generation() {
    let mut connection = database("model3", true);
    super::grant_all_positions(&connection);
    let positional = generate(&mut connection, 8);
    let transitional = generate_draft(&mut connection, 2026, 12, 8, &mut |_| {}).unwrap();
    assert_eq!(
        transitional.draft.planning_model,
        PLANNING_MODEL_TRANSITIONAL
    );
    assert_eq!(transitional.report.plan.status, PlanStatus::Complete);
    assert_eq!(transitional.assignments.len(), 271);
    assert!(transitional.position_assignments.is_empty());
    // Bearbeitung über die Positionsfunktion ist für Modell 3 nicht möglich.
    assert!(apply_position_draft_changes(
        &mut connection,
        &transitional.draft.id,
        &[change("e01", 3, None)]
    )
    .is_err());
    // Übernahme Modell 3 unverändert; danach ist der Positionsentwurf veraltet.
    assert_eq!(
        apply_draft(&mut connection, &transitional.draft.id, false)
            .unwrap()
            .outcome,
        ApplyOutcome::Applied
    );
    assert!(
        get_draft(&connection, &positional.draft.id)
            .unwrap()
            .draft
            .is_stale
    );
}
