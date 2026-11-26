//! Einheitliches Monatsziel 176 h im positionsbasierten Modell (Phase 6,
//! Schritt 8): Sollberechnung, Statuskennzeichnung, Generatorverhalten und
//! Fingerprint. Eigene Testdaten; Datenbanktests nur auf temporären DBs.

use super::calendar::MonthContext;
use super::catalog::{
    PlanningCatalog, Position, PositionPermission, ShiftDefinition, Workdays,
    PLANNING_MODEL_POSITIONS,
};
use super::model::{
    allowed_shifts, ConflictCode, IndividualPermissions, PlanEmployee, PlannerConfig, Severity,
    Wish, WishPriority,
};
use super::position_generator::*;
use super::position_validate::*;
use super::schedule_view::month_view;
use super::targets::*;
use super::validate::PlanStatus;
use chrono::NaiveDate;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Testdaten
// ---------------------------------------------------------------------------

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn d(day: u32) -> NaiveDate {
    date(2026, 12, day)
}

fn shift(id: &str, start: i64, end: i64, workdays: Workdays, night: bool) -> ShiftDefinition {
    ShiftDefinition {
        id: id.into(),
        name: id.into(),
        color: "#aabbcc".into(),
        start_min: start,
        end_min: end,
        workdays,
        night_rules: night,
        active: true,
        sort_order: 0,
    }
}

fn position(id: &str, shift_id: &str, demand: u32) -> Position {
    Position {
        id: id.into(),
        code: id.to_uppercase(),
        name: String::new(),
        shift_id: shift_id.into(),
        color: None,
        demand,
        active: true,
        sort_order: 0,
    }
}

/// Aufbau wie die Ausgangskonfiguration: 3 Früh, 3 Spät, 2 Nacht, 1 Mo–Fr.
fn full_catalog() -> PlanningCatalog {
    PlanningCatalog {
        shifts: vec![
            shift("sf", 360, 840, Workdays::ALL, false),
            shift("ss", 840, 1320, Workdays::ALL, false),
            shift("sn", 1320, 360, Workdays::ALL, true),
            shift("sw", 480, 960, Workdays::MONDAY_TO_FRIDAY, false),
        ],
        positions: vec![
            position("f1", "sf", 1),
            position("f2", "sf", 1),
            position("f3", "sf", 1),
            position("s1", "ss", 1),
            position("s2", "ss", 1),
            position("s3", "ss", 1),
            position("n1", "sn", 1),
            position("n2", "sn", 1),
            position("w1", "sw", 1),
        ],
    }
}

