//! Tests des positionsbasierten Generators (Modell 2).
//! Jeder erzeugte Plan wird durch die unabhängige Validierung bestätigt.

use super::catalog::{PlanningCatalog, Position, PositionPermission, ShiftDefinition, Workdays};
use super::model::{allowed_shifts, IndividualPermissions, PlanEmployee, Wish, WishPriority};
use super::position_generator::*;
use super::position_validate::*;
use super::validate::PlanStatus;
use chrono::{Datelike, NaiveDate, Weekday};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

// ---------------------------------------------------------------------------
// Testdaten (erfunden; Aufbau wie die Ausgangskonfiguration)
// ---------------------------------------------------------------------------

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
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

fn position(id: &str, shift_id: &str, sort: i64) -> Position {
    Position {
        id: id.into(),
        code: id.to_uppercase(),
        name: String::new(),
        shift_id: shift_id.into(),
        color: None,
        demand: 1,
        active: true,
        sort_order: sort,
    }
}

/// Früh (3), Spät (3), Nacht (2, Nachtregeln), Tagesposition Mo–Fr (1).
fn catalog() -> PlanningCatalog {
    PlanningCatalog {
        shifts: vec![
            shift("sf", 360, 840, Workdays::ALL, false),
            shift("ss", 840, 1320, Workdays::ALL, false),
            shift("sn", 1320, 360, Workdays::ALL, true),
            shift("sw", 480, 960, Workdays::MONDAY_TO_FRIDAY, false),
        ],
        positions: vec![
            position("f1", "sf", 1),
            position("f2", "sf", 2),
            position("f3", "sf", 3),
            position("s1", "ss", 1),
            position("s2", "ss", 2),
            position("s3", "ss", 3),
            position("n1", "sn", 1),
            position("n2", "sn", 2),
            position("w1", "sw", 1),
        ],
    }
}

fn employee(id: &str) -> PlanEmployee {
    PlanEmployee {
        id: id.into(),
        display_name: format!("Test {id}"),
        active: true,
        weekly_hours: 40.0,
        contract_type: "Vollzeit".into(),
        shift_profile: "Alle Dienste".into(),
        allowed: allowed_shifts("Alle Dienste", IndividualPermissions::default()),
        excluded: false,
        exclusion_note: String::new(),
    }
}

/// `count` Mitarbeiter, jeder für alle Positionen freigegeben.
fn input_with(catalog: PlanningCatalog, count: usize) -> PositionPlanningInput {
    let employees: Vec<PlanEmployee> = (1..=count).map(|n| employee(&format!("e{n:02}"))).collect();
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
        year: 2026,
        month: 12,
        employees,
        catalog,
        permissions,
        fixed: Vec::new(),
        wishes: Vec::new(),
        rules: PositionRules::default(),
        holidays: Vec::new(),
        settings: Default::default(),
    }
}

fn search(seed: u64) -> PositionSearchConfig {
    PositionSearchConfig {
        seed,
        max_iterations: 15_000,
        time_budget_ms: 60_000,
    }
}

/// Generieren + unabhängig validieren.
fn run(input: &PositionPlanningInput, seed: u64) -> (PositionGeneratedPlan, PositionPlanReport) {
    let plan = generate_positions(input, &search(seed), &mut |_| {}).unwrap();
    let report = validate_positions(input, &plan.assignments).unwrap();
    (plan, report)
}

fn assert_no_errors(report: &PositionPlanReport) {
    let errors: Vec<_> = report
        .conflicts
        .iter()
        .filter(|c| c.severity == super::model::Severity::Error)
        .map(|c| format!("{:?}: {}", c.code, c.message))
        .collect();
    assert!(errors.is_empty(), "Validierungsfehler: {errors:#?}");
}

fn is_weekend(date: NaiveDate) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

// ---------------------------------------------------------------------------
// Besetzung
// ---------------------------------------------------------------------------

