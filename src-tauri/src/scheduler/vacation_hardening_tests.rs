//! Tests der abgesicherten Urlaubsverwaltung (Phase 7 / Schritt 4): Modell 3,
//! manuelle Änderungspfade, Konflikte, Stammdaten, Jahreswechsel, Integrität.
//! Nur erfundene Daten und temporäre Datenbanken – nie die echte Datenbank.

use super::calendar::MonthContext;
use super::model::{
    Assignment, ConflictCode, EntryKind, PlannerConfig, Severity, ShiftKind, Source,
};
use super::repository::*;
use super::targets::compute_target;
use super::vacation::{DayReason, VacationStatus};
use super::vacation_planning_tests::{database, dd, entry, set_nrw};
use super::vacation_repository as vr;
use crate::database::{insert_shift, save_shift, Shift};
use rusqlite::{params, Connection};

const MON_FRI: u8 = 0b001_1111;
const MON_SAT: u8 = 0b011_1111;

fn approve(c: &Connection, employee: &str, from: (u32, u32), to: (u32, u32)) -> String {
    vr::create_entry(
        c,
        entry(
            employee,
            dd(2026, from.0, from.1),
            dd(2026, to.0, to.1),
            VacationStatus::Approved,
        ),
    )
    .unwrap()
    .id
}

fn position_id(c: &Connection, code: &str) -> String {
    c.query_row(
        "SELECT id FROM positions WHERE code = ?1",
        params![code],
        |r| r.get(0),
    )
    .unwrap()
}

fn duty(id: &str, employee: &str, date: &str, position: &str) -> Shift {
    Shift {
        id: id.into(),
        employee_id: employee.into(),
        date: date.into(),
        shift_type: "LF".into(),
        note: String::new(),
        position_id: Some(position.into()),
    }
}

fn plain(id: &str, employee: &str, date: &str, kind: &str) -> Shift {
    Shift {
        id: id.into(),
        employee_id: employee.into(),
        date: date.into(),
        shift_type: kind.into(),
        note: String::new(),
        position_id: None,
    }
}

fn shift_count(c: &Connection) -> i64 {
    c.query_row("SELECT COUNT(*) FROM shifts", [], |r| r.get(0))
        .unwrap()
}

fn assert_integrity(c: &Connection) {
    let integrity: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let violations = c
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .count();
    assert_eq!(violations, 0, "Fremdschlüssel verletzt");
}

// ---------------------------------------------------------------------------
// 1./2. Modell 3 (Übergang): feste Abwesenheit und Gutschrift
// ---------------------------------------------------------------------------

#[test]
fn model3_sees_approved_vacation_as_fixed_absence_with_credit_only_for_counted_days() {
    let c = database("m3fixed");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    approve(&c, "e03", (12, 7), (12, 13));
    let input = load_planning_input(&c, 2026, 12, PlannerConfig::default()).unwrap();
    let mine: Vec<_> = input
        .fixed
        .iter()
        .filter(|e| e.employee_id == "e03")
        .collect();
    assert_eq!(mine.len(), 7, "ganze Spanne gesperrt");
    assert_eq!(
        mine.iter()
            .filter(|e| e.kind == EntryKind::Vacation)
            .count(),
        5
    );
    assert_eq!(
        mine.iter()
            .filter(|e| e.kind == EntryKind::VacationUncredited)
            .count(),
        2
    );
    let context = MonthContext::new(2026, 12).unwrap();
    let employee = input.employees.iter().find(|e| e.id == "e03").unwrap();
    let target = compute_target(employee, &context, &input.fixed, &input.config);
    assert_eq!(target.absence_days, 5, "nur gezählte Tage");
    assert_eq!(
        target.absence_credit_h, 40.0,
        "5 × 8 h, keine Gutschrift am Wochenende"
    );
}

