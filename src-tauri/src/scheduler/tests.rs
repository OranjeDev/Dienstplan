//! Tests des Generators und der unabhängigen Validierung.
//!
//! Grundsatz: Ein Generatortest gilt nur dann als bestanden, wenn die
//! unabhängige Validierung (`validate.rs`) das Ergebnis bestätigt.
//! Alle Daten sind erfunden; es wird keine Datenbank verwendet.

use super::calendar::{weekdays_in_month, MonthContext};
use super::feasibility::check_feasibility;
use super::generator::{diagnose_assignments, generate, GeneratedPlan};
use super::model::*;
use super::targets::compute_target;
use super::validate::{draft, validate, PlanReport, PlanStatus};
use chrono::NaiveDate;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Hilfsfunktionen
// ---------------------------------------------------------------------------

fn d(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn employee(id: &str, profile: &str) -> PlanEmployee {
    employee_with(id, profile, IndividualPermissions::default(), 40.0)
}

fn employee_with(
    id: &str,
    profile: &str,
    individual: IndividualPermissions,
    weekly_hours: f64,
) -> PlanEmployee {
    PlanEmployee {
        id: id.to_string(),
        display_name: format!("Test {id}"),
        active: true,
        weekly_hours,
        contract_type: "Vollzeit".into(),
        shift_profile: profile.into(),
        allowed: allowed_shifts(profile, individual),
        excluded: false,
        exclusion_note: String::new(),
    }
}

fn excluded(id: &str) -> PlanEmployee {
    PlanEmployee {
        excluded: true,
        exclusion_note: "Testgrund".into(),
        ..employee(id, "Alle Dienste")
    }
}

fn team(count: usize, profile: &str) -> Vec<PlanEmployee> {
    (1..=count)
        .map(|n| employee(&format!("e{n:02}"), profile))
        .collect()
}

fn input(year: i32, month: u32, employees: Vec<PlanEmployee>) -> PlanningInput {
    PlanningInput {
        year,
        month,
        employees,
        fixed: Vec::new(),
        wishes: Vec::new(),
        config: PlannerConfig {
            seed: 7,
            max_iterations: 20_000,
            ..PlannerConfig::default()
        },
    }
}

fn fixed(employee_id: &str, date: NaiveDate, label: &str) -> FixedEntry {
    FixedEntry {
        employee_id: employee_id.into(),
        date,
        kind: EntryKind::from_label(label),
        auto_from_wish: false,
    }
}

fn wish(id: &str, employee_id: &str, date: NaiveDate, priority: WishPriority) -> Wish {
    Wish {
        id: id.into(),
        employee_id: employee_id.into(),
        date,
        priority,
    }
}

/// Generieren + unabhängig validieren.
fn run(input: &PlanningInput) -> (GeneratedPlan, PlanReport) {
    let plan = generate(input, &mut |_| {}).expect("Generierung");
    let report = validate(input, &plan.assignments).expect("Validierung");
    (plan, report)
}

fn errors(report: &PlanReport) -> Vec<&Conflict> {
    report
        .conflicts
        .iter()
        .filter(|c| c.severity == Severity::Error)
        .collect()
}

fn has_code(report: &PlanReport, code: ConflictCode, severity: Severity) -> bool {
    report
        .conflicts
        .iter()
        .any(|c| c.code == code && c.severity == severity)
}

fn assert_no_errors(report: &PlanReport) {
    let errors = errors(report);
    assert!(errors.is_empty(), "Validierungsfehler: {errors:#?}");
}

fn validate_drafts(input: &PlanningInput, drafts: &[Assignment]) -> PlanReport {
    validate(input, drafts).unwrap()
}

// ---------------------------------------------------------------------------
// Kalender und Stunden
// ---------------------------------------------------------------------------

#[test]
fn weekdays_and_monthly_target_method_a() {
    let dec = MonthContext::new(2026, 12).unwrap();
    let jan = MonthContext::new(2027, 1).unwrap();
    let feb = MonthContext::new(2027, 2).unwrap();
    assert_eq!(weekdays_in_month(&dec), 23);
    assert_eq!(weekdays_in_month(&jan), 21);
    assert_eq!(weekdays_in_month(&feb), 20);

    let config = PlannerConfig::default();
    let full = employee("a", "Alle Dienste");
    let part = employee_with("b", "Alle Dienste", IndividualPermissions::default(), 20.0);
    assert_eq!(
        compute_target(&full, &dec, &[], &config).monthly_target_h,
        184.0
    );
    assert_eq!(
        compute_target(&full, &jan, &[], &config).monthly_target_h,
        168.0
    );
    assert_eq!(
        compute_target(&full, &feb, &[], &config).monthly_target_h,
        160.0
    );
    assert_eq!(
        compute_target(&part, &dec, &[], &config).monthly_target_h,
        92.0
    );
}

#[test]
fn vacation_and_sickness_are_credited_with_8_hours() {
    // Monat mit 22 Werktagen → Soll 176 h (Beispiel der Spezifikation).
    let context = (1..=12)
        .map(|month| MonthContext::new(2026, month).unwrap())
        .find(|context| weekdays_in_month(context) == 22)
        .expect("Monat mit 22 Werktagen");
    let config = PlannerConfig::default();
    let a = employee("a", "Alle Dienste");
    let entries = vec![
        fixed("a", context.first, "Urlaub"),
        fixed("a", context.first.succ_opt().unwrap(), "Krank"),
    ];

    let target = compute_target(&a, &context, &entries, &config);
    assert_eq!(target.monthly_target_h, 176.0);
    assert_eq!(target.absence_credit_h, 16.0);
    assert_eq!(target.remaining_target_h, 160.0);
    assert_eq!(target.max_total_h, 184.0);
    assert_eq!(target.cap_h, 168.0);
    assert_eq!(target.max_new_shifts(8.0), 21);
}

#[test]
fn fixed_shifts_reduce_remaining_target_and_cap() {
    let dec = MonthContext::new(2026, 12).unwrap();
    let config = PlannerConfig::default();
    let a = employee("a", "Alle Dienste");
    let entries: Vec<FixedEntry> = (1..=10)
        .map(|day| fixed("a", d(2026, 12, day), "Früh"))
        .collect();

    let target = compute_target(&a, &dec, &entries, &config);
    assert_eq!(target.fixed_work_h, 80.0);
    assert_eq!(target.remaining_target_h, 104.0);
    assert_eq!(target.cap_h, 112.0); // 184 + 8 − 80
    assert_eq!(target.max_new_shifts(8.0), 14);
}

// ---------------------------------------------------------------------------
// Profile
// ---------------------------------------------------------------------------

#[test]
fn profile_mapping_matches_specification() {
    use ShiftKind::*;
    let none = IndividualPermissions::default();
    let table: [(&str, [bool; 4]); 7] = [
        ("Alle Dienste", [true, true, true, true]),
        ("Nur Früh", [true, true, false, false]),
        ("Nur Spät", [false, false, true, false]),
        ("Nur Nacht", [false, false, false, true]),
        ("Früh + Spät", [true, true, true, false]),
        ("Früh + Nacht", [true, true, false, true]),
        ("Spät + Nacht", [false, false, true, true]),
    ];
    for (profile, expected) in table {
        let set = allowed_shifts(profile, none);
        for (kind, allowed) in [Early, Day, Late, Night].into_iter().zip(expected) {
            assert_eq!(set.contains(kind), allowed, "{profile} / {}", kind.label());
        }
    }
    assert!(allowed_shifts("Unbekannt", none).is_empty());
}

#[test]
fn individual_profile_uses_individual_flags_including_day() {
    use ShiftKind::*;
    for bits in 0u8..16 {
        let flags = IndividualPermissions {
            early: bits & 1 != 0,
            day: bits & 2 != 0,
            late: bits & 4 != 0,
            night: bits & 8 != 0,
        };
        let set = allowed_shifts("Individuell", flags);
        assert_eq!(set.contains(Early), flags.early);
        assert_eq!(set.contains(Day), flags.day);
        assert_eq!(set.contains(Late), flags.late);
        assert_eq!(set.contains(Night), flags.night);
    }
}

#[test]
fn generator_respects_profiles_and_individual_day_permission() {
    let no_day = IndividualPermissions {
        early: true,
        day: false,
        late: true,
        night: true,
    };
    let with_day = IndividualPermissions {
        early: false,
        day: true,
        late: false,
        night: false,
    };
    let mut employees = vec![
        employee("p1", "Nur Früh"),
        employee("p2", "Nur Spät"),
        employee("p3", "Nur Nacht"),
        employee("p4", "Nur Nacht"),
        employee("p5", "Früh + Spät"),
        employee("p6", "Früh + Nacht"),
        employee("p7", "Spät + Nacht"),
        employee_with("p8", "Individuell", no_day, 40.0),
        employee_with("p9", "Individuell", with_day, 40.0),
    ];
    employees.extend(team(6, "Alle Dienste"));
    let input = input(2026, 12, employees);
    let (plan, report) = run(&input);

    assert_no_errors(&report);
    for assignment in &plan.assignments {
        let employee = input
            .employees
            .iter()
            .find(|e| e.id == assignment.employee_id)
            .unwrap();
        assert!(
            employee.allowed.contains(assignment.shift),
            "{} hat unzulässige Schicht {}",
            employee.id,
            assignment.shift.label()
        );
    }
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.employee_id == "p8" && a.shift == ShiftKind::Day));
    assert!(plan
        .assignments
        .iter()
        .all(|a| a.employee_id != "p9" || a.shift == ShiftKind::Day));
}

