//! Tests der Qualitäts- und Belastungsanalyse (Phase 7 / Schritt 2).
//!
//! Die Analyse ist reine Auswertung: Die meisten Tests arbeiten mit von Hand
//! gebauten Plänen, damit jede Kennzahl exakt nachvollziehbar ist. Nur
//! erfundene Daten und temporäre Datenbanken.

use super::balance_fixtures::*;
use super::catalog::PLANNING_MODEL_POSITIONS;
use super::distribution::DistributionReport;
use super::model::Source;
use super::position_balance::{
    sequence_event_list, sequence_events, Duty, SequenceEventKind, SequenceEvents,
};
use super::position_generator::*;
use super::position_validate::*;
use super::quality::*;
use super::repository::*;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use chrono::Datelike;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

fn assign(employee: &str, day: u32, position: &str) -> PositionAssignment {
    PositionAssignment {
        employee_id: employee.into(),
        date: d(day),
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

fn emp<'a>(q: &'a QualityReport, id: &str) -> &'a EmployeeQuality {
    q.employees.iter().find(|e| e.employee_id == id).unwrap()
}

fn generated(input: &PositionPlanningInput, seed: u64) -> Vec<PositionAssignment> {
    let config = PositionSearchConfig {
        seed,
        max_iterations: 6_000,
        time_budget_ms: 60_000,
    };
    generate_positions(input, &config, &mut |_| {})
        .unwrap()
        .assignments
}

fn dim<'a>(q: &'a QualityReport, key: &str) -> &'a DimensionQuality {
    q.team.dimensions.iter().find(|x| x.key == key).unwrap()
}

// ---------------------------------------------------------------------------
// 1 Stundenverteilung
// ---------------------------------------------------------------------------

#[test]
fn hours_include_credit_target_and_difference() {
    let mut input = uniform16();
    for day in [1, 2] {
        input
            .fixed
            .push(fixed("e02", d(day), PositionEntryKind::Vacation));
    }
    input
        .fixed
        .push(fixed("e02", d(3), PositionEntryKind::Sick));
    // „Frei“ zählt 0 Stunden.
    input
        .fixed
        .push(fixed("e03", d(1), PositionEntryKind::Free));
    let plan = vec![
        assign("e02", 7, "f1"),
        assign("e02", 8, "f1"),
        assign("e03", 7, "f2"),
    ];
    let (report, _, q) = analyze(&input, &plan);
    let e02 = &emp(&q, "e02").hours;
    assert_eq!(e02.credit_h, 24.0, "2 × Urlaub + 1 × Krank je 8 h");
    assert_eq!(e02.worked_h, 16.0);
    assert_eq!(e02.total_h, 40.0);
    assert_eq!((e02.target_h, e02.difference_h), (176.0, -136.0));
    assert_eq!(e02.status, "Unterdeckung");
    let e03 = &emp(&q, "e03").hours;
    assert_eq!((e03.credit_h, e03.worked_h, e03.total_h), (0.0, 8.0, 8.0));
    // Werte stammen aus der Validierung, nicht aus einer zweiten Rechnung.
    let stats = report
        .employees
        .iter()
        .find(|s| s.employee_id == "e02")
        .unwrap();
    assert_eq!(e02.total_h, stats.total_hours);
    assert_eq!(e02.difference_h, stats.deviation_hours);
}

#[test]
fn hours_over_target_is_labelled_and_capped_at_184() {
    let mut input = uniform16();
    for day in (1..=31)
        .map(d)
        .filter(|x| !matches!(x.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun))
        .take(23)
    {
        input
            .fixed
            .push(fixed("e04", day, work("f2", "F2", 360, 480, false)));
    }
    let (_, _, q) = analyze(&input, &[]);
    let h = &emp(&q, "e04").hours;
    assert_eq!((h.total_h, h.difference_h), (184.0, 8.0));
    assert_eq!(h.status, "Überschreitung");
}

// ---------------------------------------------------------------------------
// 2 Mitarbeiter ohne Berechtigungen
// ---------------------------------------------------------------------------

