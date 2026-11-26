//! Tests der ausgewogenen Dienstverteilung (Phase 7 / Schritt 1).
//!
//! Alle Läufe sind deterministisch (feste Seeds). Die Tests prüfen Verhalten
//! und Kennzahlen, keine einzelnen Dienstpläne. Nur erfundene Daten.

use super::balance_fixtures::*;
use super::distribution::{build_distribution, EmployeeDistribution, Model};
use super::position_balance::*;
use super::position_generator::*;
use super::position_validate::*;
use chrono::{Datelike, NaiveDate, Weekday};
use std::collections::{BTreeMap, BTreeSet};

/// Weniger Iterationen als in der Produktion (30 000), damit die Tests im
/// Debug-Build zügig laufen; Vorher und Nachher erhalten immer dasselbe Budget.
const TEST_ITERATIONS: u32 = 8_000;

fn search(seed: u64) -> PositionSearchConfig {
    PositionSearchConfig {
        seed,
        max_iterations: TEST_ITERATIONS,
        time_budget_ms: 60_000,
    }
}

fn run_with(
    input: &PositionPlanningInput,
    seed: u64,
    scoring: &Scoring,
) -> (PositionGeneratedPlan, Metrics) {
    let plan = generate_positions_with(input, &search(seed), scoring, &mut |_| {}).unwrap();
    let m = metrics(input, &plan);
    (plan, m)
}

fn run(input: &PositionPlanningInput, seed: u64) -> (PositionGeneratedPlan, Metrics) {
    run_with(input, seed, &Scoring::default())
}

fn weights(f: impl FnOnce(&mut ScoreWeights)) -> Scoring {
    let mut scoring = Scoring::default();
    f(&mut scoring.weights);
    scoring
}

fn error_messages(m: &Metrics) -> Vec<String> {
    m.report
        .conflicts
        .iter()
        .filter(|c| c.severity == super::model::Severity::Error)
        .map(|c| c.message.clone())
        .collect()
}

/// Grundlegende Korrektheit: keine harten Fehler, nur berechtigte Mitarbeiter,
/// höchstens ein Dienst je Mitarbeiter und Tag, kein Bedarf überschritten.
fn assert_sound(input: &PositionPlanningInput, m: &Metrics, plan: &PositionGeneratedPlan) {
    assert_eq!(
        m.errors,
        0,
        "harte Regelverletzungen: {:?}",
        error_messages(m)
    );
    let mut days = BTreeSet::new();
    for a in &plan.assignments {
        assert!(
            input.permissions.iter().any(|p| p.allowed
                && p.employee_id == a.employee_id
                && p.position_id == a.position_id),
            "{} ohne Berechtigung für {}",
            a.employee_id,
            a.position_id
        );
        assert!(
            days.insert((a.employee_id.clone(), a.date)),
            "zwei Dienste am selben Tag"
        );
    }
    assert!(m.report.coverage.iter().all(|c| c.assigned <= c.required));
}

fn demand_total(input: &PositionPlanningInput) -> usize {
    let context = super::calendar::MonthContext::new(input.year, input.month).unwrap();
    context
        .month_dates()
        .iter()
        .map(|day| input.catalog.daily_demand(*day) as usize)
        .sum()
}

fn row<'a>(m: &'a Metrics, id: &str) -> &'a EmployeeDistribution {
    m.distribution
        .employees
        .iter()
        .find(|e| e.employee_id == id)
        .unwrap()
}

fn position_count(row: &EmployeeDistribution, code: &str) -> u32 {
    row.positions.iter().find(|p| p.code == code).unwrap().count
}

fn weekdays_of_december(count: usize) -> Vec<NaiveDate> {
    (1..=31)
        .map(d)
        .filter(|day| !matches!(day.weekday(), Weekday::Sat | Weekday::Sun))
        .take(count)
        .collect()
}

// ---------------------------------------------------------------------------
// Stundenverteilung (1–7)
// ---------------------------------------------------------------------------

#[test]
fn hours_fewer_hours_are_preferred_under_comparable_conditions() {
    // e01 hat 10 Urlaubstage (80 h Gutschrift): Er soll entsprechend weniger
    // Dienste bekommen, die Gesamtstunden aller bleiben nah beieinander.
    let mut input = uniform16();
    for day in weekdays_of_december(10) {
        input
            .fixed
            .push(fixed("e01", day, PositionEntryKind::Vacation));
    }
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    let own = row(&m, "e01");
    let others: Vec<f64> = m
        .distribution
        .employees
        .iter()
        .filter(|e| e.employee_id != "e01")
        .map(|e| e.shifts as f64)
        .collect();
    let mean_others = others.iter().sum::<f64>() / others.len() as f64;
    assert!(
        (own.shifts as f64) < mean_others - 5.0,
        "e01 {} Dienste, Übrige im Mittel {mean_others:.1}",
        own.shifts
    );
    assert!(
        m.distribution.summary.hours.range <= 16.0,
        "Gesamtstunden-Spreizung {} h",
        m.distribution.summary.hours.range
    );
}

#[test]
fn hours_employee_at_target_is_not_burdened_unnecessarily() {
    // e01 hat durch feste Dienste bereits 176 h; alle anderen haben Kapazität.
    let mut input = uniform16();
    for day in weekdays_of_december(22) {
        input
            .fixed
            .push(fixed("e01", day, work("f1", "F1", 360, 480, false)));
    }
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    assert_eq!(row(&m, "e01").total_hours, 176.0);
    let added = plan
        .assignments
        .iter()
        .filter(|a| a.employee_id == "e01")
        .count();
    assert_eq!(
        added, 0,
        "e01 wurde trotz erreichtem Ziel zusätzlich belastet"
    );
}