// ---------------------------------------------------------------------------
// Vollständige Besetzung, Determinismus, Fairness, Laufzeit
// ---------------------------------------------------------------------------

#[test]
fn fifteen_plannable_employees_fill_december_completely() {
    let mut employees = team(15, "Alle Dienste");
    employees.push(excluded("x1"));
    employees.push(excluded("x2"));
    let input = input(2026, 12, employees);

    let started = Instant::now();
    let (plan, report) = run(&input);
    let elapsed = started.elapsed();

    assert_no_errors(&report);
    assert_eq!(
        report.status,
        PlanStatus::Complete,
        "offene Stellen: {:?}",
        report.open_slots
    );
    // 31 × 8 + 23 Werktage × Tagdienst (T3: Tag nur Mo–Fr).
    assert_eq!(report.summary.required_slots, 271);
    assert_eq!(report.summary.filled_slots, 271);
    assert_eq!(report.summary.open_slots, 0);
    assert_eq!(report.summary.excluded_employees, 2);
    assert_eq!(report.summary.plannable_employees, 15);
    assert!(plan
        .assignments
        .iter()
        .all(|a| a.employee_id != "x1" && a.employee_id != "x2"));

    // Tägliche Besetzung exakt nach Bedarf.
    for day in &report.coverage {
        let weekend = matches!(
            chrono::Datelike::weekday(&day.date),
            chrono::Weekday::Sat | chrono::Weekday::Sun
        );
        let expected = if weekend { [3, 0, 3, 2] } else { [3, 1, 3, 2] };
        assert_eq!(day.assigned, expected, "{}", day.date);
        assert_eq!(day.required, expected, "{}", day.date);
    }

    // Faire Verteilung: Spannweite höchstens 1 Dienst bei gleichen Verträgen.
    let shifts: Vec<u32> = report
        .employees
        .iter()
        .filter(|s| s.plannable)
        .map(|s| s.draft_shifts)
        .collect();
    let (min, max) = (shifts.iter().min().unwrap(), shifts.iter().max().unwrap());
    assert!(max - min <= 1, "Dienste je Mitarbeiter {min}..{max}");

    let nights: Vec<u32> = report
        .employees
        .iter()
        .filter(|s| s.plannable)
        .map(|s| s.per_shift[ShiftKind::Night.index()])
        .collect();
    let (min, max) = (nights.iter().min().unwrap(), nights.iter().max().unwrap());
    assert!(max - min <= 2, "Nächte je Mitarbeiter {min}..{max}");

    // Unterdeckung der Sollstunden ist nur ein Hinweis.
    assert!(has_code(
        &report,
        ConflictCode::StructuralTargetGap,
        Severity::Info
    ));

    eprintln!(
        "Laufzeit 15 MA × 31 Tage: {elapsed:?} ({} Iterationen)",
        plan.iterations
    );
}

