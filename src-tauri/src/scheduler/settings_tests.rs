//! Planungseinstellungen (Modell 2) auf Datenbankebene: Standardwerte ohne
//! gespeicherte Einstellungen, Fingerprint und Schnappschuss offener Entwürfe,
//! Besetzung je Tagestyp in Generator und Validierung, Stundenobergrenze,
//! Hinweise zu Berechtigungen – Modell 3 und freigegebene Pläne unverändert.
//! Nur erfundene Daten und temporäre Datenbanken.

use super::calendar::MonthContext;
use super::catalog::PLANNING_MODEL_POSITIONS;
use super::model::PlannerConfig;
use super::planning_settings::{PlanningSettings, PositionStaffing};
use super::release::{approve_draft, month_releases, ReleaseOutcomeKind};
use super::repository::load_planning_input;
use super::repository::*;
use super::settings_repository::*;
use super::targets::DutyTargetRange;
use super::vacation_planning_tests::{database, set_nrw};
use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::{params, Connection};

const MODEL_TRANSITIONAL: i64 = 3;

fn december() -> MonthContext {
    MonthContext::new(2026, 12).unwrap()
}

fn position_id(c: &Connection, code: &str) -> String {
    c.query_row(
        "SELECT id FROM positions WHERE code = ?1",
        params![code],
        |row| row.get(0),
    )
    .unwrap()
}

fn generate(c: &mut Connection, seed: u64) -> DraftDetail {
    generate_position_draft(c, 2026, 12, seed, &mut |_| {}).unwrap()
}

fn stored_rows(c: &Connection) -> i64 {
    c.query_row(
        "SELECT COUNT(*) FROM app_settings WHERE key = ?1",
        params![SETTINGS_KEY],
        |row| row.get(0),
    )
    .unwrap()
}

fn custom() -> PlanningSettings {
    PlanningSettings {
        max_monthly_hours: 190.0,
        ..PlanningSettings::default()
    }
}

#[test]
fn without_stored_settings_the_defaults_apply_and_nothing_is_written() {
    let c = database("set-default");
    assert_eq!(
        load_planning_settings(&c).unwrap(),
        PlanningSettings::default()
    );
    let before = fingerprint_for_model(&c, &december(), PLANNING_MODEL_POSITIONS).unwrap();
    // Speichern der Standardwerte legt keine Zeile an und ändert den Fingerprint nicht.
    save_planning_settings(&c, &PlanningSettings::default()).unwrap();
    assert_eq!(stored_rows(&c), 0);
    assert_eq!(
        fingerprint_for_model(&c, &december(), PLANNING_MODEL_POSITIONS).unwrap(),
        before
    );
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    assert_eq!(input.settings, PlanningSettings::default());
    let overview = planning_settings_overview(&c).unwrap();
    assert!(overview.is_default);
    assert_eq!(overview.settings, overview.defaults);
}

#[test]
fn stored_settings_round_trip_and_reset_removes_them() {
    let c = database("set-roundtrip");
    let lf = position_id(&c, "LF");
    let settings = PlanningSettings {
        duty_target_february: DutyTargetRange { min: 18, max: 20 },
        duty_target_other_months: DutyTargetRange { min: 22, max: 24 },
        max_monthly_hours: 176.0,
        min_monthly_hours: 170.0,
        free_days_per_week: crate::scheduler::planning_settings::FreeDaysRange {
            min: 1.0,
            max: 2.5,
        },
        fairness_history_months: 6,
        staffing: vec![
            PositionStaffing {
                position_id: lf.clone(),
                saturday: Some(2),
                ..PositionStaffing::default()
            },
            // Leere Einträge und unbekannte Positionen werden nicht gespeichert.
            PositionStaffing {
                position_id: "gibt-es-nicht".into(),
                weekday: Some(3),
                ..PositionStaffing::default()
            },
            PositionStaffing {
                position_id: position_id(&c, "LS"),
                ..PositionStaffing::default()
            },
        ],
    };
    let saved = save_planning_settings(&c, &settings).unwrap();
    assert_eq!(stored_rows(&c), 1);
    assert_eq!(saved.staffing.len(), 1);
    assert_eq!(saved.staffing[0].position_id, lf);
    assert_eq!(load_planning_settings(&c).unwrap(), saved);

    save_planning_settings(&c, &PlanningSettings::default()).unwrap();
    assert_eq!(stored_rows(&c), 0);
}