#[test]
fn hours_vacation_and_sickness_credit_is_part_of_the_comparison() {
    let mut input = uniform16();
    for day in [d(1), d(2)] {
        input
            .fixed
            .push(fixed("e02", day, PositionEntryKind::Vacation));
    }
    input
        .fixed
        .push(fixed("e02", d(3), PositionEntryKind::Sick));
    let (plan, m) = run(&input, 2);
    assert_sound(&input, &m, &plan);
    let r = row(&m, "e02");
    // Gesamt = gearbeitet + 3 × 8 h Gutschrift.
    assert_eq!(r.total_hours, r.shifts as f64 * 8.0 + 24.0);
    assert!(r.in_hours_group);
    assert!(r.total_hours <= 184.0);
}

#[test]
fn hours_fixed_duties_count_towards_the_total() {
    let mut input = uniform16();
    for day in weekdays_of_december(8) {
        input
            .fixed
            .push(fixed("e03", day, work("s1", "S1", 840, 480, false)));
    }
    let (plan, m) = run(&input, 3);
    assert_sound(&input, &m, &plan);
    let r = row(&m, "e03");
    assert!(r.shifts >= 8, "feste Dienste zählen zur Dienstzahl");
    let mean = m.distribution.summary.hours.mean;
    assert!(
        (r.total_hours - mean).abs() <= 16.0,
        "e03 {} h, Mittel {mean:.0} h",
        r.total_hours
    );
}

#[test]
fn hours_shortfall_is_shown_as_underdeficit() {
    // 271 Dienste × 8 h bei 16 Mitarbeitern: alle unter 176 h.
    let input = uniform16();
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    for r in &m.distribution.employees {
        assert_eq!(r.difference_h, r.total_hours - 176.0);
        assert!(r.difference_h < 0.0);
    }
    assert!(m
        .report
        .employees
        .iter()
        .all(|s| s.target_status == "Unterdeckung"));
    assert_eq!(m.status, super::validate::PlanStatus::Complete);
}

#[test]
fn hours_excess_is_shown_as_overshoot() {
    let mut input = uniform16();
    for day in weekdays_of_december(23) {
        input
            .fixed
            .push(fixed("e04", day, work("f2", "F2", 360, 480, false)));
    }
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    let r = row(&m, "e04");
    assert_eq!((r.total_hours, r.difference_h), (184.0, 8.0));
    let stats = m
        .report
        .employees
        .iter()
        .find(|s| s.employee_id == "e04")
        .unwrap();
    assert_eq!(stats.target_status, "Überschreitung");
}

#[test]
fn hours_no_artificial_duties_are_created() {
    let input = uniform16();
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    assert_eq!(
        plan.assignments.len(),
        demand_total(&input),
        "genau der Bedarf"
    );
    // Bei zu wenig Personal bleiben Positionen offen, statt dass der Bedarf
    // überschritten oder die Obergrenze verletzt wird.
    let mut small = input.clone();
    small.employees.truncate(5);
    small
        .permissions
        .retain(|p| ["e01", "e02", "e03", "e04", "e05"].contains(&p.employee_id.as_str()));
    let (plan, m) = run(&small, 1);
    assert_sound(&small, &m, &plan);
    assert!(m.open > 0);
    assert!(plan.assignments.len() < demand_total(&small));
    // Phase 7 / Dienstziel-Logik: Es gibt keine harte Stundenobergrenze (184 h) mehr; bei
    // Personalmangel arbeiten die Personen bis zu den unveränderten Zeitregeln (assert_sound).
    assert!(m
        .distribution
        .employees
        .iter()
        .any(|e| e.total_hours > 184.0));
}

// ---------------------------------------------------------------------------
// Nachtverteilung (8–12)
// ---------------------------------------------------------------------------

#[test]
fn nights_are_distributed_evenly() {
    let input = uniform16();
    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        let s = &m.distribution.summary;
        assert_eq!(s.nights.total as usize, 62);
        assert!(s.nights.range <= 2.0, "Nacht-Spreizung {}", s.nights.range);
        assert!(m.nights_cost <= 0.4, "Nachtkosten {}", m.nights_cost);
    }
}

#[test]
fn nights_employees_without_night_permission_are_not_compared() {
    let input = team14();
    let model = Model::new(&input).unwrap();
    let pools = model.pools();
    let night_members: Vec<&str> = (0..model.employees.len())
        .filter(|&e| pools.night[e])
        .map(|e| model.employees[e].id.as_str())
        .collect();
    assert_eq!(
        night_members,
        vec!["e01", "e02", "e05", "e09", "e12", "e13"]
    );
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    assert_eq!(m.distribution.summary.nights.members, 6);
    for id in ["e03", "e08", "e14"] {
        let r = row(&m, id);
        assert!(!r.in_night_group && r.nights_expected.is_none());
        assert_eq!(r.nights, 0);
    }
    assert!(row(&m, "e02").nights_expected.is_some());
}