fn single_catalog() -> PlanningCatalog {
    PlanningCatalog {
        shifts: vec![shift("sf", 360, 840, Workdays::ALL, false)],
        positions: vec![position("f1", "sf", 1)],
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

fn input_for(
    year: i32,
    month: u32,
    catalog: PlanningCatalog,
    count: usize,
) -> PositionPlanningInput {
    let employees: Vec<PlanEmployee> = (1..=count)
        .map(|n| employee(&format!("e{n:02}"), 40.0))
        .collect();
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

fn fixed(employee: &str, date: NaiveDate, kind: PositionEntryKind) -> PositionFixedEntry {
    PositionFixedEntry {
        employee_id: employee.into(),
        date,
        kind,
        auto_from_wish: false,
    }
}

fn work(position_id: &str, code: &str) -> PositionEntryKind {
    PositionEntryKind::Work {
        position_id: Some(position_id.into()),
        code: code.into(),
        start_min: 360,
        duration_min: 480,
        night_rules: false,
    }
}

fn stats<'a>(report: &'a PositionPlanReport, id: &str) -> &'a PositionEmployeeStats {
    report
        .employees
        .iter()
        .find(|s| s.employee_id == id)
        .unwrap()
}

fn search(seed: u64) -> PositionSearchConfig {
    PositionSearchConfig {
        seed,
        max_iterations: 15_000,
        time_budget_ms: 60_000,
    }
}

fn run(input: &PositionPlanningInput, seed: u64) -> (PositionGeneratedPlan, PositionPlanReport) {
    let plan = generate_positions(input, &search(seed), &mut |_| {}).unwrap();
    let report = validate_positions(input, &plan.assignments).unwrap();
    (plan, report)
}

fn errors(report: &PositionPlanReport) -> Vec<String> {
    report
        .conflicts
        .iter()
        .filter(|c| c.severity == Severity::Error)
        .map(|c| format!("{:?}: {}", c.code, c.message))
        .collect()
}

// ---------------------------------------------------------------------------
// Monatsziel (9–23)
// ---------------------------------------------------------------------------

#[test]
fn active_employee_gets_176_hours_independent_of_weekly_hours() {
    let mut part_time = employee("x", 20.0);
    assert_eq!(position_monthly_target(&part_time), 176.0);
    part_time.weekly_hours = 0.0;
    assert_eq!(position_monthly_target(&part_time), 176.0);
    part_time.weekly_hours = 48.0;
    assert_eq!(position_monthly_target(&part_time), 176.0);

    let mut input = input_for(2026, 12, single_catalog(), 2);
    input.employees[0].weekly_hours = 20.0;
    let report = validate_positions(&input, &[]).unwrap();
    assert_eq!(stats(&report, "e01").target.monthly_target_h, 176.0);
    assert_eq!(stats(&report, "e02").target.monthly_target_h, 176.0);
}

#[test]
fn target_is_176_for_every_month_length() {
    for (year, month) in [(2026, 2), (2028, 2), (2026, 4), (2026, 12), (2027, 1)] {
        let report = validate_positions(&input_for(year, month, single_catalog(), 1), &[]).unwrap();
        let e = stats(&report, "e01");
        assert_eq!(e.target.monthly_target_h, 176.0, "{year}-{month}");
        assert_eq!(e.target.max_total_h, 184.0, "{year}-{month}");
    }
}

#[test]
fn inactive_employees_get_no_planning_target() {
    let mut inactive = employee("x", 40.0);
    inactive.active = false;
    assert_eq!(position_monthly_target(&inactive), 0.0);

    let mut input = input_for(2026, 12, single_catalog(), 2);
    input.employees[1].active = false;
    // Historischer Dienst des inaktiven Mitarbeiters bleibt sichtbar.
    input.fixed = vec![fixed("e02", d(3), work("f1", "F1"))];
    let report = validate_positions(&input, &[]).unwrap();
    let e2 = stats(&report, "e02");
    assert_eq!(e2.target.monthly_target_h, 0.0);
    assert_eq!(e2.target_status, STATUS_NO_TARGET);
    assert_eq!(e2.total_hours, 8.0);
    assert!(!report
        .conflicts
        .iter()
        .any(|c| c.employee_id.as_deref() == Some("e02")));
}

#[test]
fn vacation_and_sickness_credit_8_hours_each_without_double_counting() {
    let mut input = input_for(2026, 12, single_catalog(), 1);
    input.fixed = vec![
        fixed("e01", d(1), PositionEntryKind::Vacation),
        fixed("e01", d(2), PositionEntryKind::Vacation),
        fixed("e01", d(3), PositionEntryKind::Sick),
        fixed("e01", d(4), PositionEntryKind::Free),
        fixed("e01", d(7), work("f1", "F1")),
    ];
    let report = validate_positions(&input, &[]).unwrap();
    let e = stats(&report, "e01");
    assert_eq!(e.target.absence_days, 3);
    assert_eq!(
        e.target.absence_credit_h, 24.0,
        "Urlaub 2 × 8 h + Krank 1 × 8 h, Frei 0 h"
    );
    assert_eq!(e.target.fixed_work_h, 8.0);
    assert_eq!(
        e.total_hours, 32.0,
        "Gearbeitet + Gutschrift, nichts doppelt"
    );
    assert_eq!(e.deviation_hours, -144.0);

    // Entwurfsdienst an einem Urlaubstag wird nicht zusätzlich gezählt,
    // sondern als Konflikt abgewiesen.
    let draft = PositionAssignment {
        employee_id: "e01".into(),
        date: d(1),
        position_id: "f1".into(),
        source: super::model::Source::Manual,
    };
    let report = validate_positions(&input, &[draft]).unwrap();
    assert!(!errors(&report).is_empty());
}

#[test]
fn worked_hours_use_actual_durations() {
    let mut input = input_for(2026, 12, single_catalog(), 1);
    input.fixed = vec![
        fixed("e01", d(7), work("f1", "F1")),
        fixed(
            "e01",
            d(9),
            PositionEntryKind::Work {
                position_id: None,
                code: "Lang".into(),
                start_min: 1200,
                duration_min: 720,
                night_rules: true,
            },
        ),
    ];
    let report = validate_positions(&input, &[]).unwrap();
    assert_eq!(stats(&report, "e01").target.fixed_work_h, 20.0);
}

#[test]
fn status_under_reached_and_over() {
    assert_eq!(position_target_status(true, 175.99, 176.0), STATUS_UNDER);
    assert_eq!(position_target_status(true, 176.0, 176.0), STATUS_REACHED);
    assert_eq!(position_target_status(true, 176.004, 176.0), STATUS_REACHED);
    assert_eq!(position_target_status(true, 184.0, 176.0), STATUS_OVER);
    assert_eq!(position_target_status(false, 0.0, 0.0), STATUS_NO_TARGET);

    let vacation = |days: u32| -> PositionPlanReport {
        let mut input = input_for(2026, 12, single_catalog(), 1);
        input.fixed = (1..=days)
            .map(|day| fixed("e01", d(day), PositionEntryKind::Vacation))
            .collect();
        validate_positions(&input, &[]).unwrap()
    };
    let under = vacation(21);
    assert_eq!(
        (
            stats(&under, "e01").deviation_hours,
            stats(&under, "e01").target_status.as_str()
        ),
        (-8.0, STATUS_UNDER)
    );
    // Phase 2: Die Stundenhinweise entfallen für Modell 2 (Hinweise laufen auf Dienstbasis).
    assert!(!under
        .conflicts
        .iter()
        .any(|c| matches!(c.code, ConflictCode::TargetUnder | ConflictCode::TargetOver)));
    let reached = vacation(22);
    assert_eq!(
        (
            stats(&reached, "e01").deviation_hours,
            stats(&reached, "e01").target_status.as_str()
        ),
        (0.0, STATUS_REACHED)
    );
    assert!(!reached
        .conflicts
        .iter()
        .any(|c| matches!(c.code, ConflictCode::TargetUnder | ConflictCode::TargetOver)));
    let over = vacation(23);
    assert_eq!(
        (
            stats(&over, "e01").deviation_hours,
            stats(&over, "e01").target_status.as_str()
        ),
        (8.0, STATUS_OVER)
    );
    assert!(!over
        .conflicts
        .iter()
        .any(|c| matches!(c.code, ConflictCode::TargetUnder | ConflictCode::TargetOver)));
    // Unter-/Überschreitung des Ziels sind keine Fehler.
    for report in [&under, &reached, &over] {
        assert!(errors(report).is_empty());
    }
}

#[test]
fn month_view_shows_the_same_hours_as_the_report() {
    let mut input = input_for(2026, 12, full_catalog(), 4);
    input.fixed = vec![
        fixed("e01", d(1), PositionEntryKind::Vacation),
        fixed("e02", d(2), PositionEntryKind::Sick),
        fixed("e03", d(3), work("f1", "F1")),
    ];
    let view = month_view(&input).unwrap();
    let report = validate_positions(&input, &[]).unwrap();
    for s in &report.employees {
        let h = view
            .hours
            .iter()
            .find(|h| h.employee_id == s.employee_id)
            .unwrap();
        assert_eq!(h.monthly_target_h, 176.0);
        assert_eq!(h.monthly_target_h, s.target.monthly_target_h);
        assert_eq!(h.worked_h, s.target.fixed_work_h);
        assert_eq!(h.absence_credit_h, s.target.absence_credit_h);
        assert_eq!(h.total_h, s.total_hours);
        assert_eq!(h.difference_h, s.deviation_hours);
        assert_eq!(h.target_status, s.target_status);
    }
}

// ---------------------------------------------------------------------------
// Generator (24–32)
// ---------------------------------------------------------------------------

#[test]
fn generator_prefers_employees_with_fewer_hours() {
    // Gleiche Bedingungen bis auf die Gutschrift: e01 hat 10 Urlaubstage
    // (80 h), e02 und e03 keine. Bedarf: eine Position täglich (31 Dienste).
    let mut input = input_for(2026, 12, single_catalog(), 3);
    input.fixed = (1..=10)
        .map(|day| fixed("e01", d(day), PositionEntryKind::Vacation))
        .collect();
    let (plan, report) = run(&input, 7);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    let shifts = |id: &str| {
        plan.assignments
            .iter()
            .filter(|a| a.employee_id == id)
            .count()
    };
    assert!(
        shifts("e01") < shifts("e02") && shifts("e01") < shifts("e03"),
        "e01 {} / e02 {} / e03 {}",
        shifts("e01"),
        shifts("e02"),
        shifts("e03")
    );
    // Gesamtstunden (inkl. Gutschrift) liegen nah beieinander.
    let totals: Vec<f64> = ["e01", "e02", "e03"]
        .iter()
        .map(|id| stats(&report, id).total_hours)
        .collect();
    let spread = totals.iter().cloned().fold(f64::MIN, f64::max)
        - totals.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spread <= 16.0, "Gesamtstunden {totals:?}");
}