#[test]
fn invalid_settings_are_rejected_and_nothing_changes() {
    let c = database("set-invalid");
    let bad = PlanningSettings {
        duty_target_other_months: DutyTargetRange { min: 27, max: 26 },
        ..PlanningSettings::default()
    };
    assert!(save_planning_settings(&c, &bad).is_err());
    assert_eq!(stored_rows(&c), 0);
}

#[test]
fn a_corrupt_stored_value_is_reported_not_silently_replaced() {
    let c = database("set-corrupt");
    c.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, 'kein json')",
        params![SETTINGS_KEY],
    )
    .unwrap();
    assert!(load_planning_settings(&c)
        .unwrap_err()
        .contains("fehlerhaft"));
}

#[test]
fn a_generated_draft_stores_a_settings_snapshot() {
    let mut c = database("set-snapshot");
    let detail = generate(&mut c, 1);
    let snapshot = detail.settings_snapshot.expect("Schnappschuss");
    assert!(snapshot.is_default);
    assert_eq!(snapshot.settings, PlanningSettings::default());
    assert_eq!(snapshot.hash, PlanningSettings::default().hash());

    save_planning_settings(&c, &custom()).unwrap();
    let detail = generate(&mut c, 2);
    let snapshot = detail.settings_snapshot.expect("Schnappschuss");
    assert!(!snapshot.is_default);
    assert_eq!(snapshot.settings.max_monthly_hours, 190.0);
    assert_eq!(snapshot.hash, custom().hash());
}

#[test]
fn changing_settings_makes_open_model_2_drafts_stale_and_revalidation_restores_them() {
    let mut c = database("set-stale");
    let id = generate(&mut c, 1).draft.id;
    assert!(!get_draft(&c, &id).unwrap().draft.is_stale);

    save_planning_settings(&c, &custom()).unwrap();
    let detail = get_draft(&c, &id).unwrap();
    assert!(detail.draft.is_stale, "Einstellungsänderung → veraltet");
    // Der Schnappschuss bleibt der Stand der Erzeugung.
    assert!(detail.settings_snapshot.unwrap().is_default);

    let detail = revalidate_draft(&mut c, &id).unwrap();
    assert!(!detail.draft.is_stale);
    let snapshot = detail.settings_snapshot.unwrap();
    assert_eq!(snapshot.hash, custom().hash(), "Schnappschuss neu gesetzt");

    // Zurück auf Standard: erneut veraltet (Einstellungen haben sich geändert).
    save_planning_settings(&c, &PlanningSettings::default()).unwrap();
    assert!(get_draft(&c, &id).unwrap().draft.is_stale);
}

#[test]
fn model_3_fingerprints_follow_only_the_maximum_hours() {
    let c = database("set-model3");
    let model3 = || fingerprint_for_model(&c, &december(), MODEL_TRANSITIONAL).unwrap();
    let before = model3();

    // Andere Einstellungen betreffen das Übergangsmodell nicht.
    let mut settings = PlanningSettings::default();
    settings.min_monthly_hours = 100.0;
    save_planning_settings(&c, &settings).unwrap();
    assert_eq!(model3(), before);

    settings.max_monthly_hours = 192.0;
    save_planning_settings(&c, &settings).unwrap();
    assert_ne!(model3(), before);
    let input = load_planning_input(&c, 2026, 12, PlannerConfig::default()).unwrap();
    assert_eq!(input.config.over_target_tolerance_h, 16.0);
}

#[test]
fn released_plans_are_not_changed_by_settings() {
    let mut c = database("set-released");
    let id = generate(&mut c, 1).draft.id;
    let outcome = approve_draft(&mut c, &id, true).unwrap();
    assert_eq!(
        outcome.outcome,
        ReleaseOutcomeKind::Released,
        "{}",
        outcome.message
    );
    let release = outcome.release.unwrap();
    let shifts_before: Vec<(String, String, String)> = c
        .prepare("SELECT employee_id, shift_date, shift_type FROM shifts ORDER BY 1, 2")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();

    let lf = position_id(&c, "LF");
    save_planning_settings(
        &c,
        &PlanningSettings {
            max_monthly_hours: 100.0,
            min_monthly_hours: 0.0,
            staffing: vec![PositionStaffing {
                position_id: lf,
                weekday: Some(3),
                ..PositionStaffing::default()
            }],
            ..PlanningSettings::default()
        },
    )
    .unwrap();

    let shifts_after: Vec<(String, String, String)> = c
        .prepare("SELECT employee_id, shift_date, shift_type FROM shifts ORDER BY 1, 2")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(shifts_before, shifts_after, "Dienste unverändert");
    let months = month_releases(&c, 2026, 12).unwrap();
    assert!(months.locked, "Monat bleibt gesperrt");
    let active = months.active.expect("aktive Freigabe");
    assert_eq!(active.id, release.id);
    assert_eq!(active.content_hash, release.content_hash);
    assert_eq!(active.fingerprint, release.fingerprint);
    // Neu generieren bleibt gesperrt.
    assert!(generate_position_draft(&mut c, 2026, 12, 3, &mut |_| {}).is_err());
}