#[test]
fn nights_existing_nights_are_taken_into_account() {
    let mut input = uniform16();
    for day in [3, 4, 5, 12, 13, 14] {
        input
            .fixed
            .push(fixed("e01", d(day), work("n1", "N1", 1320, 480, true)));
    }
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    assert_eq!(row(&m, "e01").nights, 6, "feste Nächte, keine zusätzlichen");
    let others: Vec<u32> = m
        .distribution
        .employees
        .iter()
        .filter(|e| e.employee_id != "e01")
        .map(|e| e.nights)
        .collect();
    let mean = others.iter().sum::<u32>() as f64 / others.len() as f64;
    assert!(
        others.iter().all(|&n| (n as f64 - mean).abs() <= 2.0),
        "{others:?}"
    );
}

#[test]
fn nights_block_from_previous_month_is_respected() {
    // Drei Nächte 28.–30.11. → ein Nachtblock; danach zwei freie Tage.
    let mut input = uniform16();
    for day in [28, 29, 30] {
        input.fixed.push(fixed(
            "e01",
            date(2026, 11, day),
            work("n1", "N1", 1320, 480, true),
        ));
    }
    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        for day in [1, 2] {
            assert!(
                !plan
                    .assignments
                    .iter()
                    .any(|a| a.employee_id == "e01" && a.date == d(day)),
                "e01 am {day}.12. trotz Nachtblock im Vormonat"
            );
        }
    }
}

#[test]
fn nights_hard_rules_stay_unchanged() {
    // Nachtlastiges Team mit Vormonatsblock, festen Nächten und Abwesenheiten.
    let input = team14_busy();
    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        let mut nights: BTreeMap<&str, BTreeSet<NaiveDate>> = BTreeMap::new();
        for a in &plan.assignments {
            if a.position_id.starts_with('n') {
                nights
                    .entry(a.employee_id.as_str())
                    .or_default()
                    .insert(a.date);
            }
        }
        for (employee, days) in nights {
            let mut run_len = 0;
            let mut previous: Option<NaiveDate> = None;
            for day in days {
                run_len = if previous.is_some_and(|p| (day - p).num_days() == 1) {
                    run_len + 1
                } else {
                    1
                };
                assert!(run_len <= 3, "{employee}: mehr als drei Nächte am Stück");
                previous = Some(day);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Wochenendverteilung (13–16)
// ---------------------------------------------------------------------------

#[test]
fn weekends_saturdays_are_distributed_evenly() {
    let input = uniform16();
    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        let s = &m.distribution.summary;
        assert_eq!(
            s.saturdays.total as usize,
            4 * 8,
            "vier Samstage × 8 Positionen"
        );
        assert!(
            s.saturdays.range <= 2.0,
            "Samstags-Spreizung {}",
            s.saturdays.range
        );
        assert!(
            m.saturdays_cost <= 0.45,
            "Samstagskosten {}",
            m.saturdays_cost
        );
    }
}

#[test]
fn weekends_sundays_are_distributed_evenly() {
    let input = uniform16();
    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        let s = &m.distribution.summary;
        assert_eq!(s.sundays.total as usize, 4 * 8);
        assert!(
            s.sundays.range <= 2.0,
            "Sonntags-Spreizung {}",
            s.sundays.range
        );
        assert!(m.sundays_cost <= 0.45, "Sonntagskosten {}", m.sundays_cost);
    }
}

#[test]
fn weekends_saturdays_and_sundays_are_counted_separately() {
    let input = uniform16();
    let assignments: Vec<PositionAssignment> = [
        ("e01", 5, "f1"),
        ("e01", 12, "f1"),
        ("e02", 6, "f1"),
        ("e02", 9, "f1"),
    ]
    .iter()
    .map(|(employee, day, position)| PositionAssignment {
        employee_id: (*employee).into(),
        date: d(*day),
        position_id: (*position).into(),
        source: super::model::Source::Manual,
    })
    .collect();
    let report = validate_positions(&input, &assignments).unwrap();
    let distribution = build_distribution(&input, &assignments, &report).unwrap();
    let find = |id: &str| {
        distribution
            .employees
            .iter()
            .find(|e| e.employee_id == id)
            .unwrap()
    };
    assert_eq!((find("e01").saturdays, find("e01").sundays), (2, 0));
    assert_eq!((find("e02").saturdays, find("e02").sundays), (0, 1));
    assert_eq!(find("e02").shifts, 2);
}

#[test]
fn weekends_employees_without_matching_permission_are_not_comparators() {
    let input = team14();
    let model = Model::new(&input).unwrap();
    let pools = model.pools();
    let index = |id: &str| model.employees.iter().position(|e| e.id == id).unwrap();
    // e08 darf nur die Montag–Freitag-Position: kein Wochenendvergleich.
    assert!(!pools.saturday[index("e08")] && !pools.sunday[index("e08")]);
    assert_eq!(pools.fair_saturdays[index("e08")], 0.0);
    assert!(pools.saturday[index("e01")] && pools.sunday[index("e01")]);
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    let r = row(&m, "e08");
    assert!(!r.in_saturday_group && !r.in_sunday_group);
    assert_eq!((r.saturdays, r.sundays), (0, 0));
    assert_eq!(m.distribution.summary.saturdays.members, 13);
}

// ---------------------------------------------------------------------------
// Positionsverteilung (17–20)
// ---------------------------------------------------------------------------

#[test]
fn positions_are_distributed_fairly() {
    let input = uniform16();
    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        for p in &m.distribution.summary.positions {
            assert!(p.max - p.min <= 3, "{}: {}..{}", p.code, p.min, p.max);
        }
        assert!(
            m.positions_cost <= 0.4,
            "Positionskosten {}",
            m.positions_cost
        );
    }
}

