//! Tests der unabhängigen positionsbasierten Validierung (Modell 2).
//! Eigenständige Testdaten; alle Entwürfe werden von Hand konstruiert –
//! kein Generator beteiligt.

use super::catalog::{PlanningCatalog, Position, PositionPermission, ShiftDefinition, Workdays};
use super::model::{
    allowed_shifts, ConflictCode, IndividualPermissions, PlanEmployee, Severity, Source, Wish,
    WishPriority,
};
use super::position_validate::*;
use super::validate::PlanStatus;
use chrono::NaiveDate;

// ---------------------------------------------------------------------------
// Testdaten
// ---------------------------------------------------------------------------

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

fn shift(id: &str, start: i64, end: i64, workdays: Workdays, night: bool) -> ShiftDefinition {
    ShiftDefinition {
        id: id.into(),
        name: format!("Schicht {id}"),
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

fn employee(id: &str) -> PlanEmployee {
    PlanEmployee {
        id: id.into(),
        display_name: format!("Test {id}"),
        active: true,
        weekly_hours: 40.0,
        contract_type: "Vollzeit".into(),
        // Altes Profil erlaubt alles – darf die Positionsberechtigung NICHT ersetzen.
        shift_profile: "Alle Dienste".into(),
        allowed: allowed_shifts("Alle Dienste", IndividualPermissions::default()),
        excluded: false,
        exclusion_note: String::new(),
    }
}

/// Katalog: F (06–14), S (14–22), N (22–06, Nachtregeln), W (08–16, Mo–Fr),
/// L (20–08, 12 h, Nachtregeln); Positionen je Bedarf 1.
fn catalog() -> PlanningCatalog {
    PlanningCatalog {
        shifts: vec![
            shift("f", 360, 840, Workdays::ALL, false),
            shift("s", 840, 1320, Workdays::ALL, false),
            shift("n", 1320, 360, Workdays::ALL, true),
            shift("w", 480, 960, Workdays::MONDAY_TO_FRIDAY, false),
            shift("l", 1200, 480, Workdays::ALL, true),
        ],
        positions: vec![
            position("f1", "f", 1),
            position("s1", "s", 1),
            position("n1", "n", 1),
            position("w1", "w", 1),
            position("l1", "l", 1),
        ],
    }
}

/// Mitarbeiter e1–e8; jeder ist für alle Katalogpositionen freigegeben.
fn input_with(catalog: PlanningCatalog) -> PositionPlanningInput {
    let employees: Vec<PlanEmployee> = (1..=8).map(|n| employee(&format!("e{n}"))).collect();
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

fn input() -> PositionPlanningInput {
    input_with(catalog())
}

fn a(employee: &str, day: u32, position: &str) -> PositionAssignment {
    PositionAssignment {
        employee_id: employee.into(),
        date: d(day),
        position_id: position.into(),
        source: Source::Manual,
    }
}

fn has(report: &PositionPlanReport, code: ConflictCode, severity: Severity) -> bool {
    report
        .conflicts
        .iter()
        .any(|c| c.code == code && c.severity == severity)
}

fn errors(report: &PositionPlanReport) -> Vec<String> {
    report
        .conflicts
        .iter()
        .filter(|c| c.severity == Severity::Error)
        .map(|c| format!("{:?}: {}", c.code, c.message))
        .collect()
}

fn work(
    position_id: Option<&str>,
    code: &str,
    start: i64,
    duration: i64,
    night: bool,
) -> PositionEntryKind {
    PositionEntryKind::Work {
        position_id: position_id.map(str::to_string),
        code: code.into(),
        start_min: start,
        duration_min: duration,
        night_rules: night,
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

fn validate(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> PositionPlanReport {
    validate_positions(input, assignments).unwrap()
}

// ---------------------------------------------------------------------------
// Berechtigungen und Positionsstatus
// ---------------------------------------------------------------------------

#[test]
fn permitted_employee_on_active_position_has_no_errors() {
    let report = validate(&input(), &[a("e1", 7, "f1")]);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    assert_eq!(
        report.status,
        PlanStatus::Incomplete,
        "übrige Positionen offen"
    );
    let day = report
        .coverage
        .iter()
        .find(|c| c.date == d(7) && c.position_id == "f1")
        .unwrap();
    assert_eq!((day.required, day.assigned), (1, 1));
}

#[test]
fn missing_permission_is_an_error_even_with_old_profile() {
    let mut input = input();
    input
        .permissions
        .retain(|p| !(p.employee_id == "e1" && p.position_id == "f1"));
    let report = validate(&input, &[a("e1", 7, "f1")]);
    assert!(has(
        &report,
        ConflictCode::PositionNotPermitted,
        Severity::Error
    ));
    assert_eq!(report.status, PlanStatus::Invalid);
}

#[test]
fn explicitly_denied_permission_is_an_error() {
    let mut input = input();
    for permission in input
        .permissions
        .iter_mut()
        .filter(|p| p.employee_id == "e1" && p.position_id == "f1")
    {
        permission.allowed = false;
    }
    let report = validate(&input, &[a("e1", 7, "f1")]);
    assert!(has(
        &report,
        ConflictCode::PositionNotPermitted,
        Severity::Error
    ));
}

#[test]
fn inactive_position_or_shift_is_an_error() {
    let mut inactive_position = catalog();
    inactive_position.positions[0].active = false;
    let report = validate(&input_with(inactive_position), &[a("e1", 7, "f1")]);
    assert!(has(
        &report,
        ConflictCode::PositionInactive,
        Severity::Error
    ));
    assert!(
        report
            .coverage
            .iter()
            .all(|c| c.position_id != "f1" || c.required == 0),
        "kein Bedarf"
    );

    let mut inactive_shift = catalog();
    inactive_shift.shifts[0].active = false;
    let report = validate(&input_with(inactive_shift), &[a("e1", 7, "f1")]);
    assert!(has(
        &report,
        ConflictCode::PositionInactive,
        Severity::Error
    ));
}

#[test]
fn inactive_or_excluded_employee_is_an_error() {
    let mut input = input();
    input.employees[0].active = false;
    input.employees[1].excluded = true;
    let report = validate(&input, &[a("e1", 7, "f1"), a("e2", 7, "s1")]);
    assert!(has(
        &report,
        ConflictCode::NotPlannableAssigned,
        Severity::Error
    ));
    assert!(has(
        &report,
        ConflictCode::ExcludedEmployeeAssigned,
        Severity::Error
    ));
}

#[test]
fn unknown_or_missing_position_id_is_detected() {
    let report = validate(&input(), &[a("e1", 7, "gibt-es-nicht"), a("e2", 8, "")]);
    let unknown: Vec<_> = report
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::UnknownPosition)
        .collect();
    assert_eq!(unknown.len(), 2);
    assert!(unknown.iter().all(|c| c.severity == Severity::Error));
    assert_eq!(report.status, PlanStatus::Invalid);
}

#[test]
fn unknown_shift_reference_is_detected() {
    let mut catalog = catalog();
    catalog.positions.push(position("x1", "verwaist", 1));
    let mut input = input_with(catalog);
    input.permissions.push(PositionPermission {
        employee_id: "e1".into(),
        position_id: "x1".into(),
        allowed: true,
    });
    let report = validate(&input, &[a("e1", 7, "x1")]);
    assert!(has(
        &report,
        ConflictCode::UnknownShiftReference,
        Severity::Error
    ));
}

// ---------------------------------------------------------------------------
// Arbeitstage und Bedarf
// ---------------------------------------------------------------------------

#[test]
fn position_outside_shift_workdays_is_an_error() {
    let mut catalog = catalog();
    catalog.shifts[0].workdays = Workdays::of(&[chrono::Weekday::Mon, chrono::Weekday::Wed]);
    let input = input_with(catalog);
    // 2026-12-08 = Dienstag, 2026-12-09 = Mittwoch
    let report = validate(&input, &[a("e1", 8, "f1"), a("e2", 9, "f1")]);
    let not_on_workday: Vec<_> = report
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::PositionNotOnWorkday)
        .collect();
    assert_eq!(not_on_workday.len(), 1);
    assert_eq!(not_on_workday[0].date, Some(d(8)));
}

#[test]
fn weekday_only_position_on_weekend_is_an_error() {
    // 2026-12-04 Freitag, 05 Samstag, 06 Sonntag
    let report = validate(
        &input(),
        &[a("e1", 4, "w1"), a("e2", 5, "w1"), a("e3", 6, "w1")],
    );
    let dates: Vec<_> = report
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::PositionNotOnWorkday)
        .filter_map(|c| c.date)
        .collect();
    assert_eq!(dates, vec![d(5), d(6)]);
    // Kein Bedarf am Wochenende.
    assert!(report
        .coverage
        .iter()
        .filter(|c| c.position_id == "w1" && (c.date == d(5) || c.date == d(6)))
        .all(|c| c.required == 0));
}

#[test]
fn demand_per_position_and_understaffing() {
    let mut catalog = catalog();
    catalog.positions[0].demand = 2;
    let report = validate(&input_with(catalog), &[a("e1", 7, "f1")]);
    let f1 = report
        .coverage
        .iter()
        .find(|c| c.date == d(7) && c.position_id == "f1")
        .unwrap();
    assert_eq!((f1.required, f1.assigned), (2, 1));
    assert!(report
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::UnfilledPosition
            && c.severity == Severity::Warning
            && c.message.contains("1 von 2")));
    // Dezember 2026: f1 2×31, s1/n1/l1 je 31, w1 23 Werktage = 178 Plätze.
    assert_eq!(report.summary.required_slots, 62 + 31 * 3 + 23);
    assert_eq!(report.summary.open_slots, report.summary.required_slots - 1);
    assert_eq!(report.status, PlanStatus::Incomplete);
}

#[test]
fn overstaffing_is_a_warning() {
    let report = validate(&input(), &[a("e1", 7, "f1"), a("e2", 7, "f1")]);
    assert!(has(
        &report,
        ConflictCode::PositionOverstaffed,
        Severity::Warning
    ));
    assert!(errors(&report).is_empty());
}

#[test]
fn complete_plan_with_rotation() {
    // Ein einziger Bedarf (f1, täglich); 6 Mitarbeiter im Wechsel → vollständig.
    let mut catalog = catalog();
    catalog.positions.retain(|p| p.id == "f1");
    let input = input_with(catalog);
    let assignments: Vec<_> = (1..=31)
        .map(|day| a(&format!("e{}", (day - 1) % 6 + 1), day, "f1"))
        .collect();
    let report = validate(&input, &assignments);
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    assert_eq!(report.status, PlanStatus::Complete);
    assert_eq!(
        (
            report.summary.required_slots,
            report.summary.filled_slots,
            report.summary.open_slots
        ),
        (31, 31, 0)
    );
}

// ---------------------------------------------------------------------------
// Zeiten, Ruhezeit, Nachtregeln, Folgetage, ISO-Woche
// ---------------------------------------------------------------------------

#[test]
fn night_over_midnight_and_custom_lengths() {
    // Nacht 22–06, danach Früh 06:00 → 0 h Ruhe.
    let report = validate(&input(), &[a("e1", 7, "n1"), a("e1", 8, "f1")]);
    assert!(has(
        &report,
        ConflictCode::RestTimeViolation,
        Severity::Error
    ));
    // Zwei Nächte hintereinander sind erlaubt.
    let report = validate(&input(), &[a("e1", 7, "n1"), a("e1", 8, "n1")]);
    assert!(
        !has(&report, ConflictCode::RestTimeViolation, Severity::Error),
        "{:?}",
        errors(&report)
    );
    // 12-h-Nacht 20–08, danach Spät 14:00 → 6 h Ruhe; Stunden 12 + 8.
    let report = validate(&input(), &[a("e1", 7, "l1"), a("e1", 8, "s1")]);
    assert!(report
        .conflicts
        .iter()
        .any(|c| c.code == ConflictCode::RestTimeViolation && c.message.contains("6.0 h")));
    let e1 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e1")
        .unwrap();
    assert_eq!(e1.draft_hours, 20.0);
}

#[test]
fn rest_time_below_11_hours() {
    let report = validate(&input(), &[a("e1", 7, "s1"), a("e1", 8, "f1")]);
    assert!(has(
        &report,
        ConflictCode::RestTimeViolation,
        Severity::Error
    ));
    let report = validate(&input(), &[a("e1", 7, "f1"), a("e1", 8, "s1")]);
    assert!(!has(
        &report,
        ConflictCode::RestTimeViolation,
        Severity::Error
    ));
}

#[test]
fn more_than_six_consecutive_days_and_iso_week() {
    // Mo 07.12. – So 13.12.
    let seven: Vec<_> = (7..=13).map(|day| a("e1", day, "f1")).collect();
    let report = validate(&input(), &seven);
    assert!(has(
        &report,
        ConflictCode::MaxConsecutiveDays,
        Severity::Error
    ));
    assert!(has(&report, ConflictCode::MaxWeeklyShifts, Severity::Error));
    let six: Vec<_> = (7..=12).map(|day| a("e1", day, "f1")).collect();
    assert!(errors(&validate(&input(), &six)).is_empty());
}

#[test]
fn more_than_three_nights_and_two_free_days_after_block() {
    let four: Vec<_> = (7..=10).map(|day| a("e1", day, "n1")).collect();
    assert!(has(
        &validate(&input(), &four),
        ConflictCode::MaxConsecutiveNights,
        Severity::Error
    ));

    // Letzte Nacht 07.12. → 08. und 09. frei, 10. frühester Dienst.
    let too_early = validate(&input(), &[a("e1", 7, "n1"), a("e1", 9, "f1")]);
    assert!(has(
        &too_early,
        ConflictCode::NightBlockRestViolation,
        Severity::Error
    ));
    let ok = validate(&input(), &[a("e1", 7, "n1"), a("e1", 10, "f1")]);
    assert!(errors(&ok).is_empty(), "{:?}", errors(&ok));
    // Nachtregeln hängen an der Schichteigenschaft, nicht am Namen.
    let mut catalog = catalog();
    catalog.shifts[2].night_rules = false;
    let report = validate(&input_with(catalog), &[a("e1", 7, "n1"), a("e1", 9, "f1")]);
    assert!(!has(
        &report,
        ConflictCode::NightBlockRestViolation,
        Severity::Error
    ));
}

// ---------------------------------------------------------------------------
// Stunden
// ---------------------------------------------------------------------------

#[test]
fn monthly_hours_stay_visible_but_the_old_cap_is_no_longer_a_hard_rule() {
    let mut input = input();
    // Wochenstunden bestimmen das Ziel nicht mehr (Schritt 8): 176 h, Obergrenze 184 h.
    input.employees[0].weekly_hours = 5.0;
    // 21 Urlaubstage = 168 h Gutschrift; zwei Dienste → 184 h (zulässig).
    for day in 1..=21 {
        input
            .fixed
            .push(fixed("e1", d(day), PositionEntryKind::Vacation));
    }
    let two: Vec<_> = [23, 25].iter().map(|&day| a("e1", day, "f1")).collect();
    let report = validate(&input, &two);
    let e1 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e1")
        .unwrap();
    assert_eq!(e1.target.monthly_target_h, 176.0);
    assert_eq!(e1.target.max_total_h, 184.0);
    assert_eq!(e1.total_hours, 184.0);
    assert_eq!(e1.target_status, "Überschreitung");
    assert!(!has(&report, ConflictCode::CapExceeded, Severity::Error));

    // Phase 2 (Spezifikation 25.4): Die Obergrenze von 184 h / 23 Diensten ist für Modell 2
    // keine harte Regel mehr – ein dritter Dienst (192 h) ist kein Fehler.
    let three: Vec<_> = [23, 25, 27].iter().map(|&day| a("e1", day, "f1")).collect();
    let over_cap = validate(&input, &three);
    assert!(!has(&over_cap, ConflictCode::CapExceeded, Severity::Error));
    assert!(errors(&over_cap).is_empty(), "{:?}", errors(&over_cap));

    // Urlaub wird mit 8 h angerechnet.
    input
        .fixed
        .push(fixed("e2", d(2), PositionEntryKind::Vacation));
    let report = validate(&input, &[]);
    let e2 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e2")
        .unwrap();
    assert_eq!(e2.target.absence_credit_h, 8.0);
    // Der Stundenhinweis entfällt für Modell 2; bei diesem Bedarf (8 Personen, 147 Plätze)
    // erscheint stattdessen der zusammengefasste Hinweis zur strukturellen Unterdeckung.
    assert!(!has(&report, ConflictCode::TargetUnder, Severity::Info));
    assert!(has(
        &report,
        ConflictCode::StructuralDutyGap,
        Severity::Info
    ));
    assert!(errors(&report).is_empty());
}

// ---------------------------------------------------------------------------
// Altdienste, fixierte Dienste, Wünsche, Manipulation
// ---------------------------------------------------------------------------

#[test]
fn legacy_entries_without_position_are_readable_but_do_not_count() {
    let mut input = input();
    input
        .fixed
        .push(fixed("e1", d(7), work(None, "Spät", 840, 480, false)));
    let report = validate(&input, &[a("e2", 7, "s1")]);
    assert!(has(
        &report,
        ConflictCode::LegacyEntryWithoutPosition,
        Severity::Warning
    ));
    let s1 = report
        .coverage
        .iter()
        .find(|c| c.date == d(7) && c.position_id == "s1")
        .unwrap();
    assert_eq!(s1.assigned, 1, "Altdienst zählt nicht zur Position");
    let e1 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e1")
        .unwrap();
    assert_eq!(
        (e1.legacy_entries, e1.target.fixed_work_h),
        (1, 8.0),
        "historische Zeiten bleiben wirksam"
    );

    // Ruhezeit mit historischen Zeiten: Altdienst Spät + Entwurf Früh am Folgetag.
    let report = validate(&input, &[a("e1", 8, "f1")]);
    assert!(has(
        &report,
        ConflictCode::RestTimeViolation,
        Severity::Error
    ));
}

#[test]
fn legacy_entry_kind_from_database_rows() {
    let catalog = catalog();
    // Altdienst ohne historische Angaben → Zeiten des alten Schichttyps.
    match PositionEntryKind::from_row("Nacht", None, None, None, None, None, &catalog) {
        PositionEntryKind::Work {
            position_id,
            start_min,
            duration_min,
            night_rules,
            ..
        } => {
            assert_eq!(
                (position_id, start_min, duration_min, night_rules),
                (None, 1320, 480, true)
            );
        }
        other => panic!("{other:?}"),
    }
    // Positionsdienst ohne Historie → aktuelle Katalogzeiten.
    match PositionEntryKind::from_row("F1", Some("f1".into()), None, None, None, None, &catalog) {
        PositionEntryKind::Work {
            code, start_min, ..
        } => assert_eq!((code.as_str(), start_min), ("F1", 360)),
        other => panic!("{other:?}"),
    }
    // Historische Angaben haben Vorrang vor dem aktuellen Katalog.
    match PositionEntryKind::from_row(
        "F1",
        Some("f1".into()),
        Some("ALT".into()),
        Some(300),
        Some(600),
        Some(false),
        &catalog,
    ) {
        PositionEntryKind::Work {
            code,
            start_min,
            duration_min,
            ..
        } => {
            assert_eq!((code.as_str(), start_min, duration_min), ("ALT", 300, 600));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        PositionEntryKind::from_row("Urlaub", None, None, None, None, None, &catalog),
        PositionEntryKind::Vacation
    );
    assert!(matches!(
        PositionEntryKind::from_row("Seminar", None, None, None, None, None, &catalog),
        PositionEntryKind::Unknown { .. }
    ));
}

#[test]
fn fixed_productive_entries_count_and_are_protected() {
    let mut input = input();
    input
        .fixed
        .push(fixed("e1", d(7), work(Some("f1"), "F1", 360, 480, false)));
    input.fixed.push(fixed("e2", d(7), PositionEntryKind::Sick));
    // Bestehender Verstoß nur in fixierten Diensten → Warnung.
    input
        .fixed
        .push(fixed("e3", d(10), work(Some("s1"), "S1", 840, 480, false)));
    input
        .fixed
        .push(fixed("e3", d(11), work(Some("f1"), "F1", 360, 480, false)));

    let report = validate(&input, &[a("e1", 7, "s1"), a("e2", 7, "n1")]);
    assert!(has(
        &report,
        ConflictCode::FixedEntryConflict,
        Severity::Error
    ));
    assert!(has(&report, ConflictCode::AbsenceOverlap, Severity::Error));
    let f1 = report
        .coverage
        .iter()
        .find(|c| c.date == d(7) && c.position_id == "f1")
        .unwrap();
    assert_eq!(f1.assigned, 1, "fixierter Positionsdienst zählt");

    let report = validate(&input, &[]);
    assert!(has(
        &report,
        ConflictCode::PreexistingConflict,
        Severity::Warning
    ));
    assert!(errors(&report).is_empty());
}

#[test]
fn wishes_by_priority() {
    let mut input = input();
    let wish = |id: &str, employee: &str, day: u32, priority| Wish {
        id: id.into(),
        employee_id: employee.into(),
        date: d(day),
        priority,
    };
    input.wishes = vec![
        wish("w1", "e1", 7, WishPriority::Normal),
        wish("w2", "e2", 7, WishPriority::Wichtig),
        wish("w3", "e3", 7, WishPriority::Fest),
        wish("w4", "e4", 7, WishPriority::Normal),
    ];
    let report = validate(
        &input,
        &[a("e1", 7, "f1"), a("e2", 7, "s1"), a("e3", 7, "n1")],
    );
    assert!(has(
        &report,
        ConflictCode::WishNormalViolated,
        Severity::Info
    ));
    assert!(has(
        &report,
        ConflictCode::WishImportantViolated,
        Severity::Warning
    ));
    assert!(has(
        &report,
        ConflictCode::FestWishViolated,
        Severity::Error
    ));
    let fulfilled: Vec<_> = report
        .wishes
        .iter()
        .filter(|w| w.fulfilled)
        .map(|w| w.wish_id.as_str())
        .collect();
    assert_eq!(fulfilled, vec!["w4"]);
}

#[test]
fn manipulated_drafts_are_detected() {
    let report = validate(
        &input(),
        &[
            a("niemand", 7, "f1"),
            a("e1", 1, "f1"),
            PositionAssignment {
                employee_id: "e1".into(),
                date: NaiveDate::from_ymd_opt(2027, 1, 3).unwrap(),
                position_id: "f1".into(),
                source: Source::Generated,
            },
            a("e1", 1, "s1"),
            a("e2", 2, "' OR 1=1 --"),
        ],
    );
    assert!(has(&report, ConflictCode::UnknownEmployee, Severity::Error));
    assert!(has(
        &report,
        ConflictCode::OutsidePlanningMonth,
        Severity::Error
    ));
    assert!(has(
        &report,
        ConflictCode::DoubleAssignment,
        Severity::Error
    ));
    assert!(has(&report, ConflictCode::UnknownPosition, Severity::Error));
    assert_eq!(report.status, PlanStatus::Invalid);
}

#[test]
fn json_contract_of_report() {
    let json = serde_json::to_value(validate(&input(), &[a("e1", 7, "f1")])).unwrap();
    for key in [
        "status",
        "year",
        "month",
        "summary",
        "employees",
        "coverage",
        "wishes",
        "conflicts",
    ] {
        assert!(json.get(key).is_some(), "Feld {key} fehlt");
    }
    for key in [
        "date",
        "positionId",
        "code",
        "shiftId",
        "required",
        "assigned",
    ] {
        assert!(
            json["coverage"][0].get(key).is_some(),
            "Besetzungsfeld {key} fehlt"
        );
    }
    let codes: Vec<String> = json["conflicts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["code"].as_str().unwrap().to_string())
        .collect();
    assert!(codes.contains(&"UNFILLED_POSITION".to_string()));
}

// ---------------------------------------------------------------------------
// Dienst-Zielbereiche (Phase 7, Spezifikation Abschnitt 25)
// ---------------------------------------------------------------------------

/// Nur e1 ist planbar: 147 Plätze im Dezember (≥ 25), also keine strukturelle Unterdeckung.
fn single_person_input() -> PositionPlanningInput {
    let mut input = input();
    input.employees.truncate(1);
    input.permissions.retain(|p| p.employee_id == "e1");
    input
}

/// Dienste von e1 an den ersten `count` Arbeitstagen eines 6-an-1-frei-Musters
/// (Montag frei) im Dezember 2026: hält 6 am Stück und 6 je ISO-Woche ein.
fn december_duties(count: usize) -> Vec<PositionAssignment> {
    [
        1u32, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18, 19, 20, 22, 23, 24, 25, 26, 27,
        29, 30, 31,
    ]
    .iter()
    .take(count)
    .map(|&day| a("e1", day, "f1"))
    .collect()
}

fn stats_of<'a>(report: &'a PositionPlanReport, id: &str) -> &'a PositionEmployeeStats {
    report
        .employees
        .iter()
        .find(|s| s.employee_id == id)
        .unwrap()
}

fn has_code(report: &PositionPlanReport, code: ConflictCode) -> bool {
    report.conflicts.iter().any(|c| c.code == code)
}

#[test]
fn below_the_range_is_only_a_hint() {
    let input = single_person_input();
    let report = validate(&input, &december_duties(21));
    let e1 = stats_of(&report, "e1");
    assert_eq!(e1.duties, 21);
    assert_eq!(e1.duty_target.map(|t| (t.min, t.max)), Some((25, 26)));
    assert_eq!(e1.duty_deviation, -4);
    assert_eq!(e1.duty_status, "unter dem Zielbereich");
    assert!(has(&report, ConflictCode::DutyTargetUnder, Severity::Info));
    assert!(!has_code(&report, ConflictCode::DutyTargetOver));
    assert!(
        !has_code(&report, ConflictCode::StructuralDutyGap),
        "Bedarf reicht strukturell"
    );
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
}

#[test]
fn inside_the_range_there_is_no_target_message() {
    let input = single_person_input();
    for count in [25, 26] {
        let report = validate(&input, &december_duties(count));
        let e1 = stats_of(&report, "e1");
        assert_eq!((e1.duties as usize, e1.duty_deviation), (count, 0));
        assert_eq!(e1.duty_status, "im Zielbereich");
        for code in [
            ConflictCode::DutyTargetUnder,
            ConflictCode::DutyTargetOver,
            ConflictCode::StructuralDutyGap,
        ] {
            assert!(!has_code(&report, code), "{count} Dienste: {code:?}");
        }
        assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    }
}

#[test]
fn above_the_range_is_a_warning_and_never_a_rule_violation() {
    let input = single_person_input();
    let report = validate(&input, &december_duties(27));
    let e1 = stats_of(&report, "e1");
    assert_eq!((e1.duties, e1.duty_deviation), (27, 1));
    assert_eq!(e1.duty_status, "über dem Zielbereich");
    assert!(has(
        &report,
        ConflictCode::DutyTargetOver,
        Severity::Warning
    ));
    // Keine neue harte Regel: 27 Dienste liegen weit über der früheren Grenze von 23.
    assert!(!has_code(&report, ConflictCode::CapExceeded));
    assert!(errors(&report).is_empty(), "{:?}", errors(&report));
    assert_ne!(report.status, PlanStatus::Invalid);
}

#[test]
fn the_range_does_not_change_the_plan_status() {
    let input = single_person_input();
    let under = validate(&input, &december_duties(21));
    let within = validate(&input, &december_duties(25));
    let over = validate(&input, &december_duties(27));
    // Der Status hängt nur an Fehlern und offenen Plätzen (hier sind Plätze offen).
    for report in [&under, &within, &over] {
        assert_eq!(report.status, PlanStatus::Incomplete);
        assert!(errors(report).is_empty());
    }
}

#[test]
fn structural_gap_is_one_summary_hint_not_an_understaffing() {
    // 8 Personen, 147 Plätze im Dezember: Ø 18,4 < 25.
    let input = input();
    let report = validate(&input, &december_duties(21));
    let gaps: Vec<_> = report
        .conflicts
        .iter()
        .filter(|c| c.code == ConflictCode::StructuralDutyGap)
        .collect();
    assert_eq!(gaps.len(), 1, "genau ein zusammengefasster Hinweis");
    assert_eq!(gaps[0].severity, Severity::Info);
    assert!(
        gaps[0]
            .message
            .contains("Bedarf 147 Dienste für 8 Personen"),
        "{}",
        gaps[0].message
    );
    assert!(gaps[0].message.contains("Zielbereich 25–26"));
    assert!(gaps[0].message.contains("keine Unterbesetzung"));
    // Die Einzelhinweise unter dem Bereich entfallen in diesem Fall ...
    assert!(!has_code(&report, ConflictCode::DutyTargetUnder));
    // ... und offene Positionen bleiben davon getrennt (echte Unterbesetzung).
    assert!(has(
        &report,
        ConflictCode::UnfilledPosition,
        Severity::Warning
    ));
    assert_eq!(report.status, PlanStatus::Incomplete);
    // Die Dienstzahl je Person wird trotzdem ausgewertet.
    assert_eq!(stats_of(&report, "e1").duty_status, "unter dem Zielbereich");
    assert_eq!(stats_of(&report, "e2").duties, 0);
}

#[test]
fn a_warning_above_the_range_stays_individual_even_with_a_structural_gap() {
    let report = validate(&input(), &december_duties(27));
    assert!(has_code(&report, ConflictCode::StructuralDutyGap));
    assert!(has(
        &report,
        ConflictCode::DutyTargetOver,
        Severity::Warning
    ));
}

#[test]
fn no_gap_hint_when_the_demand_is_large_enough() {
    // 5 planbare Personen × 25 = 125 ≤ 147 Plätze: keine strukturelle Unterdeckung,
    // Einzelhinweise unter dem Bereich bleiben.
    let mut input = input();
    input.employees.truncate(5);
    input
        .permissions
        .retain(|p| ["e1", "e2", "e3", "e4", "e5"].contains(&p.employee_id.as_str()));
    let report = validate(&input, &december_duties(21));
    assert!(!has_code(&report, ConflictCode::StructuralDutyGap));
    assert!(has(&report, ConflictCode::DutyTargetUnder, Severity::Info));
}

fn february_input(year: i32) -> PositionPlanningInput {
    let mut input = single_person_input();
    input.year = year;
    input.month = 2;
    input
}

/// Februar: sonntags frei; Montag bis Samstag Dienst auf F1.
fn february_duties(year: i32, count: usize) -> Vec<PositionAssignment> {
    use chrono::Datelike;
    let days = if year == 2028 { 29 } else { 28 };
    (1..=days)
        .map(|day| NaiveDate::from_ymd_opt(year, 2, day).unwrap())
        .filter(|date| date.weekday() != chrono::Weekday::Sun)
        .take(count)
        .map(|date| PositionAssignment {
            employee_id: "e1".into(),
            date,
            position_id: "f1".into(),
            source: Source::Manual,
        })
        .collect()
}

#[test]
fn february_with_28_and_29_days_targets_20_to_21() {
    for year in [2027, 2028] {
        let input = february_input(year);
        for (count, status, deviation) in [
            (19usize, "unter dem Zielbereich", -1),
            (20, "im Zielbereich", 0),
            (21, "im Zielbereich", 0),
            (22, "über dem Zielbereich", 1),
        ] {
            let report = validate(&input, &february_duties(year, count));
            let e1 = stats_of(&report, "e1");
            assert_eq!(
                e1.duty_target.map(|t| (t.min, t.max)),
                Some((20, 21)),
                "{year}"
            );
            assert_eq!(
                (e1.duties as usize, e1.duty_deviation),
                (count, deviation),
                "{year}"
            );
            assert_eq!(e1.duty_status, status, "{year}: {count} Dienste");
            assert!(errors(&report).is_empty(), "{year}: {:?}", errors(&report));
        }
    }
}

#[test]
fn inactive_people_have_no_target_and_no_messages() {
    let mut input = single_person_input();
    input.employees[0].active = false;
    let report = validate(&input, &[]);
    // Inaktiv ohne Einträge erscheint nicht in der Statistik; mit Eintrag: kein Ziel.
    assert!(report.employees.iter().all(|s| s.employee_id != "e1"));
    input
        .fixed
        .push(fixed("e1", d(2), work(Some("f1"), "F1", 360, 480, false)));
    let report = validate(&input, &[]);
    let e1 = stats_of(&report, "e1");
    assert_eq!(
        (e1.duty_target, e1.duty_deviation, e1.duty_status.as_str()),
        (None, 0, "kein Planungsziel")
    );
    assert!(!has_code(&report, ConflictCode::DutyTargetUnder));
    assert!(!has_code(&report, ConflictCode::DutyTargetOver));
}

#[test]
fn fixed_entries_and_legacy_entries_count_as_duties() {
    let mut input = single_person_input();
    input
        .fixed
        .push(fixed("e1", d(2), work(Some("f1"), "F1", 360, 480, false)));
    input
        .fixed
        .push(fixed("e1", d(3), work(None, "Spät", 840, 480, false)));
    let report = validate(&input, &[a("e1", 4, "f1")]);
    // eingetragener Dienst + Altdienst ohne Position + Entwurfsdienst = 3 Dienste
    assert_eq!(stats_of(&report, "e1").duties, 3);
}

#[test]
fn old_stored_reports_without_the_new_fields_still_load() {
    let input = single_person_input();
    let report = validate(&input, &december_duties(25));
    let mut json = serde_json::to_value(&report).unwrap();
    for employee in json["employees"].as_array_mut().unwrap() {
        let object = employee.as_object_mut().unwrap();
        for key in ["duties", "dutyTarget", "dutyDeviation", "dutyStatus"] {
            object.remove(key);
        }
    }
    let loaded: PositionPlanReport = serde_json::from_value(json).unwrap();
    assert_eq!(loaded.employees[0].duties, 0);
    assert_eq!(loaded.employees[0].duty_status, "");
}