#[test]
fn staffing_per_day_type_is_used_identically_by_generator_and_validation() {
    let mut c = database("set-staffing");
    set_nrw(&c); // 25./26.12. sind Feiertage
    let lf = position_id(&c, "LF");
    let ls = position_id(&c, "LS");
    let base = load_position_planning_input(&c, 2026, 12).unwrap();
    let base_report = super::position_validate::validate_positions(&base, &[]).unwrap();

    save_planning_settings(
        &c,
        &PlanningSettings {
            staffing: vec![
                PositionStaffing {
                    position_id: lf.clone(),
                    weekday: Some(2),
                    saturday: Some(0),
                    sunday: Some(0),
                    holiday: Some(0),
                },
                PositionStaffing {
                    position_id: ls.clone(),
                    holiday: Some(2),
                    ..PositionStaffing::default()
                },
            ],
            ..PlanningSettings::default()
        },
    )
    .unwrap();
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    let report = super::position_validate::validate_positions(&input, &[]).unwrap();

    let context = december();
    let is_holiday = |date: NaiveDate| date.day() == 25 || date.day() == 26;
    let lf_weekdays = context
        .month_dates()
        .into_iter()
        .filter(|d| !matches!(d.weekday(), Weekday::Sat | Weekday::Sun) && !is_holiday(*d))
        .count() as u32;
    // LF: +1 an jedem normalen Wochentag, 0 statt 1 an Sa/So/Feiertagen.
    // LS: +1 an den beiden Feiertagen.
    let weekend_or_holiday = 31 - lf_weekdays;
    assert_eq!(
        report.summary.required_slots,
        base_report.summary.required_slots + lf_weekdays - weekend_or_holiday + 2
    );
    for cov in &report.coverage {
        if cov.position_id == lf {
            let expected = if is_holiday(cov.date)
                || matches!(cov.date.weekday(), Weekday::Sat | Weekday::Sun)
            {
                0
            } else {
                2
            };
            assert_eq!(cov.required, expected, "{}", cov.date);
        }
        if cov.position_id == ls && is_holiday(cov.date) {
            assert_eq!(cov.required, 2, "{}", cov.date);
        }
    }

    // Der Generator nutzt denselben Bedarf: keine LF-Dienste an Wochenenden
    // und Feiertagen, höchstens 2 an Wochentagen; der Bericht bestätigt das.
    let detail = generate(&mut c, 5);
    let mut lf_per_day = std::collections::BTreeMap::new();
    for a in &detail.position_assignments {
        if a.position_id == lf {
            *lf_per_day.entry(a.date).or_insert(0u32) += 1;
        }
    }
    for (date, count) in &lf_per_day {
        assert!(
            !is_holiday(*date) && !matches!(date.weekday(), Weekday::Sat | Weekday::Sun),
            "LF am {date}"
        );
        assert!(*count <= 2);
    }
    let position = detail.report.position.unwrap();
    assert_eq!(
        position.summary.required_slots,
        report.summary.required_slots
    );
    assert!(
        !position
            .conflicts
            .iter()
            .any(|c| c.code == super::model::ConflictCode::PositionOverstaffed),
        "Generator plant nicht über den eingestellten Bedarf"
    );
}

#[test]
fn the_hard_hours_cap_follows_the_setting_in_generator_and_report() {
    let mut c = database("set-cap");
    save_planning_settings(
        &c,
        &PlanningSettings {
            max_monthly_hours: 120.0,
            min_monthly_hours: 0.0,
            ..PlanningSettings::default()
        },
    )
    .unwrap();
    let detail = generate(&mut c, 1);
    let report = detail.report.position.unwrap();
    for stats in report.employees.iter().filter(|s| s.plannable) {
        assert_eq!(stats.target.max_total_h, 120.0);
        assert!(
            stats.total_hours <= 120.0 + 1e-9,
            "{}: {} h",
            stats.employee_id,
            stats.total_hours
        );
    }
}