#[test]
fn generation_is_deterministic_for_same_seed() {
    let input = input(2026, 12, team(15, "Alle Dienste"));
    let (first, _) = run(&input);
    let (second, _) = run(&input);
    assert_eq!(first.assignments, second.assignments);
}

#[test]
fn understaffed_team_is_incomplete_never_complete() {
    let input = input(2026, 12, team(6, "Alle Dienste"));
    let (plan, report) = run(&input);

    assert_no_errors(&report);
    assert_eq!(report.status, PlanStatus::Incomplete);
    assert!(report.summary.open_slots > 0);
    assert_eq!(report.summary.filled_slots + report.summary.open_slots, 271);
    assert!(!plan.unfilled.is_empty());
    assert!(plan.unfilled.iter().all(|slot| !slot.message.is_empty()));

    let feasibility = check_feasibility(&input).unwrap();
    assert!(!feasibility.looks_feasible);
    assert!(feasibility
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::DayCapacityShortage));
}

#[test]
fn missing_night_permission_leaves_nights_open() {
    let input = input(2027, 1, team(14, "Früh + Spät"));
    let (plan, report) = run(&input);

    assert_no_errors(&report);
    assert_eq!(report.status, PlanStatus::Incomplete);
    assert!(plan.assignments.iter().all(|a| a.shift != ShiftKind::Night));
    let night_open: u32 = report
        .open_slots
        .iter()
        .filter(|slot| slot.shift == ShiftKind::Night)
        .map(|slot| slot.missing)
        .sum();
    assert_eq!(night_open, 62);

    let feasibility = check_feasibility(&input).unwrap();
    assert!(feasibility
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::NoEligibleEmployees));
    assert_eq!(
        feasibility
            .guaranteed_gaps
            .iter()
            .filter(|g| g.shift == ShiftKind::Night)
            .count(),
        31
    );
}