#[test]
fn model3_generator_plans_no_duty_in_approved_vacation_and_validator_flags_collisions() {
    let mut c = database("m3gen");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    approve(&c, "e03", (12, 7), (12, 13));
    let detail = generate_draft(&mut c, 2026, 12, 7, &mut |_| {}).unwrap();
    assert!(
        detail.assignments.iter().all(|a| !(a.employee_id == "e03"
            && a.date >= dd(2026, 12, 7)
            && a.date <= dd(2026, 12, 13))),
        "keine Dienste im genehmigten Urlaub"
    );
    // Der Entwurf zeigt den Urlaub als feste Abwesenheit.
    assert_eq!(
        detail
            .fixed
            .iter()
            .filter(|f| f.employee_id == "e03" && f.label == "Urlaub")
            .count(),
        7
    );
    // Validator: ein Dienst im Urlaub (gezählter Tag und Wochenendtag) ist ein Fehler.
    let input = load_planning_input(&c, 2026, 12, PlannerConfig::default()).unwrap();
    for day in [8, 12] {
        let report = super::validate::validate(
            &input,
            &[Assignment {
                employee_id: "e03".into(),
                date: dd(2026, 12, day),
                shift: ShiftKind::Early,
                source: Source::Manual,
            }],
        )
        .unwrap();
        assert!(
            report
                .conflicts
                .iter()
                .any(|x| x.code == ConflictCode::AbsenceOverlap && x.severity == Severity::Error),
            "{day}.12.: {:?}",
            report.conflicts
        );
    }
}

#[test]
fn model3_manual_draft_edit_in_approved_vacation_is_rejected() {
    let mut c = database("m3edit");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let detail = generate_draft(&mut c, 2026, 12, 3, &mut |_| {}).unwrap();
    approve(&c, "e03", (12, 7), (12, 13));
    let error = update_draft_assignment(
        &c,
        &detail.draft.id,
        "e03",
        dd(2026, 12, 9),
        Some(ShiftKind::Early),
    )
    .unwrap_err();
    assert!(error.contains("Urlaub"), "{error}");
}

#[test]
fn model3_never_credits_vacation_twice() {
    let c = database("m3double");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    // Bisheriger Urlaub im Dienstplan …
    for day in ["2026-12-08", "2026-12-09"] {
        c.execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES (?1, 'e03', ?2, 'Urlaub', '')",
            params![format!("u{day}"), day],
        )
        .unwrap();
    }
    // … und derselbe Zeitraum nachträglich genehmigt.
    approve(&c, "e03", (12, 7), (12, 11));
    let input = load_planning_input(&c, 2026, 12, PlannerConfig::default()).unwrap();
    let context = MonthContext::new(2026, 12).unwrap();
    let employee = input.employees.iter().find(|e| e.id == "e03").unwrap();
    let target = compute_target(employee, &context, &input.fixed, &input.config);
    assert_eq!(target.absence_days, 5, "5 Tage, nicht 7");
    assert_eq!(shift_count(&c), 2, "nichts zusätzlich geschrieben");
}

#[test]
fn model3_draft_becomes_stale_and_stays_untouched_when_vacation_changes() {
    let mut c = database("m3stale");
    let context = MonthContext::new(2026, 12).unwrap();
    let before = fingerprint(&c, &context).unwrap();
    let detail = generate_draft(&mut c, 2026, 12, 5, &mut |_| {}).unwrap();
    let assignments_before = detail.assignments.clone();
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    // Storniert/vorgemerkt verändert den Fingerprint nicht (ohne Wirkung).
    let planned = vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 8),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    assert_eq!(fingerprint(&c, &context).unwrap(), before);
    vr::cancel_entry(&c, &planned.id).unwrap();
    assert_eq!(fingerprint(&c, &context).unwrap(), before);
    assert!(!get_draft(&c, &detail.draft.id).unwrap().draft.is_stale);
    // Genehmigung: Entwurf veraltet, bleibt aber unverändert lesbar.
    approve(&c, "e03", (12, 14), (12, 15));
    let after = get_draft(&c, &detail.draft.id).unwrap();
    assert!(after.draft.is_stale);
    assert_eq!(
        after.assignments, assignments_before,
        "Entwurf nicht verändert"
    );
    assert_integrity(&c);
}

// ---------------------------------------------------------------------------
// 3. Manuelle Dienständerungen
// ---------------------------------------------------------------------------