#[test]
fn the_default_cap_is_unchanged_at_184_hours() {
    let mut c = database("set-cap-default");
    let report = generate(&mut c, 1).report.position.unwrap();
    for stats in report.employees.iter().filter(|s| s.plannable) {
        assert_eq!(stats.target.max_total_h, 184.0);
        assert!(stats.total_hours <= 184.0 + 1e-9);
    }
}

#[test]
fn duty_targets_from_the_settings_appear_in_the_report() {
    let c = database("set-targets");
    save_planning_settings(
        &c,
        &PlanningSettings {
            duty_target_february: DutyTargetRange { min: 17, max: 19 },
            duty_target_other_months: DutyTargetRange { min: 21, max: 23 },
            ..PlanningSettings::default()
        },
    )
    .unwrap();
    for (month, expected) in [
        (12, DutyTargetRange { min: 21, max: 23 }),
        (2, DutyTargetRange { min: 17, max: 19 }),
    ] {
        let year = if month == 2 { 2027 } else { 2026 };
        let input = load_position_planning_input(&c, year, month).unwrap();
        let report = super::position_validate::validate_positions(&input, &[]).unwrap();
        for stats in report.employees.iter().filter(|s| s.plannable) {
            assert_eq!(stats.duty_target, Some(expected), "{month}");
        }
    }
}

#[test]
fn settings_do_not_bypass_permissions_and_show_a_hint_for_few_eligible_employees() {
    let mut c = database("set-hint");
    let lf = position_id(&c, "LF");
    // Nur noch e01 darf LF.
    c.execute(
        "UPDATE employee_position_permissions SET allowed = 0 WHERE position_id = ?1 AND employee_id <> 'e01'",
        params![lf],
    )
    .unwrap();
    let permissions_before: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM employee_position_permissions WHERE allowed = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    save_planning_settings(
        &c,
        &PlanningSettings {
            staffing: vec![PositionStaffing {
                position_id: lf.clone(),
                weekday: Some(2),
                ..PositionStaffing::default()
            }],
            ..PlanningSettings::default()
        },
    )
    .unwrap();
    let overview = planning_settings_overview(&c).unwrap();
    let row = overview
        .positions
        .iter()
        .find(|p| p.position_id == lf)
        .unwrap();
    assert_eq!((row.eligible_active, row.eligible_plannable), (1, 1));
    assert_eq!(row.max_daily_demand, 2);
    assert!(row.hint.as_deref().unwrap().contains("nicht erreichbar"));
    // Positionen mit allen 14 Berechtigten haben keinen Hinweis.
    assert!(overview
        .positions
        .iter()
        .filter(|p| p.position_id != lf && p.plannable)
        .all(|p| p.hint.is_none()));

    let permissions_after: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM employee_position_permissions WHERE allowed = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        permissions_before, permissions_after,
        "keine Berechtigung angelegt"
    );

    // Der Generator setzt nur den Berechtigten ein; die übrigen LF-Plätze bleiben offen.
    let detail = generate(&mut c, 1);
    assert!(detail
        .position_assignments
        .iter()
        .filter(|a| a.position_id == lf)
        .all(|a| a.employee_id == "e01"));
    assert!(detail.report.plan.summary.open_slots > 0);
}

#[test]
fn eligibility_hints_are_graded() {
    assert_eq!(eligibility_hint(5, 5, 0), None, "kein Bedarf");
    assert!(eligibility_hint(0, 0, 1).unwrap().contains("Kein aktiver"));
    assert!(eligibility_hint(2, 0, 1)
        .unwrap()
        .contains("automatisch planbar (ausgeschlossen"));
    assert!(eligibility_hint(1, 1, 2)
        .unwrap()
        .contains("nicht erreichbar"));
    assert!(eligibility_hint(3, 3, 2).unwrap().contains("offen bleiben"));
    assert!(eligibility_hint(1, 1, 1).unwrap().contains("offen bleiben"));
    assert_eq!(eligibility_hint(2, 2, 1), None);
    assert_eq!(eligibility_hint(4, 4, 2), None);
}

// ---------------------------------------------------------------------------
// Weiche Mindeststunden (Standard 173 h)
// ---------------------------------------------------------------------------