#[test]
fn employees_without_permissions_are_not_compared() {
    let mut input = uniform16();
    input.permissions.retain(|p| p.employee_id != "e16");
    let plan = generated(&input, 1);
    let (_, d, q) = analyze(&input, &plan);
    let e = emp(&q, "e16");
    assert!(e.hours.team_deviation.is_none());
    assert!(e.nights.is_none() && e.saturdays.is_none() && e.sundays.is_none());
    assert!(e
        .positions
        .iter()
        .all(|p| !p.permitted && p.deviation.is_none()));
    assert_eq!(e.positions_level, None);
    // Keine falsche Abweichungswarnung, aber ein Hinweis.
    assert!(!q
        .findings
        .iter()
        .any(|f| f.employee_id.as_deref() == Some("e16") && f.class == FindingClass::Deviation));
    let notice = q
        .findings
        .iter()
        .find(|f| f.employee_id.as_deref() == Some("e16") && f.class == FindingClass::Notice)
        .expect("Hinweis auf fehlende Berechtigung");
    assert!(notice.message.contains("keine Einsatzberechtigung"));
    // Die Vergleichsgruppe enthält ihn nicht (15 von 16).
    assert_eq!(dim(&q, "hours").members, 15);
    assert_eq!(d.summary.hours.members, 15);
}

// ---------------------------------------------------------------------------
// 3 Nacht in vergleichbaren Gruppen
// ---------------------------------------------------------------------------

#[test]
fn nights_are_compared_only_within_the_eligible_group() {
    let input = team14();
    let plan = generated(&input, 1);
    let (report, d, q) = analyze(&input, &plan);
    assert_eq!(report.summary.errors, 0);
    let members: Vec<&str> = q
        .employees
        .iter()
        .filter(|e| e.nights.is_some())
        .map(|e| e.employee_id.as_str())
        .collect();
    assert_eq!(members, vec!["e01", "e02", "e05", "e09", "e12", "e13"]);
    assert_eq!(dim(&q, "nights").members, 6);
    // Faire Anteile stammen unverändert aus der Verteilungsübersicht.
    for row in &d.employees {
        let nights = emp(&q, &row.employee_id).nights;
        assert_eq!(nights.map(|n| n.expected), row.nights_expected);
        assert_eq!(
            nights.map(|n| n.actual),
            row.nights_expected.map(|_| row.nights as f64)
        );
    }
    // Vollständiger Plan: Soll und Ist summieren sich über die Gruppe gleich.
    if report.summary.open_slots == 0 {
        let sum: f64 = q
            .employees
            .iter()
            .filter_map(|e| e.nights)
            .map(|n| n.deviation)
            .sum();
        assert!(sum.abs() < 1e-6, "Σ Abweichung {sum}");
    }
}

// ---------------------------------------------------------------------------
// 4 Samstag und Sonntag getrennt
// ---------------------------------------------------------------------------

#[test]
fn saturdays_and_sundays_are_evaluated_separately() {
    let input = uniform16();
    let plan = vec![
        assign("e01", 5, "f1"),
        assign("e01", 12, "f1"),
        assign("e02", 6, "f1"),
    ];
    let (_, _, q) = analyze(&input, &plan);
    let e01 = emp(&q, "e01");
    let e02 = emp(&q, "e02");
    assert_eq!(e01.saturdays.unwrap().actual, 2.0);
    assert_eq!(e01.sundays.unwrap().actual, 0.0);
    assert_eq!(e02.saturdays.unwrap().actual, 0.0);
    assert_eq!(e02.sundays.unwrap().actual, 1.0);
    // Getrennte Teamkennzahlen, keine zusammengefasste Wochenendzahl.
    let keys: Vec<&str> = q.team.dimensions.iter().map(|d| d.key.as_str()).collect();
    assert_eq!(
        keys,
        vec!["hours", "nights", "saturdays", "sundays", "positions"]
    );
    assert!(!keys.contains(&"weekends"));
}

// ---------------------------------------------------------------------------
// 5 Positionsverteilung mit unterschiedlichen Berechtigungen
// ---------------------------------------------------------------------------