#[test]
fn positions_only_permitted_employees_are_considered() {
    let input = team14();
    let model = Model::new(&input).unwrap();
    let pools = model.pools();
    for (p, code) in model.position_codes.iter().enumerate() {
        let expected: BTreeSet<&str> = input
            .permissions
            .iter()
            .filter(|perm| perm.allowed && perm.position_id.eq_ignore_ascii_case(code))
            .map(|perm| perm.employee_id.as_str())
            .collect();
        let actual: BTreeSet<&str> = pools.position_pool[p]
            .iter()
            .map(|&e| model.employees[e].id.as_str())
            .collect();
        assert_eq!(actual, expected, "Pool von {code}");
    }
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    for r in &m.distribution.employees {
        for p in &r.positions {
            assert!(p.permitted || (p.count == 0 && p.expected.is_none()));
        }
    }
}

#[test]
fn positions_new_positions_are_considered_automatically() {
    // Neue Schicht und Position mit beliebigem Kürzel, vier Berechtigte.
    let mut input = uniform16();
    input.catalog.shifts.push(super::catalog::ShiftDefinition {
        id: "sx".into(),
        name: "Sonder".into(),
        color: "#336699".into(),
        start_min: 600,
        end_min: 1080,
        workdays: super::catalog::Workdays::ALL,
        night_rules: false,
        active: true,
        sort_order: 90,
    });
    input.catalog.positions.push(super::catalog::Position {
        id: "x1".into(),
        code: "XY7".into(),
        name: String::new(),
        shift_id: "sx".into(),
        color: None,
        demand: 1,
        active: true,
        sort_order: 1,
    });
    for employee in ["e01", "e02", "e03", "e04"] {
        input.permissions.push(super::catalog::PositionPermission {
            employee_id: employee.into(),
            position_id: "x1".into(),
            allowed: true,
        });
    }
    let (plan, m) = run(&input, 1);
    assert_sound(&input, &m, &plan);
    let spread = m
        .distribution
        .summary
        .positions
        .iter()
        .find(|p| p.code == "XY7")
        .expect("neue Position in der Verteilung");
    assert_eq!((spread.pool, spread.total), (4, 31));
    assert!(
        spread.max - spread.min <= 3,
        "{}..{}",
        spread.min,
        spread.max
    );
    let outside = m
        .distribution
        .employees
        .iter()
        .filter(|e| !["e01", "e02", "e03", "e04"].contains(&e.employee_id.as_str()));
    assert!(outside.clone().all(|e| position_count(e, "XY7") == 0));
    assert_eq!(outside.count(), 12);
}

#[test]
fn positions_permission_groups_are_treated_separately() {
    // „A1“ darf nur e08 (sonst nichts) und e14 (viele Positionen): e08 muss den
    // Hauptteil übernehmen, damit er nicht benachteiligt wird.
    let input = team14();
    let model = Model::new(&input).unwrap();
    let pools = model.pools();
    let a1 = model.position_codes.iter().position(|c| c == "A1").unwrap();
    let e08 = model.employees.iter().position(|e| e.id == "e08").unwrap();
    let e14 = model.employees.iter().position(|e| e.id == "e14").unwrap();
    assert!(pools.fair_position[a1][e08] > 3.0 * pools.fair_position[a1][e14]);
    assert!((pools.fair_position[a1][e08] + pools.fair_position[a1][e14] - 23.0).abs() < 1e-6);

    for seed in [1, 2] {
        let (plan, m) = run(&input, seed);
        assert_sound(&input, &m, &plan);
        let a1_count = position_count(row(&m, "e08"), "A1");
        assert!(a1_count >= 16, "e08 A1 {a1_count}");
        assert!(row(&m, "e08").total_hours >= m.distribution.summary.hours.mean - 32.0);
    }
}

#[test]
fn positions_fair_shares_are_consistent() {
    let model = Model::new(&team14_busy()).unwrap();
    let pools = model.pools();
    for p in 0..model.position_ids.len() {
        let demand: f64 = model.demand[p].iter().map(|&n| n as f64).sum();
        let shares: f64 = (0..model.employees.len())
            .map(|e| pools.fair_position[p][e])
            .sum();
        assert!(
            (shares - demand).abs() < 1e-6,
            "{}: {shares} ≠ {demand}",
            model.position_codes[p]
        );
    }
    let night_demand: f64 = (0..model.position_ids.len())
        .filter(|&p| model.position_night[p])
        .map(|p| model.demand[p].iter().map(|&n| n as f64).sum::<f64>())
        .sum();
    assert!((pools.fair_nights.iter().sum::<f64>() - night_demand).abs() < 1e-6);
    // e07 hat einen Fest-Wunsch am 19.12. (Samstag) → dort nicht verfügbar,
    // der Samstags-Soll liegt unter dem eines voll verfügbaren Kollegen.
    let index = |id: &str| model.employees.iter().position(|e| e.id == id).unwrap();
    assert!(pools.fair_saturdays[index("e07")] < pools.fair_saturdays[index("e06")]);
}

// ---------------------------------------------------------------------------
// Ergonomie (21–23)
// ---------------------------------------------------------------------------

#[test]
fn ergonomics_unnecessary_changes_are_reduced() {
    let input = team14();
    let with = Scoring::default();
    let without = weights(|w| w.ergonomics = 0.0);
    let (mut cost_with, mut cost_without) = (0.0, 0.0);
    for seed in [1, 2] {
        cost_with += run_with(&input, seed, &with).1.ergonomic_cost;
        cost_without += run_with(&input, seed, &without).1.ergonomic_cost;
    }
    assert!(
        cost_with < cost_without * 0.8,
        "Ergonomiekosten mit {cost_with:.0}, ohne {cost_without:.0}"
    );
}