fn min_hour_conflicts(
    report: &super::position_validate::PositionPlanReport,
    code: super::model::ConflictCode,
) -> Vec<&super::model::Conflict> {
    report.conflicts.iter().filter(|c| c.code == code).collect()
}

#[test]
fn the_default_minimum_is_173_hours_and_appears_in_the_report() {
    let c = database("set-min-default");
    assert_eq!(load_planning_settings(&c).unwrap().min_monthly_hours, 173.0);
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    let report = super::position_validate::validate_positions(&input, &[]).unwrap();
    for stats in report.employees.iter().filter(|s| s.plannable) {
        assert_eq!(stats.min_total_h, 173.0, "{}", stats.employee_id);
        assert_eq!(
            stats.min_shortfall_h,
            173.0 - stats.total_hours,
            "{}",
            stats.employee_id
        );
    }
}

#[test]
fn the_generator_reaches_the_minimum_when_the_demand_suffices() {
    let mut c = database("set-min-reach");
    // 12 statt 14 aktive Personen: Ø ≈ 181 h je Person, Minimum erreichbar.
    c.execute(
        "UPDATE employees SET active = 0 WHERE last_name IN ('e13', 'e14')",
        [],
    )
    .unwrap();
    let report = generate(&mut c, 1).report.position.unwrap();
    let plannable: Vec<_> = report.employees.iter().filter(|s| s.plannable).collect();
    assert_eq!(plannable.len(), 12);
    for stats in &plannable {
        assert!(
            stats.total_hours + 1e-9 >= 173.0 && stats.total_hours <= 184.0 + 1e-9,
            "{}: {} h",
            stats.employee_id,
            stats.total_hours
        );
        assert_eq!(stats.min_shortfall_h, 0.0);
    }
    assert!(min_hour_conflicts(&report, super::model::ConflictCode::MinHoursShortfall).is_empty());
    assert!(min_hour_conflicts(&report, super::model::ConflictCode::StructuralHoursGap).is_empty());
}

#[test]
fn a_structural_gap_is_shared_fairly_and_reported_only_as_information() {
    let mut c = database("set-min-gap");
    let report = generate(&mut c, 1).report.position.unwrap();
    // Weiche Regel: Plan bleibt vollständig, nichts blockiert.
    assert_eq!(report.status, super::validate::PlanStatus::Complete);
    let gap = min_hour_conflicts(&report, super::model::ConflictCode::StructuralHoursGap);
    assert_eq!(gap.len(), 1, "ein zusammengefasster Hinweis");
    let short = min_hour_conflicts(&report, super::model::ConflictCode::MinHoursShortfall);
    assert!(!short.is_empty());
    assert!(gap
        .iter()
        .chain(short.iter())
        .all(|c| c.severity == super::model::Severity::Info));
    // Faire Verteilung: höchstens ein Dienst (8 h) Unterschied.
    let totals: Vec<f64> = report
        .employees
        .iter()
        .filter(|s| s.plannable)
        .map(|s| s.total_hours)
        .collect();
    let spread = totals.iter().cloned().fold(f64::MIN, f64::max)
        - totals.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spread <= 8.0 + 1e-9, "Spanne {spread} h");
    // Keine Dienste über den Bedarf hinaus.
    assert!(
        min_hour_conflicts(&report, super::model::ConflictCode::PositionOverstaffed).is_empty()
    );
}

#[test]
fn a_minimum_of_zero_disables_the_hints() {
    let mut c = database("set-min-off");
    save_planning_settings(
        &c,
        &PlanningSettings {
            min_monthly_hours: 0.0,
            ..PlanningSettings::default()
        },
    )
    .unwrap();
    let report = generate(&mut c, 1).report.position.unwrap();
    assert!(min_hour_conflicts(&report, super::model::ConflictCode::MinHoursShortfall).is_empty());
    assert!(min_hour_conflicts(&report, super::model::ConflictCode::StructuralHoursGap).is_empty());
    assert!(report.employees.iter().all(|s| s.min_shortfall_h == 0.0));
}

#[test]
fn a_minimum_above_the_cap_is_rejected() {
    let c = database("set-min-cap");
    let bad = PlanningSettings {
        min_monthly_hours: 190.0,
        ..PlanningSettings::default()
    };
    assert!(save_planning_settings(&c, &bad).is_err());
    assert_eq!(stored_rows(&c), 0);
}
