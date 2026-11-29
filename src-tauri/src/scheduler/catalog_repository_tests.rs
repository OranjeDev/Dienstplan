//! Tests für Schicht-/Positionsverwaltung, Einsatzberechtigungen und die
//! Sperre alter Entwürfe (Phase 6, Schritt 2). Nur temporäre SQLite-Dateien
//! mit erfundenen Testdaten.

use super::catalog::{PositionPermission, ShiftDefinition, Workdays, PLANNING_MODEL_LEGACY};
use super::catalog_repository::*;
use super::repository::{
    apply_draft, delete_draft, discard_draft, generate_draft, get_draft, revalidate_draft,
    update_draft_assignment, validate_draft, ApplyOutcome, DraftDetail, STATUS_DISCARDED,
};
use crate::database::create_schema;
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-catalog-test-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    for n in 1..=15 {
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

fn count(connection: &Connection, sql: &str) -> i64 {
    connection.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn d(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn new_shift(name: &str) -> ShiftDefinition {
    ShiftDefinition {
        id: String::new(),
        name: name.into(),
        color: "#AABBCC".into(),
        start_min: 10 * 60,
        end_min: 18 * 60,
        workdays: Workdays::ALL,
        night_rules: false,
        active: true,
        sort_order: 50,
    }
}

/// Offener Entwurf im Übergangsmodell (planning_model = 3).
fn open_draft(connection: &mut Connection) -> DraftDetail {
    super::grant_all_positions(connection);
    generate_draft(connection, 2026, 12, 3, &mut |_| {}).unwrap()
}

// ---------------------------------------------------------------------------
// Katalog
// ---------------------------------------------------------------------------

#[test]
fn initial_catalog_matches_specification() {
    let connection = database("initial");
    let catalog = load_catalog(&connection).unwrap();
    assert!(catalog.check().is_empty(), "{:?}", catalog.check());
    assert_eq!(catalog.shifts.len(), 4);
    assert_eq!(catalog.positions.len(), 9);

    let codes_of = |name: &str| -> Vec<String> {
        let shift = catalog
            .shifts
            .iter()
            .find(|shift| shift.name == name)
            .unwrap();
        catalog
            .positions_of_shift(&shift.id)
            .iter()
            .map(|p| p.code.clone())
            .collect()
    };
    assert_eq!(codes_of("Früh"), vec!["LF", "IK1F", "IK2F"]);
    assert_eq!(codes_of("Spät"), vec!["LS", "IK1S", "IK2S"]);
    assert_eq!(codes_of("Nacht"), vec!["LN", "IK1N"]);
    assert_eq!(codes_of("IK3"), vec!["IK3"]);

    let night = catalog
        .shifts
        .iter()
        .find(|shift| shift.name == "Nacht")
        .unwrap();
    assert!(night.night_rules && night.crosses_midnight());
    assert_eq!(night.duration_min(), 480);
    assert!(catalog
        .shifts
        .iter()
        .filter(|s| s.name != "Nacht")
        .all(|s| !s.night_rules));
    assert!(catalog.shifts.iter().all(|s| s.duration_min() == 480));

    // IK3 nur Mo–Fr, 08:00–16:00, Bedarf 1; Tagesbedarf Mo–Fr 9, Sa/So 8.
    let ik3 = catalog.position_by_code("IK3").unwrap();
    let ik3_shift = catalog.shift_of(ik3).unwrap();
    assert_eq!((ik3_shift.start_min, ik3_shift.end_min), (480, 960));
    assert_eq!(ik3_shift.workdays, Workdays::MONDAY_TO_FRIDAY);
    assert_eq!(ik3_shift.color, "#c4ee8f");
    assert_eq!(catalog.demand_on(ik3, d(2026, 12, 4)), 1); // Freitag
    assert_eq!(catalog.demand_on(ik3, d(2026, 12, 5)), 0); // Samstag
    assert_eq!(catalog.demand_on(ik3, d(2026, 12, 6)), 0); // Sonntag
    assert_eq!(catalog.daily_demand(d(2026, 12, 7)), 9);
    assert_eq!(catalog.daily_demand(d(2026, 12, 12)), 8);
    assert_eq!(catalog.shift_demand(&ik3_shift.id), 1);

    // Farben: Position ohne eigene Farbe übernimmt die Schichtfarbe.
    let lf = catalog.position_by_code("LF").unwrap();
    assert_eq!(lf.effective_color(catalog.shift_of(lf).unwrap()), "#f2c65f");

    // Alle Berechtigungen „Nein“.
    assert!(load_permissions(&connection).unwrap().is_empty());
}

#[test]
fn shifts_can_be_created_changed_deactivated_and_deleted_when_empty() {
    let connection = database("shifts");
    let created = create_shift(&connection, new_shift("  Zwischendienst ")).unwrap();
    assert_eq!(created.name, "Zwischendienst");
    assert_eq!(created.color, "#aabbcc");

    let mut changed = created.clone();
    changed.name = "Mitteldienst".into();
    changed.start_min = 20 * 60;
    changed.end_min = 4 * 60; // über Mitternacht
    changed.night_rules = true;
    changed.workdays = Workdays::of(&[chrono::Weekday::Sat, chrono::Weekday::Sun]);
    let updated = update_shift(&connection, changed).unwrap();
    assert_eq!(updated.name, "Mitteldienst");
    assert!(updated.crosses_midnight());
    assert_eq!(updated.duration_min(), 480);

    let mut invalid = updated.clone();
    invalid.end_min = invalid.start_min;
    assert!(update_shift(&connection, invalid).is_err());

    assert!(
        !set_shift_active(&connection, &created.id, false)
            .unwrap()
            .active
    );
    delete_shift(&connection, &created.id).unwrap();
    assert!(find_shift(&connection, &created.id).is_err());

    // Schicht mit Positionen → nicht löschbar, Hinweis auf Deaktivierung.
    let catalog = load_catalog(&connection).unwrap();
    let early = catalog
        .shifts
        .iter()
        .find(|shift| shift.name == "Früh")
        .unwrap();
    let error = delete_shift(&connection, &early.id).unwrap_err();
    assert!(error.contains("deaktivieren"), "{error}");
}

#[test]
fn positions_can_be_created_renamed_reassigned_deactivated() {
    let connection = database("positions");
    let catalog = load_catalog(&connection).unwrap();
    let night = catalog
        .shifts
        .iter()
        .find(|shift| shift.name == "Nacht")
        .unwrap()
        .clone();
    let early = catalog
        .shifts
        .iter()
        .find(|shift| shift.name == "Früh")
        .unwrap()
        .clone();

    let mut position = catalog.position_by_code("IK1N").unwrap().clone();
    // Doppeltes Kürzel (ohne Groß-/Kleinschreibung) ist nicht erlaubt.
    let mut duplicate = position.clone();
    duplicate.id = String::new();
    duplicate.code = "lf".into();
    assert!(create_position(&connection, duplicate)
        .unwrap_err()
        .contains("bereits vergeben"));

    // IK1N ist vorläufig und einfach umbenennbar (E14).
    position.code = "IK2N".into();
    position.name = "Nachtposition 2".into();
    position.color = Some("#123456".into());
    position.demand = 2;
    let renamed = update_position(&connection, position.clone()).unwrap();
    assert_eq!(renamed.code, "IK2N");
    assert_eq!(renamed.demand, 2);
    assert_eq!(renamed.effective_color(&night), "#123456");

    // Neue Position einer anderen Schicht zuordnen.
    let mut created = renamed.clone();
    created.id = String::new();
    created.code = "IK4F".into();
    created.shift_id = early.id.clone();
    created.color = None;
    let created = create_position(&connection, created).unwrap();
    assert_eq!(created.shift_id, early.id);

    // Unbekannte Schicht wird abgelehnt.
    let mut orphan = created.clone();
    orphan.id = String::new();
    orphan.code = "X1".into();
    orphan.shift_id = "gibt-es-nicht".into();
    assert!(create_position(&connection, orphan).is_err());

    // Neue Position: alle Mitarbeiter „Nein“ (kein Eintrag).
    assert_eq!(
        count(
            &connection,
            &format!(
                "SELECT COUNT(*) FROM employee_position_permissions WHERE position_id = '{}'",
                created.id
            )
        ),
        0
    );
    assert!(allowed_position_ids(&connection, "e01").unwrap().is_empty());

    assert!(
        !set_position_active(&connection, &created.id, false)
            .unwrap()
            .active
    );
    let catalog = load_catalog(&connection).unwrap();
    assert!(!catalog.is_plannable(catalog.position(&created.id).unwrap()));
}

#[test]
fn positions_with_dependent_data_cannot_be_deleted() {
    let mut connection = database("delete-position");
    let lf = position_id(&connection, "LF");
    let ls = position_id(&connection, "LS");
    let ik3 = position_id(&connection, "IK3");

    // Produktiver Dienst verweist auf LF.
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, position_id, snapshot_code) \
             VALUES ('s1', 'e01', '2026-12-01', 'LF', '', ?1, 'LF')",
            params![lf],
        )
        .unwrap();
    let error = delete_position(&connection, &lf).unwrap_err();
    assert!(error.contains("deaktivieren"), "{error}");

    // Entwurfsdienst verweist auf LS.
    let draft = open_draft(&mut connection);
    // Nur für die Generierung nötig; die Abhängigkeitszählung bleibt unberührt.
    connection
        .execute("DELETE FROM employee_position_permissions", [])
        .unwrap();
    connection
        .execute(
            "UPDATE schedule_draft_assignments SET position_id = ?1 WHERE id = \
             (SELECT id FROM schedule_draft_assignments WHERE draft_id = ?2 LIMIT 1)",
            params![ls, draft.draft.id],
        )
        .unwrap();
    assert!(delete_position(&connection, &ls).is_err());
    assert_eq!(
        position_dependencies(&connection, &ls)
            .unwrap()
            .draft_assignments,
        1
    );

    // Ohne Abhängigkeiten löschbar; gespeicherte Berechtigungen werden mit entfernt.
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e02".into(),
            position_id: ik3.clone(),
            allowed: true,
        },
    )
    .unwrap();
    delete_position(&connection, &ik3).unwrap();
    assert!(find_position(&connection, &ik3).is_err());
    assert_eq!(
        count(
            &connection,
            "SELECT COUNT(*) FROM employee_position_permissions"
        ),
        0
    );
    assert_eq!(
        count(&connection, "SELECT COUNT(*) FROM employees"),
        15,
        "Mitarbeiter bleiben"
    );
}

