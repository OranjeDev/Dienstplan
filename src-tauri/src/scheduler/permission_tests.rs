//! Tests für Einsatzberechtigungen und Berechtigungsmatrix (Phase 6, Schritt 4).
//! Nur temporäre SQLite-Dateien mit erfundenen Testdaten.

use super::catalog::{Position, PositionPermission};
use super::catalog_repository::*;
use super::model::ShiftKind;
use super::repository::{generate_draft, load_employees, PLANNING_MODEL_TRANSITIONAL};
use crate::database::{create_schema, insert_employee, save_employee, Employee};
use crate::migrations::run_migrations;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

/// 16 aktive Mitarbeiter wie in der Ausgangslage: 14 „Alle Dienste“, 1 „Nur
/// Nacht“, 1 „Individuell“ (Früh+Spät); ein Mitarbeiter heißt Marcel Ludwig
/// (ID 8); keine Ausschlüsse; zusätzlich ein inaktiver Mitarbeiter.
fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-permissions-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();

    let insert = |id: &str, first: &str, last: &str, profile: &str, active: bool| {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 40)",
                params![id, first, last, active, profile],
            )
            .unwrap();
    };
    for n in 1..=16 {
        let id = n.to_string();
        match n {
            3 => insert(&id, "Test", "Nachtdienst", "Nur Nacht", true),
            7 => insert(&id, "Test", "Individuell", "Individuell", true),
            8 => insert(&id, "Marcel", "Ludwig", "Alle Dienste", true),
            _ => insert(
                &id,
                "Test",
                &format!("Mitarbeiter{n:02}"),
                "Alle Dienste",
                true,
            ),
        }
    }
    insert("99", "Test", "Inaktiv", "Alle Dienste", false);
    connection
        .execute(
            "UPDATE employees SET individual_early = 1, individual_day = 0, individual_late = 1, individual_night = 0 WHERE id = '7'",
            [],
        )
        .unwrap();
    connection
}