#[test]
fn generator_distributes_evenly_without_artificial_shifts() {
    let input = input_for(2026, 12, full_catalog(), 16);
    let (plan, report) = run(&input, 3);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    assert_eq!(report.status, PlanStatus::Complete);

    // Keine künstlichen Dienste: genau der Bedarf (8 × 31 + 23 Werktage).
    let context = MonthContext::new(2026, 12).unwrap();
    let demand: u32 = context
        .month_dates()
        .into_iter()
        .map(|day| input.catalog.daily_demand(day))
        .sum();
    assert_eq!(demand, 271);
    assert_eq!(plan.assignments.len() as u32, demand);
    // Bedarf je Position und Tag nie überschritten, ein Dienst je Tag.
    let mut per_slot: BTreeMap<(NaiveDate, String), u32> = BTreeMap::new();
    let mut per_day: BTreeMap<(NaiveDate, String), u32> = BTreeMap::new();
    for a in &plan.assignments {
        *per_slot.entry((a.date, a.position_id.clone())).or_default() += 1;
        *per_day.entry((a.date, a.employee_id.clone())).or_default() += 1;
    }
    assert!(per_slot.values().all(|&n| n == 1));
    assert!(per_day.values().all(|&n| n == 1));
    assert!(report.coverage.iter().all(|c| c.assigned <= c.required));

    // 271 × 8 h = 2168 h < 16 × 176 h: alle in Unterdeckung, aber gleichmäßig.
    let hours: Vec<f64> = report.employees.iter().map(|s| s.total_hours).collect();
    let max = hours.iter().cloned().fold(f64::MIN, f64::max);
    let min = hours.iter().cloned().fold(f64::MAX, f64::min);
    assert!(max - min <= 16.0, "Stunden {hours:?}");
    assert!(report
        .employees
        .iter()
        .all(|s| s.target_status == STATUS_UNDER));
    // Unterdeckung ist nur ein Hinweis; der Plan bleibt vollständig.
    assert!(report
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::TargetUnder)
        .all(|c| c.severity == Severity::Info));
}

