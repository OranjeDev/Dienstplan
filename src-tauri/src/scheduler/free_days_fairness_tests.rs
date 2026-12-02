//! Freie Tage je Woche, monatsübergreifende Sonntags-/Feiertagsfairness und
//! Mindeststunden (173 h) in Generierung und Bewertung. Nur erfundene Daten.

use super::balance_fixtures::*;
use super::fairness_history::{EmployeeHistory, FairnessHistory};
use super::free_days::FREE_STATUS_BELOW;
use super::holidays::Holiday;
use super::model::{ConflictCode, Severity};
use super::planning_settings::{FreeDaysRange, PlanningSettings};
use super::position_generator::*;
use super::position_validate::*;
use super::repository::load_position_planning_input;
use super::schedule_view::month_view;
use super::settings_repository::save_planning_settings;
use super::targets::DutyTargetRange;
use super::vacation_planning_tests::{database, dd, set_nrw};
use rusqlite::params;

/// Wie im Produktivbetrieb (`PositionSearchConfig::default`).
const ITERATIONS: u32 = 30_000;

fn generate(input: &PositionPlanningInput) -> (PositionGeneratedPlan, Metrics) {
    let plan = generate_positions(
        input,
        &PositionSearchConfig {
            seed: 1,
            max_iterations: ITERATIONS,
            time_budget_ms: 60_000,
        },
        &mut |_| {},
    )
    .unwrap();
    let metrics = metrics(input, &plan);
    (plan, metrics)
}

/// Alle Pflichtplätze besetzt, keine Regelverletzung.
fn assert_valid(m: &Metrics) {
    assert_eq!(m.open, 0, "Bedarf vollständig besetzt");
    assert_eq!(m.errors, 0, "keine harte Regel verletzt: {:?}", errors(m));
}

fn errors(m: &Metrics) -> Vec<String> {
    m.report
        .conflicts
        .iter()
        .filter(|c| c.severity == Severity::Error)
        .map(|c| c.message.clone())
        .collect()
}

fn stats<'a>(m: &'a Metrics, id: &str) -> &'a PositionEmployeeStats {
    m.report
        .employees
        .iter()
        .find(|s| s.employee_id == id)
        .unwrap()
}

fn conflicts(m: &Metrics, code: ConflictCode) -> Vec<&super::model::Conflict> {
    m.report
        .conflicts
        .iter()
        .filter(|c| c.code == code)
        .collect()
}

/// `uniform16` mit nur `count` Mitarbeitern (alle für alle Positionen berechtigt).
fn uniform(count: usize) -> PositionPlanningInput {
    let mut input = uniform16();
    input.employees.truncate(count);
    let keep: Vec<String> = input.employees.iter().map(|e| e.id.clone()).collect();
    input
        .permissions
        .retain(|permission| keep.contains(&permission.employee_id));
    input
}

fn history(months: u32, entries: &[(&str, u32, u32, u32)]) -> FairnessHistory {
    FairnessHistory {
        months,
        from: Some(date(2025, 12, 1)),
        to: Some(date(2026, 11, 30)),
        first_data: Some(date(2025, 12, 1)),
        holiday_state: true,
        employees: entries
            .iter()
            .map(|&(id, sundays, holidays, months_worked)| EmployeeHistory {
                employee_id: id.into(),
                sundays,
                holidays,
                months_worked,
            })
            .collect(),
    }
}

fn holiday(day: u32, name: &str) -> Holiday {
    Holiday {
        date: d(day),
        name: name.into(),
        key: name.to_lowercase(),
        regional: false,
    }
}

// ---------------------------------------------------------------------------
// Freie Tage je Woche
// ---------------------------------------------------------------------------