#[test]
fn position_distribution_respects_permission_groups() {
    let input = team14();
    let plan = generated(&input, 1);
    let (_, _, q) = analyze(&input, &plan);
    let e08 = emp(&q, "e08");
    // e08 darf nur A1: nur dort vergleichbar, sonst „–“.
    for p in &e08.positions {
        if p.code == "A1" {
            assert!(p.permitted && p.deviation.is_some());
        } else {
            assert!(
                !p.permitted && p.deviation.is_none() && p.count == 0,
                "{}",
                p.code
            );
        }
    }
    let e14 = emp(&q, "e14");
    let a1 = |e: &EmployeeQuality| {
        e.positions
            .iter()
            .find(|p| p.code == "A1")
            .unwrap()
            .deviation
            .unwrap()
    };
    // Der beschränkte Mitarbeiter hat den deutlich größeren fairen Anteil.
    assert!(a1(e08).expected > 3.0 * a1(e14).expected);
    assert!(e08.positions_level.is_some());
}

// ---------------------------------------------------------------------------
// 6 Ergonomie ohne harte Regelverletzung / 7 echte Regelverletzungen
// ---------------------------------------------------------------------------

#[test]
fn ergonomic_findings_are_not_rule_violations() {
    let input = uniform16();
    // Zulässig: einzelne Nacht (10.12.), danach Früh nach zwei freien Tagen,
    // ein Schichtwechsel Früh → Spät und ein Positionswechsel.
    let plan = vec![
        assign("e01", 10, "n1"),
        assign("e01", 14, "f1"),
        assign("e01", 15, "s1"),
        assign("e01", 16, "s2"),
    ];
    let (report, _, q) = analyze(&input, &plan);
    assert_eq!(report.summary.errors, 0, "keine harte Regelverletzung");
    assert_eq!(q.team.violations, 0);
    assert!(!q
        .findings
        .iter()
        .any(|f| f.class == FindingClass::Violation));
    let e = emp(&q, "e01");
    assert_eq!(e.events.single_nights, 1);
    assert!(e.events.shift_changes >= 1 && e.events.position_changes >= 1);
    // Einzelne Nacht: ergonomische Auffälligkeit; Wechsel: nur weniger günstig.
    let notable = q
        .findings
        .iter()
        .find(|f| f.class == FindingClass::Notable)
        .unwrap();
    assert!(notable.message.contains("einzelne Nächte"));
    assert!(e
        .sequence
        .iter()
        .any(|s| s.notable && s.kind == SequenceEventKind::SingleNight));
    assert!(e
        .sequence
        .iter()
        .any(|s| !s.notable && s.kind == SequenceEventKind::ShiftChange));
    assert!(e
        .sequence
        .iter()
        .any(|s| !s.notable && s.kind == SequenceEventKind::PositionChange));
}

#[test]
fn real_rule_violations_are_reported_separately() {
    let input = uniform16();
    // Vier Nächte am Stück (höchstens drei) und Dienst direkt nach dem Block.
    let plan = vec![
        assign("e01", 10, "n1"),
        assign("e01", 11, "n1"),
        assign("e01", 12, "n1"),
        assign("e01", 13, "n1"),
        assign("e01", 14, "f1"),
    ];
    let (report, _, q) = analyze(&input, &plan);
    assert!(report.summary.errors >= 2);
    assert_eq!(q.team.violations, report.summary.errors);
    assert_eq!(q.team.status, super::validate::PlanStatus::Invalid);
    let violations: Vec<&Finding> = q
        .findings
        .iter()
        .filter(|f| f.class == FindingClass::Violation)
        .collect();
    assert_eq!(violations.len() as u32, report.summary.errors);
    assert!(violations
        .iter()
        .any(|f| f.message.contains("Nachtdienste am Stück")));
    assert!(violations
        .iter()
        .all(|f| f.employee_id.as_deref() == Some("e01")));
    // Der Nachtblock zeigt die verletzte Erholung.
    let block = q
        .night_blocks
        .iter()
        .find(|b| b.employee_id == "e01")
        .unwrap();
    assert_eq!((block.length, block.free_days_after), (4, 0));
    assert_eq!(block.recovery, Recovery::Violation);
    // Weiche Auffälligkeiten sind nie als Verletzung eingestuft.
    assert!(q
        .findings
        .iter()
        .filter(|f| f.class == FindingClass::Notable)
        .all(|f| !violations.iter().any(|v| v.message == f.message)));
}