#[test]
fn shortage_is_reported_as_open_positions_not_invented_shifts() {
    // Drei Mitarbeiter für neun Positionen: Unterbesetzung bleibt offen.
    let input = input_for(2026, 12, full_catalog(), 3);
    let (plan, report) = run(&input, 5);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    assert_eq!(report.status, PlanStatus::Incomplete);
    assert!(report.summary.open_slots > 0);
    assert!(!plan.unfilled.is_empty());
    assert!(report.coverage.iter().all(|c| c.assigned <= c.required));
    // Phase 7 / Dienstziel-Logik: Es gibt keine harte Stundenobergrenze mehr. Bei
    // Personalmangel arbeiten die Personen bis zu den unveränderten Zeitregeln (keine
    // Fehler, oben geprüft), und es werden weiterhin keine Dienste erfunden.
    assert!(report.employees.iter().any(|s| s.total_hours > 184.0));
}

#[test]
fn target_does_not_change_plan_status_on_its_own() {
    let input = input_for(2026, 12, full_catalog(), 16);
    let (_, report) = run(&input, 11);
    // Alle unter 176 h, trotzdem „Complete“.
    assert!(report.employees.iter().all(|s| s.total_hours < 176.0));
    assert_eq!(report.status, PlanStatus::Complete);
}