#[test]
fn the_free_days_setting_steers_generation_and_evaluation() {
    // 16 Mitarbeiter, e01 mit 10 Tagen Urlaub. Die Stundenfairness allein gäbe
    // e01 wegen der Gutschrift sehr wenige Dienste (viele freie Tage). Mit
    // einem Zielbereich von 3–3,5 freien Tagen je Woche werden e01 mehr
    // Dienste zugeteilt als ohne wirksamen Zielbereich (0–7).
    let base = || {
        let mut input = uniform16();
        for day in 1..=10 {
            input
                .fixed
                .push(fixed("e01", d(day), PositionEntryKind::Vacation));
        }
        // Bedarf reicht für die Mindeststunden → „zu viele freie Tage“ zählt.
        input.settings.min_monthly_hours = 120.0;
        input
    };
    let mut wide = base();
    wide.settings.free_days_per_week = FreeDaysRange { min: 0.0, max: 7.0 };
    let mut narrow = base();
    narrow.settings.free_days_per_week = FreeDaysRange { min: 3.0, max: 3.5 };

    let (_, wide_m) = generate(&wide);
    let (_, narrow_m) = generate(&narrow);
    assert_valid(&wide_m);
    assert_valid(&narrow_m);

    let wide_e01 = stats(&wide_m, "e01");
    let narrow_e01 = stats(&narrow_m, "e01");
    // Urlaub zählt nicht als frei: Bezugszeitraum 21 Tage.
    assert_eq!(narrow_e01.free_days.reference_days, 21);
    assert_eq!(narrow_e01.free_days.excluded_days, 10);
    assert!(
        narrow_e01.duties > wide_e01.duties,
        "Zielbereich wirkt in der Generierung: {} Dienste (3–3,5) gegenüber {} (0–7)",
        narrow_e01.duties,
        wide_e01.duties
    );
    assert!(narrow_e01.free_days_per_week < wide_e01.free_days_per_week);
    // Bewertung mit demselben Zielbereich.
    assert_eq!(
        wide_e01.free_days_status,
        super::free_days::FREE_STATUS_WITHIN
    );
    assert!(conflicts(&wide_m, ConflictCode::FreeDaysAboveRange).is_empty());
}

#[test]
fn vacation_sickness_and_wish_free_are_not_counted_unchecked_as_free_days() {
    let mut input = uniform(12);
    for day in 1..=5 {
        input
            .fixed
            .push(fixed("e02", d(day), PositionEntryKind::Vacation));
    }
    input
        .fixed
        .push(fixed("e02", d(6), PositionEntryKind::Sick));
    input
        .fixed
        .push(fixed("e02", d(7), PositionEntryKind::Free));
    // Wunschfrei (Normal) zählt nur, wenn an dem Tag kein Dienst steht.
    input.wishes.push(super::model::Wish {
        id: "w".into(),
        employee_id: "e03".into(),
        date: d(8),
        priority: super::model::WishPriority::Normal,
    });
    let report = validate_positions(
        &input,
        &[PositionAssignment {
            employee_id: "e03".into(),
            date: d(8),
            position_id: "f1".into(),
            source: super::model::Source::Generated,
        }],
    )
    .unwrap();
    let e02 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e02")
        .unwrap();
    assert_eq!(e02.free_days.excluded_days, 6, "Urlaub und Krank");
    assert_eq!(e02.free_days.reference_days, 25);
    assert_eq!(e02.free_days.free_days, 25, "„Frei“ und leere Tage");
    let e03 = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e03")
        .unwrap();
    assert_eq!(e03.free_days.work_days, 1);
    assert_eq!(
        e03.free_days.free_days, 30,
        "Wunschfrei mit Dienst zählt nicht"
    );
}

// ---------------------------------------------------------------------------
// Sonntage und Feiertage über Monate
// ---------------------------------------------------------------------------