#[test]
fn several_seeds_and_mixed_data_never_produce_validation_errors() {
    for seed in 1..=4u64 {
        let mut employees = team(10, "Alle Dienste");
        employees.push(employee("n1", "Nur Nacht"));
        employees.push(employee("n2", "Spät + Nacht"));
        employees.push(employee("f1", "Nur Früh"));
        employees.push(employee_with(
            "t1",
            "Alle Dienste",
            IndividualPermissions::default(),
            20.0,
        ));
        employees.push(excluded("x1"));
        let mut input = input(2027, 2, employees);
        input.config.seed = seed;
        input.fixed = vec![
            fixed("e01", d(2027, 2, 3), "Urlaub"),
            fixed("e01", d(2027, 2, 4), "Urlaub"),
            fixed("e02", d(2027, 2, 10), "Krank"),
            fixed("e03", d(2027, 1, 31), "Nacht"),
            fixed("e04", d(2027, 2, 14), "Frei"),
            fixed("x1", d(2027, 2, 5), "Früh"),
        ];
        input.wishes = vec![
            wish("w1", "e05", d(2027, 2, 20), WishPriority::Fest),
            wish("w2", "e06", d(2027, 2, 21), WishPriority::Normal),
        ];

        let (plan, report) = run(&input);
        assert_no_errors(&report);
        assert_ne!(report.status, PlanStatus::Invalid, "Seed {seed}");
        assert!(plan.assignments.iter().all(|a| a.employee_id != "x1"));
    }
}

// ---------------------------------------------------------------------------
// Ausschluss
// ---------------------------------------------------------------------------

#[test]
fn excluded_employee_is_never_planned_but_fixed_shifts_count() {
    let mut employees = team(15, "Alle Dienste");
    employees.push(excluded("boss"));
    let mut input = input(2026, 12, employees);
    input.fixed = vec![fixed("boss", d(2026, 12, 7), "Tag")];

    let (plan, report) = run(&input);
    assert_no_errors(&report);
    assert!(plan.assignments.iter().all(|a| a.employee_id != "boss"));
    // Der fixierte Tagdienst deckt den Bedarf: kein weiterer Tagdienst am 07.12.
    let day7 = report
        .coverage
        .iter()
        .find(|c| c.date == d(2026, 12, 7))
        .unwrap();
    assert_eq!(day7.assigned[ShiftKind::Day.index()], 1);
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.date == d(2026, 12, 7) && a.shift == ShiftKind::Day));

    let boss = report
        .employees
        .iter()
        .find(|s| s.employee_id == "boss")
        .unwrap();
    assert!(boss.excluded && !boss.plannable);
    assert!(has_code(
        &report,
        ConflictCode::ExcludedInfo,
        Severity::Info
    ));
}

#[test]
fn manual_draft_for_excluded_employee_is_invalid() {
    let mut employees = team(3, "Alle Dienste");
    employees.push(excluded("boss"));
    let input = input(2026, 12, employees);

    let report = validate_drafts(&input, &[draft("boss", d(2026, 12, 3), ShiftKind::Early)]);
    assert_eq!(report.status, PlanStatus::Invalid);
    assert!(has_code(
        &report,
        ConflictCode::ExcludedEmployeeAssigned,
        Severity::Error
    ));
}

#[test]
fn inactive_or_zero_hour_employees_are_not_planned() {
    let mut employees = team(15, "Alle Dienste");
    employees.push(PlanEmployee {
        active: false,
        ..employee("inactive", "Alle Dienste")
    });
    employees.push(employee_with(
        "zero",
        "Alle Dienste",
        IndividualPermissions::default(),
        0.0,
    ));
    let input = input(2026, 12, employees);

    let (plan, report) = run(&input);
    assert_no_errors(&report);
    assert!(plan
        .assignments
        .iter()
        .all(|a| a.employee_id != "inactive" && a.employee_id != "zero"));

    let invalid = validate_drafts(&input, &[draft("zero", d(2026, 12, 2), ShiftKind::Late)]);
    assert!(has_code(
        &invalid,
        ConflictCode::NotPlannableAssigned,
        Severity::Error
    ));
}

// ---------------------------------------------------------------------------
// Bestehende Einträge, Abwesenheit, Freiwünsche
// ---------------------------------------------------------------------------