#[test]
fn wishes_fixed_entries_and_permissions_are_respected() {
    let mut input = input_for(2026, 12, full_catalog(), 16);
    // e01 darf keine Nachtpositionen.
    input
        .permissions
        .retain(|p| !(p.employee_id == "e01" && (p.position_id == "n1" || p.position_id == "n2")));
    input.fixed = vec![
        fixed("e02", d(10), PositionEntryKind::Vacation),
        fixed("e03", d(11), PositionEntryKind::Sick),
        fixed("e04", d(12), work("f1", "F1")),
    ];
    input.wishes = vec![Wish {
        id: "w".into(),
        employee_id: "e05".into(),
        date: d(13),
        priority: WishPriority::Fest,
    }];
    let (plan, report) = run(&input, 9);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    let on = |id: &str, day: u32| {
        plan.assignments
            .iter()
            .any(|a| a.employee_id == id && a.date == d(day))
    };
    assert!(!on("e02", 10) && !on("e03", 11) && !on("e04", 12) && !on("e05", 13));
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.employee_id == "e01" && a.position_id.starts_with('n')));
    // Fixierter Dienst belegt seine Position (kein zweiter Dienst dort).
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.date == d(12) && a.position_id == "f1"));
}

// ---------------------------------------------------------------------------
// Generator und Dienst-Zielbereich (Phase 7, Spezifikation Abschnitt 25, Phase 3)
// ---------------------------------------------------------------------------

/// Eine Person, eine Position mit Bedarf an jedem Tag des Dezembers (31 Plätze).
fn one_person_everyday() -> PositionPlanningInput {
    input_for(2026, 12, single_catalog(), 1)
}

#[test]
fn without_the_hard_cap_the_balanced_profile_covers_more_than_23_duties() {
    let input = one_person_everyday();
    let (plan, report) = run(&input, 1);
    let duties = plan.assignments.len();
    // Früher harte Grenze: 184 h = 23 Dienste. Jetzt begrenzen nur noch die Zeitregeln
    // (höchstens 6 am Stück: im Dezember höchstens 27 Dienste).
    assert!(duties > 23, "{duties} Dienste");
    assert!(duties <= 27, "Zeitregeln gelten weiter: {duties}");
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    // Es werden keine Dienste über den Bedarf hinaus erzeugt.
    assert!(report.coverage.iter().all(|c| c.assigned <= c.required));
    assert!(duties <= 31);
}

