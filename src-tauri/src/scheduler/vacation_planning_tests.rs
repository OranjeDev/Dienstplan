//! Tests der Urlaubs- und Feiertagsverwaltung im Zusammenspiel mit Dienstplan,
//! Generator, Validator und Prüfbericht (Phase 7 / Schritt 3).
//! Nur erfundene Daten und temporäre Datenbanken – nie die echte Datenbank.

use super::balance_fixtures::*;
use super::distribution::DistributionReport;
use super::holidays::{FederalState, Holiday, HolidayOptions};
use super::model::{PlannerConfig, Source};
use super::position_balance::Scoring;
use super::position_generator::*;
use super::position_validate::*;
use super::quality::{analyze_plan, QualityReport};
use super::repository::*;
use super::vacation::{VacationStatus, WorkWeek};
use super::vacation_repository as vr;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn dd(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn holiday(date: NaiveDate, name: &str) -> Holiday {
    Holiday {
        date,
        name: name.into(),
        key: name.to_lowercase(),
        regional: false,
    }
}

fn assign(employee: &str, date: NaiveDate, position: &str) -> PositionAssignment {
    PositionAssignment {
        employee_id: employee.into(),
        date,
        position_id: position.into(),
        source: Source::Manual,
    }
}

fn analyze(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> (PositionPlanReport, DistributionReport, QualityReport) {
    let report = validate_positions(input, assignments).unwrap();
    let (distribution, quality) = analyze_plan(input, assignments, &report).unwrap();
    (report, distribution, quality)
}

fn search(seed: u64) -> PositionSearchConfig {
    PositionSearchConfig {
        seed,
        max_iterations: 8_000,
        time_budget_ms: 60_000,
    }
}

// ---------------------------------------------------------------------------
// Temporäre Datenbank
// ---------------------------------------------------------------------------

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-vacation-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    for n in 1..=14 {
        connection
            .execute(
                "INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours) \
                 VALUES (?1, 'Test', ?1, 1, 'Alle Dienste', 40)",
                params![format!("e{n:02}")],
            )
            .unwrap();
    }
    connection
        .execute(
            "INSERT INTO employee_position_permissions (employee_id, position_id, allowed) \
             SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p",
            [],
        )
        .unwrap();
    connection
}

fn entry(
    employee: &str,
    start: NaiveDate,
    end: NaiveDate,
    status: VacationStatus,
) -> vr::EntryInput {
    vr::EntryInput {
        id: String::new(),
        employee_id: employee.into(),
        start,
        end,
        status,
        note: String::new(),
    }
}

fn set_nrw(connection: &Connection) {
    vr::set_holiday_settings(connection, Some("NW"), HolidayOptions::default()).unwrap();
}

// ---------------------------------------------------------------------------
// Einstellungen, Arbeitstage, Ansprüche
// ---------------------------------------------------------------------------

#[test]
fn settings_default_to_nothing_and_validate_input() {
    let c = database("settings");
    let s = vr::get_holiday_settings(&c).unwrap();
    assert_eq!((s.state, s.options), (None, HolidayOptions::default()));
    assert!(vr::load_calendar(&c)
        .unwrap()
        .between(dd(2026, 1, 1), dd(2026, 12, 31))
        .is_empty());
    let saved = vr::set_holiday_settings(
        &c,
        Some("by"),
        HolidayOptions {
            augsburg_peace_festival: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (saved.state.as_deref(), saved.state_name.as_deref()),
        (Some("BY"), Some("Bayern"))
    );
    assert!(saved.options.augsburg_peace_festival);
    assert!(vr::set_holiday_settings(&c, Some("XX"), HolidayOptions::default()).is_err());
    assert_eq!(
        vr::get_holiday_settings(&c).unwrap().state.as_deref(),
        Some("BY"),
        "ungültige Eingabe ändert nichts"
    );
    let cleared = vr::set_holiday_settings(&c, None, HolidayOptions::default()).unwrap();
    assert_eq!(cleared.state, None);
}

#[test]
fn work_weeks_and_entitlements_have_no_defaults_and_are_validated() {
    let c = database("weeks");
    assert!(
        vr::load_work_weeks(&c).unwrap().is_empty(),
        "keine Vorbelegung"
    );
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::set_work_week(&c, "e02", Some(WorkWeek::MONDAY_TO_SATURDAY.0)).unwrap();
    let weeks = vr::load_work_weeks(&c).unwrap();
    assert_eq!(weeks.len(), 2);
    assert_eq!(weeks["e02"].days_per_week(), 6);
    assert!(vr::set_work_week(&c, "e01", Some(0)).is_err());
    assert!(vr::set_work_week(&c, "e01", Some(200)).is_err());
    assert!(vr::set_work_week(&c, "gibt-es-nicht", Some(31)).is_err());
    vr::set_work_week(&c, "e01", None).unwrap();
    assert_eq!(vr::load_work_weeks(&c).unwrap().len(), 1);

    assert_eq!(vr::get_entitlement(&c, "e01", 2026).unwrap(), (None, None));
    vr::set_entitlement(&c, "e01", 2026, Some(30.0), Some(4.5)).unwrap();
    assert_eq!(
        vr::get_entitlement(&c, "e01", 2026).unwrap(),
        (Some(30.0), Some(4.5))
    );
    assert_eq!(vr::get_entitlement(&c, "e01", 2027).unwrap(), (None, None));
    assert!(vr::set_entitlement(&c, "e01", 2026, Some(-1.0), None).is_err());
    assert!(vr::set_entitlement(&c, "e01", 2026, Some(400.0), None).is_err());
    vr::set_entitlement(&c, "e01", 2026, None, None).unwrap();
    assert_eq!(vr::get_entitlement(&c, "e01", 2026).unwrap(), (None, None));
}

// ---------------------------------------------------------------------------
// Urlaubseinträge
// ---------------------------------------------------------------------------

#[test]
fn entries_need_a_work_week_and_reject_overlaps() {
    let c = database("entries");
    set_nrw(&c);
    // Ohne Arbeitstage keine Berechnung – nichts wird geraten.
    let error = vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Approved,
        ),
    )
    .unwrap_err();
    assert!(error.contains("nicht festgelegt"), "{error}");
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    let created = vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 7),
            dd(2026, 12, 13),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    assert!(created.id.starts_with('v'));
    let stored: i64 = c
        .query_row(
            "SELECT counted_days FROM vacation_entries WHERE id = ?1",
            params![created.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, 5, "5 Arbeitstage, Wochenende zählt nicht");
    // Überschneidung (auch vorgemerkt) wird abgewiesen.
    let overlap = vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 11),
            dd(2026, 12, 16),
            VacationStatus::Planned,
        ),
    )
    .unwrap_err();
    assert!(overlap.contains("überschneidet"), "{overlap}");
    // Anderer Mitarbeiter und angrenzender Zeitraum sind erlaubt.
    vr::set_work_week(&c, "e02", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e02",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 14),
            dd(2026, 12, 18),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    // Ungültiger Zeitraum und unbekannte Mitarbeiter.
    assert!(vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 20),
            dd(2026, 12, 19),
            VacationStatus::Planned
        )
    )
    .is_err());
    assert!(vr::create_entry(
        &c,
        entry(
            "x99",
            dd(2026, 12, 20),
            dd(2026, 12, 21),
            VacationStatus::Planned
        )
    )
    .is_err());
}