#[test]
fn fixed_entries_absences_and_fest_wishes_are_respected() {
    let mut input = input(2026, 12, team(15, "Alle Dienste"));
    input.fixed = vec![
        fixed("e01", d(2026, 12, 1), "Urlaub"),
        fixed("e01", d(2026, 12, 2), "Urlaub"),
        fixed("e02", d(2026, 12, 5), "Krank"),
        FixedEntry {
            auto_from_wish: true,
            ..fixed("e03", d(2026, 12, 24), "Frei")
        },
        fixed("e04", d(2026, 12, 10), "Spät"),
    ];
    input.wishes = vec![
        wish("w1", "e05", d(2026, 12, 31), WishPriority::Fest),
        wish("w2", "e03", d(2026, 12, 24), WishPriority::Wichtig),
    ];

    let (plan, report) = run(&input);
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
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.employee_id == "e05" && a.date == d(2026, 12, 31)));
    assert!(report.wishes.iter().all(|w| w.fulfilled));

    let e01 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e01")
        .unwrap();
    assert_eq!(e01.target.absence_credit_h, 16.0);
    // Fixierter Spätdienst zählt zur Besetzung.
    let day10 = report
        .coverage
        .iter()
        .find(|c| c.date == d(2026, 12, 10))
        .unwrap();
    assert_eq!(day10.assigned[ShiftKind::Late.index()], 3);
}

#[test]
fn soft_wishes_are_fulfilled_when_staff_allows() {
    let mut input = input(2026, 12, team(15, "Alle Dienste"));
    input.wishes = (1..=10)
        .map(|n| {
            wish(
                &format!("w{n}"),
                &format!("e{n:02}"),
                d(2026, 12, n),
                WishPriority::Normal,
            )
        })
        .chain([wish("wi", "e11", d(2026, 12, 12), WishPriority::Wichtig)])
        .collect();

    let (_, report) = run(&input);
    assert_no_errors(&report);
    let unfulfilled: Vec<_> = report.wishes.iter().filter(|w| !w.fulfilled).collect();
    assert!(unfulfilled.is_empty(), "nicht erfüllt: {unfulfilled:?}");
}

#[test]
fn draft_conflicts_with_absence_fixed_entry_and_fest_wish_are_invalid() {
    let mut input = input(2026, 12, team(3, "Alle Dienste"));
    input.fixed = vec![
        fixed("e01", d(2026, 12, 4), "Urlaub"),
        fixed("e02", d(2026, 12, 4), "Frei"),
    ];
    input.wishes = vec![
        wish("w1", "e03", d(2026, 12, 4), WishPriority::Fest),
        wish("w2", "e03", d(2026, 12, 8), WishPriority::Wichtig),
        wish("w3", "e03", d(2026, 12, 9), WishPriority::Normal),
    ];
    let report = validate_drafts(
        &input,
        &[
            draft("e01", d(2026, 12, 4), ShiftKind::Early),
            draft("e02", d(2026, 12, 4), ShiftKind::Early),
            draft("e03", d(2026, 12, 4), ShiftKind::Early),
            draft("e03", d(2026, 12, 8), ShiftKind::Early),
            draft("e03", d(2026, 12, 9), ShiftKind::Early),
        ],
    );
    assert_eq!(report.status, PlanStatus::Invalid);
    assert!(has_code(
        &report,
        ConflictCode::AbsenceOverlap,
        Severity::Error
    ));
    assert!(has_code(
        &report,
        ConflictCode::FixedEntryConflict,
        Severity::Error
    ));
    assert!(has_code(
        &report,
        ConflictCode::FestWishViolated,
        Severity::Error
    ));
    assert!(has_code(
        &report,
        ConflictCode::WishImportantViolated,
        Severity::Warning
    ));
    assert!(has_code(
        &report,
        ConflictCode::WishNormalViolated,
        Severity::Info
    ));
}

#[test]
fn preexisting_violations_are_warnings_not_invalid() {
    let mut input = input(2026, 12, team(3, "Alle Dienste"));
    // Bestehend: Spät → Früh (8 h Ruhe) und Fest-Wunsch auf bestehendem Dienst.
    input.fixed = vec![
        fixed("e01", d(2026, 12, 1), "Spät"),
        fixed("e01", d(2026, 12, 2), "Früh"),
    ];
    input.wishes = vec![wish("w", "e01", d(2026, 12, 2), WishPriority::Fest)];

    let report = validate_drafts(&input, &[]);
    assert!(errors(&report).is_empty());
    assert_eq!(report.status, PlanStatus::Incomplete);
    assert!(has_code(
        &report,
        ConflictCode::PreexistingConflict,
        Severity::Warning
    ));
}

#[test]
fn draft_that_worsens_preexisting_situation_is_invalid() {
    let mut input = input(2026, 12, team(3, "Alle Dienste"));
    input.fixed = vec![fixed("e01", d(2026, 12, 1), "Spät")];
    let report = validate_drafts(&input, &[draft("e01", d(2026, 12, 2), ShiftKind::Early)]);
    assert!(has_code(
        &report,
        ConflictCode::RestTimeViolation,
        Severity::Error
    ));
    assert_eq!(report.status, PlanStatus::Invalid);
}

// ---------------------------------------------------------------------------
// Ruhezeit, Nachtblöcke, Folgetage, ISO-Woche
// ---------------------------------------------------------------------------