#[test]
fn sundays_are_balanced_across_months() {
    // Dezember 2026: 4 Sonntage × 8 Plätze = 32 Sonntagsdienste für 16 Personen.
    // e01–e04 hatten in den Vormonaten je 10 Sonntagsdienste, die übrigen keine.
    let mut input = uniform16();
    let entries: Vec<(String, u32)> = (1..=16)
        .map(|n| (format!("e{n:02}"), if n <= 4 { 10 } else { 0 }))
        .collect();
    let refs: Vec<(&str, u32, u32, u32)> = entries
        .iter()
        .map(|(id, sundays)| (id.as_str(), *sundays, 0, 12))
        .collect();
    let (_, without) = generate(&input);
    input.history = history(12, &refs);
    let (_, with) = generate(&input);
    assert_valid(&with);

    let sundays = |m: &Metrics, ids: &[&str]| -> u32 {
        m.distribution
            .employees
            .iter()
            .filter(|row| ids.contains(&row.employee_id.as_str()))
            .map(|row| row.sundays)
            .sum()
    };
    let ahead = ["e01", "e02", "e03", "e04"];
    let rest: Vec<String> = (5..=16).map(|n| format!("e{n:02}")).collect();
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    // Ohne Historie bekommen alle ihren Monatsanteil (≈ 2).
    assert!(
        sundays(&without, &ahead) >= 6,
        "ohne Historie gleich verteilt"
    );
    // Mit Historie: e01–e04 haben einen Vorsprung und bekommen deutlich weniger
    // Sonntage (erwartet ≈ 0; Ergonomie und Regeln können einzelne erfordern).
    assert!(
        sundays(&with, &ahead) * 2 <= sundays(&without, &ahead) && sundays(&with, &ahead) <= 4,
        "Vorsprung wird ausgeglichen: {} Sonntage für e01–e04 (ohne Historie {})",
        sundays(&with, &ahead),
        sundays(&without, &ahead)
    );
    assert_eq!(sundays(&with, &ahead) + sundays(&with, &rest), 32);
    // Erwarteter Anteil im Bericht ist um den Vorsprung korrigiert.
    let e01 = with
        .distribution
        .employees
        .iter()
        .find(|row| row.employee_id == "e01")
        .unwrap();
    assert!(e01.sundays_expected.unwrap() < 0.5);
    assert!(e01.sundays_carry < -5.0);
    assert_eq!(e01.sundays_history, Some(10));
    assert!(with
        .distribution
        .notes
        .iter()
        .any(|note| note.contains("monatsübergreifend")));
}

#[test]
fn holidays_are_balanced_across_months_and_counted_separately() {
    // 25./26.12.: 2 Feiertage. e01–e08 hatten je 2 Feiertagsdienste, e09–e16 keinen.
    let mut input = uniform16();
    input.holidays = vec![
        holiday(25, "1. Weihnachtstag"),
        holiday(26, "2. Weihnachtstag"),
    ];
    let entries: Vec<String> = (1..=16).map(|n| format!("e{n:02}")).collect();
    let refs: Vec<(&str, u32, u32, u32)> = entries
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), 0, if i < 8 { 2 } else { 0 }, 12))
        .collect();
    input.history = history(12, &refs);
    let (_, m) = generate(&input);
    assert_valid(&m);

    let holidays = |range: std::ops::RangeInclusive<usize>| -> u32 {
        m.distribution
            .employees
            .iter()
            .filter(|row| range.contains(&row.employee_id[1..].parse::<usize>().unwrap()))
            .map(|row| row.holidays)
            .sum()
    };
    let total = holidays(1..=16);
    assert!(total > 0);
    assert!(
        holidays(1..=8) * 3 <= holidays(9..=16),
        "Rückstand wird ausgeglichen: e01–e08 {} / e09–e16 {}",
        holidays(1..=8),
        holidays(9..=16)
    );
    // Sonntage bleiben davon unberührt (keine Sonntagshistorie).
    let row = |id: &str| {
        m.distribution
            .employees
            .iter()
            .find(|row| row.employee_id == id)
            .unwrap()
    };
    assert!(row("e01").holidays_expected.unwrap() < row("e09").holidays_expected.unwrap());
    assert_eq!(row("e01").sundays_carry, 0.0);
}