#[test]
fn ergonomics_existing_sequences_are_taken_into_account() {
    // Bestehende Dienstfolge aus dem Vormonat: Spätdienst am 30.11., Frühdienst
    // am 1.12. ist eine Rückwärtsrotation und wird bewertet.
    let input = uniform16();
    let mut with_history = input.clone();
    with_history.fixed.push(fixed(
        "e01",
        date(2026, 11, 30),
        work("s1", "S1", 840, 480, false),
    ));
    let early = vec![PositionAssignment {
        employee_id: "e01".into(),
        date: d(1),
        position_id: "f1".into(),
        source: super::model::Source::Manual,
    }];
    let late = vec![PositionAssignment {
        position_id: "s2".into(),
        ..early[0].clone()
    }];
    let events = |input: &PositionPlanningInput, a: &[PositionAssignment]| {
        let report = validate_positions(input, a).unwrap();
        build_distribution(input, a, &report)
            .unwrap()
            .employees
            .into_iter()
            .find(|e| e.employee_id == "e01")
            .unwrap()
            .events
    };
    let backward = events(&with_history, &early);
    let same_shift = events(&with_history, &late);
    assert_eq!(backward.backward_rotations, 1);
    assert_eq!(backward.shift_changes, 1);
    assert_eq!(
        (same_shift.backward_rotations, same_shift.shift_changes),
        (0, 0)
    );
    assert_eq!(
        same_shift.position_changes, 1,
        "gleiche Schicht, andere Position"
    );
    assert_eq!(events(&input, &early).backward_rotations, 0);
}

#[test]
fn ergonomics_never_violates_a_hard_rule() {
    // Selbst bei extremem Ergonomie- und Fairnessgewicht bleiben alle harten
    // Regeln unverändert eingehalten.
    let input = team14_busy();
    let heavy = Scoring {
        weights: ScoreWeights {
            unit: 50_000.0,
            ergonomics: 50.0,
            ..ScoreWeights::default()
        },
        ..Scoring::default()
    };
    for seed in [1, 2] {
        let (plan, m) = run_with(&input, seed, &heavy);
        assert_sound(&input, &m, &plan);
    }
}

// ---------------------------------------------------------------------------
// Bewertungsfunktion (24–27)
// ---------------------------------------------------------------------------

#[test]
fn scoring_is_deterministic() {
    let input = team14_busy();
    let (first, _) = run(&input, 5);
    let (second, _) = run(&input, 5);
    assert_eq!(first.assignments, second.assignments);
    assert_eq!(first.cost, second.cost);
    assert_eq!(fingerprint(&first), fingerprint(&second));
    let (other, m) = run(&input, 6);
    assert_eq!(m.errors, 0);
    assert_ne!(fingerprint(&first), fingerprint(&other));
}

#[test]
fn scoring_every_dimension_contributes() {
    let pools = Model::new(&uniform16()).unwrap().pools();
    let n = pools.employees;
    let p = pools.positions;
    let equal = || Counts {
        total_h: 136.0,
        nights: 4,
        saturdays: 2,
        sundays: 2,
        holidays: 0,
        positions: vec![2; p],
    };
    let balanced: Vec<Counts> = (0..n).map(|_| equal()).collect();
    let base = dimension_costs(&pools, &balanced);
    let w = ScoreWeights::default();
    let base_total = base.weighted(&pools, &w);

    let mutate = |f: &dyn Fn(&mut Counts)| {
        let mut counts = balanced.clone();
        f(&mut counts[0]);
        let costs = dimension_costs(&pools, &counts);
        (costs, costs.weighted(&pools, &w))
    };
    let (hours, total) = mutate(&|c| c.total_h += 16.0);
    assert!(hours.hours > base.hours && total > base_total);
    let (nights, total) = mutate(&|c| c.nights += 3);
    assert!(nights.nights > base.nights && total > base_total);
    let (sat, total) = mutate(&|c| c.saturdays += 3);
    assert!(sat.saturdays > base.saturdays && total > base_total);
    let (sun, total) = mutate(&|c| c.sundays += 3);
    assert!(sun.sundays > base.sundays && total > base_total);
    let (pos, total) = mutate(&|c| c.positions[0] += 3);
    assert!(pos.positions > base.positions && total > base_total);

    // Jedes Gewicht wirkt nur auf seinen Bereich und die Bereiche addieren sich.
    let mut counts = balanced.clone();
    counts[0].total_h += 16.0;
    counts[0].nights += 3;
    counts[0].saturdays += 3;
    counts[0].positions[0] += 3;
    let worse = dimension_costs(&pools, &counts);
    let only = |hours, nights, weekends, positions| {
        worse.weighted(
            &pools,
            &ScoreWeights {
                hours,
                nights,
                weekends,
                positions,
                ergonomics: 0.0,
                ..w
            },
        )
    };
    let parts = [
        only(1.0, 0.0, 0.0, 0.0),
        only(0.0, 1.0, 0.0, 0.0),
        only(0.0, 0.0, 1.0, 0.0),
        only(0.0, 0.0, 0.0, 1.0),
    ];
    assert!(parts.iter().all(|&part| part > 0.0), "{parts:?}");
    assert!((only(1.0, 1.0, 1.0, 1.0) - parts.iter().sum::<f64>()).abs() < 1e-6);
    assert_eq!(only(0.0, 0.0, 0.0, 0.0), 0.0);
}

