//! Tests der positionsbasierten Monatsansicht (Phase 6, Schritt 7).
//! Reine Berechnung mit eigenen Testdaten sowie Speichern/Laden auf
//! temporären Datenbanken – niemals auf der realen Datenbank.

use super::calendar::MonthContext;
use super::catalog::{PlanningCatalog, Position, PositionPermission, ShiftDefinition, Workdays};
use super::model::{allowed_shifts, IndividualPermissions, PlanEmployee, Wish, WishPriority};
use super::position_validate::*;
use super::schedule_view::*;
use crate::database::{create_schema, insert_shift, save_shift, Shift};
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Testdaten
// ---------------------------------------------------------------------------

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn d(day: u32) -> NaiveDate {
    date(2026, 12, day)
}

fn shift(id: &str, color: &str, start: i64, end: i64, workdays: Workdays) -> ShiftDefinition {
    ShiftDefinition {
        id: id.into(),
        name: format!("Schicht {id}"),
        color: color.into(),
        start_min: start,
        end_min: end,
        workdays,
        night_rules: false,
        active: true,
        sort_order: 0,
    }
}

fn position(id: &str, code: &str, shift_id: &str, color: Option<&str>, demand: u32) -> Position {
    Position {
        id: id.into(),
        code: code.into(),
        name: String::new(),
        shift_id: shift_id.into(),
        color: color.map(str::to_string),
        demand,
        active: true,
        sort_order: 0,
    }
}

fn employee(id: &str, weekly_hours: f64) -> PlanEmployee {
    PlanEmployee {
        id: id.into(),
        display_name: format!("Test {id}"),
        active: true,
        weekly_hours,
        contract_type: "Vollzeit".into(),
        shift_profile: "Alle Dienste".into(),
        allowed: allowed_shifts("Alle Dienste", IndividualPermissions::default()),
        excluded: false,
        exclusion_note: String::new(),
    }
}

/// Frühschicht (täglich) mit zwei Positionen, Werktagsschicht (Mo–Fr).
fn catalog() -> PlanningCatalog {
    PlanningCatalog {
        shifts: vec![
            shift("f", "#F2C65F", 360, 840, Workdays::ALL),
            shift("w", "#c4ee8f", 480, 960, Workdays::MONDAY_TO_FRIDAY),
        ],
        positions: vec![
            // Eigene Farbe (Großschreibung wird normalisiert).
            position("p-lf", "LF", "f", Some("#AA0000"), 1),
            // Keine eigene Farbe → Schichtfarbe.
            position("p-ik1f", "IK1F", "f", None, 2),
            position("p-wt", "WT", "w", None, 1),
        ],
    }
}

fn input_for(year: i32, month: u32, catalog: PlanningCatalog) -> PositionPlanningInput {
    let employees = vec![employee("e1", 40.0), employee("e2", 20.0)];
    let permissions = employees
        .iter()
        .flat_map(|e| {
            catalog.positions.iter().map(|p| PositionPermission {
                employee_id: e.id.clone(),
                position_id: p.id.clone(),
                allowed: true,
            })
        })
        .collect();
    PositionPlanningInput {
        year,
        month,
        employees,
        catalog,
        permissions,
        fixed: Vec::new(),
        wishes: Vec::new(),
        rules: PositionRules::default(),
        holidays: Vec::new(),
    }
}

fn input() -> PositionPlanningInput {
    input_for(2026, 12, catalog())
}

fn work(position_id: Option<&str>, code: &str, start: i64, duration: i64) -> PositionEntryKind {
    PositionEntryKind::Work {
        position_id: position_id.map(str::to_string),
        code: code.into(),
        start_min: start,
        duration_min: duration,
        night_rules: false,
    }
}

fn fixed(employee: &str, date: NaiveDate, kind: PositionEntryKind) -> PositionFixedEntry {
    PositionFixedEntry {
        employee_id: employee.into(),
        date,
        kind,
        auto_from_wish: false,
    }
}

fn cell<'a>(view: &'a MonthView, employee: &str, date: NaiveDate) -> &'a ViewCell {
    view.cells
        .iter()
        .find(|c| c.employee_id == employee && c.date == date)
        .unwrap()
}

fn row<'a>(view: &'a MonthView, code: &str) -> &'a PositionCoverageRow {
    view.positions.iter().find(|r| r.code == code).unwrap()
}