#[test]
fn entries_can_be_edited_approved_and_cancelled() {
    let c = database("edit");
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    let created = vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 8, 3),
            dd(2026, 8, 7),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    assert_eq!(created.status, VacationStatus::Planned);
    let approved = vr::update_entry(
        &c,
        vr::EntryInput {
            id: created.id.clone(),
            status: VacationStatus::Approved,
            end: dd(2026, 8, 14),
            ..entry(
                "e01",
                dd(2026, 8, 3),
                dd(2026, 8, 14),
                VacationStatus::Approved,
            )
        },
    )
    .unwrap();
    assert_eq!(
        (approved.status, approved.end),
        (VacationStatus::Approved, dd(2026, 8, 14))
    );
    // Eigene Änderung überschneidet sich nicht mit sich selbst.
    vr::update_entry(
        &c,
        vr::EntryInput {
            id: created.id.clone(),
            note: "Sommer".into(),
            ..entry(
                "e01",
                dd(2026, 8, 3),
                dd(2026, 8, 14),
                VacationStatus::Approved,
            )
        },
    )
    .unwrap();
    assert!(vr::update_entry(
        &c,
        vr::EntryInput {
            id: created.id.clone(),
            ..entry(
                "e02",
                dd(2026, 8, 3),
                dd(2026, 8, 14),
                VacationStatus::Approved
            )
        }
    )
    .is_err());
    let cancelled = vr::cancel_entry(&c, &created.id).unwrap();
    assert_eq!(cancelled.status, VacationStatus::Cancelled);
    assert!(
        vr::update_entry(&c, entry_with_id(&created.id)).is_err(),
        "storniert: keine Änderung mehr"
    );
    // Stornierter Urlaub wirkt nirgends mehr und blockiert keinen neuen Eintrag.
    assert!(vr::approved_days(&c, dd(2026, 1, 1), dd(2026, 12, 31))
        .unwrap()
        .is_empty());
    vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 8, 5),
            dd(2026, 8, 6),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
}

fn entry_with_id(id: &str) -> vr::EntryInput {
    vr::EntryInput {
        id: id.into(),
        ..entry(
            "e01",
            dd(2026, 8, 3),
            dd(2026, 8, 7),
            VacationStatus::Approved,
        )
    }
}