#[test]
fn scoring_no_dimension_displaces_the_others() {
    // Jeder Bereich wird einmal allein optimiert. Das ausgewogene Ergebnis liegt
    // in jedem Bereich nahe am besten bekannten Wert; die Einzeloptimierung
    // verschlechtert dagegen andere Bereiche deutlich.
    let zero = ScoreWeights {
        hours: 0.0,
        nights: 0.0,
        weekends: 0.0,
        positions: 0.0,
        ergonomics: 0.0,
        ..ScoreWeights::default()
    };
    let variants: [ScoreWeights; 4] = [
        ScoreWeights { hours: 1.0, ..zero },
        ScoreWeights {
            nights: 1.0,
            ..zero
        },
        ScoreWeights {
            weekends: 1.0,
            ..zero
        },
        ScoreWeights {
            positions: 1.0,
            ..zero
        },
    ];
    let cost = |m: &Metrics| {
        [
            m.hours_cost,
            m.nights_cost,
            (m.saturdays_cost + m.sundays_cost) / 2.0,
            m.positions_cost,
        ]
    };
    let input = uniform16();
    let (_, balanced) = run(&input, 1);
    let balanced_costs = cost(&balanced);
    let mut best = balanced_costs;
    let mut displaced = 0;
    for (k, w) in variants.iter().enumerate() {
        let single = run_with(
            &input,
            1,
            &Scoring {
                weights: *w,
                ..Scoring::default()
            },
        )
        .1;
        let c = cost(&single);
        for i in 0..4 {
            best[i] = best[i].min(c[i]);
            if i != k && c[i] > 3.0 * balanced_costs[i] + 0.3 {
                displaced += 1;
            }
        }
    }
    for i in 0..4 {
        assert!(
            balanced_costs[i] <= 3.0 * best[i] + 0.3,
            "Bereich {i}: ausgewogen {:.3}, bester Einzelwert {:.3}",
            balanced_costs[i],
            best[i]
        );
    }
    assert!(
        displaced >= 3,
        "Einzeloptimierung verdrängte nur {displaced} Bereiche"
    );
}

#[test]
fn scoring_hard_rule_violations_are_excluded_regardless_of_the_score() {
    let input = team14_busy();
    for (hours, unit) in [(1000.0, 1.0e7), (0.001, 1.0)] {
        let scoring = Scoring {
            weights: ScoreWeights {
                unit,
                hours,
                ..ScoreWeights::default()
            },
            ..Scoring::default()
        };
        let (plan, m) = run_with(&input, 1, &scoring);
        // Harte Regeln, Bedarf und Berechtigungen prüft assert_sound; die frühere harte
        // Stundenobergrenze (184 h) gibt es im Profil Balanced nicht mehr (Phase 7).
        assert_sound(&input, &m, &plan);
    }
    // Eine Position ohne jede Berechtigung bleibt offen – auch wenn die
    // Fairness sie gern besetzen würde.
    let mut locked = uniform16();
    locked.permissions.retain(|p| p.position_id != "n1");
    let (plan, m) = run(&locked, 1);
    assert_sound(&locked, &m, &plan);
    assert_eq!(m.open, 31, "n1 bleibt an allen 31 Tagen offen");
}

// ---------------------------------------------------------------------------
// Vorher-Nachher-Vergleich (reproduzierbar, identische Eingaben)
// ---------------------------------------------------------------------------

/// Fingerabdrücke des Verfahrens bis Phase 6 (15 000 Iterationen), vor dem
/// Umbau gemessen. Das erhaltene Profil `Baseline` muss sie exakt
/// reproduzieren – damit ist der Vergleich mit dem tatsächlichen Vorgänger
/// belegt.
#[test]
fn baseline_profile_reproduces_the_previous_results_exactly() {
    let cases: [(&str, PositionPlanningInput, u64, u64); 4] = [
        ("team14", team14(), 1, 0xa432fbb2ad7fb09d),
        ("team14", team14(), 2, 0x3a21df5bf0d5859e),
        ("team14_busy", team14_busy(), 1, 0xc805bd6856d1a8a2),
        ("uniform16", uniform16(), 1, 0x0d0bdbb3aa7e3615),
    ];
    for (name, input, seed, expected) in cases {
        let config = PositionSearchConfig {
            seed,
            max_iterations: 15_000,
            time_budget_ms: 60_000,
        };
        let plan =
            generate_positions_with(&input, &config, &Scoring::baseline(), &mut |_| {}).unwrap();
        assert_eq!(fingerprint(&plan), expected, "{name} Seed {seed}");
    }
}

/// Mittelwerte je Profil: Stunden-, Nacht-, Wochenend-, Positionskosten,
/// Ergonomie, offene Positionen.
fn profile_means(input: &PositionPlanningInput, scoring: &Scoring, seeds: &[u64]) -> [f64; 6] {
    let rows: Vec<Metrics> = seeds
        .iter()
        .map(|&seed| {
            let (plan, m) = run_with(input, seed, scoring);
            assert_sound(input, &m, &plan);
            m
        })
        .collect();
    let avg = |f: &dyn Fn(&Metrics) -> f64| rows.iter().map(f).sum::<f64>() / rows.len() as f64;
    [
        avg(&|m| m.hours_cost),
        avg(&|m| m.nights_cost),
        avg(&|m| (m.saturdays_cost + m.sundays_cost) / 2.0),
        avg(&|m| m.positions_cost),
        avg(&|m| m.ergonomic_cost),
        avg(&|m| m.open as f64),
    ]
}