#[test]
fn every_manual_path_respects_approved_vacation() {
    let c = database("manual");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    vr::set_work_week(&c, "e04", Some(MON_FRI)).unwrap();
    let lf = position_id(&c, "LF");
    // Vorhandene Dienste außerhalb des Urlaubs.
    insert_shift(&c, duty("s1", "e03", "2026-12-04", &lf)).unwrap();
    insert_shift(&c, duty("s2", "e04", "2026-12-09", &lf)).unwrap();
    approve(&c, "e03", (12, 7), (12, 13));

    // Neuer Dienst im Urlaub (gezählter und nicht gezählter Tag).
    for day in ["2026-12-08", "2026-12-12"] {
        let error = insert_shift(&c, duty("n", "e03", day, &lf)).unwrap_err();
        assert!(error.contains("genehmigter Urlaub"), "{error}");
    }
    // Verschieben auf einen Urlaubstag.
    let error = save_shift(&c, duty("s1", "e03", "2026-12-09", &lf)).unwrap_err();
    assert!(error.contains("genehmigter Urlaub"), "{error}");
    // Mitarbeiter wechseln: Dienst von e04 auf e03 (im Urlaub).
    let error = save_shift(&c, duty("s2", "e03", "2026-12-09", &lf)).unwrap_err();
    assert!(error.contains("genehmigter Urlaub"), "{error}");
    // Position ändern an einem Dienst im Urlaub ist ebenfalls gesperrt.
    let ik1f = position_id(&c, "IK1F");
    let error = save_shift(&c, duty("s2", "e03", "2026-12-10", &ik1f)).unwrap_err();
    assert!(error.contains("genehmigter Urlaub"), "{error}");
    // Krankmeldung im genehmigten Urlaub.
    let error = insert_shift(&c, plain("k", "e03", "2026-12-08", "Krank")).unwrap_err();
    assert!(error.contains("genehmigter Urlaub"), "{error}");
    // Ein Urlaubs- oder Frei-Eintrag selbst bleibt möglich.
    insert_shift(&c, plain("u", "e03", "2026-12-08", "Urlaub")).unwrap();
    insert_shift(&c, plain("f", "e03", "2026-12-09", "Frei")).unwrap();

    // Andere Mitarbeiter und Tage außerhalb sind nicht betroffen.
    insert_shift(&c, duty("ok1", "e04", "2026-12-08", &lf)).unwrap();
    insert_shift(&c, duty("ok2", "e03", "2026-12-14", &lf)).unwrap();
    save_shift(&c, duty("s1", "e03", "2026-12-05", &lf)).unwrap();

    // Nichts Unerwartetes gespeichert: s1 (verschoben auf 5.12.), s2, ok1, ok2, u, f.
    assert_eq!(shift_count(&c), 6);
    assert_integrity(&c);
}

#[test]
fn planned_vacation_blocks_no_duties_and_cancelled_vacation_releases_the_days() {
    let c = database("planned");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let lf = position_id(&c, "LF");
    let planned = vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    insert_shift(&c, duty("a", "e03", "2026-12-08", &lf)).unwrap();
    // Vormerkung ohne Wirkung auf die Planung.
    assert!(load_position_planning_input(&c, 2026, 12)
        .unwrap()
        .fixed
        .iter()
        .all(|f| f.employee_id != "e03" || f.date != dd(2026, 12, 9)));
    vr::cancel_entry(&c, &planned.id).unwrap();

    let approved = approve(&c, "e03", (12, 14), (12, 18));
    assert!(insert_shift(&c, duty("b", "e03", "2026-12-15", &lf)).is_err());
    vr::cancel_entry(&c, &approved).unwrap();
    insert_shift(&c, duty("b", "e03", "2026-12-15", &lf)).unwrap();
    // Verlauf bleibt erhalten, wirkt aber nirgends.
    let entries = vr::load_entries(&c).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries
        .iter()
        .all(|(e, _)| e.status == VacationStatus::Cancelled));
    assert!(vr::approved_days(&c, dd(2026, 12, 1), dd(2026, 12, 31))
        .unwrap()
        .is_empty());
    // Storniertes lässt sich nicht mehr bearbeiten.
    let mut again = entry(
        "e03",
        dd(2026, 12, 14),
        dd(2026, 12, 18),
        VacationStatus::Approved,
    );
    again.id = approved;
    assert!(vr::update_entry(&c, again).is_err());
    assert_integrity(&c);
}

// ---------------------------------------------------------------------------
// 4. Nachträgliche Genehmigung mit Dienstkollision
// ---------------------------------------------------------------------------