#[test]
fn rest_time_rules_including_night_over_midnight() {
    use ShiftKind::*;
    let cases = [
        (Late, Early, true),   // 8 h
        (Late, Day, true),     // 10 h
        (Night, Early, true),  // 0 h
        (Night, Day, true),    // 2 h
        (Night, Late, true),   // 8 h
        (Day, Early, false),   // 14 h
        (Early, Late, false),  // 24 h
        (Early, Night, false), // 32 h
    ];
    for (first, second, violates) in cases {
        let input = input(2026, 12, team(1, "Alle Dienste"));
        let report = validate_drafts(
            &input,
            &[
                draft("e01", d(2026, 12, 7), first),
                draft("e01", d(2026, 12, 8), second),
            ],
        );
        assert_eq!(
            has_code(&report, ConflictCode::RestTimeViolation, Severity::Error),
            violates,
            "{} → {}",
            first.label(),
            second.label()
        );
    }
}

#[test]
fn night_followed_by_night_is_allowed() {
    let input = input(2026, 12, team(1, "Alle Dienste"));
    let report = validate_drafts(
        &input,
        &[
            draft("e01", d(2026, 12, 7), ShiftKind::Night),
            draft("e01", d(2026, 12, 8), ShiftKind::Night),
        ],
    );
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
}

#[test]
fn two_free_days_after_night_block() {
    // Mo 07.12. letzte Nacht → Di + Mi frei, Do frühester Dienst.
    let base = input(2026, 12, team(1, "Alle Dienste"));
    let night = draft("e01", d(2026, 12, 7), ShiftKind::Night);

    for (day, violates) in [(9, true), (10, false)] {
        for shift in [ShiftKind::Early, ShiftKind::Night] {
            let report = validate_drafts(
                &base,
                &[night.clone(), draft("e01", d(2026, 12, day), shift)],
            );
            assert_eq!(
                has_code(
                    &report,
                    ConflictCode::NightBlockRestViolation,
                    Severity::Error
                ),
                violates,
                "{} am {day}.12.",
                shift.label()
            );
        }
    }
}

#[test]
fn night_block_rule_across_month_start() {
    let mut input = input(2026, 12, team(1, "Alle Dienste"));
    input.fixed = vec![
        fixed("e01", d(2026, 11, 29), "Nacht"),
        fixed("e01", d(2026, 11, 30), "Nacht"),
    ];

    let blocked = validate_drafts(&input, &[draft("e01", d(2026, 12, 2), ShiftKind::Early)]);
    assert!(has_code(
        &blocked,
        ConflictCode::NightBlockRestViolation,
        Severity::Error
    ));
    let rest = validate_drafts(&input, &[draft("e01", d(2026, 12, 1), ShiftKind::Late)]);
    assert!(has_code(
        &rest,
        ConflictCode::RestTimeViolation,
        Severity::Error
    ));
    let allowed = validate_drafts(&input, &[draft("e01", d(2026, 12, 3), ShiftKind::Early)]);
    assert!(errors(&allowed).is_empty());
}

#[test]
fn night_and_rest_rules_across_month_end() {
    let mut input = input(2026, 12, team(1, "Alle Dienste"));
    input.fixed = vec![fixed("e01", d(2027, 1, 1), "Früh")];

    let night_end = validate_drafts(&input, &[draft("e01", d(2026, 12, 31), ShiftKind::Night)]);
    assert!(errors(&night_end).iter().any(|c| matches!(
        c.code,
        ConflictCode::RestTimeViolation | ConflictCode::NightBlockRestViolation
    )));
    let block_end = validate_drafts(&input, &[draft("e01", d(2026, 12, 30), ShiftKind::Night)]);
    assert!(has_code(
        &block_end,
        ConflictCode::NightBlockRestViolation,
        Severity::Error
    ));
}