fn day_total(view: &MonthView, date: NaiveDate) -> &DayTotal {
    view.day_totals.iter().find(|t| t.date == date).unwrap()
}

// ---------------------------------------------------------------------------
// Kalender
// ---------------------------------------------------------------------------

#[test]
fn month_lengths_leap_years_and_year_change() {
    for (year, month, len) in [
        (2026, 2, 28),
        (2028, 2, 29),
        (2100, 2, 28),
        (2000, 2, 29),
        (2026, 4, 30),
        (2026, 12, 31),
        (2027, 1, 31),
    ] {
        let view = month_view(&input_for(year, month, catalog())).unwrap();
        assert_eq!(view.days.len(), len, "{year}-{month}");
        assert_eq!(view.day_totals.len(), len);
        assert_eq!(view.days.first().unwrap().date, date(year, month, 1));
        assert_eq!(view.days.last().unwrap().day, len as u32);
    }
    // Jahreswechsel: Dezember → Januar des Folgejahres.
    let january = month_view(&input_for(2027, 1, catalog())).unwrap();
    assert_eq!((january.year, january.month), (2027, 1));
    assert_eq!(january.days[0].date, date(2027, 1, 1));
    assert!(month_view(&input_for(2026, 13, catalog())).is_err());
}

#[test]
fn weekday_kinds_for_header_colors() {
    let view = month_view(&input()).unwrap();
    // 05.12.2026 = Samstag, 06.12. = Sonntag, 07.12. = Montag.
    let day = |n: u32| view.days.iter().find(|x| x.day == n).unwrap();
    assert_eq!(
        (day(5).kind, day(5).weekday.as_str()),
        (DayKind::Saturday, "Sa")
    );
    assert_eq!(
        (day(6).kind, day(6).weekday.as_str()),
        (DayKind::Sunday, "So")
    );
    assert_eq!(
        (day(7).kind, day(7).weekday.as_str()),
        (DayKind::Weekday, "Mo")
    );
    assert_eq!(day(4).kind, DayKind::Weekday);
}

// ---------------------------------------------------------------------------
// Zellen
// ---------------------------------------------------------------------------

#[test]
fn position_cells_show_code_and_color_with_fallbacks() {
    let mut input = input();
    input.fixed = vec![
        fixed("e1", d(7), work(Some("p-lf"), "LF", 360, 480)),
        fixed("e2", d(7), work(Some("p-ik1f"), "IK1F", 360, 480)),
    ];
    let view = month_view(&input).unwrap();
    let lf = cell(&view, "e1", d(7));
    assert_eq!(lf.kind, CellKind::Position);
    assert_eq!(lf.label, "LF");
    assert_eq!(lf.color.as_deref(), Some("#aa0000"), "Positionsfarbe");
    assert_eq!(lf.shift_name.as_deref(), Some("Schicht f"));
    assert_eq!((lf.start_min, lf.duration_min), (Some(360), Some(480)));
    let ik = cell(&view, "e2", d(7));
    assert_eq!(ik.label, "IK1F");
    assert_eq!(
        ik.color.as_deref(),
        Some("#f2c65f"),
        "Fallback Schichtfarbe"
    );
}

#[test]
fn invalid_colors_fall_back_to_neutral() {
    let mut catalog = catalog();
    catalog.shifts[0].color = "gelb".into();
    catalog.positions[0].color = Some("#12".into());
    assert_eq!(position_color(&catalog, "p-lf"), None);
    assert_eq!(position_color(&catalog, "p-ik1f"), None);
    assert_eq!(position_color(&catalog, "p-wt").as_deref(), Some("#c4ee8f"));
    assert_eq!(position_color(&catalog, "unbekannt"), None);
}

#[test]
fn codes_are_dynamic_from_catalog_and_history() {
    // Neue Position mit beliebigem Kürzel – nichts ist fest verdrahtet.
    let mut catalog = catalog();
    catalog
        .positions
        .push(position("p-x", "XY9", "f", Some("#123456"), 1));
    let mut input = input_for(2026, 12, catalog);
    input.fixed = vec![fixed("e1", d(8), work(Some("p-x"), "XY9", 360, 480))];
    let view = month_view(&input).unwrap();
    assert_eq!(cell(&view, "e1", d(8)).label, "XY9");
    assert_eq!(row(&view, "XY9").assigned, 1);
}