#[test]
fn late_approval_with_existing_duties_is_refused_without_touching_anything() {
    let c = database("late");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let lf = position_id(&c, "LF");
    insert_shift(&c, duty("d1", "e03", "2026-12-09", &lf)).unwrap();
    insert_shift(&c, plain("sick", "e03", "2026-12-10", "Krank")).unwrap();
    insert_shift(&c, plain("free", "e03", "2026-12-11", "Frei")).unwrap();

    // Vorgemerkt ist trotz Dienst möglich …
    let planned = vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    // … die Genehmigung nicht – direkt angelegt oder nachträglich.
    let mut approval = entry(
        "e03",
        dd(2026, 12, 7),
        dd(2026, 12, 11),
        VacationStatus::Approved,
    );
    approval.id = planned.id.clone();
    let error = vr::update_entry(&c, approval).unwrap_err();
    assert!(error.contains("nicht genehmigt werden"), "{error}");
    assert!(
        error.contains("09.12.2026") && error.contains("10.12.2026"),
        "{error}"
    );
    assert!(
        !error.contains("11.12.2026"),
        "„Frei“ ist kein Konflikt: {error}"
    );
    let direct = vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 8),
            dd(2026, 12, 9),
            VacationStatus::Approved,
        ),
    );
    assert!(direct.is_err());

    assert_eq!(shift_count(&c), 3, "kein Dienst gelöscht oder verschoben");
    let entries = vr::load_entries(&c).unwrap();
    assert_eq!(entries.len(), 1, "kein halber Eintrag");
    assert_eq!(entries[0].0.status, VacationStatus::Planned);

    // Nach manueller Bereinigung ist die Genehmigung möglich; „Frei“ weicht dem Urlaub.
    c.execute("DELETE FROM shifts WHERE id IN ('d1', 'sick')", [])
        .unwrap();
    let mut approval = entry(
        "e03",
        dd(2026, 12, 7),
        dd(2026, 12, 11),
        VacationStatus::Approved,
    );
    approval.id = planned.id;
    vr::update_entry(&c, approval).unwrap();
    let input = load_position_planning_input(&c, 2026, 12).unwrap();
    assert!(input
        .fixed
        .iter()
        .filter(|f| f.employee_id == "e03" && f.date == dd(2026, 12, 11))
        .all(|f| matches!(
            f.kind,
            super::position_validate::PositionEntryKind::Vacation
        )));
    assert_integrity(&c);
}

#[test]
fn editing_an_approved_vacation_cannot_swallow_existing_duties() {
    let c = database("edit");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let lf = position_id(&c, "LF");
    let id = approve(&c, "e03", (12, 7), (12, 9));
    insert_shift(&c, duty("d", "e03", "2026-12-11", &lf)).unwrap();
    let mut longer = entry(
        "e03",
        dd(2026, 12, 7),
        dd(2026, 12, 11),
        VacationStatus::Approved,
    );
    longer.id = id.clone();
    assert!(vr::update_entry(&c, longer).is_err());
    // Unverändert: weiterhin 3 Tage.
    let (stored, counted) = vr::load_entries(&c).unwrap().remove(0);
    assert_eq!((stored.end, counted), (dd(2026, 12, 9), Some(3)));
    assert_eq!(shift_count(&c), 1);
}

// ---------------------------------------------------------------------------
// 6. Überschneidungen
// ---------------------------------------------------------------------------

#[test]
fn overlapping_vacations_are_refused_in_every_status_combination() {
    let c = database("overlap");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let id = approve(&c, "e03", (12, 7), (12, 11));
    for status in [VacationStatus::Approved, VacationStatus::Planned] {
        let error = vr::create_entry(&c, entry("e03", dd(2026, 12, 11), dd(2026, 12, 14), status))
            .unwrap_err();
        assert!(error.contains("überschneidet"), "{error}");
    }
    // Direkt angrenzend ist erlaubt; ein vorgemerkter Eintrag überschneidet sich auch
    // nicht still mit einem später genehmigten.
    let planned = vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 14),
            dd(2026, 12, 16),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    let mut stretch = entry(
        "e03",
        dd(2026, 12, 14),
        dd(2026, 12, 16),
        VacationStatus::Approved,
    );
    stretch.id = planned.id;
    vr::update_entry(&c, stretch).unwrap();
    // Ein Verlängern des ersten Eintrags in den zweiten hinein ist nicht möglich.
    let mut grow = entry(
        "e03",
        dd(2026, 12, 7),
        dd(2026, 12, 14),
        VacationStatus::Approved,
    );
    grow.id = id.clone();
    assert!(vr::update_entry(&c, grow).is_err());
    // Nach Stornierung ist der Zeitraum frei.
    vr::cancel_entry(&c, &id).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 9),
            dd(2026, 12, 11),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    // Anderer Mitarbeiter ist unabhängig.
    vr::set_work_week(&c, "e04", Some(MON_FRI)).unwrap();
    approve(&c, "e04", (12, 7), (12, 11));
    assert_integrity(&c);
}