#[test]
fn a_holiday_on_a_sunday_counts_as_sunday_and_as_holiday() {
    // November 2026: Allerheiligen (NRW) fällt auf Sonntag, 1.11.
    let mut input = uniform(12);
    input.month = 11;
    input.holidays = vec![Holiday {
        date: date(2026, 11, 1),
        name: "Allerheiligen".into(),
        key: "all-saints".into(),
        regional: false,
    }];
    input.fixed.push(fixed(
        "e01",
        date(2026, 11, 1),
        work("f1", "F1", 360, 480, false),
    ));
    let report = validate_positions(&input, &[]).unwrap();
    let distribution = super::distribution::build_distribution(&input, &[], &report).unwrap();
    let e01 = distribution
        .employees
        .iter()
        .find(|row| row.employee_id == "e01")
        .unwrap();
    assert_eq!((e01.shifts, e01.sundays, e01.holidays), (1, 1, 1));
}

#[test]
fn history_is_loaded_from_applied_duties_of_previous_months_with_the_location_calendar() {
    let c = database("fair-history");
    let insert = |id: &str, employee: &str, day: &str, label: &str| {
        c.execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES (?1, ?2, ?3, ?4, '')",
            params![id, employee, day, label],
        )
        .unwrap();
    };
    insert("a", "e01", "2026-11-01", "Früh"); // Sonntag + Allerheiligen
    insert("b", "e01", "2026-10-03", "Spät"); // Samstag, Tag der Deutschen Einheit
    insert("c", "e01", "2026-10-04", "Nacht"); // Sonntag
    insert("d", "e02", "2026-11-08", "Urlaub"); // kein Dienst
    insert("e", "e02", "2026-08-02", "Früh"); // außerhalb von 3 Monaten
    let mut settings = PlanningSettings {
        fairness_history_months: 3,
        ..PlanningSettings::default()
    };
    save_planning_settings(&c, &settings).unwrap();

    // Ohne Bundesland keine Feiertage – und ein klarer Hinweis.
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    let e01 = input.history.of("e01").unwrap();
    assert_eq!((e01.sundays, e01.holidays, e01.months_worked), (2, 0, 2));
    assert!(input.history.of("e02").is_none());
    assert!(input
        .history
        .notes(false)
        .join(" ")
        .contains("Kein Bundesland"));

    set_nrw(&c);
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    assert_eq!(input.history.from, Some(dd(2026, 9, 1)));
    assert_eq!(input.history.to, Some(dd(2026, 11, 30)));
    let e01 = input.history.of("e01").unwrap();
    assert_eq!(
        (e01.sundays, e01.holidays),
        (2, 2),
        "1.11. zählt als Sonntag und als Feiertag"
    );
    assert!(input
        .history
        .notes(true)
        .join(" ")
        .contains("erst ab 10/2026"));

    // Rückblick ausgeschaltet.
    settings.fairness_history_months = 0;
    save_planning_settings(&c, &settings).unwrap();
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    assert!(input.history.employees.is_empty());
    let view = month_view(&input).unwrap();
    assert!(view.fairness_notes.join(" ").contains("ausgeschaltet"));
    assert!(view
        .fairness
        .iter()
        .all(|row| row.sundays_history.is_none()));
}

// ---------------------------------------------------------------------------
// Mindeststunden (173 h)
// ---------------------------------------------------------------------------