#[test]
fn comparison_balanced_improves_fairness_without_regressions() {
    let scenarios = [
        ("team14", team14()),
        ("team14_busy", team14_busy()),
        ("uniform16", uniform16()),
    ];
    let seeds = [1u64, 2, 3];
    for (name, input) in scenarios {
        let before = profile_means(&input, &Scoring::baseline(), &seeds);
        let after = profile_means(&input, &Scoring::default(), &seeds);
        println!("{name}: vorher {before:.3?}\n{name}: nachher {after:.3?}");
        assert!(after[5] <= before[5] + 1e-9, "{name}: offene Positionen");
        for (i, label) in ["Stunden", "Nacht", "Wochenende", "Positionen"]
            .iter()
            .enumerate()
        {
            assert!(
                after[i] <= before[i] * 1.15 + 0.05,
                "{name}/{label}: vorher {:.3}, nachher {:.3}",
                before[i],
                after[i]
            );
        }
        assert!(
            (0..4).any(|i| after[i] < before[i] * 0.75 && before[i] - after[i] > 0.1),
            "{name}: keine nachvollziehbare Verbesserung ({before:.3?} → {after:.3?})"
        );
        assert!(
            after[4] <= before[4] * 1.3,
            "{name}: Ergonomie {:.0} → {:.0}",
            before[4],
            after[4]
        );
    }
}

/// Vollständige Tabelle für die Dokumentation (Release-Build):
/// `cargo test --release print_comparison -- --ignored --nocapture`
#[test]
#[ignore]
fn print_comparison() {
    let seeds: Vec<u64> = (1..=12).collect();
    let config = |seed| PositionSearchConfig {
        seed,
        max_iterations: 30_000,
        time_budget_ms: 60_000,
    };
    for (name, input) in [
        ("team14", team14()),
        ("team14_busy", team14_busy()),
        ("uniform16", uniform16()),
    ] {
        for (label, scoring) in [
            ("vorher ", Scoring::baseline()),
            ("nachher", Scoring::default()),
        ] {
            let mut rows = Vec::new();
            let mut ms = 0u128;
            for &seed in &seeds {
                let started = std::time::Instant::now();
                let plan =
                    generate_positions_with(&input, &config(seed), &scoring, &mut |_| {}).unwrap();
                ms += started.elapsed().as_millis();
                rows.push(metrics(&input, &plan));
            }
            let avg =
                |f: &dyn Fn(&Metrics) -> f64| rows.iter().map(f).sum::<f64>() / rows.len() as f64;
            println!(
                "{name:12} {label} offen {:.2} Fehler {:.0} | Spanne h {:.1} N {:.1} Sa {:.1} So {:.1} | Kosten h {:.3} n {:.3} sa {:.3} so {:.3} pos {:.3} | Ergo {:.0} Wechsel {:.0}+{:.0}+{:.0} | {} ms",
                avg(&|m| m.open as f64),
                avg(&|m| m.errors as f64),
                avg(&|m| m.hours_range),
                avg(&|m| m.nights_range),
                avg(&|m| m.saturdays_range),
                avg(&|m| m.sundays_range),
                avg(&|m| m.hours_cost),
                avg(&|m| m.nights_cost),
                avg(&|m| m.saturdays_cost),
                avg(&|m| m.sundays_cost),
                avg(&|m| m.positions_cost),
                avg(&|m| m.ergonomic_cost),
                avg(&|m| m.shift_changes as f64),
                avg(&|m| m.night_day_changes as f64),
                avg(&|m| m.position_changes as f64),
                ms / rows.len() as u128
            );
        }
    }
}