// ---------------------------------------------------------------------------
// 7./8. Fehlende Stammdaten und Feiertagsregion
// ---------------------------------------------------------------------------

#[test]
fn completeness_lists_exactly_what_is_missing_for_active_employees() {
    let c = database("complete");
    c.execute("UPDATE employees SET active = 0 WHERE id = 'e14'", [])
        .unwrap();
    // e01 vollständig, e02 ohne Übertrag, e03 ohne Anspruch, e04 ohne Arbeitstage.
    vr::set_work_week(&c, "e01", Some(MON_FRI)).unwrap();
    vr::set_entitlement(&c, "e01", 2026, Some(30.0), Some(0.0)).unwrap();
    vr::set_work_week(&c, "e02", Some(MON_SAT)).unwrap();
    vr::set_entitlement(&c, "e02", 2026, Some(30.0), None).unwrap();
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let overview = vr::overview(&c, 2026, dd(2026, 6, 1)).unwrap();
    let missing = |id: &str| {
        overview
            .employees
            .iter()
            .find(|e| e.employee_id == id)
            .unwrap()
            .missing
            .clone()
    };
    assert!(missing("e01").is_empty(), "Übertrag 0 ist eine Angabe");
    assert_eq!(missing("e02"), vec!["carryOver"]);
    assert_eq!(missing("e03"), vec!["entitlement", "carryOver"]);
    assert_eq!(missing("e04"), vec!["workWeek", "entitlement", "carryOver"]);
    assert!(
        missing("e14").is_empty(),
        "inaktive Mitarbeiter nicht gemeldet"
    );
    assert!(overview.settings.state.is_none(), "Region fehlt");
    // Nichts wurde automatisch ergänzt.
    let weeks: i64 = c
        .query_row("SELECT COUNT(*) FROM employee_work_week", [], |r| r.get(0))
        .unwrap();
    assert_eq!(weeks, 3);
}

#[test]
fn work_week_cannot_be_removed_while_vacation_depends_on_it() {
    let c = database("noclear");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let id = approve(&c, "e03", (12, 7), (12, 11));
    let error = vr::set_work_week(&c, "e03", None).unwrap_err();
    assert!(error.contains("Arbeitstage"), "{error}");
    vr::cancel_entry(&c, &id).unwrap();
    vr::set_work_week(&c, "e03", None).unwrap();
}

#[test]
fn without_a_holiday_region_no_holiday_is_assumed_and_the_preview_says_so() {
    let c = database("noregion");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let preview = vr::preview(&c, "e03", dd(2026, 12, 21), dd(2026, 12, 25), None).unwrap();
    assert!(!preview.holidays_configured);
    assert_eq!(preview.calculation.counted, 5, "Weihnachten nicht geraten");
    set_nrw(&c);
    let preview = vr::preview(&c, "e03", dd(2026, 12, 21), dd(2026, 12, 25), None).unwrap();
    assert!(preview.holidays_configured);
    assert_eq!(preview.calculation.counted, 4);
}

#[test]
fn changing_the_region_marks_stale_counts_without_rewriting_history() {
    let c = database("region");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    approve(&c, "e03", (12, 21), (12, 25));
    let (_, stored) = vr::load_entries(&c).unwrap().remove(0);
    assert_eq!(stored, Some(5));
    set_nrw(&c);
    let overview = vr::overview(&c, 2026, dd(2026, 6, 1)).unwrap();
    // Gespeicherter Wert bleibt (Verlauf), die Abweichung wird gemeldet.
    let (_, still) = vr::load_entries(&c).unwrap().remove(0);
    assert_eq!(still, Some(5));
    assert!(overview
        .issues
        .iter()
        .any(|i| i.message.contains("gespeichert")));
    let e03 = overview
        .employees
        .iter()
        .find(|e| e.employee_id == "e03")
        .unwrap();
    assert_eq!(
        e03.balance.approved_upcoming, 4,
        "Bilanz nutzt die aktuelle Berechnung"
    );
}

// ---------------------------------------------------------------------------
// 9./10. Jahreswechsel, Wochenend-Feiertage, Sondertage
// ---------------------------------------------------------------------------