#[test]
fn absences_are_distinguishable_and_not_positions() {
    let mut input = input();
    input.fixed = vec![
        fixed("e1", d(1), PositionEntryKind::Free),
        fixed("e1", d(2), PositionEntryKind::Vacation),
        fixed("e1", d(3), PositionEntryKind::Sick),
    ];
    let view = month_view(&input).unwrap();
    let kinds: Vec<(CellKind, &str)> = (1..=3)
        .map(|n| {
            let c = cell(&view, "e1", d(n));
            assert!(c.position_id.is_none() && c.color.is_none());
            (c.kind, c.label.as_str())
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (CellKind::Free, "Frei"),
            (CellKind::Vacation, "Urlaub"),
            (CellKind::Sick, "Krank")
        ]
    );
    assert!(view.positions.iter().all(|r| r.assigned == 0));
    // Urlaub und Krank je 8 h Gutschrift, Frei nicht.
    let e1 = view.hours.iter().find(|h| h.employee_id == "e1").unwrap();
    assert_eq!(e1.absence_credit_h, 16.0);
}

#[test]
fn legacy_entries_are_visible_neutral_and_not_counted() {
    let mut input = input();
    input.fixed = vec![fixed("e1", d(7), work(None, "Früh", 360, 480))];
    let view = month_view(&input).unwrap();
    let legacy = cell(&view, "e1", d(7));
    assert_eq!(legacy.kind, CellKind::Legacy);
    assert_eq!(legacy.label, "Früh");
    assert_eq!(legacy.color, None, "neutrale Darstellung");
    assert_eq!(
        row(&view, "LF")
            .days
            .iter()
            .map(|x| x.assigned)
            .sum::<u32>(),
        0
    );
    assert_eq!(day_total(&view, d(7)).filled, 0);
    // Stunden zählen weiterhin (bestehende Sollberechnung).
    let e1 = view.hours.iter().find(|h| h.employee_id == "e1").unwrap();
    assert_eq!((e1.worked_h, e1.legacy_entries), (8.0, 1));
}

// ---------------------------------------------------------------------------
// Besetzung
// ---------------------------------------------------------------------------

#[test]
fn coverage_shows_demand_filled_open_and_over() {
    let mut input = input();
    input.fixed = vec![
        // 07.12. (Mo): LF doppelt (1 über), IK1F einmal (1 offen), WT leer.
        fixed("e1", d(7), work(Some("p-lf"), "LF", 360, 480)),
        fixed("e2", d(7), work(Some("p-lf"), "LF", 360, 480)),
        fixed("e2", d(8), work(Some("p-ik1f"), "IK1F", 360, 480)),
    ];
    let view = month_view(&input).unwrap();
    let total = day_total(&view, d(7));
    assert_eq!(
        (total.required, total.filled, total.open, total.over),
        (4, 1, 3, 1)
    );
    let lf = row(&view, "LF");
    assert_eq!(lf.required, 31);
    assert_eq!(lf.assigned, 2);
    assert_eq!(lf.over, 1);
    assert_eq!(lf.open, 30);
    let ik = row(&view, "IK1F");
    assert_eq!((ik.required, ik.assigned, ik.open), (62, 1, 61));
}

#[test]
fn workday_restricted_position_has_no_weekend_demand() {
    let view = month_view(&input()).unwrap();
    let wt = row(&view, "WT");
    // Dezember 2026: 23 Werktage (Mo–Fr).
    assert_eq!(wt.required, 23);
    assert!(wt.days.iter().all(|x| x.date != d(5) && x.date != d(6)));
    assert_eq!(day_total(&view, d(5)).required, 3, "Samstag ohne WT");
    assert_eq!(day_total(&view, d(7)).required, 4, "Montag mit WT");
}

#[test]
fn inactive_positions_and_shifts_are_excluded() {
    let mut catalog = catalog();
    catalog.positions[1].active = false; // IK1F
    catalog.shifts[1].active = false; // Schicht w → WT nicht planbar
    let view = month_view(&input_for(2026, 12, catalog.clone())).unwrap();
    assert!(view.positions.iter().all(|r| r.code == "LF"));
    assert_eq!(day_total(&view, d(7)).required, 1);

    // Bestehender Dienst auf inaktiver Position bleibt sichtbar, zählt aber nicht.
    let mut input = input_for(2026, 12, catalog);
    input.fixed = vec![fixed("e1", d(7), work(Some("p-ik1f"), "IK1F", 360, 480))];
    let view = month_view(&input).unwrap();
    assert_eq!(cell(&view, "e1", d(7)).label, "IK1F");
    let ik = row(&view, "IK1F");
    assert!(!ik.active);
    assert_eq!(ik.required, 0);
    let total = day_total(&view, d(7));
    assert_eq!((total.required, total.over), (1, 0));
}