#[test]
fn night_blocks_show_recovery_including_previous_month() {
    let mut input = uniform16();
    for day in [28, 29, 30] {
        input.fixed.push(fixed(
            "e01",
            date(2026, 11, day),
            work("n1", "N1", 1320, 480, true),
        ));
    }
    // Nächste Arbeit am 3.12.: genau zwei freie Tage (1. und 2.) = Mindestpause.
    let plan = vec![
        assign("e01", 3, "f1"),
        assign("e02", 5, "n1"),
        assign("e02", 6, "n1"),
    ];
    let (report, _, q) = analyze(&input, &plan);
    assert_eq!(report.summary.errors, 0);
    let previous = q
        .night_blocks
        .iter()
        .find(|b| b.employee_id == "e01")
        .expect("Block aus dem Vormonat mit Erholung im Planungsmonat");
    assert_eq!((previous.length, previous.free_days_after), (3, 2));
    assert_eq!(previous.required_free_days, 2);
    assert_eq!(previous.recovery, Recovery::Minimum);
    assert!(previous.followed_by_duty);
    // Zwei Nächte, danach kein Dienst im Fenster: ausreichend.
    let e02 = q
        .night_blocks
        .iter()
        .find(|b| b.employee_id == "e02")
        .unwrap();
    assert_eq!((e02.length, e02.recovery), (2, Recovery::Comfortable));
}

// ---------------------------------------------------------------------------
// 8 Offene Positionen / 9 Inaktive Mitarbeiter
// ---------------------------------------------------------------------------

#[test]
fn open_positions_are_counted_without_being_violations() {
    let input = uniform16();
    let plan = vec![assign("e01", 7, "f1")];
    let (report, _, q) = analyze(&input, &plan);
    assert!(q.team.open_positions > 0);
    assert_eq!(q.team.open_positions, report.summary.open_slots);
    assert_eq!(q.team.violations, 0);
    assert_eq!(q.team.status, super::validate::PlanStatus::Incomplete);
    assert!(q.team.warnings >= 1);
}

#[test]
fn inactive_employees_have_no_target_and_no_comparison() {
    let mut input = uniform16();
    input.employees[15].active = false; // e16
                                        // Ein historischer Dienst eines inaktiven Mitarbeiters bleibt sichtbar.
    input
        .fixed
        .push(fixed("e16", d(4), work("f1", "F1", 360, 480, false)));
    let plan = generated(&input, 2);
    let (_, _, q) = analyze(&input, &plan);
    let e = emp(&q, "e16");
    assert!(!e.active && !e.plannable);
    assert_eq!(e.hours.target_h, 0.0);
    assert_eq!(e.hours.status, "kein Planungsziel");
    assert!(e.hours.team_deviation.is_none() && e.nights.is_none());
    assert_eq!(dim(&q, "hours").members, 15);
    assert!(!q
        .findings
        .iter()
        .any(|f| f.employee_id.as_deref() == Some("e16")
            && matches!(f.class, FindingClass::Deviation | FindingClass::Notice)));
    // Inaktive ohne Einträge erscheinen gar nicht.
    let mut none = uniform16();
    none.employees[14].active = false; // e15
    let (_, _, q) = analyze(&none, &generated(&none, 1));
    assert!(q.employees.iter().all(|e| e.employee_id != "e15"));
}

// ---------------------------------------------------------------------------
// 10 ältere Entwürfe
// ---------------------------------------------------------------------------

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-quality-{name}-{}-{nanos}",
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

fn table_dump(connection: &Connection) -> Vec<String> {
    let mut rows = Vec::new();
    for sql in [
        "SELECT id || '|' || report_json || '|' || is_stale FROM schedule_drafts ORDER BY id",
        "SELECT draft_id || '|' || employee_id || '|' || shift_date || '|' || shift_type || '|' || IFNULL(position_id, '-') FROM schedule_draft_assignments ORDER BY 1",
        "SELECT id || '|' || employee_id || '|' || shift_date || '|' || shift_type FROM shifts ORDER BY id",
    ] {
        let mut statement = connection.prepare(sql).unwrap();
        rows.extend(
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .map(Result::unwrap),
        );
    }
    rows
}