#[test]
fn catalog_changes_make_open_drafts_stale() {
    let mut connection = database("stale");
    let draft = open_draft(&mut connection);
    assert!(!draft.draft.is_stale);

    let mut shift = load_shifts(&connection)
        .unwrap()
        .into_iter()
        .find(|s| s.name == "Spät")
        .unwrap();
    shift.color = "#dd9955".into();
    update_shift(&connection, shift).unwrap();

    let reloaded = get_draft(&connection, &draft.draft.id).unwrap();
    assert!(
        reloaded.draft.is_stale,
        "Schichtänderung lässt offene Entwürfe veralten (E11)"
    );

    // Auch eine Positionsänderung wird über den Fingerprint erkannt.
    revalidate_draft(&mut connection, &draft.draft.id).unwrap();
    connection
        .execute("UPDATE positions SET demand = 2 WHERE code = 'LN'", [])
        .unwrap();
    let reloaded = get_draft(&connection, &draft.draft.id).unwrap();
    assert!(reloaded.draft.is_stale);
}

// ---------------------------------------------------------------------------
// Berechtigungen
// ---------------------------------------------------------------------------

#[test]
fn permissions_are_individual_persistent_and_respect_inactive_positions() {
    let mut connection = database("permissions");
    let lf = position_id(&connection, "LF");
    let ik1f = position_id(&connection, "IK1F");
    let ik3 = position_id(&connection, "IK3");

    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e01".into(),
            position_id: lf.clone(),
            allowed: true,
        },
    )
    .unwrap();
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e01".into(),
            position_id: ik3.clone(),
            allowed: true,
        },
    )
    .unwrap();
    assert_eq!(allowed_position_ids(&connection, "e01").unwrap().len(), 2);
    assert!(allowed_position_ids(&connection, "e02").unwrap().is_empty());

    // Zurücksetzen auf Nein.
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e01".into(),
            position_id: ik3.clone(),
            allowed: false,
        },
    )
    .unwrap();
    assert_eq!(
        allowed_position_ids(&connection, "e01").unwrap(),
        vec![lf.clone()]
    );

    // Deaktivierung behält gespeicherte Berechtigungen; neue Zuweisung wird abgelehnt.
    set_position_active(&connection, &lf, false).unwrap();
    assert_eq!(
        allowed_position_ids(&connection, "e01").unwrap(),
        vec![lf.clone()]
    );
    let error = set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e02".into(),
            position_id: lf.clone(),
            allowed: true,
        },
    )
    .unwrap_err();
    assert!(error.contains("inaktiv"), "{error}");
    // „Nein“ setzen bleibt auch bei inaktiver Position möglich.
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e01".into(),
            position_id: lf.clone(),
            allowed: false,
        },
    )
    .unwrap();

    // Änderungen an anderen Positionen lassen Berechtigungen unberührt.
    set_permission(
        &connection,
        &PositionPermission {
            employee_id: "e03".into(),
            position_id: ik1f.clone(),
            allowed: true,
        },
    )
    .unwrap();
    let mut other = find_position(&connection, &ik3).unwrap();
    other.code = "IK3X".into();
    update_position(&connection, other).unwrap();
    assert_eq!(
        allowed_position_ids(&connection, "e03").unwrap(),
        vec![ik1f.clone()]
    );

    // Matrix: ganz oder gar nicht.
    let before = load_permissions(&connection).unwrap();
    let batch = vec![
        PositionPermission {
            employee_id: "e04".into(),
            position_id: ik1f.clone(),
            allowed: true,
        },
        PositionPermission {
            employee_id: "e05".into(),
            position_id: lf.clone(),
            allowed: true,
        }, // inaktiv → Fehler
    ];
    assert!(set_permissions(&mut connection, &batch).is_err());
    assert_eq!(load_permissions(&connection).unwrap(), before);

    let batch = vec![
        PositionPermission {
            employee_id: "e04".into(),
            position_id: ik1f.clone(),
            allowed: true,
        },
        PositionPermission {
            employee_id: "e05".into(),
            position_id: ik1f.clone(),
            allowed: true,
        },
    ];
    assert_eq!(set_permissions(&mut connection, &batch).unwrap(), 2);
    assert!(set_permission(
        &connection,
        &PositionPermission {
            employee_id: "unbekannt".into(),
            position_id: ik1f,
            allowed: true
        }
    )
    .is_err());
}