#[test]
fn generator_respects_fixed_entries_in_adjacent_months() {
    let mut input = input(2026, 12, team(15, "Alle Dienste"));
    // Alle haben am 01.01. Frühdienst und Ende November Nachtdienste.
    for n in 1..=15 {
        let id = format!("e{n:02}");
        input.fixed.push(fixed(&id, d(2027, 1, 1), "Früh"));
    }
    input.fixed.push(fixed("e01", d(2026, 11, 30), "Nacht"));
    input.fixed.push(fixed("e02", d(2026, 11, 29), "Nacht"));
    input.fixed.push(fixed("e02", d(2026, 11, 30), "Nacht"));

    let (plan, report) = run(&input);
    assert_no_errors(&report);
    // Niemand bekommt die Nacht am 30./31.12. (Nachtblock-Regel bzw. Ruhezeit zum 01.01.).
    assert!(!plan.assignments.iter().any(|a| {
        a.shift == ShiftKind::Night && (a.date == d(2026, 12, 30) || a.date == d(2026, 12, 31))
    }));
    // e01/e02: Am 01./02.12. ist nur eine Fortsetzung des Nachtblocks zulässig
    // (max. 3 Nächte); jeder andere Dienst verletzt die Nachtblock-Regel.
    for id in ["e01", "e02"] {
        assert!(plan
            .assignments
            .iter()
            .filter(
                |a| a.employee_id == id && (a.date == d(2026, 12, 1) || a.date == d(2026, 12, 2))
            )
            .all(|a| a.shift == ShiftKind::Night));
    }
    // e02 hatte bereits 2 Nächte → höchstens noch 1 Nacht (01.12.), am 02.12. nichts.
    assert!(!plan
        .assignments
        .iter()
        .any(|a| a.employee_id == "e02" && a.date == d(2026, 12, 2)));
    assert_eq!(report.status, PlanStatus::Incomplete);
    let night_open: u32 = report
        .open_slots
        .iter()
        .filter(|slot| slot.shift == ShiftKind::Night)
        .map(|slot| slot.missing)
        .sum();
    assert_eq!(night_open, 4);
}

#[test]
fn max_consecutive_nights_days_and_weekly_shifts() {
    let input = input(2026, 12, team(1, "Alle Dienste"));

    let four_nights: Vec<Assignment> = (7..=10)
        .map(|day| draft("e01", d(2026, 12, day), ShiftKind::Night))
        .collect();
    let report = validate_drafts(&input, &four_nights);
    assert!(has_code(
        &report,
        ConflictCode::MaxConsecutiveNights,
        Severity::Error
    ));

    let three_nights: Vec<Assignment> = (7..=9)
        .map(|day| draft("e01", d(2026, 12, day), ShiftKind::Night))
        .collect();
    assert!(!has_code(
        &validate_drafts(&input, &three_nights),
        ConflictCode::MaxConsecutiveNights,
        Severity::Error
    ));

    // Mo 07.12. – So 13.12.: 7 Frühdienste → 7 Tage am Stück und 7 Dienste in KW 50.
    let seven_days: Vec<Assignment> = (7..=13)
        .map(|day| draft("e01", d(2026, 12, day), ShiftKind::Early))
        .collect();
    let report = validate_drafts(&input, &seven_days);
    assert!(has_code(
        &report,
        ConflictCode::MaxConsecutiveDays,
        Severity::Error
    ));
    assert!(has_code(
        &report,
        ConflictCode::MaxWeeklyShifts,
        Severity::Error
    ));

    let six_days: Vec<Assignment> = (7..=12)
        .map(|day| draft("e01", d(2026, 12, day), ShiftKind::Early))
        .collect();
    assert!(errors(&validate_drafts(&input, &six_days)).is_empty());
}

#[test]
fn consecutive_days_across_month_start_are_counted() {
    let mut input = input(2026, 12, team(1, "Alle Dienste"));
    input.fixed = (26..=30)
        .map(|day| fixed("e01", d(2026, 11, day), "Früh"))
        .collect();
    let report = validate_drafts(
        &input,
        &[
            draft("e01", d(2026, 12, 1), ShiftKind::Early),
            draft("e01", d(2026, 12, 2), ShiftKind::Early),
        ],
    );
    assert!(has_code(
        &report,
        ConflictCode::MaxConsecutiveDays,
        Severity::Error
    ));
}

// ---------------------------------------------------------------------------
// Obergrenze
// ---------------------------------------------------------------------------

#[test]
fn cap_of_target_plus_8_hours_is_respected_and_validated() {
    // Teilzeit 20 h → Soll 92 h, Obergrenze 100 h → höchstens 12 Dienste.
    let mut employees = team(15, "Alle Dienste");
    employees.push(employee_with(
        "part",
        "Alle Dienste",
        IndividualPermissions::default(),
        20.0,
    ));
    let input = input(2026, 12, employees);

    let (plan, report) = run(&input);
    assert_no_errors(&report);
    let part_shifts = plan
        .assignments
        .iter()
        .filter(|a| a.employee_id == "part")
        .count();
    assert!(part_shifts <= 12, "{part_shifts} Dienste");
    for stats in &report.employees {
        assert!(
            stats.total_hours <= stats.target.max_total_h + 1e-9,
            "{}",
            stats.employee_id
        );
    }

    // Manuell 13 Dienste → Obergrenze überschritten.
    let small = input_with(vec![employee_with(
        "part",
        "Alle Dienste",
        IndividualPermissions::default(),
        20.0,
    )]);
    let days = [1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 15, 16, 17];
    let drafts: Vec<Assignment> = days
        .iter()
        .map(|&day| draft("part", d(2026, 12, day), ShiftKind::Early))
        .collect();
    let report = validate_drafts(&small, &drafts);
    assert!(has_code(
        &report,
        ConflictCode::CapExceeded,
        Severity::Error
    ));
}

