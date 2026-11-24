//! Neue Schichten und Positionen in der Berechtigungsmatrix (Phase 6,
//! Schritt 9). Jeder Aufruf von `permission_matrix` liest den aktuellen
//! Katalog; die Tests zeigen, dass Änderungen ohne Neustart sichtbar sind,
//! keine Berechtigungen entstehen und bestehende erhalten bleiben.
//! Nur temporäre Datenbanken.

use super::catalog::{Position, PositionPermission, ShiftDefinition, Workdays};
use super::catalog_repository::*;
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
        "dienstplan-matrix-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    for (id, first, last, active) in [
        ("1", "Anna", "Becker", 1),
        ("2", "Marcel", "Ludwig", 1),
        ("3", "Inge", "Inaktiv", 0),
    ] {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, ?2, ?3, ?4, 'Alle Dienste', 40)",
                params![id, first, last, active],
            )
            .unwrap();
    }
    connection
}

fn new_shift(name: &str) -> ShiftDefinition {
    ShiftDefinition {
        id: String::new(),
        name: name.into(),
        color: "#44aa88".into(),
        start_min: 360,
        end_min: 840,
        workdays: Workdays::MONDAY_TO_FRIDAY,
        night_rules: false,
        active: true,
        sort_order: 900,
    }
}

fn new_position(shift_id: &str, code: &str) -> Position {
    Position {
        id: String::new(),
        code: code.into(),
        name: String::new(),
        shift_id: shift_id.into(),
        color: None,
        demand: 1,
        active: true,
        sort_order: 10,
    }
}

fn permission_rows(connection: &Connection) -> Vec<(String, String, i64)> {
    let mut statement = connection
        .prepare(
            "SELECT employee_id, position_id, allowed FROM employee_position_permissions ORDER BY 1, 2",
        )
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn lf(connection: &Connection) -> String {
    connection
        .query_row("SELECT id FROM positions WHERE code = 'LF'", [], |row| {
            row.get(0)
        })
        .unwrap()
}

fn matrix_position<'a>(matrix: &'a PermissionMatrix, code: &str) -> Option<&'a MatrixPosition> {
    matrix.positions.iter().find(|p| p.code == code)
}

fn matrix_shift<'a>(matrix: &'a PermissionMatrix, name: &str) -> Option<&'a MatrixShift> {
    matrix.shifts.iter().find(|s| s.name == name)
}

#[test]
fn new_shift_and_position_appear_with_all_employees_on_no() {
    let connection = database("new");
    // Bestehende Berechtigung als Referenz.
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "2".into(),
            position_id: lf(&connection),
            allowed: true,
        },
    )
    .unwrap();
    let before = permission_rows(&connection);

    let shift = create_shift(&connection, new_shift("ANL")).unwrap();
    assert!(shift.active && !shift.id.is_empty(), "Schicht gespeichert");
    let position = create_position(&connection, new_position(&shift.id, "ANL")).unwrap();
    assert!(position.active && position.shift_id == shift.id);

    let matrix = permission_matrix(&connection).unwrap();
    let column = matrix_position(&matrix, "ANL").expect("neue Position in der Matrix");
    assert!(column.assignable && column.shift_active);
    assert_eq!(
        (column.shift_id.as_str(), column.shift_name.as_str()),
        (shift.id.as_str(), "ANL")
    );
    let group = matrix_shift(&matrix, "ANL").unwrap();
    assert_eq!(
        (group.position_count, group.plannable_position_count),
        (1, 1)
    );

    // Alle Mitarbeiter (auch inaktive) stehen auf „Nein“: keine Zeile, kein „Ja“.
    assert!(matrix.allowed.iter().all(|p| p.position_id != position.id));
    assert!(matrix
        .summaries
        .iter()
        .all(|s| !s.codes.contains(&"ANL".to_string())));
    assert_eq!(matrix.employees.len(), 3);
    // Keine automatische Berechtigungsvergabe; bestehende unverändert.
    assert_eq!(permission_rows(&connection), before);
}

#[test]
fn shift_without_position_stays_visible_as_empty_group() {
    let connection = database("empty");
    let shift = create_shift(&connection, new_shift("ANL")).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    let group = matrix_shift(&matrix, "ANL").expect("Schicht ohne Position sichtbar");
    assert!(group.active);
    assert_eq!(
        (group.position_count, group.plannable_position_count),
        (0, 0)
    );
    assert_eq!((group.start_min, group.end_min), (360, 840));
    assert!(matrix.positions.iter().all(|p| p.shift_id != shift.id));

    // Position nachträglich anlegen – ohne Neustart sofort sichtbar.
    create_position(&connection, new_position(&shift.id, "ANL")).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(matrix_shift(&matrix, "ANL").unwrap().position_count, 1);
    assert!(matrix_position(&matrix, "ANL").is_some());
}