// ---------------------------------------------------------------------------
// Alte Entwürfe (E8)
// ---------------------------------------------------------------------------

#[test]
fn legacy_model_drafts_are_locked_but_viewable() {
    let mut connection = database("legacy");
    // Entwurf aus der Zeit vor Schema v2 nachbilden (planning_model = 1).
    super::grant_all_positions(&connection);
    let generated = generate_draft(&mut connection, 2026, 12, 5, &mut |_| {}).unwrap();
    connection
        .execute(
            "UPDATE schedule_drafts SET planning_model = ?2 WHERE id = ?1",
            params![generated.draft.id, PLANNING_MODEL_LEGACY],
        )
        .unwrap();
    let draft = get_draft(&connection, &generated.draft.id).unwrap();
    assert_eq!(draft.draft.planning_model, PLANNING_MODEL_LEGACY);
    let id = draft.draft.id.clone();
    let shifts_before = count(&connection, "SELECT COUNT(*) FROM shifts");

    let result = apply_draft(&mut connection, &id, true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::LegacyModel);
    assert_eq!(
        count(&connection, "SELECT COUNT(*) FROM shifts"),
        shifts_before
    );

    assert!(revalidate_draft(&mut connection, &id)
        .unwrap_err()
        .contains("alten Planungsmodell"));
    assert!(validate_draft(&connection, &id).is_err());
    let assignment = draft.assignments[0].clone();
    assert!(update_draft_assignment(
        &connection,
        &id,
        &assignment.employee_id,
        assignment.date,
        None
    )
    .is_err());

    // Ansehen, Verwerfen und Löschen bleiben möglich.
    let viewed = get_draft(&connection, &id).unwrap();
    assert_eq!(viewed.assignments.len(), draft.assignments.len());
    assert_eq!(
        discard_draft(&connection, &id).unwrap().status,
        STATUS_DISCARDED
    );
    delete_draft(&connection, &id).unwrap();
}