#[test]
fn employees_under_173_hours_show_target_actual_difference_and_cause() {
    // Strukturell: 16 Personen teilen 271 Dienste (Ø 135,5 h) – niemand wird
    // über den Bedarf hinaus eingeplant, die Fehlstunden werden ausgewiesen.
    let (plan, m) = generate(&uniform16());
    assert_valid(&m);
    let required: u32 = m.report.summary.required_slots;
    assert_eq!(
        plan.assignments.len() as u32,
        required,
        "keine Dienste über den Bedarf"
    );
    for s in &m.report.employees {
        assert_eq!(s.min_total_h, 173.0);
        assert!(s.min_shortfall_h > 0.0);
        assert!((s.min_shortfall_h - (173.0 - s.total_hours)).abs() < 0.01);
        assert_eq!(s.min_shortfall_reason, SHORTFALL_STRUCTURAL);
    }
    assert_eq!(conflicts(&m, ConflictCode::StructuralHoursGap).len(), 1);
    // Mehr freie Tage als vorgesehen: ein zusammengefasster Hinweis statt 16.
    let above = conflicts(&m, ConflictCode::FreeDaysAboveRange);
    assert_eq!(above.len(), 1);
    assert!(above[0].message.contains("keine Dienste über den Bedarf"));

    // Nicht strukturell: 13 Personen (Ø 166,8 h), Mindeststunden 160 h. e01 hat
    // 12 Frei-Einträge und kann an 19 Tagen höchstens 152 h erreichen – Ursache
    // „zu wenige verfügbare Tage“; die übrigen erreichen die Mindeststunden.
    let mut input = uniform(13);
    for day in 1..=12 {
        input
            .fixed
            .push(fixed("e01", d(day), PositionEntryKind::Free));
    }
    input.settings.min_monthly_hours = 160.0;
    let (_, m) = generate(&input);
    assert_valid(&m);
    let e01 = stats(&m, "e01");
    assert!(e01.min_shortfall_h > 0.0, "e01 erreicht 173 h nicht");
    assert_eq!(e01.min_shortfall_reason, SHORTFALL_AVAILABILITY);
    assert!(conflicts(&m, ConflictCode::StructuralHoursGap).is_empty());
    for s in m.report.employees.iter().filter(|s| s.employee_id != "e01") {
        assert_eq!(s.min_shortfall_h, 0.0, "{} erreicht 160 h", s.employee_id);
        assert!(s.min_shortfall_reason.is_empty());
    }
    let message = conflicts(&m, ConflictCode::MinHoursShortfall)
        .into_iter()
        .find(|c| c.employee_id.as_deref() == Some("e01"))
        .unwrap()
        .message
        .clone();
    assert!(message.contains("Ursache"), "{message}");
}

#[test]
fn the_cause_names_open_demand_without_permission_or_still_plannable_slots() {
    // Nur F1 ist jeden Tag besetzt (e02–e05 im Wechsel); alle anderen Plätze
    // sind offen. e01 darf nur F1 → offener Bedarf nur ohne Berechtigung.
    // e06 darf auch S1 → offene Plätze mit Berechtigung (noch planbar).
    let mut input = uniform(12);
    input
        .permissions
        .retain(|p| p.employee_id != "e01" || p.position_id == "f1");
    let assignments: Vec<PositionAssignment> = (1..=31)
        .map(|day| PositionAssignment {
            employee_id: format!("e{:02}", 2 + (day - 1) % 4),
            date: d(day),
            position_id: "f1".into(),
            source: super::model::Source::Generated,
        })
        .collect();
    let report = validate_positions(&input, &assignments).unwrap();
    let reason = |id: &str| {
        report
            .employees
            .iter()
            .find(|s| s.employee_id == id)
            .unwrap()
            .min_shortfall_reason
            .clone()
    };
    assert_eq!(reason("e01"), SHORTFALL_PERMISSIONS);
    assert_eq!(reason("e06"), SHORTFALL_OPEN_PERMITTED);
    let message = &report
        .conflicts
        .iter()
        .find(|c| {
            c.code == ConflictCode::MinHoursShortfall && c.employee_id.as_deref() == Some("e01")
        })
        .unwrap()
        .message;
    assert!(
        message.contains("ohne Berechtigung") && message.contains("S1"),
        "{message}"
    );
}

// ---------------------------------------------------------------------------
// Konflikte zwischen den Regeln
// ---------------------------------------------------------------------------