// ---------------------------------------------------------------------------
// Soll/Ist und Wochenstunden
// ---------------------------------------------------------------------------

#[test]
fn hours_match_existing_target_calculation() {
    let mut input = input();
    input.fixed = vec![
        fixed("e2", d(7), work(Some("p-lf"), "LF", 360, 480)),
        fixed("e2", d(8), PositionEntryKind::Vacation),
    ];
    let view = month_view(&input).unwrap();
    let report = validate_positions(&input, &[]).unwrap();
    for stats in &report.employees {
        let hours = view
            .hours
            .iter()
            .find(|h| h.employee_id == stats.employee_id)
            .unwrap();
        assert_eq!(hours.monthly_target_h, stats.target.monthly_target_h);
        assert_eq!(hours.total_h, stats.total_hours);
        assert_eq!(hours.difference_h, stats.deviation_hours);
    }
    let e2 = view.hours.iter().find(|h| h.employee_id == "e2").unwrap();
    // Einheitliches Monatsziel 176 h (Wochenstunden 20 h ohne Einfluss);
    // 8 h Arbeit + 8 h Gutschrift.
    assert_eq!(e2.monthly_target_h, 176.0);
    assert_eq!(
        (e2.worked_h, e2.absence_credit_h, e2.total_h),
        (8.0, 8.0, 16.0)
    );
    assert_eq!(e2.difference_h, -160.0);
    assert_eq!(e2.target_status, "Unterdeckung");
}

#[test]
fn week_hours_use_actual_durations_across_month_borders() {
    let mut input = input();
    // KW ab Mo 30.11.2026: Dienst im Vormonat zählt zur Woche (Ladefenster).
    input.fixed = vec![
        fixed("e1", date(2026, 11, 30), work(Some("p-lf"), "LF", 360, 480)),
        fixed("e1", d(1), work(None, "Lang", 1200, 720)),
        fixed("e1", d(7), work(Some("p-lf"), "LF", 360, 480)),
    ];
    let view = month_view(&input).unwrap();
    let week = |start: NaiveDate| {
        view.week_hours
            .iter()
            .find(|w| w.employee_id == "e1" && w.week_start == start)
            .map(|w| w.hours)
    };
    assert_eq!(week(date(2026, 11, 30)), Some(20.0));
    assert_eq!(week(d(7)), Some(8.0));
    // Vormonat erscheint nicht als Zelle.
    assert!(view
        .cells
        .iter()
        .all(|c| c.date.format("%m").to_string() == "12"));
}

#[test]
fn wishes_are_limited_to_the_month() {
    let mut input = input();
    input.wishes = vec![
        Wish {
            id: "w1".into(),
            employee_id: "e1".into(),
            date: d(24),
            priority: WishPriority::Wichtig,
        },
        Wish {
            id: "w2".into(),
            employee_id: "e1".into(),
            date: date(2027, 1, 1),
            priority: WishPriority::Normal,
        },
    ];
    let view = month_view(&input).unwrap();
    assert_eq!(view.wishes.len(), 1);
    assert_eq!(view.wishes[0].priority, WishPriority::Wichtig);
}

#[test]
fn month_days_follow_month_context() {
    let context = MonthContext::new(2028, 2).unwrap();
    let days = month_days(&context);
    assert_eq!(days.len(), 29);
    assert_eq!(days[28].date, date(2028, 2, 29));
}

// ---------------------------------------------------------------------------
// Speichern und Laden (temporäre Datenbank)
// ---------------------------------------------------------------------------

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-schedule-view-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    for n in 1..=3 {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, 'Test', ?1, 1, 'Alle Dienste', 40)",
                params![format!("e{n}")],
            )
            .unwrap();
    }
    // Testmitarbeiter sind für alle Positionen berechtigt (nur temporäre DB);
    // die Berechtigungsprüfung selbst testet `manual_assignment_tests`.
    connection
        .execute(
            "INSERT INTO employee_position_permissions (employee_id, position_id, allowed)              SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p",
            [],
        )
        .unwrap();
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