// ---------------------------------------------------------------------------
// Verwaltungsoberfläche (Phase 6, Schritt 3)
// ---------------------------------------------------------------------------

fn input(code: &str, shift_id: &str, demand: i64) -> PositionInput {
    PositionInput {
        id: String::new(),
        code: code.into(),
        name: format!("Position {code}"),
        shift_id: shift_id.into(),
        color: None,
        demand,
        active: true,
        sort_order: 90,
    }
}

#[test]
fn overview_shows_durations_demand_colors_and_dependencies() {
    let connection = database("overview");
    let overview = catalog_overview(&connection).unwrap();
    assert_eq!(overview.shifts.len(), 4);
    assert_eq!(overview.positions.len(), 9);

    let by_name = |name: &str| {
        overview
            .shifts
            .iter()
            .find(|s| s.shift.name == name)
            .unwrap()
    };
    let early = by_name("Früh");
    assert_eq!(
        (
            early.duration_min,
            early.crosses_midnight,
            early.demand,
            early.position_count
        ),
        (480, false, 3, 3)
    );
    assert_eq!(early.workdays_label, "Mo–So");
    let night = by_name("Nacht");
    assert!(night.crosses_midnight, "22:00–06:00 endet am Folgetag");
    assert_eq!(
        (night.duration_min, night.demand, night.position_count),
        (480, 2, 2)
    );
    assert!(night.shift.night_rules);
    let ik3 = by_name("IK3");
    assert_eq!(ik3.workdays_label, "Mo–Fr");
    assert_eq!(ik3.shift.workdays, Workdays::MONDAY_TO_FRIDAY);
    assert_eq!((ik3.demand, ik3.duration_min), (1, 480));

    // Reihenfolge Schicht → Position; Farbvererbung; keine Abhängigkeiten.
    let codes: Vec<&str> = overview
        .positions
        .iter()
        .map(|p| p.position.code.as_str())
        .collect();
    assert_eq!(
        codes,
        vec!["LF", "IK1F", "IK2F", "LS", "IK1S", "IK2S", "LN", "IK1N", "IK3"]
    );
    let lf = &overview.positions[0];
    assert!(lf.inherits_color && lf.plannable);
    assert_eq!(lf.effective_color, "#f2c65f");
    let ik3_position = overview
        .positions
        .iter()
        .find(|p| p.position.code == "IK3")
        .unwrap();
    assert_eq!(ik3_position.effective_color, "#c4ee8f");
    assert!(overview
        .positions
        .iter()
        .all(|p| !p.dependencies.blocks_deletion()));
}