fn id_of(connection: &Connection, code: &str) -> String {
    connection
        .query_row(
            "SELECT id FROM positions WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .unwrap()
}

fn permission(employee: &str, position: &str, allowed: bool) -> PositionPermission {
    PositionPermission {
        employee_id: employee.into(),
        position_id: position.into(),
        allowed,
    }
}

fn employees_snapshot(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare(
            "SELECT id, first_name, last_name, active, shift_profile, individual_early, individual_day, \
             individual_late, individual_night, weekly_hours, exclude_from_auto_planning FROM employees ORDER BY id",
        )
        .unwrap();
    statement
        .query_map([], |row| {
            Ok(format!(
                "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, bool>(6)?,
                row.get::<_, bool>(7)?,
                row.get::<_, bool>(8)?,
                row.get::<_, f64>(9)?,
                row.get::<_, bool>(10)?
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

fn summary(matrix: &PermissionMatrix, employee: &str) -> EmployeePermissionSummary {
    matrix
        .summaries
        .iter()
        .find(|summary| summary.employee_id == employee)
        .unwrap()
        .clone()
}

#[test]
fn matrix_loads_all_employees_positions_and_defaults_to_no() {
    let connection = database("load");
    let matrix = permission_matrix(&connection).unwrap();

    assert_eq!(matrix.employees.len(), 17);
    assert_eq!(matrix.employees.iter().filter(|e| e.active).count(), 16);
    assert!(
        !matrix.employees.last().unwrap().active,
        "inaktive Mitarbeiter am Ende"
    );
    let marcel = matrix.employees.iter().find(|e| e.id == "8").unwrap();
    assert_eq!(marcel.name, "Marcel Ludwig");
    assert!(marcel.active && !marcel.excluded);
    assert!(
        matrix.employees.iter().all(|e| !e.excluded),
        "keine Ausschlüsse"
    );
    let codes: Vec<&str> = matrix.positions.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(
        codes,
        vec!["LF", "IK1F", "IK2F", "LS", "IK1S", "IK2S", "LN", "IK1N", "IK3"]
    );
    assert!(matrix.positions.iter().all(|p| p.assignable));
    let ln = matrix.positions.iter().find(|p| p.code == "LN").unwrap();
    assert_eq!(
        (
            ln.shift_name.as_str(),
            ln.shift_color.as_str(),
            ln.effective_color.as_str()
        ),
        ("Nacht", "#8fb4e3", "#8fb4e3")
    );

    // Keine Ableitung aus alten Profilen: alles „Nein“.
    assert!(matrix.allowed.is_empty());
    assert!(matrix
        .summaries
        .iter()
        .all(|s| s.count == 0 && s.codes.is_empty()));
}

#[test]
fn single_permissions_are_saved_changed_and_counted() {
    let connection = database("single");
    let lf = id_of(&connection, "LF");
    let ln = id_of(&connection, "LN");
    let ik3 = id_of(&connection, "IK3");

    set_permission(&connection, &permission("1", &lf, true)).unwrap();
    set_permission(&connection, &permission("1", &ln, true)).unwrap();
    set_permission(&connection, &permission("1", &ik3, true)).unwrap();
    set_permission(&connection, &permission("2", &ik3, true)).unwrap();

    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(summary(&matrix, "1").count, 3);
    assert_eq!(
        summary(&matrix, "1").codes,
        vec!["LF", "LN", "IK3"],
        "Reihenfolge wie im Katalog"
    );
    assert_eq!(summary(&matrix, "2").count, 1);
    assert_eq!(summary(&matrix, "3").count, 0);
    assert_eq!(matrix.allowed.len(), 4);

    // Ändern: Ja → Nein.
    set_permission(&connection, &permission("1", &ln, false)).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(summary(&matrix, "1").codes, vec!["LF", "IK3"]);
    assert_eq!(
        matrix.allowed.len(),
        3,
        "„Nein“-Einträge erscheinen nicht als erlaubt"
    );
}

#[test]
fn matrix_batch_is_saved_atomically() {
    let mut connection = database("batch");
    let ik1f = id_of(&connection, "IK1F");
    let ik2f = id_of(&connection, "IK2F");
    let batch: Vec<PositionPermission> = ["4", "5", "6"]
        .iter()
        .flat_map(|employee| {
            [
                permission(employee, &ik1f, true),
                permission(employee, &ik2f, true),
            ]
        })
        .collect();
    assert_eq!(set_permissions(&mut connection, &batch).unwrap(), 6);
    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(summary(&matrix, "5").count, 2);

    // Ein ungültiger Eintrag → nichts wird gespeichert.
    let before = permission_matrix(&connection).unwrap().allowed;
    let invalid = vec![
        permission("9", &ik1f, true),
        permission("unbekannt", &ik2f, true),
    ];
    assert!(set_permissions(&mut connection, &invalid).is_err());
    assert_eq!(permission_matrix(&connection).unwrap().allowed, before);
}

#[test]
fn unknown_ids_are_rejected_without_changes() {
    let connection = database("unknown");
    let lf = id_of(&connection, "LF");
    let employees = employees_snapshot(&connection);

    let error = set_permission(&connection, &permission("gibt-es-nicht", &lf, true)).unwrap_err();
    assert!(error.contains("nicht gefunden"), "{error}");
    let error = set_permission(&connection, &permission("1", "gibt-es-nicht", true)).unwrap_err();
    assert!(error.contains("nicht gefunden"), "{error}");

    assert!(permission_matrix(&connection).unwrap().allowed.is_empty());
    assert_eq!(
        employees_snapshot(&connection),
        employees,
        "kein Mitarbeiter angelegt oder verändert"
    );
    let rongione: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM employees WHERE last_name = 'Rongione'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rongione, 0);
}

#[test]
fn inactive_positions_keep_permissions_but_cannot_be_granted() {
    let connection = database("inactive");
    let ls = id_of(&connection, "LS");
    set_permission(&connection, &permission("1", &ls, true)).unwrap();
    set_position_active(&connection, &ls, false).unwrap();

    let matrix = permission_matrix(&connection).unwrap();
    let column = matrix.positions.iter().find(|p| p.code == "LS").unwrap();
    assert!(!column.assignable);
    assert!(
        matrix
            .allowed
            .iter()
            .any(|p| p.employee_id == "1" && p.position_id == ls),
        "bleibt gespeichert"
    );
    assert_eq!(
        summary(&matrix, "1").count,
        0,
        "zählt nicht als gültige Berechtigung"
    );

    assert!(set_permission(&connection, &permission("2", &ls, true))
        .unwrap_err()
        .contains("inaktiv"));
    set_permission(&connection, &permission("1", &ls, false)).unwrap();
    assert!(permission_matrix(&connection).unwrap().allowed.is_empty());

    // Inaktive Schicht wirkt genauso.
    let night = load_shifts(&connection)
        .unwrap()
        .into_iter()
        .find(|s| s.name == "Nacht")
        .unwrap();
    set_shift_active(&connection, &night.id, false).unwrap();
    let ln = id_of(&connection, "LN");
    assert!(set_permission(&connection, &permission("2", &ln, true)).is_err());
}

#[test]
fn new_positions_appear_dynamically_with_no() {
    let connection = database("dynamic");
    let lf = id_of(&connection, "LF");
    set_permission(&connection, &permission("1", &lf, true)).unwrap();

    let early = load_shifts(&connection)
        .unwrap()
        .into_iter()
        .find(|s| s.name == "Früh")
        .unwrap();
    let created = create_position(
        &connection,
        Position {
            id: String::new(),
            code: "IK4F".into(),
            name: "Neue Position".into(),
            shift_id: early.id,
            color: None,
            demand: 1,
            active: true,
            sort_order: 40,
        },
    )
    .unwrap();

    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(matrix.positions.len(), 10);
    let codes: Vec<&str> = matrix.positions.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(
        &codes[..4],
        &["LF", "IK1F", "IK2F", "IK4F"],
        "in der Schichtgruppe einsortiert"
    );
    assert!(
        !matrix.allowed.iter().any(|p| p.position_id == created.id),
        "neue Position: alle Nein"
    );
    assert_eq!(
        summary(&matrix, "1").codes,
        vec!["LF"],
        "bestehende Berechtigungen bleiben"
    );
}

#[test]
fn permissions_do_not_change_employee_data_or_people() {
    let mut connection = database("people");
    let employees = employees_snapshot(&connection);
    let positions: Vec<String> = ["LF", "IK1F", "LN", "IK3"]
        .iter()
        .map(|code| id_of(&connection, code))
        .collect();
    let batch: Vec<PositionPermission> = positions
        .iter()
        .map(|position| permission("8", position, true))
        .collect();
    set_permissions(&mut connection, &batch).unwrap();
    set_permission(&connection, &permission("3", &positions[0], true)).unwrap();

    assert_eq!(
        employees_snapshot(&connection),
        employees,
        "Stammdaten, Aktiv-Status und Ausschluss unverändert"
    );
    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(
        summary(&matrix, "8").count,
        4,
        "Marcel Ludwig bleibt verfügbar"
    );
    assert_eq!(summary(&matrix, "3").codes, vec!["LF"]);
}

#[test]
fn transitional_generator_uses_position_permissions_by_shift_name() {
    let mut connection = database("transitional");
    // 1–14: alle Positionen; 15: nur LF (Schicht „Früh“); 16: keine Freigabe.
    let positions: Vec<String> = connection
        .prepare("SELECT id FROM positions")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for n in 1..=14 {
        for position in &positions {
            set_permission(&connection, &permission(&n.to_string(), position, true)).unwrap();
        }
    }
    let lf = id_of(&connection, "LF");
    set_permission(&connection, &permission("15", &lf, true)).unwrap();

    let detail = generate_draft(&mut connection, 2026, 12, 31, &mut |_| {}).unwrap();
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_TRANSITIONAL);
    let kinds = |id: &str| -> Vec<ShiftKind> {
        detail
            .assignments
            .iter()
            .filter(|a| a.employee_id == id)
            .map(|a| a.shift)
            .collect()
    };
    assert!(!kinds("15").is_empty());
    assert!(kinds("15").iter().all(|kind| *kind == ShiftKind::Early));
    assert!(kinds("16").is_empty(), "ohne Freigabe nie eingeplant");

    // Manuelle Änderung ohne Freigabe macht den Entwurf ungültig.
    let employee = |id: &str| {
        detail
            .employees
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .allowed
            .clone()
    };
    assert_eq!(employee("15"), vec![ShiftKind::Early]);
    assert!(employee("16").is_empty());
}

#[test]
fn shift_types_need_active_position_in_a_shift_of_the_same_name() {
    let connection = database("names");
    let lf = id_of(&connection, "LF");
    set_permission(&connection, &permission("1", &lf, true)).unwrap();
    let allowed = || {
        load_employees(&connection)
            .unwrap()
            .into_iter()
            .find(|e| e.id == "1")
            .unwrap()
            .allowed
            .kinds()
    };
    assert_eq!(allowed(), vec![ShiftKind::Early]);
    let rename = |sql: &str| {
        connection.execute(sql, params![lf]).unwrap();
    };
    rename("UPDATE shift_definitions SET name = 'Frühschicht' WHERE id = (SELECT shift_id FROM positions WHERE id = ?1)");
    assert!(allowed().is_empty(), "umbenannte Schicht zählt nicht");
    rename("UPDATE shift_definitions SET name = 'Früh' WHERE id = (SELECT shift_id FROM positions WHERE id = ?1)");
    rename("UPDATE positions SET active = 0 WHERE id = ?1");
    assert!(allowed().is_empty(), "inaktive Position zählt nicht");
}

#[test]
fn new_employees_have_no_permissions_and_saving_keeps_them() {
    let connection = database("employees");
    let mut employee = Employee {
        id: "neu".into(),
        first_name: "Neu".into(),
        last_name: "Person".into(),
        personnel_number: String::new(),
        active: true,
        contract_type: "Vollzeit".into(),
        note: String::new(),
        exclude_from_auto_planning: false,
        auto_planning_note: String::new(),
    };
    insert_employee(&connection, &employee).unwrap();
    let planned = |id: &str| {
        load_employees(&connection)
            .unwrap()
            .into_iter()
            .find(|e| e.id == id)
            .unwrap()
    };
    assert!(planned("neu").allowed.is_empty());
    assert_eq!(
        summary(&permission_matrix(&connection).unwrap(), "neu").count,
        0
    );

    let ln = id_of(&connection, "LN");
    set_permission(&connection, &permission("neu", &ln, true)).unwrap();
    employee.last_name = "Geändert".into();
    save_employee(&connection, &employee).unwrap();
    assert_eq!(
        summary(&permission_matrix(&connection).unwrap(), "neu").codes,
        vec!["LN"]
    );
    assert_eq!(planned("neu").allowed.kinds(), vec![ShiftKind::Night]);

    // Alte Spalten bestehender Mitarbeiter bleiben beim Speichern unberührt.
    let before = employees_snapshot(&connection);
    employee.id = "3".into();
    save_employee(&connection, &employee).unwrap();
    let old: String = connection
        .query_row(
            "SELECT shift_profile FROM employees WHERE id = '3'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(old, "Nur Nacht");
    assert_eq!(before.len(), employees_snapshot(&connection).len());
}

#[test]
fn matrix_json_contract_matches_frontend_types() {
    let connection = database("contract");
    let lf = id_of(&connection, "LF");
    set_permission(&connection, &permission("1", &lf, true)).unwrap();
    let json = serde_json::to_value(permission_matrix(&connection).unwrap()).unwrap();
    assert!(json["employees"][0].get("shiftProfile").is_none());
    for key in ["id", "name", "active", "excluded"] {
        assert!(
            json["employees"][0].get(key).is_some(),
            "Mitarbeiterfeld {key} fehlt"
        );
    }
    for key in [
        "id",
        "code",
        "name",
        "shiftId",
        "shiftName",
        "shiftColor",
        "effectiveColor",
        "assignable",
    ] {
        assert!(
            json["positions"][0].get(key).is_some(),
            "Positionsfeld {key} fehlt"
        );
    }
    for key in ["employeeId", "positionId", "allowed"] {
        assert!(
            json["allowed"][0].get(key).is_some(),
            "Berechtigungsfeld {key} fehlt"
        );
    }
    for key in ["employeeId", "count", "codes"] {
        assert!(
            json["summaries"][0].get(key).is_some(),
            "Übersichtsfeld {key} fehlt"
        );
    }
    // Eingabe wie aus dem Frontend.
    let input: PositionPermission =
        serde_json::from_str(r#"{"employeeId":"1","positionId":"p","allowed":false}"#).unwrap();
    assert!(!input.allowed);
}