#[test]
fn full_coverage_with_sufficient_permissions() {
    let input = input_with(catalog(), 16);
    let (plan, report) = run(&input, 1);
    assert_no_errors(&report);
    assert_eq!(
        report.status,
        PlanStatus::Complete,
        "{:?}",
        plan.unfilled.iter().take(5).collect::<Vec<_>>()
    );
    // Dezember 2026: 8 Positionen × 31 Tage + Tagesposition an 23 Werktagen.
    assert_eq!(report.summary.required_slots, 8 * 31 + 23);
    assert_eq!(report.summary.filled_slots, report.summary.required_slots);
    assert!(plan.unfilled.is_empty());

    // Keine doppelten Tagesdienste.
    let mut seen = BTreeSet::new();
    for assignment in &plan.assignments {
        assert!(
            seen.insert((assignment.employee_id.clone(), assignment.date)),
            "doppelt: {assignment:?}"
        );
    }
    // Tagesposition nur Mo–Fr.
    assert!(plan
        .assignments
        .iter()
        .filter(|a| a.position_id == "w1")
        .all(|a| !is_weekend(a.date)));
}

#[test]
fn missing_permission_leaves_position_open_with_reason() {
    let mut input = input_with(catalog(), 16);
    input.permissions.retain(|p| p.position_id != "w1");
    let (plan, report) = run(&input, 2);
    assert_no_errors(&report);
    assert_eq!(report.status, PlanStatus::Incomplete);
    assert!(plan.assignments.iter().all(|a| a.position_id != "w1"));
    let open: Vec<_> = plan
        .unfilled
        .iter()
        .filter(|slot| slot.position_id == "w1")
        .collect();
    assert_eq!(open.len(), 23, "alle Werktage offen");
    assert!(
        open.iter()
            .all(|slot| slot.message.contains("keine Berechtigung")),
        "{}",
        open[0].message
    );
    assert_eq!(report.summary.open_slots, 23);
}

#[test]
fn only_explicitly_permitted_positions_are_assigned() {
    let mut input = input_with(catalog(), 16);
    // e01 darf nur f1, e02 nur Nacht.
    input
        .permissions
        .retain(|p| p.employee_id != "e01" || p.position_id == "f1");
    input
        .permissions
        .retain(|p| p.employee_id != "e02" || p.position_id.starts_with('n'));
    let (plan, report) = run(&input, 3);
    assert_no_errors(&report);
    assert!(plan
        .assignments
        .iter()
        .filter(|a| a.employee_id == "e01")
        .all(|a| a.position_id == "f1"));
    assert!(plan
        .assignments
        .iter()
        .filter(|a| a.employee_id == "e02")
        .all(|a| a.position_id.starts_with('n')));
}

#[test]
fn inactive_positions_shifts_and_employees_are_not_planned() {
    let mut catalog = catalog();
    catalog.positions[2].active = false; // f3
    catalog.shifts[3].active = false; // Tagesposition
    let mut input = input_with(catalog, 16);
    input.employees[0].active = false;
    input.employees[1].excluded = true;
    input.employees[2].weekly_hours = 0.0;
    let (plan, report) = run(&input, 4);
    assert_no_errors(&report);
    assert!(plan
        .assignments
        .iter()
        .all(|a| a.position_id != "f3" && a.position_id != "w1"));
    assert!(plan
        .assignments
        .iter()
        .all(|a| !["e01", "e02", "e03"].contains(&a.employee_id.as_str())));
    assert_eq!(report.summary.required_slots, 7 * 31);
}