#[test]
fn own_position_color_and_inactive_state_are_reflected() {
    let connection = database("overview-color");
    let lf = position_id(&connection, "LF");
    let mut position = find_position(&connection, &lf).unwrap();
    position.color = Some("#AA0011".into());
    update_position(&connection, position).unwrap();
    set_position_active(&connection, &position_id(&connection, "IK2F"), false).unwrap();

    let overview = catalog_overview(&connection).unwrap();
    let lf = overview
        .positions
        .iter()
        .find(|p| p.position.code == "LF")
        .unwrap();
    assert!(!lf.inherits_color);
    assert_eq!(lf.effective_color, "#aa0011");
    let ik2f = overview
        .positions
        .iter()
        .find(|p| p.position.code == "IK2F")
        .unwrap();
    assert!(!ik2f.plannable);
    let early = overview
        .shifts
        .iter()
        .find(|s| s.shift.name == "Früh")
        .unwrap();
    assert_eq!(early.demand, 2, "Bedarfssumme nur aus aktiven Positionen");
    assert_eq!(early.position_count, 3);

    // Inaktive Schicht → ihre Positionen sind nicht planbar.
    let night = load_shifts(&connection)
        .unwrap()
        .into_iter()
        .find(|s| s.name == "Nacht")
        .unwrap();
    set_shift_active(&connection, &night.id, false).unwrap();
    let overview = catalog_overview(&connection).unwrap();
    assert!(overview
        .positions
        .iter()
        .filter(|p| p.position.shift_id == night.id)
        .all(|p| !p.plannable));
}

#[test]
fn position_input_rejects_negative_demand() {
    let connection = database("negative");
    let shift_id = load_shifts(&connection).unwrap()[0].id.clone();
    let error = input("NEG", &shift_id, -1).into_position().unwrap_err();
    assert!(error.contains("nicht negativ"), "{error}");
    assert!(input("BIG", &shift_id, i64::MAX).into_position().is_err());
    // Auch die Datenbank verhindert negative Bedarfe.
    assert!(connection
        .execute("UPDATE positions SET demand = -1 WHERE code = 'LF'", [])
        .is_err());
    // Bedarf 0 ist erlaubt (Position vorübergehend ohne Bedarf).
    let created = create_position(
        &connection,
        input("NULL0", &shift_id, 0).into_position().unwrap(),
    )
    .unwrap();
    assert_eq!(created.demand, 0);
}