#[test]
fn inactive_employees_get_no_new_entries() {
    let c = database("inactive");
    vr::set_work_week(&c, "e03", Some(31)).unwrap();
    c.execute("UPDATE employees SET active = 0 WHERE id = 'e03'", [])
        .unwrap();
    assert!(vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 8, 3),
            dd(2026, 8, 7),
            VacationStatus::Planned
        )
    )
    .unwrap_err()
    .contains("inaktive"));
}

#[test]
fn preview_explains_every_day_and_warns_about_conflicts() {
    let c = database("preview");
    set_nrw(&c);
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    c.execute(
        "INSERT INTO shifts (id, employee_id, shift_date, shift_type) VALUES ('s1', 'e01', '2026-12-09', 'Krank')",
        [],
    )
    .unwrap();
    let p = vr::preview(&c, "e01", dd(2026, 12, 21), dd(2026, 12, 27), None).unwrap();
    assert_eq!(
        p.calculation.counted, 4,
        "Weihnachten fällt am Freitag auf einen Arbeitstag"
    );
    assert!(p.holidays_configured);
    assert_eq!(p.work_week_label, "Mo–Fr");
    assert!(p.calculation.days.iter().all(|d| !d.explanation.is_empty()));
    let with_sick = vr::preview(&c, "e01", dd(2026, 12, 7), dd(2026, 12, 11), None).unwrap();
    assert_eq!(with_sick.conflicts.len(), 1);
    assert!(with_sick.conflicts[0].contains("Krank"));
    // Nichts wurde gespeichert.
    let count: i64 = c
        .query_row("SELECT COUNT(*) FROM vacation_entries", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn year_overview_balances_follow_the_calculation() {
    let c = database("overview");
    set_nrw(&c);
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::set_work_week(&c, "e02", Some(WorkWeek::MONDAY_TO_SATURDAY.0)).unwrap();
    vr::set_entitlement(&c, "e01", 2026, Some(30.0), Some(3.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 7, 6),
            dd(2026, 7, 10),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 28),
            dd(2027, 1, 8),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 10, 12),
            dd(2026, 10, 16),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    vr::create_entry(
        &c,
        entry(
            "e02",
            dd(2026, 12, 7),
            dd(2026, 12, 13),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let o = vr::overview(&c, 2026, dd(2026, 9, 15)).unwrap();
    assert_eq!(o.holidays.len(), 11, "NRW 2026");
    let e01 = o.employees.iter().find(|e| e.employee_id == "e01").unwrap();
    assert_eq!(
        (
            e01.balance.taken,
            e01.balance.approved_upcoming,
            e01.balance.planned
        ),
        (5, 4, 5)
    );
    assert_eq!(e01.balance.remaining, Some(30.0 + 3.0 - 5.0 - 4.0));
    assert_eq!(e01.work_week_label, "Mo–Fr");
    // 2027 nimmt den Rest der Jahreswechsel-Spanne auf.
    let o27 = vr::overview(&c, 2027, dd(2026, 9, 15)).unwrap();
    let e01_27 = o27
        .employees
        .iter()
        .find(|e| e.employee_id == "e01")
        .unwrap();
    assert_eq!(e01_27.balance.approved_upcoming, 5);
    assert_eq!(
        e01_27.balance.remaining, None,
        "kein Anspruch für 2027 eingetragen"
    );
    // 6-Tage-Vertrag: Samstag zählt, Sonntag nicht.
    let e02 = o.employees.iter().find(|e| e.employee_id == "e02").unwrap();
    assert_eq!(e02.entries[0].counted, Some(6));
    // Mitarbeiter ohne Arbeitstage sind sichtbar, aber nicht berechenbar.
    let e05 = o.employees.iter().find(|e| e.employee_id == "e05").unwrap();
    assert!(!e05.work_week_set && e05.balance.entitlement.is_none());
}

#[test]
fn consistency_check_reports_overlaps_duties_in_vacation_and_stale_counts() {
    let c = database("issues");
    set_nrw(&c);
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e01",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    // Dienst im genehmigten Urlaub (nachträglich eingetragen) und überschneidender Eintrag
    // (von Hand in die Tabelle, wie es ein Datenfehler erzeugen könnte).
    c.execute(
        "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES ('d', 'e01', '2026-12-09', 'Früh', '')",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO vacation_entries (id, employee_id, start_date, end_date, status, counted_days) \
         VALUES ('dup', 'e01', '2026-12-10', '2026-12-14', 'vorgemerkt', 3)",
        [],
    )
    .unwrap();
    // Arbeitstage ändern: gespeicherte Tage weichen ab.
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_SATURDAY.0)).unwrap();
    let issues = vr::overview(&c, 2026, dd(2026, 6, 1)).unwrap().issues;
    let text: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
    assert!(text.iter().any(|m| m.contains("überschneiden")), "{text:?}");
    assert!(
        text.iter()
            .any(|m| m.contains("im genehmigten Urlaub") && m.contains("Früh")),
        "{text:?}"
    );
    assert!(
        text.iter()
            .any(|m| m.contains("gespeichert") && m.contains("aktuellen")),
        "{text:?}"
    );
}

#[test]
fn special_days_are_separate_and_do_not_change_vacation_or_holidays() {
    let c = database("special");
    set_nrw(&c);
    vr::set_work_week(&c, "e01", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    let list = vr::add_special_day(&c, dd(2026, 12, 24), "Betriebsfeier", "intern").unwrap();
    assert_eq!(list.len(), 1);
    assert!(vr::add_special_day(&c, dd(2026, 12, 24), "Doppelt", "")
        .unwrap_err()
        .contains("bereits"));
    assert!(vr::add_special_day(&c, dd(2026, 12, 30), "  ", "").is_err());
    // 24.12. ist kein gesetzlicher Feiertag und wird als Arbeitstag gezählt.
    let preview = vr::preview(&c, "e01", dd(2026, 12, 24), dd(2026, 12, 24), None).unwrap();
    assert_eq!(preview.calculation.counted, 1);
    assert!(vr::load_calendar(&c)
        .unwrap()
        .on(dd(2026, 12, 24))
        .is_none());
    let o = vr::overview(&c, 2026, dd(2026, 6, 1)).unwrap();
    assert_eq!(o.special_days.len(), 1);
    assert!(o.holidays.iter().all(|h| h.date != dd(2026, 12, 24)));
    assert!(vr::delete_special_day(&c, &list[0].id).unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Anbindung an die Planung
// ---------------------------------------------------------------------------

#[test]
fn approved_vacation_becomes_a_fixed_absence_in_the_planning_input() {
    let c = database("planning");
    set_nrw(&c);
    vr::set_work_week(&c, "e03", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 13),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    vr::create_entry(
        &c,
        entry(
            "e04",
            dd(2026, 12, 14),
            dd(2026, 12, 15),
            VacationStatus::Planned,
        ),
    )
    .ok(); // ohne Arbeitstage: abgewiesen
    vr::set_work_week(&c, "e04", Some(31)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e04",
            dd(2026, 12, 14),
            dd(2026, 12, 15),
            VacationStatus::Planned,
        ),
    )
    .unwrap();

    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    let kinds: Vec<(String, String)> = input
        .fixed
        .iter()
        .filter(|e| e.employee_id == "e03")
        .map(|e| (e.date.to_string(), format!("{:?}", e.kind)))
        .collect();
    assert_eq!(kinds.len(), 7, "ganze Spanne gesperrt");
    assert!(
        kinds[..5].iter().all(|(_, k)| k == "Vacation"),
        "Mo–Fr gezählt: {kinds:?}"
    );
    assert!(
        kinds[5..].iter().all(|(_, k)| k == "VacationUncredited"),
        "Wochenende ohne Gutschrift"
    );
    // Vorgemerkter Urlaub ist noch keine feste Abwesenheit.
    assert!(input.fixed.iter().all(|e| e.employee_id != "e04"));
    assert_eq!(
        vr::planned_days(&c, dd(2026, 12, 1), dd(2026, 12, 31))
            .unwrap()
            .len(),
        2
    );
    // Feiertage des Betriebs stehen im Planungseingang (25./26.12.).
    let days: Vec<NaiveDate> = input.holidays.iter().map(|h| h.date).collect();
    assert!(days.contains(&dd(2026, 12, 25)) && days.contains(&dd(2026, 12, 26)));
}

#[test]
fn generator_excludes_vacation_and_credits_only_counted_days() {
    let mut c = database("generate");
    set_nrw(&c);
    vr::set_work_week(&c, "e03", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 13),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let detail = generate_position_draft(&mut c, 2026, 12, 3, &mut |_| {}).unwrap();
    // Kein Entwurfsdienst innerhalb der genehmigten Spanne (auch nicht am Wochenende).
    for day in 7..=13 {
        assert!(
            !detail
                .position_assignments
                .iter()
                .any(|a| a.employee_id == "e03" && a.date == dd(2026, 12, day)),
            "e03 am {day}.12. trotz Urlaub eingeplant"
        );
    }
    let report = detail.report.position.unwrap();
    assert_eq!(report.summary.errors, 0);
    let stats = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e03")
        .unwrap();
    assert_eq!(
        stats.target.absence_credit_h, 40.0,
        "5 gezählte Tage × 8 h, Wochenende ohne Gutschrift"
    );
    assert_eq!(stats.target.absence_days, 5);
    // Besetzung wird von den anderen übernommen.
    assert_eq!(report.summary.open_slots, 0);
    // Der Feiertagsbericht liegt vor (25./26.12.).
    let quality = detail.report.quality.unwrap();
    assert_eq!(quality.team.holidays_in_month.len(), 2);
}

#[test]
fn manual_assignment_during_approved_vacation_is_a_hard_error() {
    let c = database("manual");
    vr::set_work_week(&c, "e03", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 13),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    let lf = input
        .catalog
        .positions
        .iter()
        .find(|p| p.code == "LF")
        .unwrap()
        .id
        .clone();
    // Gezählter Urlaubstag und nicht gezählter Wochenendtag der Spanne.
    for day in [8, 12] {
        let report = validate_positions(&input, &[assign("e03", dd(2026, 12, day), &lf)]).unwrap();
        assert!(
            report
                .conflicts
                .iter()
                .any(|x| x.code == super::model::ConflictCode::AbsenceOverlap
                    && x.severity == super::model::Severity::Error),
            "{day}.12.: {:?}",
            report.conflicts
        );
    }
}

#[test]
fn existing_production_vacation_is_never_credited_twice() {
    let c = database("noduplicate");
    vr::set_work_week(&c, "e03", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    // Bisherige Urlaubseinträge im Dienstplan (shifts) bleiben gültig …
    for day in ["2026-12-08", "2026-12-09"] {
        c.execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type) VALUES (?1, 'e03', ?2, 'Urlaub')",
            params![format!("s{day}"), day],
        )
        .unwrap();
    }
    // … und eine genehmigte Spanne darüber erzeugt keine zweite Gutschrift.
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    let mine: Vec<_> = input
        .fixed
        .iter()
        .filter(|e| e.employee_id == "e03")
        .collect();
    assert_eq!(mine.len(), 5, "kein Tag doppelt");
    let report = validate_positions(&input, &[]).unwrap();
    let stats = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e03")
        .unwrap();
    assert_eq!(
        (stats.target.absence_days, stats.target.absence_credit_h),
        (5, 40.0)
    );
    // Ohne genehmigte Spanne bleibt die bisherige Gutschrift (2 Tage = 16 h).
    let c2 = database("legacy");
    for day in ["2026-12-08", "2026-12-09"] {
        c2.execute("INSERT INTO shifts (id, employee_id, shift_date, shift_type) VALUES (?1, 'e03', ?2, 'Urlaub')", params![format!("s{day}"), day]).unwrap();
    }
    let only = load_position_planning_input(&c2, 2026, 12).unwrap();
    let stats = validate_positions(&only, &[])
        .unwrap()
        .employees
        .into_iter()
        .find(|s| s.employee_id == "e03")
        .unwrap();
    assert_eq!(stats.target.absence_credit_h, 16.0);
    assert_eq!(
        stats.target.monthly_target_h, 176.0,
        "176-h-Ziel unverändert"
    );
}

#[test]
fn transitional_model_ignores_the_vacation_tables() {
    let mut c = database("model3");
    vr::set_work_week(&c, "e03", Some(WorkWeek::MONDAY_TO_FRIDAY.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let before: i64 = c
        .query_row("SELECT COUNT(*) FROM shifts", [], |r| r.get(0))
        .unwrap();
    let input = load_planning_input(&c, 2026, 12, PlannerConfig::default()).unwrap();
    assert!(
        input.fixed.iter().all(|e| e.employee_id != "e03"),
        "Modell 3 unverändert"
    );
    let detail = generate_draft(&mut c, 2026, 12, 1, &mut |_| {}).unwrap();
    assert!(detail.report.quality.is_none() && detail.report.distribution.is_none());
    let after: i64 = c
        .query_row("SELECT COUNT(*) FROM shifts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(before, after, "Dienste unverändert");
}

// ---------------------------------------------------------------------------
// Feiertagsfairness
// ---------------------------------------------------------------------------

fn with_holidays(mut input: PositionPlanningInput, days: &[(u32, &str)]) -> PositionPlanningInput {
    input.holidays = days
        .iter()
        .map(|(d, n)| holiday(dd(2026, 12, *d), n))
        .collect();
    input
}

#[test]
fn holiday_duties_are_distributed_fairly() {
    // Synthetische Feiertage mit Bedarf an allen Positionen: 4 Tage × 8 Positionen.
    let input = with_holidays(uniform16(), &[(8, "A"), (15, "B"), (25, "C"), (26, "D")]);
    for seed in [1u64, 2] {
        let plan = generate_positions(&input, &search(seed), &mut |_| {}).unwrap();
        let (report, d, q) = analyze(&input, &plan.assignments);
        assert_eq!(report.summary.errors, 0);
        assert_eq!(d.summary.holiday_count, 4);
        assert_eq!(
            d.summary.holidays.total as usize,
            3 * 9 + 8,
            "3 Wochentage mit 9 Positionen, 1 Samstag mit 8"
        );
        assert!(
            d.summary.holidays.range <= 2.0,
            "Spanne {}",
            d.summary.holidays.range
        );
        assert!(
            d.summary.costs.holidays <= 0.5,
            "Kosten {}",
            d.summary.costs.holidays
        );
        assert!(q.team.dimensions.iter().any(|x| x.key == "holidays"));
    }
}

#[test]
fn sundays_and_holidays_are_evaluated_separately() {
    // Do 10.12. Feiertag (kein Sonntag); So 13.12. Sonntag (kein Feiertag).
    let input = with_holidays(uniform16(), &[(10, "Testfeiertag")]);
    let plan = vec![
        assign("e01", dd(2026, 12, 10), "f1"),
        assign("e02", dd(2026, 12, 13), "f1"),
    ];
    let (_, d, q) = analyze(&input, &plan);
    let row = |id: &str| d.employees.iter().find(|e| e.employee_id == id).unwrap();
    assert_eq!((row("e01").holidays, row("e01").sundays), (1, 0));
    assert_eq!((row("e02").holidays, row("e02").sundays), (0, 1));
    let keys: Vec<&str> = q.team.dimensions.iter().map(|x| x.key.as_str()).collect();
    assert!(keys.contains(&"sundays") && keys.contains(&"holidays"));
    assert_eq!(
        q.employees
            .iter()
            .find(|e| e.employee_id == "e01")
            .unwrap()
            .holidays
            .unwrap()
            .actual,
        1.0
    );
}

#[test]
fn a_holiday_on_a_sunday_counts_in_both_categories_but_only_one_duty() {
    // 1.11.2026 ist ein Sonntag und Feiertag (NRW).
    let mut input = uniform16();
    input.month = 11;
    input.holidays = vec![holiday(dd(2026, 11, 1), "Allerheiligen")];
    let (_, d, q) = analyze(&input, &[assign("e01", dd(2026, 11, 1), "f1")]);
    let e01 = d.employees.iter().find(|e| e.employee_id == "e01").unwrap();
    assert_eq!((e01.sundays, e01.holidays), (1, 1));
    assert_eq!(e01.shifts, 1, "ein Dienst, nicht zwei");
    assert_eq!(e01.total_hours, 8.0, "Stunden nur einmal");
    assert_eq!(d.summary.sundays.total, 1.0);
    assert_eq!(d.summary.holidays.total, 1.0);
    assert_eq!(q.team.holidays_in_month.len(), 1);
}

#[test]
fn holiday_comparison_respects_permissions_and_availability() {
    let input = with_holidays(team14(), &[(25, "Weihnacht")]);
    let model = super::distribution::Model::new(&input).unwrap();
    let pools = model.pools();
    let idx = |id: &str| model.employees.iter().position(|e| e.id == id).unwrap();
    // 25.12. ist ein Freitag: auch die Mo–Fr-Position A1 hat Bedarf → e08 ist vergleichbar.
    assert!(pools.holiday[idx("e08")] && pools.holiday[idx("e01")]);
    // Feiertag nur am Wochenende (26.12. = Samstag): e08 (nur Mo–Fr-Position) nicht vergleichbar.
    let weekend = with_holidays(team14(), &[(26, "Stephanstag")]);
    let m2 = super::distribution::Model::new(&weekend).unwrap();
    let p2 = m2.pools();
    let i2 = |id: &str| m2.employees.iter().position(|e| e.id == id).unwrap();
    assert!(
        !p2.holiday[i2("e08")],
        "keine entsprechende Einsatzmöglichkeit"
    );
    assert_eq!(p2.fair_holidays[i2("e08")], 0.0);
    // Urlaub am Feiertag: nicht verfügbar → nicht in der Gruppe, kein fairer Anteil.
    let mut on_leave = with_holidays(team14(), &[(25, "Weihnacht")]);
    on_leave
        .fixed
        .push(fixed("e03", dd(2026, 12, 25), PositionEntryKind::Vacation));
    let m3 = super::distribution::Model::new(&on_leave).unwrap();
    let p3 = m3.pools();
    let i3 = |id: &str| m3.employees.iter().position(|e| e.id == id).unwrap();
    assert!(!p3.holiday[i3("e03")] && p3.fair_holidays[i3("e03")] == 0.0);
    let plan = generate_positions(&weekend, &search(1), &mut |_| {}).unwrap();
    let (_, d, q) = analyze(&weekend, &plan.assignments);
    let r = d.employees.iter().find(|e| e.employee_id == "e08").unwrap();
    assert!(!r.in_holiday_group && r.holidays_expected.is_none() && r.holidays == 0);
    assert!(
        q.employees
            .iter()
            .find(|e| e.employee_id == "e08")
            .unwrap()
            .holidays
            .is_none(),
        "„–“ statt Warnung"
    );
}

#[test]
fn holiday_fairness_does_not_worsen_the_other_areas() {
    // Gleiche Eingabe mit und ohne Feiertage sowie gegen Baseline: kein Bereich
    // wird unverhältnismäßig schlechter.
    let plain = team14();
    let with = with_holidays(team14(), &[(8, "A"), (25, "B"), (26, "C")]);
    let mean = |input: &PositionPlanningInput, scoring: &Scoring| {
        let mut sum = [0.0f64; 5];
        for seed in [1u64, 2, 3] {
            let plan = generate_positions_with(input, &search(seed), scoring, &mut |_| {}).unwrap();
            let m = metrics(input, &plan);
            assert_eq!(m.errors, 0);
            for (i, v) in [
                m.hours_cost,
                m.nights_cost,
                m.saturdays_cost,
                m.sundays_cost,
                m.positions_cost,
            ]
            .iter()
            .enumerate()
            {
                sum[i] += v / 3.0;
            }
        }
        sum
    };
    let balanced_plain = mean(&plain, &Scoring::default());
    let balanced_hol = mean(&with, &Scoring::default());
    let baseline_hol = mean(&with, &Scoring::baseline());
    for (i, label) in ["Stunden", "Nacht", "Samstag", "Sonntag", "Positionen"]
        .iter()
        .enumerate()
    {
        assert!(
            balanced_hol[i] <= baseline_hol[i] * 1.15 + 0.05,
            "{label}: Balanced {:.3} vs. Baseline {:.3} (mit Feiertagen)",
            balanced_hol[i],
            baseline_hol[i]
        );
        assert!(
            balanced_hol[i] <= balanced_plain[i] * 1.5 + 0.4,
            "{label}: mit Feiertagen {:.3} vs. ohne {:.3}",
            balanced_hol[i],
            balanced_plain[i]
        );
    }
}

#[test]
fn holiday_scoring_is_deterministic_and_leaves_hard_rules_intact() {
    let input = with_holidays(team14(), &[(8, "A"), (25, "B")]);
    let first = generate_positions(&input, &search(4), &mut |_| {}).unwrap();
    let second = generate_positions(&input, &search(4), &mut |_| {}).unwrap();
    assert_eq!(first.assignments, second.assignments);
    assert_eq!(first.cost, second.cost);
    let (report, _, _) = analyze(&input, &first.assignments);
    assert_eq!(report.summary.errors, 0);
    // Baseline ignoriert Feiertage: gleiche Eingabe ohne Feiertage → identisches Ergebnis.
    let b1 =
        generate_positions_with(&input, &search(2), &Scoring::baseline(), &mut |_| {}).unwrap();
    let b2 =
        generate_positions_with(&team14(), &search(2), &Scoring::baseline(), &mut |_| {}).unwrap();
    assert_eq!(
        b1.assignments, b2.assignments,
        "Baseline unverändert reproduzierbar"
    );
}

#[test]
fn reports_without_holiday_fields_from_older_drafts_still_load() {
    let input = with_holidays(uniform16(), &[(25, "B")]);
    let (_, d, q) = analyze(&input, &[assign("e01", dd(2026, 12, 25), "f1")]);
    let mut dv = serde_json::to_value(&d).unwrap();
    let summary = dv["summary"].as_object_mut().unwrap();
    summary.remove("holidays");
    summary.remove("holidayCount");
    summary["costs"].as_object_mut().unwrap().remove("holidays");
    for e in dv["employees"].as_array_mut().unwrap() {
        let o = e.as_object_mut().unwrap();
        for key in ["holidays", "holidaysExpected", "inHolidayGroup"] {
            o.remove(key);
        }
    }
    let old: DistributionReport = serde_json::from_value(dv).unwrap();
    assert_eq!(old.summary.holiday_count, 0);
    let mut qv = serde_json::to_value(&q).unwrap();
    qv["team"]
        .as_object_mut()
        .unwrap()
        .remove("holidaysInMonth");
    for e in qv["employees"].as_array_mut().unwrap() {
        e.as_object_mut().unwrap().remove("holidays");
    }
    let old_quality: QualityReport = serde_json::from_value(qv).unwrap();
    assert!(old_quality.team.holidays_in_month.is_empty());
    assert!(old_quality.employees.iter().all(|e| e.holidays.is_none()));
}

#[test]
fn federal_state_and_options_change_the_planning_holidays() {
    let c = database("states");
    vr::set_holiday_settings(
        &c,
        Some("BY"),
        HolidayOptions {
            augsburg_peace_festival: true,
            ..Default::default()
        },
    )
    .unwrap();
    let august = load_position_planning_input(&c, 2026, 8).unwrap();
    assert!(august
        .holidays
        .iter()
        .any(|h| h.key == "augsburg-peace-festival"));
    vr::set_holiday_settings(&c, Some("HH"), HolidayOptions::default()).unwrap();
    assert!(load_position_planning_input(&c, 2026, 8)
        .unwrap()
        .holidays
        .is_empty());
    assert!(!vr::holidays_in_month(&c, 2026, 12).unwrap().is_empty());
    assert_eq!(FederalState::from_code("HH"), Some(FederalState::HH));
}

// ---------------------------------------------------------------------------
// Migration (nur Kopien)
// ---------------------------------------------------------------------------

#[test]
fn migration_to_v3_keeps_existing_data_untouched() {
    // Datenbank mit Bestand im Schema v2, dann Migration auf v3.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dienstplan-mig3-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Connection::open(dir.join("test.db")).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    create_schema(&c).unwrap();
    run_migrations(&mut c, &dir.join("backups")).unwrap();
    c.execute_batch(
        "INSERT INTO employees (id, first_name, last_name, shift_profile, weekly_hours) VALUES ('a', 'Anna', 'Test', 'Alle Dienste', 40); \
         INSERT INTO shifts (id, employee_id, shift_date, shift_type) VALUES ('s', 'a', '2026-12-02', 'Urlaub'); \
         INSERT INTO employee_position_permissions (employee_id, position_id, allowed) SELECT 'a', id, 1 FROM positions LIMIT 3;",
    )
    .unwrap();
    // Zurück auf v2 simulieren: neue Tabellen entfernen, Version setzen.
    c.execute_batch(
        "DROP TABLE vacation_entries; DROP TABLE vacation_entitlements; DROP TABLE employee_work_week; \
         DROP TABLE app_settings; DROP TABLE company_special_days; PRAGMA user_version = 2;",
    )
    .unwrap();
    let dump = |c: &Connection| -> Vec<String> {
        let mut rows = Vec::new();
        for sql in [
            "SELECT id || first_name || last_name || weekly_hours || contract_type FROM employees",
            "SELECT id || employee_id || shift_date || shift_type FROM shifts",
            "SELECT employee_id || position_id || allowed FROM employee_position_permissions ORDER BY 1",
            "SELECT id || code FROM positions ORDER BY 1",
        ] {
            let mut st = c.prepare(sql).unwrap();
            rows.extend(st.query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap));
        }
        rows
    };
    let before = dump(&c);
    let backup = run_migrations(&mut c, &dir.join("backups")).unwrap();
    assert!(backup.is_some(), "Sicherung vor der Migration");
    assert_eq!(dump(&c), before, "Bestand unverändert");
    for table in [
        "app_settings",
        "employee_work_week",
        "vacation_entitlements",
        "vacation_entries",
        "company_special_days",
    ] {
        let n: i64 = c
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "{table} startet leer (keine Vorbelegung)");
    }
    let permissions: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM employee_position_permissions WHERE allowed = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(permissions, 3, "Berechtigungen unverändert");
}

/// Migration einer **Kopie** der echten Datenbank: vorher/nachher identisch.
/// `DIENSTPLAN_TEST_DB=<Kopie> cargo test migration_of_a_real_copy -- --ignored --nocapture`
#[test]
#[ignore]
fn migration_of_a_real_copy_keeps_everything() {
    let Some(source) = std::env::var_os("DIENSTPLAN_TEST_DB") else {
        println!("DIENSTPLAN_TEST_DB nicht gesetzt – übersprungen");
        return;
    };
    let dir = std::env::temp_dir().join(format!("dienstplan-real-mig-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("copy.db");
    std::fs::copy(&source, &copy).unwrap();
    let mut c = Connection::open(&copy).unwrap();
    let tables = [
        "employees",
        "free_requests",
        "shifts",
        "shift_definitions",
        "positions",
        "employee_position_permissions",
        "schedule_drafts",
        "schedule_draft_assignments",
    ];
    let snapshot = |c: &Connection| -> Vec<(String, i64, String)> {
        tables
            .iter()
            .map(|t| {
                let n: i64 = c
                    .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                    .unwrap();
                let mut st = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
                let cols = st.column_count();
                let mut text = String::new();
                let mut rows: Vec<String> = st
                    .query_map([], |r| {
                        let mut line = String::new();
                        for i in 0..cols {
                            line.push_str(&format!("{:?}|", r.get_ref(i).unwrap()));
                        }
                        Ok(line)
                    })
                    .unwrap()
                    .map(Result::unwrap)
                    .collect();
                rows.sort();
                text.push_str(&rows.join("\n"));
                (t.to_string(), n, text)
            })
            .collect()
    };
    let before = snapshot(&c);
    let version_before: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    run_migrations(&mut c, &dir.join("backups")).unwrap();
    let after = snapshot(&c);
    println!(
        "Schema v{version_before} → v{}",
        crate::migrations::LATEST_VERSION
    );
    for ((t, n, a), (_, _, b)) in before.iter().zip(after.iter()) {
        println!(
            "{t:32} {n:4} Zeilen  {}",
            if a == b { "IDENTISCH" } else { "ABWEICHUNG" }
        );
        assert_eq!(a, b, "{t}");
    }
    for t in [
        "app_settings",
        "employee_work_week",
        "vacation_entitlements",
        "vacation_entries",
        "company_special_days",
    ] {
        let n: i64 = c
            .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}