#[test]
fn shift_workdays_are_respected() {
    let mut catalog = catalog();
    catalog.shifts[1].workdays = Workdays::of(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]);
    let input = input_with(catalog, 16);
    let (plan, report) = run(&input, 5);
    assert_no_errors(&report);
    for assignment in plan
        .assignments
        .iter()
        .filter(|a| a.position_id.starts_with('s'))
    {
        assert!(
            matches!(
                assignment.date.weekday(),
                Weekday::Mon | Weekday::Wed | Weekday::Fri
            ),
            "{assignment:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Harte Regeln (durch unabhängige Validierung bestätigt)
// ---------------------------------------------------------------------------

#[test]
fn several_seeds_never_violate_rules() {
    for seed in 10..14 {
        let (_, report) = run(&input_with(catalog(), 15), seed);
        assert_no_errors(&report);
        assert_ne!(report.status, PlanStatus::Invalid, "Seed {seed}");
    }
}

#[test]
fn tight_staffing_stays_rule_compliant_and_reports_gaps() {
    // Zu wenige Mitarbeiter: Regeln dürfen nicht verletzt werden, Lücken bleiben offen.
    let (plan, report) = run(&input_with(catalog(), 8), 6);
    assert_no_errors(&report);
    assert_eq!(report.status, PlanStatus::Incomplete);
    assert!(!plan.unfilled.is_empty());
    assert!(plan.unfilled.iter().all(|slot| !slot.message.is_empty()));
}

#[test]
fn rest_nights_and_midnight_with_custom_shift_lengths() {
    // 12-h-Nacht (19–07, Nachtregeln) und 12-h-Tag (07–19).
    let catalog = PlanningCatalog {
        shifts: vec![
            shift("t", 420, 1140, Workdays::ALL, false),
            shift("n", 1140, 420, Workdays::ALL, true),
        ],
        positions: vec![
            position("t1", "t", 1),
            position("t2", "t", 2),
            position("n1", "n", 1),
            position("n2", "n", 2),
        ],
    };
    let input = input_with(catalog, 12);
    let (plan, report) = run(&input, 7);
    assert_no_errors(&report);
    // Stunden mit tatsächlicher Dauer (12 h).
    let hours: f64 = report.employees.iter().map(|s| s.draft_hours).sum();
    assert_eq!(hours, plan.assignments.len() as f64 * 12.0);
    // Obergrenze (Soll 184 h + 8 h) wird mit 12-h-Diensten eingehalten.
    assert!(report
        .employees
        .iter()
        .all(|s| s.total_hours <= s.target.max_total_h + 1e-9));
}

#[test]
fn fixed_entries_from_previous_month_are_respected() {
    let mut input = input_with(catalog(), 16);
    let night = PositionEntryKind::Work {
        position_id: Some("n1".into()),
        code: "N1".into(),
        start_min: 1320,
        duration_min: 480,
        night_rules: true,
    };
    // Nachtblock 29./30.11. → 01.12. und 02.12. frei (oder Fortsetzung bis max. 3 Nächte).
    for day in [29, 30] {
        input.fixed.push(PositionFixedEntry {
            employee_id: "e01".into(),
            date: NaiveDate::from_ymd_opt(2026, 11, day).unwrap(),
            kind: night.clone(),
            auto_from_wish: false,
        });
    }
    let (plan, report) = run(&input, 8);
    assert_no_errors(&report);
    let e01: Vec<_> = plan
        .assignments
        .iter()
        .filter(|a| a.employee_id == "e01" && a.date <= d(2))
        .collect();
    assert!(
        e01.iter()
            .all(|a| a.date == d(1) && a.position_id.starts_with('n')),
        "nur Fortsetzung des Nachtblocks erlaubt: {e01:?}"
    );
}

// ---------------------------------------------------------------------------
// Feste Dienste, Abwesenheiten, Wünsche
// ---------------------------------------------------------------------------

#[test]
fn fixed_duties_absences_and_wishes_are_respected() {
    let mut input = input_with(catalog(), 16);
    let fixed = |employee: &str, day: u32, kind: PositionEntryKind| PositionFixedEntry {
        employee_id: employee.into(),
        date: d(day),
        kind,
        auto_from_wish: false,
    };
    input.fixed = vec![
        fixed(
            "e01",
            7,
            PositionEntryKind::Work {
                position_id: Some("f1".into()),
                code: "F1".into(),
                start_min: 360,
                duration_min: 480,
                night_rules: false,
            },
        ),
        fixed("e02", 7, PositionEntryKind::Vacation),
        fixed("e03", 8, PositionEntryKind::Sick),
        fixed("e04", 9, PositionEntryKind::Free),
    ];
    let wish = |id: &str, employee: &str, day: u32, priority| Wish {
        id: id.into(),
        employee_id: employee.into(),
        date: d(day),
        priority,
    };
    input.wishes = vec![
        wish("w1", "e05", 10, WishPriority::Fest),
        wish("w2", "e06", 11, WishPriority::Wichtig),
        wish("w3", "e07", 12, WishPriority::Normal),
        wish("w4", "e08", 13, WishPriority::Normal),
    ];
    let (plan, report) = run(&input, 9);
    assert_no_errors(&report);
    for entry in &input.fixed {
        assert!(
            !plan
                .assignments
                .iter()
                .any(|a| a.employee_id == entry.employee_id && a.date == entry.date),
            "fixierter Eintrag überplant: {entry:?}"
        );
    }
    // Fixierter Positionsdienst zählt: f1 am 07.12. nicht zusätzlich vergeben.
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.date == d(7) && a.position_id == "f1"));
    assert!(
        report.wishes.iter().all(|w| w.fulfilled),
        "{:?}",
        report.wishes
    );
    let e02 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e02")
        .unwrap();
    assert_eq!(e02.target.absence_credit_h, 8.0);
}