#[test]
fn coverage_comes_before_the_duty_target() {
    let input = one_person_everyday();
    let (plan, report) = run(&input, 1);
    // Über dem Zielbereich (26) liegende Dienste sind nur eine Warnung ...
    let e01 = stats(&report, "e01");
    assert_eq!(e01.duties as usize, plan.assignments.len());
    if e01.duties > 26 {
        assert_eq!(e01.duty_status, "über dem Zielbereich");
        assert!(report
            .conflicts
            .iter()
            .any(|c| c.code == ConflictCode::DutyTargetOver && c.severity == Severity::Warning));
    }
    // ... und verdrängen keine Besetzung: Der Plan besetzt, soviel die Regeln zulassen,
    // statt beim Zielbereich aufzuhören.
    assert!(e01.duties > 26, "{} Dienste", e01.duties);
    assert!(
        plan.unfilled.len() as u32 + e01.duties == 31,
        "offen {}",
        plan.unfilled.len()
    );
}

#[test]
fn the_baseline_profile_keeps_its_old_hour_cap_for_the_comparison() {
    let input = one_person_everyday();
    let plan = generate_positions_with(
        &input,
        &search(1),
        &super::position_balance::Scoring::baseline(),
        &mut |_| {},
    )
    .unwrap();
    // Baseline unverändert: Obergrenze 176 + 8 h = 184 h = 23 Dienste.
    assert!(plan.assignments.len() <= 23, "{}", plan.assignments.len());
}

#[test]
fn the_balanced_profile_prefers_others_over_exceeding_the_range() {
    // e01 hat 26 eingetragene Dienste (obere Grenze des Zielbereichs), e02 keinen.
    let mut input = input_for(2026, 12, single_catalog(), 2);
    let pattern = [
        1u32, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18, 19, 20, 22, 23, 24, 25, 26, 27,
        29, 30,
    ];
    assert_eq!(pattern.len(), 26);
    input.fixed = pattern
        .iter()
        .map(|&day| fixed("e01", d(day), work("f1", "F1")))
        .collect();
    let (plan, report) = run(&input, 1);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    // Die fünf offenen Tage (7., 14., 21., 28., 31.) werden vollständig besetzt – und zwar
    // nicht über die obere Grenze von e01 hinaus.
    assert!(plan.unfilled.is_empty(), "{:?}", plan.unfilled);
    assert_eq!(stats(&report, "e01").duties, 26);
    assert_eq!(stats(&report, "e02").duties, 5);
    assert_eq!(stats(&report, "e01").duty_status, "im Zielbereich");
}

#[test]
fn many_people_do_not_create_duties_beyond_the_demand() {
    // 40 Personen für 31 Plätze: genau der Bedarf, keine Zusatzdienste, keine Fehler.
    let input = input_for(2026, 12, single_catalog(), 40);
    let (plan, report) = run(&input, 2);
    assert_eq!(plan.assignments.len(), 31);
    assert!(errors(&report).is_empty());
    assert!(report.coverage.iter().all(|c| c.assigned == c.required));
}

// ---------------------------------------------------------------------------
// Fingerprint / Veralten (33) und Modell 3 (35)
// ---------------------------------------------------------------------------