#[test]
fn conflicting_rules_are_reported_and_hard_rules_and_coverage_still_win() {
    // Gespeicherte Einstellung der echten Daten: 27–28 Dienste passen nicht zu
    // 1,5–2 freien Tagen je Woche (31 Tage → höchstens 24 Dienste).
    let settings = PlanningSettings {
        duty_target_other_months: DutyTargetRange { min: 27, max: 28 },
        ..PlanningSettings::default()
    };
    let messages = settings.rule_conflicts(12, 31, 8.0);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("27–28"));
    assert!(messages[0].contains("1,5–2 freie Tage"));
    // Februar (20–21 Dienste in 28 Tagen) passt.
    assert!(settings.rule_conflicts(2, 28, 8.0).is_empty());
    // Mindeststunden gegen freie Tage: 173 h brauchen 22 Dienste.
    let strict = PlanningSettings {
        free_days_per_week: FreeDaysRange { min: 2.5, max: 3.0 },
        ..PlanningSettings::default()
    };
    assert!(strict
        .rule_conflicts(12, 31, 8.0)
        .iter()
        .any(|m| m.contains("Mindeststunden 173 h")));

    // Generierung: 12 Personen brauchen je ≈ 22,6 Dienste; 2,5–3 freie Tage je
    // Woche ließen nur ≈ 19,9 zu. Besetzung und harte Regeln gehen vor; die
    // Abweichung wird als Warnung gezeigt, nicht durch unzulässige Pläne gelöst.
    let mut input = uniform(12);
    input.settings = strict;
    let (_, m) = generate(&input);
    assert_valid(&m);
    assert_ne!(m.status, super::validate::PlanStatus::Invalid);
    let below = conflicts(&m, ConflictCode::FreeDaysBelowRange);
    assert!(!below.is_empty());
    assert!(below.iter().all(|c| c.severity == Severity::Warning));
    assert!(m
        .report
        .employees
        .iter()
        .any(|s| s.free_days_status == FREE_STATUS_BELOW));
    assert!(!conflicts(&m, ConflictCode::PlanningRuleConflict).is_empty());

    // Default: Generator hält 1,5–2 freie Tage, wo der Bedarf es zulässt.
    let (_, m) = generate(&uniform(12));
    assert_valid(&m);
    assert!(
        conflicts(&m, ConflictCode::FreeDaysBelowRange).is_empty(),
        "{:?}",
        conflicts(&m, ConflictCode::FreeDaysBelowRange)
    );
}