#[test]
fn older_drafts_without_analysis_still_load_and_are_completed_read_only() {
    let mut connection = database("old");
    let detail = generate_position_draft(&mut connection, 2026, 12, 3, &mut |_| {}).unwrap();
    assert!(detail.report.quality.is_some() && detail.report.distribution.is_some());

    // Gespeicherter Bericht eines älteren Entwurfs: ohne beide Felder.
    let mut value = serde_json::to_value(&detail.report).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("quality");
    object.remove("distribution");
    let old: DraftReport = serde_json::from_value(value.clone()).unwrap();
    assert!(old.quality.is_none() && old.distribution.is_none() && old.position.is_some());
    connection
        .execute(
            "UPDATE schedule_drafts SET report_json = ?1 WHERE id = ?2",
            params![serde_json::to_string(&old).unwrap(), detail.draft.id],
        )
        .unwrap();
    let before = table_dump(&connection);

    // Laden ergänzt die Analyse im Speicher – ohne etwas zu schreiben.
    let loaded = get_draft(&connection, &detail.draft.id).unwrap();
    assert!(
        loaded.report.quality.is_some(),
        "Analyse im Speicher ergänzt"
    );
    assert!(loaded.report.distribution.is_some());
    assert_eq!(table_dump(&connection), before, "keine Schreibzugriffe");
    // Dieselbe Analyse wie beim Erzeugen (gleicher Plan, gleiche Daten).
    assert_eq!(loaded.report.quality, detail.report.quality);

    // Veraltete Entwürfe werden nicht ergänzt (und laden trotzdem fehlerfrei).
    connection
        .execute(
            "UPDATE employee_position_permissions SET allowed = 0 WHERE employee_id = 'e01' AND position_id = \
             (SELECT id FROM positions WHERE code = 'LF')",
            [],
        )
        .unwrap();
    let stale = get_draft(&connection, &detail.draft.id).unwrap();
    assert!(stale.draft.is_stale);
    assert!(stale.report.quality.is_none());
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_POSITIONS);
}

#[test]
fn transitional_model_reports_have_no_analysis() {
    let mut connection = database("model3");
    let detail = generate_draft(&mut connection, 2026, 12, 1, &mut |_| {}).unwrap();
    assert!(detail.report.quality.is_none());
    assert!(detail.report.distribution.is_none());
    let loaded = get_draft(&connection, &detail.draft.id).unwrap();
    assert!(loaded.report.quality.is_none());
}

// ---------------------------------------------------------------------------
// 11 deterministisch / 12 keine Veränderung / Konsistenz
// ---------------------------------------------------------------------------