#[test]
fn legacy_entries_are_visible_but_not_counted() {
    let mut input = input_with(catalog(), 16);
    input.fixed.push(PositionFixedEntry {
        employee_id: "e01".into(),
        date: d(7),
        kind: PositionEntryKind::Work {
            position_id: None,
            code: "Früh".into(),
            start_min: 360,
            duration_min: 480,
            night_rules: false,
        },
        auto_from_wish: false,
    });
    let (plan, report) = run(&input, 10);
    assert_no_errors(&report);
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.employee_id == "e01" && a.date == d(7)));
    // Alle drei Frühpositionen werden trotzdem besetzt (Altdienst zählt nicht).
    let early = plan
        .assignments
        .iter()
        .filter(|a| a.date == d(7) && a.position_id.starts_with('f'))
        .count();
    assert_eq!(early, 3);
    assert!(report
        .conflicts
        .iter()
        .any(|c| c.code == super::model::ConflictCode::LegacyEntryWithoutPosition));
}

// ---------------------------------------------------------------------------
// Verteilung, Determinismus, Laufzeit
// ---------------------------------------------------------------------------

#[test]
fn positions_and_duties_are_distributed_evenly() {
    let input = input_with(catalog(), 16);
    let (plan, report) = run(&input, 11);
    assert_no_errors(&report);
    let mut per_employee: BTreeMap<&str, BTreeMap<&str, u32>> = BTreeMap::new();
    for assignment in &plan.assignments {
        *per_employee
            .entry(&assignment.employee_id)
            .or_default()
            .entry(&assignment.position_id)
            .or_default() += 1;
    }
    // Dienste je Mitarbeiter: Spannweite höchstens 2.
    let totals: Vec<u32> = per_employee
        .values()
        .map(|counts| counts.values().sum())
        .collect();
    let (min, max) = (totals.iter().min().unwrap(), totals.iter().max().unwrap());
    assert!(max - min <= 2, "Dienste je Mitarbeiter {min}..{max}");
    // Keine Position dominiert: höchstens 40 % der Dienste eines Mitarbeiters auf einer Position.
    for (employee, counts) in &per_employee {
        let total: u32 = counts.values().sum();
        let top = counts.values().max().unwrap();
        assert!(
            *top as f64 <= total as f64 * 0.4 + 1.0,
            "{employee}: {counts:?}"
        );
    }
    // Nächte gleichmäßig: Spannweite höchstens 3.
    let nights: Vec<u32> = per_employee
        .values()
        .map(|counts| {
            counts
                .iter()
                .filter(|(p, _)| p.starts_with('n'))
                .map(|(_, c)| c)
                .sum()
        })
        .collect();
    let (min, max) = (nights.iter().min().unwrap(), nights.iter().max().unwrap());
    assert!(max - min <= 3, "Nächte je Mitarbeiter {min}..{max}");
}

#[test]
fn generation_is_deterministic() {
    let input = input_with(catalog(), 16);
    let first = generate_positions(&input, &search(42), &mut |_| {}).unwrap();
    let second = generate_positions(&input, &search(42), &mut |_| {}).unwrap();
    assert_eq!(first.assignments, second.assignments);
}

#[test]
fn performance_full_month_all_positions() {
    let input = input_with(catalog(), 16);
    let started = Instant::now();
    let plan = generate_positions(
        &input,
        &PositionSearchConfig {
            seed: 3,
            ..PositionSearchConfig::default()
        },
        &mut |_| {},
    )
    .unwrap();
    let elapsed = started.elapsed();
    let report = validate_positions(&input, &plan.assignments).unwrap();
    assert_no_errors(&report);
    eprintln!(
        "Laufzeit Modell 2 (16 MA × 9 Positionen × 31 Tage, {} Iterationen): {elapsed:?}",
        plan.iterations
    );
    assert!(elapsed.as_secs() < 60, "zu langsam: {elapsed:?}");
}

#[test]
fn weekday_helper() {
    assert_eq!(weekday_of(d(5)), Weekday::Sat);
}