/// Auswertung auf einer **Kopie** der echten Datenbank (nur lesend geöffnet,
/// Namen werden nicht ausgegeben):
/// `DIENSTPLAN_TEST_DB=<Kopie> cargo test --release real_data_free_days -- --ignored --nocapture`
#[test]
#[ignore]
fn real_data_free_days_and_min_hours() {
    let Some(source) = std::env::var_os("DIENSTPLAN_TEST_DB") else {
        println!("DIENSTPLAN_TEST_DB nicht gesetzt – übersprungen");
        return;
    };
    let connection =
        rusqlite::Connection::open_with_flags(&source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let input = load_position_planning_input(&connection, 2026, 12).unwrap();
    let s = &input.settings;
    println!(
        "Einstellungen: Dienste {}–{}, Min {} h, Max {} h, frei {}–{}/Woche, Rückblick {} Monate",
        s.duty_target_other_months.min,
        s.duty_target_other_months.max,
        s.min_monthly_hours,
        s.max_monthly_hours,
        s.free_days_per_week.min,
        s.free_days_per_week.max,
        s.fairness_history_months
    );
    for message in s.rule_conflicts(12, 31, 8.0) {
        println!("Regelkonflikt: {message}");
    }
    for note in input.history.notes(true) {
        println!("Historie: {note}");
    }
    let names: Vec<String> = input.employees.iter().map(|e| e.id.clone()).collect();
    let alias = |id: &str| format!("MA{:02}", names.iter().position(|n| n == id).unwrap() + 1);
    let print = |label: &str, report: &PositionPlanReport| {
        println!(
            "== {label}: Bedarf {}, besetzt {}, offen {}, Fehler {}",
            report.summary.required_slots,
            report.summary.filled_slots,
            report.summary.open_slots,
            report.summary.errors
        );
        for st in report.employees.iter().filter(|st| st.plannable) {
            println!(
                "{}  Dienste {:>2}  Gesamt {:>6.1} h  Min {:>5.1}  fehlt {:>5.1} h  Ursache {:<28} frei {:>2}/{:>2} Tage = {:.2}/Woche ({}), Urlaub/Krank {}",
                alias(&st.employee_id),
                st.duties,
                st.total_hours,
                st.min_total_h,
                st.min_shortfall_h,
                st.min_shortfall_reason,
                st.free_days.free_days,
                st.free_days.reference_days,
                st.free_days_per_week,
                st.free_days_status,
                st.free_days.excluded_days
            );
        }
        for c in report.conflicts.iter().filter(|c| {
            matches!(
                c.code,
                ConflictCode::StructuralHoursGap
                    | ConflictCode::PlanningRuleConflict
                    | ConflictCode::FairnessHistoryNote
                    | ConflictCode::StructuralDutyGap
            )
        }) {
            println!("  [{:?}] {}", c.code, c.message);
        }
        let below = report
            .conflicts
            .iter()
            .filter(|c| c.code == ConflictCode::FreeDaysBelowRange)
            .count();
        println!("  Warnungen „zu wenige freie Tage“: {below}");
        let mut open: std::collections::BTreeMap<&str, u32> = Default::default();
        for item in report.coverage.iter().filter(|i| i.assigned < i.required) {
            *open.entry(item.code.as_str()).or_default() += item.required - item.assigned;
        }
        let eligible = |code: &str| {
            let id = &input
                .catalog
                .positions
                .iter()
                .find(|p| p.code == code)
                .unwrap()
                .id;
            input
                .permissions
                .iter()
                .filter(|p| p.allowed && &p.position_id == id)
                .count()
        };
        for (code, count) in &open {
            println!(
                "  offen {code}: {count} Plätze, berechtigt {}",
                eligible(code)
            );
        }
    };
    // Übernommener Plan (ohne Entwurf).
    print(
        "Übernommener Dienstplan",
        &validate_positions(&input, &[]).unwrap(),
    );
    // Neu generiert (nur nicht fixierte Plätze; fixierte Dienste bleiben).
    let (plan, m) = generate(&input);
    println!("Generiert: {} Entwurfsdienste", plan.assignments.len());
    print("Generierter Entwurf", &m.report);
    // Warum bleiben Plätze offen? Gründe der Generator-Diagnose (Summe).
    let mut reasons: std::collections::BTreeMap<String, u32> = Default::default();
    for slot in &plan.unfilled {
        for (reason, count) in &slot.reasons {
            *reasons.entry(reason.clone()).or_default() += count;
        }
    }
    println!(
        "Offene Plätze: {} – Gründe (Mitarbeiter × Platz): {reasons:?}",
        plan.unfilled.iter().map(|s| s.missing).sum::<u32>()
    );
    // Einträge je Mitarbeiter im Monat: leere Tage sind die einzigen planbaren.
    let month = super::calendar::MonthContext::new(2026, 12).unwrap();
    for employee in input.employees.iter().filter(|e| e.active) {
        let entries = |pick: &dyn Fn(&PositionEntryKind) -> bool| {
            input
                .fixed
                .iter()
                .filter(|f| f.employee_id == employee.id && month.contains(f.date) && pick(&f.kind))
                .count()
        };
        let free = entries(&|k| matches!(k, PositionEntryKind::Free));
        let all = entries(&|_| true);
        let wishes = input
            .wishes
            .iter()
            .filter(|w| w.employee_id == employee.id && month.contains(w.date))
            .count();
        println!(
            "{}  Einträge {all:>2} (davon Frei {free:>2}, auto aus Wunsch {}), leere Tage {:>2}, Wünsche {wishes}",
            alias(&employee.id),
            input
                .fixed
                .iter()
                .filter(|f| f.employee_id == employee.id && month.contains(f.date) && f.auto_from_wish)
                .count(),
            31 - all
        );
    }
}