#[test]
fn analysis_is_deterministic_and_does_not_change_the_plan() {
    let input = team14_busy();
    let plan = generated(&input, 4);
    let input_before = input.clone();
    let plan_before = plan.clone();
    let (_, d1, q1) = analyze(&input, &plan);
    let (_, d2, q2) = analyze(&input, &plan);
    assert_eq!(q1, q2);
    assert_eq!(d1, d2);
    assert_eq!(plan, plan_before, "Zuweisungen unverändert");
    assert_eq!(input.fixed, input_before.fixed);
    assert_eq!(input.permissions, input_before.permissions);
    assert_eq!(input.wishes, input_before.wishes);
    // Reihenfolge der Mitarbeiter stabil (alphabetisch).
    let names: Vec<String> = q1.employees.iter().map(|e| e.name.to_lowercase()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}

#[test]
fn analysis_is_consistent_with_existing_figures() {
    let input = team14_busy();
    let plan = generated(&input, 2);
    let (report, d, q) = analyze(&input, &plan);
    // Teamzahlen stammen aus der Validierung und der Verteilungsübersicht.
    assert_eq!(q.team.violations, report.summary.errors);
    assert_eq!(q.team.warnings, report.summary.warnings);
    assert_eq!(q.team.open_positions, report.summary.open_slots);
    let ev = &d.summary.events;
    assert_eq!(
        q.team.notable,
        ev.single_nights + ev.third_nights + ev.sixth_days + ev.night_day_changes
    );
    // Einzelereignisse ergeben exakt die vorhandenen Zähler je Mitarbeiter.
    let mut notable = 0;
    for e in &q.employees {
        let counted = e
            .sequence
            .iter()
            .fold(SequenceEvents::default(), |mut acc, s| {
                let one = SequenceEvents::from_list(&[super::position_balance::SequenceEvent {
                    kind: s.kind,
                    index: 0,
                }]);
                acc.add(&one);
                acc
            });
        assert_eq!(counted, e.events, "{}", e.name);
        notable += e.sequence.iter().filter(|s| s.notable).count() as u32;
    }
    assert_eq!(notable, q.team.notable);
    // Streuung = Wurzel der vorhandenen Kosten.
    assert!((dim(&q, "hours").rms_deviation - d.summary.costs.hours.sqrt()).abs() < 1e-12);
    assert!((dim(&q, "nights").rms_deviation - d.summary.costs.nights.sqrt()).abs() < 1e-12);
    // Abweichungen sind nie als Fehler eingestuft.
    assert!(q
        .findings
        .iter()
        .filter(|f| f.class == FindingClass::Deviation)
        .all(|f| f.dimension.is_some() && f.employee_id.is_some()));
}

#[test]
fn level_thresholds_classify_deviations() {
    assert_eq!(level_of(0.0), QualityLevel::Balanced);
    assert_eq!(level_of(-1.0), QualityLevel::Balanced);
    assert_eq!(level_of(1.01), QualityLevel::Slight);
    assert_eq!(level_of(-2.0), QualityLevel::Slight);
    assert_eq!(level_of(2.4), QualityLevel::Clear);
}

#[test]
fn event_list_matches_the_counters_used_by_the_generator() {
    // Die Zähler der Bewertung sind exakt die der Ereignisliste.
    let window = 38;
    let dates: Vec<chrono::NaiveDate> = (0..window)
        .map(|i| date(2026, 11, 24) + chrono::Duration::days(i as i64))
        .collect();
    let duty = |night: bool, start: i64, shift: usize, position: usize| {
        Some(Duty {
            shift: Some(shift),
            position: Some(position),
            start_min: start,
            night,
        })
    };
    let mut duties: Vec<Option<Duty>> = vec![None; window];
    duties[8] = duty(false, 840, 1, 3);
    duties[9] = duty(false, 360, 0, 0);
    duties[12] = duty(true, 1320, 2, 6);
    duties[14] = duty(true, 1320, 2, 6);
    duties[15] = duty(true, 1320, 2, 7);
    duties[16] = duty(true, 1320, 2, 6);
    let absent = vec![false; window];
    let month = 7..38;
    let list = sequence_event_list(&duties, &absent, &dates, month.clone());
    assert_eq!(
        SequenceEvents::from_list(&list),
        sequence_events(&duties, &absent, &dates, month)
    );
    assert!(list
        .iter()
        .any(|e| e.kind == SequenceEventKind::SingleNight && e.index == 12));
    assert!(list
        .iter()
        .any(|e| e.kind == SequenceEventKind::ThirdNight && e.index == 16));
    assert!(list
        .iter()
        .any(|e| e.kind == SequenceEventKind::BackwardRotation && e.index == 8));
    assert!(SequenceEventKind::SingleNight.is_notable());
    assert!(!SequenceEventKind::ShiftChange.is_notable());
}

/// Anker: Die Auswertung der Dienstfolgen darf das Balanced-Profil nicht
/// verändern (Fingerabdrücke vor dem Umbau der Ereignisbestimmung gemessen).
#[test]
fn balanced_profile_results_are_unchanged() {
    let cases: [(&str, PositionPlanningInput, u64, u64); 3] = [
        ("team14", team14(), 1, 0xa3fb986ac703b563),
        // Phase 7 / Dienstziel-Logik: neu festgelegt, weil das Standardprofil keine harte
        // Stundenobergrenze mehr kennt (früher: 0xf75f6b7982d54370).
        ("team14_busy", team14_busy(), 2, 0x23f3b6f6fba4d197),
        ("uniform16", uniform16(), 1, 0x1cae004b2cacd547),
    ];
    for (name, input, seed, expected) in cases {
        let config = PositionSearchConfig {
            seed,
            max_iterations: 8_000,
            time_budget_ms: 60_000,
        };
        let plan = generate_positions(&input, &config, &mut |_| {}).unwrap();
        assert_eq!(
            super::balance_fixtures::fingerprint(&plan),
            expected,
            "{name} Seed {seed}"
        );
    }
}