fn new_shift(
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

type Snapshot = (
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<bool>,
);

fn snapshot(connection: &Connection, id: &str) -> Snapshot {
    connection
        .query_row(
            "SELECT shift_type, position_id, snapshot_code, snapshot_start_min, snapshot_duration_min, \
             snapshot_night_rules FROM shifts WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .unwrap()
}

#[test]
fn saving_a_position_stores_code_and_historical_times() {
    let connection = database("save");
    let ln = position_id(&connection, "LN");
    // Diensttyp vom Client wird durch das Positionskürzel ersetzt.
    let saved = insert_shift(
        &connection,
        new_shift("s1", "e1", "2026-12-05", "egal", Some(ln.clone())),
    )
    .unwrap();
    assert_eq!(saved.shift_type, "LN");
    assert_eq!(
        snapshot(&connection, "s1"),
        (
            "LN".into(),
            Some(ln),
            Some("LN".into()),
            Some(1320),
            Some(480),
            Some(true)
        )
    );

    // Wechsel zu Urlaub: Position und Zeiten entfallen.
    save_shift(
        &connection,
        new_shift("s1", "e1", "2026-12-05", "Urlaub", None),
    )
    .unwrap();
    assert_eq!(
        snapshot(&connection, "s1"),
        ("Urlaub".into(), None, None, None, None, None)
    );

    // Wechsel auf eine andere Position.
    let lf = position_id(&connection, "LF");
    save_shift(
        &connection,
        new_shift("s1", "e1", "2026-12-05", "", Some(lf.clone())),
    )
    .unwrap();
    assert_eq!(
        snapshot(&connection, "s1"),
        (
            "LF".into(),
            Some(lf),
            Some("LF".into()),
            Some(360),
            Some(480),
            Some(false)
        )
    );
}

#[test]
fn positions_outside_workdays_or_inactive_are_rejected() {
    let connection = database("reject");
    let ik3 = position_id(&connection, "IK3");
    // 05.12.2026 = Samstag: IK3 läuft nur Mo–Fr.
    let error = insert_shift(
        &connection,
        new_shift("s1", "e1", "2026-12-05", "", Some(ik3.clone())),
    )
    .unwrap_err();
    assert!(error.contains("IK3"), "{error}");
    insert_shift(
        &connection,
        new_shift("s2", "e1", "2026-12-07", "", Some(ik3)),
    )
    .unwrap();

    let ls = position_id(&connection, "LS");
    connection
        .execute("UPDATE positions SET active = 0 WHERE id = ?1", params![ls])
        .unwrap();
    assert!(insert_shift(
        &connection,
        new_shift("s3", "e2", "2026-12-07", "", Some(ls))
    )
    .is_err());
    assert!(insert_shift(
        &connection,
        new_shift("s4", "e2", "2026-12-07", "", Some("gibt-es-nicht".into()))
    )
    .is_err());
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM shifts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn month_view_loads_from_database_in_one_call() {
    let connection = database("load");
    let lf = position_id(&connection, "LF");
    insert_shift(
        &connection,
        new_shift("s1", "e1", "2026-12-07", "", Some(lf)),
    )
    .unwrap();
    insert_shift(
        &connection,
        new_shift("s2", "e2", "2026-12-07", "Krank", None),
    )
    .unwrap();
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES ('alt', 'e3', '2026-12-08', 'Nacht', '')",
            [],
        )
        .unwrap();
    let view = super::repository::load_month_view(&connection, 2026, 12).unwrap();
    assert_eq!(view.days.len(), 31);
    assert_eq!(cell(&view, "e1", d(7)).kind, CellKind::Position);
    assert_eq!(cell(&view, "e2", d(7)).kind, CellKind::Sick);
    assert_eq!(cell(&view, "e3", d(8)).kind, CellKind::Legacy);
    assert_eq!(
        row(&view, "LF")
            .days
            .iter()
            .find(|x| x.date == d(7))
            .unwrap()
            .assigned,
        1
    );
    assert_eq!(view.hours.len(), 3);
    // IK3 nur an Werktagen (Saatkatalog).
    assert_eq!(row(&view, "IK3").required, 23);
    // Jahreswechsel und Februar aus derselben Datenbank.
    assert_eq!(
        super::repository::load_month_view(&connection, 2027, 1)
            .unwrap()
            .days
            .len(),
        31
    );
    assert_eq!(
        super::repository::load_month_view(&connection, 2028, 2)
            .unwrap()
            .days
            .len(),
        29
    );
}