/// Vergleich auf einer **Kopie** der echten Datenbank (nur lesend; die Datei
/// wird zusätzlich in ein temporäres Verzeichnis kopiert):
/// `DIENSTPLAN_TEST_DB=<Kopie> cargo test --release real_data_comparison -- --ignored --nocapture`
#[test]
#[ignore]
fn real_data_comparison() {
    let Some(source) = std::env::var_os("DIENSTPLAN_TEST_DB") else {
        println!("DIENSTPLAN_TEST_DB nicht gesetzt – übersprungen");
        return;
    };
    let dir = std::env::temp_dir().join(format!("dienstplan-real-copy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("copy.db");
    std::fs::copy(&source, &copy).unwrap();
    let connection = rusqlite::Connection::open(&copy).unwrap();
    let months: Vec<(i32, u32)> = std::env::var("DIENSTPLAN_TEST_MONTHS")
        .unwrap_or_else(|_| "2026-12".into())
        .split(',')
        .map(|m| {
            let (y, mo) = m.split_once('-').unwrap();
            (y.parse().unwrap(), mo.parse().unwrap())
        })
        .collect();
    for (year, month) in months {
        let input =
            super::repository::load_position_planning_input(&connection, year, month).unwrap();
        let active = input.employees.iter().filter(|e| e.active).count();
        println!(
            "== {year}-{month:02}: {active} aktive Mitarbeiter, Bedarf {} Dienste",
            demand_total(&input)
        );
        for (label, scoring) in [
            ("vorher ", Scoring::baseline()),
            ("nachher", Scoring::default()),
        ] {
            let mut rows = Vec::new();
            let mut ms = 0u128;
            for seed in 1..=6u64 {
                let config = PositionSearchConfig {
                    seed,
                    ..PositionSearchConfig::default()
                };
                let started = std::time::Instant::now();
                let plan = generate_positions_with(&input, &config, &scoring, &mut |_| {}).unwrap();
                ms += started.elapsed().as_millis();
                rows.push(metrics(&input, &plan));
            }
            let mut wishes: BTreeMap<String, (u32, u32)> = BTreeMap::new();
            for m in &rows {
                for wish in &m.report.wishes {
                    let entry = wishes.entry(format!("{:?}", wish.priority)).or_default();
                    entry.1 += 1;
                    entry.0 += wish.fulfilled as u32;
                }
            }
            println!("{label} Wünsche erfüllt/gesamt: {wishes:?}");
            let avg =
                |f: &dyn Fn(&Metrics) -> f64| rows.iter().map(f).sum::<f64>() / rows.len() as f64;
            println!(
                "{label} offen {:.1} Fehler {:.0} | Spanne h {:.1} N {:.1} Sa {:.1} So {:.1} | Kosten h {:.3} n {:.3} sa {:.3} so {:.3} pos {:.3} | Ergo {:.0} Wechsel {:.0}+{:.0}+{:.0} | {} ms",
                avg(&|m| m.open as f64),
                avg(&|m| m.errors as f64),
                avg(&|m| m.hours_range),
                avg(&|m| m.nights_range),
                avg(&|m| m.saturdays_range),
                avg(&|m| m.sundays_range),
                avg(&|m| m.hours_cost),
                avg(&|m| m.nights_cost),
                avg(&|m| m.saturdays_cost),
                avg(&|m| m.sundays_cost),
                avg(&|m| m.positions_cost),
                avg(&|m| m.ergonomic_cost),
                avg(&|m| m.shift_changes as f64),
                avg(&|m| m.night_day_changes as f64),
                avg(&|m| m.position_changes as f64),
                ms / rows.len() as u128
            );
        }
    }
    drop(connection);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Wunscherfüllung je Profil: `cargo test --release print_wishes -- --ignored --nocapture`
#[test]
#[ignore]
fn print_wishes() {
    for (name, input) in [("team14_busy", team14_busy())] {
        for (label, scoring) in [
            ("vorher ", Scoring::baseline()),
            ("nachher", Scoring::default()),
        ] {
            let mut by_priority: BTreeMap<String, (u32, u32)> = BTreeMap::new();
            for seed in 1..=12u64 {
                let config = PositionSearchConfig {
                    seed,
                    ..PositionSearchConfig::default()
                };
                let plan = generate_positions_with(&input, &config, &scoring, &mut |_| {}).unwrap();
                let m = metrics(&input, &plan);
                for wish in &m.report.wishes {
                    let entry = by_priority
                        .entry(format!("{:?}", wish.priority))
                        .or_default();
                    entry.1 += 1;
                    if wish.fulfilled {
                        entry.0 += 1;
                    }
                }
            }
            println!("{name} {label}: {by_priority:?}");
        }
    }
}

#[test]
fn wishes_are_fulfilled_at_least_as_well_as_before() {
    // Wie in den echten Daten: Ein Nur-Nacht-Mitarbeiter (hoher fairer
    // Nachtanteil) hat mehrere Normal-Wünsche, ein anderer einen wichtigen
    // und einen festen Wunsch. Die neue Bewertung darf keine Wünsche
    // schlechter erfüllen als das bisherige Verfahren.
    let mut input = team14();
    for (id, day, priority) in [
        ("w1", 1, super::model::WishPriority::Normal),
        ("w2", 12, super::model::WishPriority::Normal),
        ("w3", 23, super::model::WishPriority::Normal),
    ] {
        input.wishes.push(super::model::Wish {
            id: id.into(),
            employee_id: "e02".into(),
            date: d(day),
            priority,
        });
    }
    input.wishes.push(super::model::Wish {
        id: "w4".into(),
        employee_id: "e05".into(),
        date: d(8),
        priority: super::model::WishPriority::Wichtig,
    });
    input.wishes.push(super::model::Wish {
        id: "w5".into(),
        employee_id: "e06".into(),
        date: d(9),
        priority: super::model::WishPriority::Fest,
    });
    let fulfilled = |scoring: &Scoring| {
        let mut count = 0;
        for seed in [1, 2, 3] {
            let (plan, m) = run_with(&input, seed, scoring);
            assert_sound(&input, &m, &plan);
            // Fest-Wünsche sind hart und immer erfüllt.
            assert!(m
                .report
                .wishes
                .iter()
                .filter(|w| w.priority == super::model::WishPriority::Fest)
                .all(|w| w.fulfilled));
            count += m.report.wishes.iter().filter(|w| w.fulfilled).count();
        }
        count
    };
    let before = fulfilled(&Scoring::baseline());
    let after = fulfilled(&Scoring::default());
    assert!(
        after >= before,
        "Wünsche erfüllt: vorher {before}, nachher {after}"
    );
}

/// Fingerabdrücke des Balanced-Profils (Regressionsanker für Umbauten an der
/// Ereignisbestimmung): `cargo test balanced_capture -- --ignored --nocapture`
#[test]
#[ignore]
fn balanced_capture() {
    for (name, input) in [
        ("team14", team14()),
        ("team14_busy", team14_busy()),
        ("uniform16", uniform16()),
    ] {
        for seed in [1u64, 2] {
            let (plan, _) = run(&input, seed);
            println!("BAL {name} {seed} {:016x}", fingerprint(&plan));
        }
    }
}