#[test]
fn inactive_shift_and_position_follow_existing_rules() {
    let connection = database("inactive");
    let shift = create_shift(&connection, new_shift("ANL")).unwrap();
    let position = create_position(&connection, new_position(&shift.id, "ANL")).unwrap();
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "1".into(),
            position_id: position.id.clone(),
            allowed: true,
        },
    )
    .unwrap();
    let before = permission_rows(&connection);

    // Inaktive Position: weiterhin im Katalog, nicht mehr planbar; die
    // gespeicherte Berechtigung bleibt erhalten und zählt nicht mehr.
    set_position_active(&connection, &position.id, false).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    let column = matrix_position(&matrix, "ANL").unwrap();
    assert!(!column.assignable && column.shift_active);
    assert_eq!(
        matrix_shift(&matrix, "ANL")
            .unwrap()
            .plannable_position_count,
        0
    );
    assert_eq!(
        matrix
            .summaries
            .iter()
            .find(|s| s.employee_id == "1")
            .unwrap()
            .count,
        0
    );
    assert_eq!(
        permission_rows(&connection),
        before,
        "Berechtigung nicht gelöscht"
    );

    // Inaktive Schicht: nicht als aktive Gruppe, Position nicht zuweisbar.
    set_position_active(&connection, &position.id, true).unwrap();
    set_shift_active(&connection, &shift.id, false).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    let group = matrix_shift(&matrix, "ANL").unwrap();
    assert!(!group.active, "als inaktiv gekennzeichnet");
    assert_eq!(group.plannable_position_count, 0);
    let column = matrix_position(&matrix, "ANL").unwrap();
    assert!(!column.assignable && !column.shift_active);
    assert_eq!(permission_rows(&connection), before);

    // Wieder aktiv: alles wie zuvor.
    set_shift_active(&connection, &shift.id, true).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    assert!(matrix_position(&matrix, "ANL").unwrap().assignable);
    assert_eq!(
        matrix
            .summaries
            .iter()
            .find(|s| s.employee_id == "1")
            .unwrap()
            .count,
        1
    );
}

#[test]
fn catalog_changes_are_visible_on_the_next_load() {
    let connection = database("refresh");
    let anl = create_shift(&connection, new_shift("ANL")).unwrap();
    let other = create_shift(&connection, new_shift("XYZ")).unwrap();
    let mut position = create_position(&connection, new_position(&anl.id, "ANL")).unwrap();

    // Code, Bedarf und Schichtzuordnung ändern.
    position.code = "ANL2".into();
    position.demand = 3;
    position.shift_id = other.id.clone();
    update_position(&connection, position.clone()).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    assert!(
        matrix_position(&matrix, "ANL").is_none(),
        "alter Code verschwunden"
    );
    let column = matrix_position(&matrix, "ANL2").unwrap();
    assert_eq!(
        (column.shift_id.as_str(), column.shift_name.as_str()),
        (other.id.as_str(), "XYZ")
    );
    assert_eq!(matrix_shift(&matrix, "ANL").unwrap().position_count, 0);
    assert_eq!(matrix_shift(&matrix, "XYZ").unwrap().position_count, 1);

    // Schichtzeiten und -name ändern.
    let mut changed = other.clone();
    changed.name = "XYZ neu".into();
    changed.start_min = 420;
    changed.end_min = 900;
    update_shift(&connection, changed).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    let group = matrix_shift(&matrix, "XYZ neu").unwrap();
    assert_eq!((group.start_min, group.end_min), (420, 900));
    assert_eq!(
        matrix_position(&matrix, "ANL2").unwrap().shift_name,
        "XYZ neu"
    );
}

#[test]
fn shifts_follow_display_order_and_existing_shifts_keep_their_groups() {
    let connection = database("order");
    let anl = create_shift(&connection, new_shift("ANL")).unwrap();
    let matrix = permission_matrix(&connection).unwrap();
    let names: Vec<&str> = matrix.shifts.iter().map(|s| s.name.as_str()).collect();
    // Ausgangsschichten in ihrer Reihenfolge, die neue Schicht mit der
    // höchsten Sortierzahl zuletzt.
    assert_eq!(names, vec!["Früh", "Spät", "Nacht", "IK3", "ANL"]);
    assert_eq!(matrix_position(&matrix, "LF").unwrap().shift_name, "Früh");
    assert!(matrix
        .shifts
        .iter()
        .all(|s| s.id != anl.id || s.position_count == 0));
    // Mitarbeiterreihenfolge der Matrix unverändert (aktiv zuerst, nach Familienname).
    let employees: Vec<&str> = matrix.employees.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        employees,
        vec!["Anna Becker", "Marcel Ludwig", "Inge Inaktiv"]
    );
}

#[test]
fn existing_permissions_survive_catalog_edits_and_no_rows_are_created() {
    let connection = database("survive");
    let lf_id = lf(&connection);
    for employee in ["1", "2"] {
        set_permission(
            &connection,
            &PositionPermission {
                employee_id: employee.into(),
                position_id: lf_id.clone(),
                allowed: true,
            },
        )
        .unwrap();
    }
    let before = permission_rows(&connection);
    let shift = create_shift(&connection, new_shift("ANL")).unwrap();
    create_position(&connection, new_position(&shift.id, "ANL")).unwrap();
    permission_matrix(&connection).unwrap();
    permission_matrix(&connection).unwrap();
    assert_eq!(permission_rows(&connection), before);
    let matrix = permission_matrix(&connection).unwrap();
    assert_eq!(matrix.allowed.len(), 2);
}
