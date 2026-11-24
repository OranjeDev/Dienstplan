//! Verbindliche Berechtigungsprüfung bei manuellen Dienstplaneintragungen
//! (Phase 6, Schritt 8). Ausschließlich temporäre Datenbanken.

use super::catalog::PositionPermission;
use super::catalog_repository::{self as catalog_repo};
use crate::database::{create_schema, insert_shift, save_shift, Shift};
use crate::migrations::run_migrations;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-manual-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    for (id, active) in [("e1", 1), ("e2", 1), ("e3", 0)] {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, 'Test', ?1, ?2, 'Alle Dienste', 40)",
                params![id, active],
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

fn permit(connection: &Connection, employee: &str, code: &str, allowed: bool) {
    catalog_repo::set_permission(
        connection,
        &PositionPermission {
            employee_id: employee.into(),
            position_id: position_id(connection, code),
            allowed,
        },
    )
    .unwrap();
}

fn shift(
    id: &str,
    employee: &str,
    date: &str,
    shift_type: &str,
    position: Option<String>,
) -> Shift {
    Shift {
        id: id.into(),
        employee_id: employee.into(),
        date: date.into(),
        shift_type: shift_type.into(),
        note: String::new(),
        position_id: position,
    }
}

/// Vollständige Zeile eines Dienstes (zum Nachweis „unverändert“).
fn row(connection: &Connection, id: &str) -> Option<String> {
    connection
        .query_row(
            "SELECT employee_id || '|' || shift_date || '|' || shift_type || '|' || IFNULL(position_id, '-') || '|' || \
             IFNULL(snapshot_code, '-') || '|' || IFNULL(snapshot_start_min, '-') || '|' || IFNULL(snapshot_duration_min, '-') \
             FROM shifts WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .ok()
}

fn count(connection: &Connection) -> i64 {
    connection
        .query_row("SELECT COUNT(*) FROM shifts", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn permitted_employee_can_take_position() {
    let connection = database("ok");
    permit(&connection, "e1", "LF", true);
    let saved = insert_shift(
        &connection,
        shift(
            "s1",
            "e1",
            "2026-12-07",
            "",
            Some(position_id(&connection, "LF")),
        ),
    )
    .unwrap();
    assert_eq!(saved.shift_type, "LF");
    assert!(row(&connection, "s1").unwrap().contains("|LF|360|480"));
}

#[test]
fn missing_or_denied_permission_is_rejected() {
    let connection = database("denied");
    let lf = position_id(&connection, "LF");
    // Keine Berechtigungszeile = „Nein“ (E7).
    let error = insert_shift(
        &connection,
        shift("s1", "e1", "2026-12-07", "", Some(lf.clone())),
    )
    .unwrap_err();
    assert!(error.contains("keine Berechtigung"), "{error}");
    assert!(error.contains("LF"), "{error}");
    // Ausdrückliches „Nein“.
    permit(&connection, "e1", "LF", false);
    assert!(insert_shift(&connection, shift("s1", "e1", "2026-12-07", "", Some(lf))).is_err());
    assert_eq!(count(&connection), 0);
}

#[test]
fn manipulated_requests_cannot_store_unpermitted_assignments() {
    let connection = database("manipulated");
    permit(&connection, "e1", "LF", true);
    let lf = position_id(&connection, "LF");
    let ls = position_id(&connection, "LS");
    insert_shift(
        &connection,
        shift("s1", "e1", "2026-12-07", "", Some(lf.clone())),
    )
    .unwrap();
    let before = row(&connection, "s1");

    // Positionswechsel auf eine nicht freigegebene Position.
    assert!(save_shift(&connection, shift("s1", "e1", "2026-12-07", "", Some(ls))).is_err());
    // Mitarbeiterwechsel auf einen nicht berechtigten Mitarbeiter.
    assert!(save_shift(
        &connection,
        shift("s1", "e2", "2026-12-07", "", Some(lf.clone()))
    )
    .is_err());
    // Unbekannter Mitarbeiter bzw. unbekannte Position.
    let error = insert_shift(
        &connection,
        shift("s2", "x99", "2026-12-07", "", Some(lf.clone())),
    )
    .unwrap_err();
    assert!(error.contains("Unbekannter Mitarbeiter"), "{error}");
    assert!(insert_shift(
        &connection,
        shift("s2", "e1", "2026-12-08", "", Some("erfunden".into()))
    )
    .is_err());
    // Arbeitsdienst ohne Position (umgeht sonst die Berechtigung).
    let error =
        insert_shift(&connection, shift("s3", "e2", "2026-12-07", "Früh", None)).unwrap_err();
    assert!(error.contains("ohne Position"), "{error}");
    assert!(save_shift(&connection, shift("s1", "e1", "2026-12-07", "LF", None)).is_err());
    // Mitgeschicktes Kürzel ersetzt nicht die Prüfung.
    assert!(insert_shift(
        &connection,
        shift(
            "s4",
            "e2",
            "2026-12-09",
            "LF",
            Some(position_id(&connection, "IK1F"))
        )
    )
    .is_err());

    assert_eq!(
        row(&connection, "s1"),
        before,
        "bestehender Dienst unverändert"
    );
    assert_eq!(count(&connection), 1);
    // Abwesenheiten bleiben ohne Position zulässig.
    for (id, date, kind) in [
        ("a1", "2026-12-14", "Frei"),
        ("a2", "2026-12-15", "Urlaub"),
        ("a3", "2026-12-16", "Krank"),
    ] {
        insert_shift(&connection, shift(id, "e2", date, kind, None)).unwrap();
        assert_eq!(
            row(&connection, id).unwrap(),
            format!("e2|{date}|{kind}|-|-|-|-")
        );
    }
}

#[test]
fn inactive_position_and_inactive_employee_stay_blocked() {
    let connection = database("inactive");
    permit(&connection, "e1", "LS", true);
    permit(&connection, "e3", "LF", true);
    let ls = position_id(&connection, "LS");
    connection
        .execute("UPDATE positions SET active = 0 WHERE id = ?1", params![ls])
        .unwrap();
    let error =
        insert_shift(&connection, shift("s1", "e1", "2026-12-07", "", Some(ls))).unwrap_err();
    assert!(error.contains("inaktiv"), "{error}");
    // e3 ist inaktiv – trotz Berechtigung gesperrt.
    let error = insert_shift(
        &connection,
        shift(
            "s2",
            "e3",
            "2026-12-07",
            "",
            Some(position_id(&connection, "LF")),
        ),
    )
    .unwrap_err();
    assert!(error.contains("inaktiv"), "{error}");
    assert_eq!(count(&connection), 0);
}

#[test]
fn position_on_non_workday_stays_blocked() {
    let connection = database("workday");
    permit(&connection, "e1", "IK3", true);
    let ik3 = position_id(&connection, "IK3");
    // 05.12.2026 = Samstag (IK3 nur Mo–Fr).
    let error = insert_shift(
        &connection,
        shift("s1", "e1", "2026-12-05", "", Some(ik3.clone())),
    )
    .unwrap_err();
    assert!(error.contains("nicht statt"), "{error}");
    insert_shift(&connection, shift("s1", "e1", "2026-12-07", "", Some(ik3))).unwrap();
}

#[test]
fn historical_entries_are_not_changed() {
    let connection = database("history");
    permit(&connection, "e1", "LF", true);
    let lf = position_id(&connection, "LF");
    // Altdienst und historischer Positionsdienst eines nicht (mehr) berechtigten Mitarbeiters.
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES ('alt', 'e2', '2026-12-01', 'Nacht', '')",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, position_id, snapshot_code, \
             snapshot_start_min, snapshot_duration_min, snapshot_night_rules) \
             VALUES ('hist', 'e2', '2026-12-02', 'LF', '', ?1, 'LF', 300, 540, 0)",
            params![lf],
        )
        .unwrap();
    let alt = row(&connection, "alt");
    let hist = row(&connection, "hist");

    // Andere Einträge speichern sowie Ansicht laden verändert sie nicht.
    insert_shift(
        &connection,
        shift("s1", "e1", "2026-12-03", "", Some(lf.clone())),
    )
    .unwrap();
    super::repository::load_month_view(&connection, 2026, 12).unwrap();
    // Erneutes Speichern ohne Berechtigung wird abgewiesen – Zeile bleibt.
    assert!(save_shift(&connection, shift("hist", "e2", "2026-12-02", "", Some(lf))).is_err());

    assert_eq!(row(&connection, "alt"), alt);
    assert_eq!(row(&connection, "hist"), hist);
    assert!(
        hist.unwrap().ends_with("|LF|300|540"),
        "historische Zeiten erhalten"
    );
}