#[test]
fn shift_and_position_management_flow_through_overview() {
    let mut connection = database("flow");
    let draft = open_draft(&mut connection);

    // Neue Schicht mit eigener Position; IDs werden erzeugt.
    let shift = create_shift(&connection, new_shift("Bereitschaft")).unwrap();
    let position = create_position(
        &connection,
        input("BER1", &shift.id, 2).into_position().unwrap(),
    )
    .unwrap();
    let overview = catalog_overview(&connection).unwrap();
    let created = overview
        .shifts
        .iter()
        .find(|s| s.shift.id == shift.id)
        .unwrap();
    assert_eq!((created.demand, created.position_count), (2, 1));
    assert!(
        get_draft(&connection, &draft.draft.id)
            .unwrap()
            .draft
            .is_stale,
        "Änderung veraltet offene Entwürfe"
    );

    // Doppeltes Kürzel wird abgelehnt.
    assert!(create_position(
        &connection,
        input("ber1", &shift.id, 1).into_position().unwrap()
    )
    .is_err());

    // Schicht mit Position nicht löschbar → erst Position löschen, dann Schicht.
    assert!(delete_shift(&connection, &shift.id)
        .unwrap_err()
        .contains("deaktivieren"));
    delete_position(&connection, &position.id).unwrap();
    delete_shift(&connection, &shift.id).unwrap();
    let overview = catalog_overview(&connection).unwrap();
    assert_eq!(
        (overview.shifts.len(), overview.positions.len()),
        (4, 9),
        "Ausgangskonfiguration unverändert"
    );
}

#[test]
fn transitional_generator_still_works_after_catalog_changes() {
    let mut connection = database("transitional-after-catalog");
    let lf = position_id(&connection, "LF");
    let mut position = find_position(&connection, &lf).unwrap();
    position.code = "LFX".into();
    update_position(&connection, position).unwrap();
    set_position_active(&connection, &position_id(&connection, "IK3"), false).unwrap();

    let detail = open_draft(&mut connection);
    assert_eq!(
        detail.draft.planning_model,
        super::repository::PLANNING_MODEL_TRANSITIONAL
    );
    assert!(!detail.draft.is_stale);
    assert_eq!(
        detail.report.plan.summary.required_slots, 271,
        "Übergangsmodell unabhängig vom Katalog"
    );
}

#[test]
fn frontend_json_contract_matches_types() {
    // Nutzlast wie aus ShiftDialog.tsx / PositionDialog.tsx.
    let shift: ShiftDefinition = serde_json::from_str(
        r##"{"id":"","name":"Test","color":"#aabbcc","startMin":1320,"endMin":360,"workdays":31,"nightRules":true,"active":true,"sortOrder":50}"##,
    )
    .unwrap();
    assert!(shift.crosses_midnight());
    assert_eq!(shift.workdays, Workdays::MONDAY_TO_FRIDAY);
    let position: PositionInput = serde_json::from_str(
        r##"{"id":"","code":"X1","name":"","shiftId":"s","color":null,"demand":-2,"active":true,"sortOrder":10}"##,
    )
    .unwrap();
    assert!(position.into_position().is_err());

    // Antwort wie in src/types/catalog.ts erwartet (flache camelCase-Felder).
    let connection = database("contract");
    let json = serde_json::to_value(catalog_overview(&connection).unwrap()).unwrap();
    let shift = &json["shifts"][0];
    for key in [
        "id",
        "name",
        "color",
        "startMin",
        "endMin",
        "workdays",
        "nightRules",
        "active",
        "sortOrder",
        "durationMin",
        "crossesMidnight",
        "demand",
        "positionCount",
        "workdaysLabel",
    ] {
        assert!(shift.get(key).is_some(), "Schichtfeld {key} fehlt");
    }
    assert!(shift["workdays"].is_u64());
    let position = &json["positions"][0];
    for key in [
        "id",
        "code",
        "name",
        "shiftId",
        "color",
        "demand",
        "active",
        "sortOrder",
        "effectiveColor",
        "inheritsColor",
        "plannable",
        "dependencies",
    ] {
        assert!(position.get(key).is_some(), "Positionsfeld {key} fehlt");
    }
    assert!(position["color"].is_null());
    for key in ["shifts", "draftAssignments", "permissions"] {
        assert!(
            position["dependencies"].get(key).is_some(),
            "Abhängigkeitsfeld {key} fehlt"
        );
    }
}