fn input_with(employees: Vec<PlanEmployee>) -> PlanningInput {
    input(2026, 12, employees)
}

#[test]
fn fixed_hours_above_cap_are_warning_and_block_new_shifts() {
    let mut input = input(2027, 2, team(15, "Alle Dienste"));
    // Februar 2027: Soll 160 h, Obergrenze 168 h = 21 Dienste; fixiert 22 Dienste.
    let days: Vec<u32> = (1..=28)
        .filter(|day| day % 7 != 0 && *day != 27)
        .take(22)
        .collect();
    input.fixed = days
        .iter()
        .map(|&day| fixed("e01", d(2027, 2, day), "Spät"))
        .collect();

    let (plan, report) = run(&input);
    assert!(plan.assignments.iter().all(|a| a.employee_id != "e01"));
    assert!(!has_code(
        &report,
        ConflictCode::CapExceeded,
        Severity::Error
    ));
    assert!(report
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::PreexistingConflict
            && c.employee_id.as_deref() == Some("e01")));
}

// ---------------------------------------------------------------------------
// Sonstige Validierungsfehler
// ---------------------------------------------------------------------------

#[test]
fn unknown_employee_outside_month_and_double_assignment_are_errors() {
    let input = input(2026, 12, team(2, "Alle Dienste"));
    let report = validate_drafts(
        &input,
        &[
            draft("ghost", d(2026, 12, 3), ShiftKind::Early),
            draft("e01", d(2027, 1, 3), ShiftKind::Early),
            draft("e02", d(2026, 12, 3), ShiftKind::Early),
            draft("e02", d(2026, 12, 3), ShiftKind::Late),
        ],
    );
    assert!(has_code(
        &report,
        ConflictCode::UnknownEmployee,
        Severity::Error
    ));
    assert!(has_code(
        &report,
        ConflictCode::OutsidePlanningMonth,
        Severity::Error
    ));
    assert!(has_code(
        &report,
        ConflictCode::DoubleAssignment,
        Severity::Error
    ));
    assert_eq!(report.status, PlanStatus::Invalid);
}

#[test]
fn profile_violation_in_draft_is_invalid() {
    let input = input(2026, 12, vec![employee("s", "Nur Spät")]);
    let report = validate_drafts(&input, &[draft("s", d(2026, 12, 3), ShiftKind::Day)]);
    assert!(has_code(
        &report,
        ConflictCode::ProfileViolation,
        Severity::Error
    ));
}

#[test]
fn unfilled_slot_diagnosis_explains_reasons() {
    let input = input(2026, 12, team(2, "Nur Spät"));
    let diagnosis = diagnose_assignments(&input, &[]).unwrap();
    let night = diagnosis
        .iter()
        .find(|slot| slot.shift == ShiftKind::Night && slot.date == d(2026, 12, 1))
        .unwrap();
    assert_eq!(night.missing, 2);
    assert!(
        night.message.contains("keine Berechtigung"),
        "{}",
        night.message
    );
}

#[test]
fn generated_draft_only_contains_month_days_and_generated_source() {
    let input = input(2026, 12, team(15, "Alle Dienste"));
    let (plan, _) = run(&input);
    let context = MonthContext::new(2026, 12).unwrap();
    assert!(plan
        .assignments
        .iter()
        .all(|a| context.contains(a.date) && a.source == Source::Generated));
}

/// Entwicklungshilfe: `cargo test print_sample_plan -- --ignored --nocapture`
#[test]
#[ignore]
fn print_sample_plan() {
    let mut employees = team(15, "Alle Dienste");
    employees.push(excluded("x1"));
    let input = input(2026, 12, employees);
    let (plan, report) = run(&input);
    let context = MonthContext::new(2026, 12).unwrap();
    for employee in input.employees.iter() {
        let row: String = context
            .month_dates()
            .iter()
            .map(|date| {
                match plan
                    .assignments
                    .iter()
                    .find(|a| a.employee_id == employee.id && a.date == *date)
                {
                    Some(a) => match a.shift {
                        ShiftKind::Early => 'F',
                        ShiftKind::Day => 'T',
                        ShiftKind::Late => 'S',
                        ShiftKind::Night => 'N',
                    },
                    None => '.',
                }
            })
            .collect();
        let stats = report
            .employees
            .iter()
            .find(|s| s.employee_id == employee.id)
            .unwrap();
        println!(
            "{:>4} {row}  {:>5.0} h  WE {}",
            employee.id, stats.total_hours, stats.weekends_worked
        );
    }
    println!("Status {:?}, Kosten {:.0}", report.status, plan.cost);
    for conflict in report
        .conflicts
        .iter()
        .filter(|c| c.severity != Severity::Info)
    {
        println!("{:?} {}", conflict.severity, conflict.message);
    }
}