#[test]
fn vacation_across_new_year_is_assigned_to_the_right_calendar_year() {
    let c = database("newyear");
    set_nrw(&c);
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    vr::set_entitlement(&c, "e03", 2026, Some(30.0), Some(2.0)).unwrap();
    vr::set_entitlement(&c, "e03", 2027, Some(30.0), Some(1.0)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 28),
            dd(2027, 1, 5),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let today = dd(2026, 12, 30);
    let y26 = vr::overview(&c, 2026, today).unwrap();
    let y27 = vr::overview(&c, 2027, today).unwrap();
    let b26 = &y26
        .employees
        .iter()
        .find(|e| e.employee_id == "e03")
        .unwrap()
        .balance;
    let b27 = &y27
        .employees
        .iter()
        .find(|e| e.employee_id == "e03")
        .unwrap()
        .balance;
    // 2026: Mo 28., Di 29. (genommen), Mi 30. (heute), Do 31. (kommend) – 4 Tage.
    assert_eq!((b26.taken, b26.approved_upcoming), (3, 1));
    // 2027: 1.1. ist Feiertag, 4. und 5.1. zählen – 2 Tage, beide kommend.
    assert_eq!((b27.taken, b27.approved_upcoming), (0, 2));
    assert_eq!(b26.remaining, Some(28.0), "30 + 2 − 4");
    assert_eq!(b27.remaining, Some(29.0), "30 + 1 − 2");
    // Der Eintrag erscheint in beiden Jahresansichten; die Tage sind lückenlos.
    for overview in [&y26, &y27] {
        let e = overview
            .employees
            .iter()
            .find(|e| e.employee_id == "e03")
            .unwrap();
        assert_eq!(e.entries.len(), 1);
        assert_eq!(e.entries[0].counted, Some(6));
    }
    // Planung im Januar sieht den Rest der Spanne.
    let january = load_position_planning_input(&c, 2027, 1).unwrap();
    assert!(january
        .fixed
        .iter()
        .any(|f| f.employee_id == "e03" && f.date == dd(2027, 1, 4)));
    assert_integrity(&c);
}

#[test]
fn holidays_on_weekends_follow_the_contract_week() {
    let c = database("weekend");
    set_nrw(&c);
    // 26.12.2026 ist ein Samstag, 1.11.2026 ein Sonntag (Allerheiligen, NRW).
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    vr::set_work_week(&c, "e04", Some(MON_SAT)).unwrap();
    let five = vr::preview(&c, "e03", dd(2026, 12, 26), dd(2026, 12, 26), None).unwrap();
    assert!(matches!(
        five.calculation.days[0].reason,
        DayReason::HolidayOnFreeDay { .. }
    ));
    let six = vr::preview(&c, "e04", dd(2026, 12, 26), dd(2026, 12, 26), None).unwrap();
    assert!(matches!(
        six.calculation.days[0].reason,
        DayReason::HolidayOnWorkday { .. }
    ));
    let sunday = vr::preview(&c, "e04", dd(2026, 11, 1), dd(2026, 11, 1), None).unwrap();
    assert_eq!(sunday.calculation.counted, 0);
    // Nicht gezählte Tage blockieren in der Planung trotzdem (ganze Spanne).
    approve(&c, "e03", (12, 24), (12, 28));
    let days = vr::approved_days(&c, dd(2026, 12, 24), dd(2026, 12, 28)).unwrap();
    assert_eq!(days.len(), 5);
    assert_eq!(days.iter().filter(|d| d.counted).count(), 2, "24. und 28.");
}

#[test]
fn company_special_days_are_never_treated_as_statutory_holidays() {
    let c = database("special");
    set_nrw(&c);
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let before = vr::preview(&c, "e03", dd(2026, 12, 21), dd(2026, 12, 24), None).unwrap();
    vr::add_special_day(&c, dd(2026, 12, 23), "Betriebsfeier", "").unwrap();
    let after = vr::preview(&c, "e03", dd(2026, 12, 21), dd(2026, 12, 24), None).unwrap();
    assert_eq!(before.calculation.counted, after.calculation.counted);
    let planning = load_position_planning_input(&c, 2026, 12).unwrap();
    assert!(planning.holidays.iter().all(|h| h.date != dd(2026, 12, 23)));
}

// ---------------------------------------------------------------------------
// 11. Inaktive Mitarbeiter
// ---------------------------------------------------------------------------