mod database {
    use super::super::calendar::MonthContext;
    use super::super::catalog::PLANNING_MODEL_LEGACY;
    use super::super::repository::*;
    use super::*;
    use crate::database::create_schema;
    use crate::migrations::run_migrations;
    use rusqlite::{params, Connection};
    use sha2::{Digest, Sha256};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn database(name: &str) -> Connection {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "dienstplan-target-{name}-{}-{nanos}",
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
                     VALUES (?1, 'Test', ?1, 1, 'Alle Dienste', 20)",
                    params![format!("e{n}")],
                )
                .unwrap();
        }
        connection
    }

    /// Fingerprint von Modell 2 nach der Regel vor Schritt 8 (ohne Sollregel).
    fn fingerprint_before_step8(connection: &Connection, context: &MonthContext) -> String {
        let mut hasher = Sha256::new();
        hasher.update(fingerprint(connection, context).unwrap().as_bytes());
        let mut statement = connection
            .prepare(
                "SELECT 'B', employee_id || '|' || position_id || '|' || allowed FROM employee_position_permissions \
                 UNION ALL \
                 SELECT 'M', id || '|' || active || '|' || weekly_hours || '|' || exclude_from_auto_planning FROM employees \
                 ORDER BY 1, 2",
            )
            .unwrap();
        let rows: Vec<(String, String)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for (kind, value) in rows {
            hasher.update(kind.as_bytes());
            hasher.update(value.as_bytes());
            hasher.update([0x1e]);
        }
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Fingerprint von Modell 2 mit einer **wählbaren** Sollregel-Kennung
    /// (gleicher Aufbau wie `fingerprint_for_model`).
    fn fingerprint_with_rule(
        connection: &Connection,
        context: &MonthContext,
        rule: &str,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(fingerprint(connection, context).unwrap().as_bytes());
        hasher.update(rule.as_bytes());
        hasher.update([0x1e]);
        let mut statement = connection
            .prepare(
                "SELECT 'B', employee_id || '|' || position_id || '|' || allowed FROM employee_position_permissions \
                 UNION ALL \
                 SELECT 'M', id || '|' || active || '|' || weekly_hours || '|' || exclude_from_auto_planning FROM employees \
                 ORDER BY 1, 2",
            )
            .unwrap();
        let rows: Vec<(String, String)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for (kind, value) in rows {
            hasher.update(kind.as_bytes());
            hasher.update(value.as_bytes());
            hasher.update([0x1e]);
        }
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn insert_draft(connection: &Connection, id: &str, fingerprint: &str) {
        connection
            .execute(
                "INSERT INTO schedule_drafts (id, plan_year, plan_month, generator_version, seed, config_json, \
                 base_fingerprint, planning_model) VALUES (?1, 2026, 12, 'test', 1, ?2, ?3, 2)",
                params![id, serde_json::to_string(&PlannerConfig::default()).unwrap(), fingerprint],
            )
            .unwrap();
    }

    #[test]
    fn drafts_from_the_old_target_rule_become_stale() {
        let mut connection = database("stale");
        let context = MonthContext::new(2026, 12).unwrap();
        let current =
            fingerprint_for_model(&connection, &context, PLANNING_MODEL_POSITIONS).unwrap();
        let old = fingerprint_before_step8(&connection, &context);
        assert_ne!(current, old, "Sollregel ist Teil des Fingerprints");

        insert_draft(&connection, "alt", &old);
        insert_draft(&connection, "neu", &current);
        let stale = get_draft(&connection, "alt").unwrap();
        assert!(
            stale.draft.is_stale,
            "alter Entwurf muss neu geprüft werden"
        );
        assert!(!get_draft(&connection, "neu").unwrap().draft.is_stale);
        // Übernahme eines veralteten Entwurfs wird verweigert – sowohl nach
        // dem Laden (bereits markiert) als auch direkt (Fingerprint-Vergleich).
        assert_eq!(
            apply_draft(&mut connection, "alt", true).unwrap().outcome,
            ApplyOutcome::Stale
        );
        insert_draft(&connection, "alt2", &old);
        assert_eq!(
            apply_draft(&mut connection, "alt2", true).unwrap().outcome,
            ApplyOutcome::BaseChanged
        );
        assert!(get_draft(&connection, "alt2").unwrap().draft.is_stale);
        // Neu geprüfter Entwurf zeigt 176 h.
        let report = get_draft(&connection, "neu")
            .unwrap()
            .report
            .position
            .unwrap();
        assert!(report
            .employees
            .iter()
            .all(|s| s.target.monthly_target_h == 176.0));
    }

    #[test]
    fn transitional_model_keeps_weekly_hours_target_and_fingerprint() {
        let connection = database("model3");
        let context = MonthContext::new(2026, 12).unwrap();
        // Modell 3 (und 1): Fingerprint unverändert ohne Sollregel.
        assert_eq!(
            fingerprint_for_model(&connection, &context, PLANNING_MODEL_TRANSITIONAL).unwrap(),
            fingerprint(&connection, &context).unwrap()
        );
        // Modell 3: Soll weiterhin Wochenstunden / 5 × Werktage (20 h → 92 h).
        let employee = load_employees(&connection)
            .unwrap()
            .into_iter()
            .find(|e| e.id == "e1")
            .unwrap();
        let target = compute_target(&employee, &context, &[], &PlannerConfig::default());
        assert_eq!(target.monthly_target_h, 92.0);
    }

    #[test]
    fn the_model_2_fingerprint_contains_the_duty_target_rule() {
        let connection = database("rule-in-fingerprint");
        let context = MonthContext::new(2026, 12).unwrap();
        let current =
            fingerprint_for_model(&connection, &context, PLANNING_MODEL_POSITIONS).unwrap();
        assert_eq!(
            current,
            fingerprint_with_rule(&connection, &context, POSITION_TARGET_RULE),
            "die aktuelle Regelkennung fließt in den Fingerprint ein"
        );
        assert_ne!(
            current,
            fingerprint_with_rule(&connection, &context, "soll-176h-aktiv-v1"),
            "die frühere 176-h-Kennung ergibt einen anderen Fingerprint"
        );
        assert_ne!(
            current,
            fingerprint_with_rule(&connection, &context, "andere-regel"),
            "jede andere Kennung ergibt einen anderen Fingerprint"
        );
    }

    #[test]
    fn open_model_2_drafts_from_the_176h_rule_become_stale_and_can_be_revalidated() {
        let mut connection = database("rule-stale");
        let context = MonthContext::new(2026, 12).unwrap();
        let current =
            fingerprint_for_model(&connection, &context, PLANNING_MODEL_POSITIONS).unwrap();
        let old_rule = fingerprint_with_rule(&connection, &context, "soll-176h-aktiv-v1");
        insert_draft(&connection, "alt", &old_rule);
        insert_draft(&connection, "neu", &current);

        assert!(
            get_draft(&connection, "alt").unwrap().draft.is_stale,
            "offener Entwurf mit alter Regel ist veraltet"
        );
        assert!(!get_draft(&connection, "neu").unwrap().draft.is_stale);
        assert_eq!(
            apply_draft(&mut connection, "alt", true).unwrap().outcome,
            ApplyOutcome::Stale,
            "veraltet: keine Übernahme"
        );
        // „Neu prüfen“ setzt den Basisstand neu; der Entwurf ist danach nicht mehr veraltet.
        revalidate_draft(&mut connection, "alt").unwrap();
        assert!(!get_draft(&connection, "alt").unwrap().draft.is_stale);
    }

    #[test]
    fn models_1_and_3_fingerprints_do_not_depend_on_the_duty_target_rule() {
        let connection = database("rule-model3");
        for (year, month) in [(2026, 12), (2027, 2), (2028, 2), (2027, 4)] {
            let context = MonthContext::new(year, month).unwrap();
            let plain = fingerprint(&connection, &context).unwrap();
            for model in [PLANNING_MODEL_LEGACY, PLANNING_MODEL_TRANSITIONAL] {
                assert_eq!(
                    fingerprint_for_model(&connection, &context, model).unwrap(),
                    plain,
                    "Modell {model}, {year}-{month}"
                );
            }
            assert_ne!(
                fingerprint_for_model(&connection, &context, PLANNING_MODEL_POSITIONS).unwrap(),
                plain,
                "Modell 2 enthält zusätzlich die Regelkennung"
            );
        }
    }
}