#[test]
fn deactivated_and_reactivated_employees_keep_their_vacation_history() {
    let c = database("inactive");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let id = approve(&c, "e03", (12, 7), (12, 11));
    c.execute("UPDATE employees SET active = 0 WHERE id = 'e03'", [])
        .unwrap();
    // Verlauf bleibt, neue Einträge sind gesperrt.
    assert_eq!(vr::load_entries(&c).unwrap().len(), 1);
    assert!(vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 14),
            dd(2026, 12, 15),
            VacationStatus::Planned
        )
    )
    .is_err());
    // Genehmigter Urlaub bleibt als Abwesenheit sichtbar; Stornieren bleibt möglich.
    assert!(!vr::approved_days(&c, dd(2026, 12, 1), dd(2026, 12, 31))
        .unwrap()
        .is_empty());
    let overview = vr::overview(&c, 2026, dd(2026, 6, 1)).unwrap();
    let e = overview
        .employees
        .iter()
        .find(|e| e.employee_id == "e03")
        .unwrap();
    assert!(!e.active && e.missing.is_empty());
    assert_eq!(e.entries.len(), 1);
    c.execute("UPDATE employees SET active = 1 WHERE id = 'e03'", [])
        .unwrap();
    let mut edit = entry(
        "e03",
        dd(2026, 12, 7),
        dd(2026, 12, 10),
        VacationStatus::Approved,
    );
    edit.id = id;
    vr::update_entry(&c, edit).unwrap();
    assert_integrity(&c);
}

// ---------------------------------------------------------------------------
// 12./13./14. Integrität
// ---------------------------------------------------------------------------

#[test]
fn vacation_operations_never_touch_duties_permissions_or_drafts() {
    let mut c = database("untouched");
    let detail = generate_draft(&mut c, 2026, 12, 11, &mut |_| {}).unwrap();
    let lf = position_id(&c, "LF");
    insert_shift(&c, duty("keep", "e05", "2026-12-02", &lf)).unwrap();
    let snapshot = |c: &Connection| -> (String, String, String, i64) {
        let shifts: String = c
            .query_row(
                "SELECT group_concat(id || shift_date || shift_type || employee_id, '|') FROM shifts",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let permissions: String = c
            .query_row(
                "SELECT group_concat(employee_id || position_id || allowed, '|') FROM (SELECT * FROM employee_position_permissions ORDER BY 1, 2)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let drafts: String = c
            .query_row(
                "SELECT group_concat(draft_id || employee_id || shift_date || shift_type, '|') FROM (SELECT * FROM schedule_draft_assignments ORDER BY 1, 2, 3)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let employees: i64 = c
            .query_row("SELECT SUM(active) FROM employees", [], |r| r.get(0))
            .unwrap();
        (shifts, permissions, drafts, employees)
    };
    let before = snapshot(&c);
    set_nrw(&c);
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    vr::set_entitlement(&c, "e03", 2026, Some(30.0), Some(0.0)).unwrap();
    let a = approve(&c, "e03", (12, 7), (12, 11));
    let mut shorter = entry(
        "e03",
        dd(2026, 12, 7),
        dd(2026, 12, 9),
        VacationStatus::Approved,
    );
    shorter.id = a.clone();
    vr::update_entry(&c, shorter).unwrap();
    vr::cancel_entry(&c, &a).unwrap();
    vr::add_special_day(&c, dd(2026, 12, 24), "Betriebsruhe", "").unwrap();
    assert_eq!(
        snapshot(&c),
        before,
        "Dienste, Rechte, Entwürfe unverändert"
    );
    assert_eq!(
        detail.assignments,
        get_draft(&c, &detail.draft.id).unwrap().assignments
    );
    assert_integrity(&c);
}

#[test]
fn month_view_credits_each_vacation_day_once() {
    let c = database("credit");
    set_nrw(&c);
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    // Bereits übernommener Urlaub (shifts) + später genehmigter, überlappender Zeitraum.
    c.execute(
        "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES ('u1', 'e03', '2026-12-08', 'Urlaub', '')",
        [],
    )
    .unwrap();
    approve(&c, "e03", (12, 7), (12, 11));
    let view = load_month_view(&c, 2026, 12).unwrap();
    let hours = view.hours.iter().find(|h| h.employee_id == "e03").unwrap();
    assert_eq!(hours.absence_credit_h, 40.0, "5 Tage × 8 h, nicht 6");
    assert_eq!(hours.monthly_target_h, 176.0, "Monatsziel unverändert");
}
