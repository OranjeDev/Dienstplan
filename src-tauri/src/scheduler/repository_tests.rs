//! Tests für Entwurfsverwaltung und transaktionale Übernahme.
//! Ausschließlich temporäre SQLite-Dateien mit erfundenen Testdaten.

use super::calendar::MonthContext;
use super::model::ShiftKind;
use super::repository::*;
use super::validate::PlanStatus;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn d(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-repo-test-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Testdatenbank: 15 planbare Mitarbeiter, 1 ausgeschlossener, 1 „Nur Spät“ (inaktiv).
fn database(name: &str) -> Connection {
    let dir = temp_dir(name);
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();

    for n in 1..=15 {
        insert_employee(
            &connection,
            &format!("e{n:02}"),
            "Alle Dienste",
            true,
            false,
        );
    }
    insert_employee(&connection, "boss", "Alle Dienste", true, true);
    insert_employee(&connection, "late", "Nur Spät", false, false);
    super::grant_all_positions(&connection);
    connection
}

fn insert_employee(connection: &Connection, id: &str, profile: &str, active: bool, excluded: bool) {
    connection
        .execute(
            r#"
            INSERT INTO employees (id, first_name, last_name, active, shift_profile, weekly_hours,
                contract_type, exclude_from_auto_planning, auto_planning_note)
            VALUES (?1, 'Test', ?1, ?2, ?3, 40, 'Vollzeit', ?4, ?5)
            "#,
            params![
                id,
                active,
                profile,
                excluded,
                if excluded { "Testgrund" } else { "" }
            ],
        )
        .unwrap();
}

fn insert_shift(
    connection: &Connection,
    employee_id: &str,
    date: NaiveDate,
    label: &str,
    note: &str,
) {
    connection
        .execute(
            "INSERT INTO shifts (id, employee_id, shift_date, shift_type, note) VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4)",
            params![employee_id, date.to_string(), label, note],
        )
        .unwrap();
}

/// Inhalt von `shifts` als vergleichbare Liste (inkl. ID und Notiz).
fn shifts_snapshot(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare("SELECT id, employee_id, shift_date, shift_type, note FROM shifts ORDER BY id")
        .unwrap();
    statement
        .query_map([], |row| {
            Ok(format!(
                "{}|{}|{}|{}|{}",
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

/// Erzeugt einen Entwurf im Übergangsmodell (planning_model = 3), genau so,
/// wie ihn der Generator im Übergangsbetrieb speichert.
fn generate(connection: &mut Connection, seed: u64) -> DraftDetail {
    generate_draft(connection, 2026, 12, seed, &mut |_| {}).unwrap()
}

#[test]
fn generate_stores_draft_and_never_touches_shifts() {
    let mut connection = database("generate");
    insert_shift(&connection, "e01", d(2026, 12, 3), "Urlaub", "");
    let before = shifts_snapshot(&connection);

    let detail = generate(&mut connection, 11);

    assert_eq!(shifts_snapshot(&connection), before);
    assert_eq!(detail.draft.status, STATUS_DRAFT);
    assert!(!detail.draft.is_stale);
    assert_eq!(detail.report.plan.status, PlanStatus::Complete);
    // Dezember 2026: 31 × 8 + 23 Werktage × Tagdienst = 271 (T3: Tag nur Mo–Fr).
    assert_eq!(detail.assignments.len(), 271);
    assert!(detail
        .assignments
        .iter()
        .all(|a| a.employee_id != "boss" && a.employee_id != "late"));
    assert!(detail.report.feasibility.is_some());
    assert_eq!(detail.fixed.len(), 1);
    assert_eq!(
        list_drafts(&connection, Some(2026), Some(12))
            .unwrap()
            .len(),
        1
    );
    assert!(list_drafts(&connection, Some(2027), Some(1))
        .unwrap()
        .is_empty());

    // Nach „Neustart“ (neue Verbindung) ist der Entwurf weiterhin vorhanden.
    let reopened = get_draft(&connection, &detail.draft.id).unwrap();
    assert_eq!(reopened.assignments, detail.assignments);
}

#[test]
fn apply_complete_draft_inserts_and_marks_other_drafts_stale() {
    let mut connection = database("apply");
    let first = generate(&mut connection, 1);
    let second = generate(&mut connection, 2);

    let result = apply_draft(&mut connection, &first.draft.id, false).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Applied, "{}", result.message);
    assert_eq!(result.inserted, 271);
    assert_eq!(shifts_snapshot(&connection).len(), 271);

    let applied = get_draft(&connection, &first.draft.id).unwrap();
    assert_eq!(applied.draft.status, STATUS_APPLIED);
    assert!(applied.draft.applied_at.is_some());

    let other = get_draft(&connection, &second.draft.id).unwrap();
    assert!(other.draft.is_stale);

    // Veralteter Entwurf: auch ein direkter Aufruf wird abgelehnt.
    let before = shifts_snapshot(&connection);
    let result = apply_draft(&mut connection, &second.draft.id, true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Stale);
    assert_eq!(shifts_snapshot(&connection), before);

    // Bereits übernommen → keine zweite Übernahme.
    let again = apply_draft(&mut connection, &first.draft.id, true).unwrap();
    assert_eq!(again.outcome, ApplyOutcome::NotDraft);
    assert_eq!(shifts_snapshot(&connection), before);
}

#[test]
fn fingerprint_conflict_marks_stale_without_invalid_and_changes_nothing() {
    let mut connection = database("fingerprint");
    let detail = generate(&mut connection, 3);

    // Zwischenzeitliche Änderung im produktiven Dienstplan.
    let free_day = (1..=31)
        .map(|day| d(2026, 12, day))
        .find(|date| {
            !detail
                .assignments
                .iter()
                .any(|a| a.employee_id == "e05" && a.date == *date)
        })
        .unwrap();
    insert_shift(&connection, "e05", free_day, "Urlaub", "");
    let before = shifts_snapshot(&connection);

    let result = apply_draft(&mut connection, &detail.draft.id, true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::BaseChanged);
    assert_eq!(
        shifts_snapshot(&connection),
        before,
        "shifts muss unverändert bleiben"
    );

    let stale = get_draft(&connection, &detail.draft.id).unwrap();
    assert!(stale.draft.is_stale);
    assert!(stale.draft.stale_since.is_some());
    // Kein fachlicher Regelverstoß: Planstatus bleibt Complete.
    assert_eq!(stale.draft.plan_status, Some(PlanStatus::Complete));

    let blocked = apply_draft(&mut connection, &detail.draft.id, true).unwrap();
    assert_eq!(blocked.outcome, ApplyOutcome::Stale);
    assert_eq!(shifts_snapshot(&connection), before);

    // „Erneut prüfen“ → aktuell, keine Kollision → übernehmbar.
    let rechecked = revalidate_draft(&mut connection, &detail.draft.id).unwrap();
    assert!(!rechecked.draft.is_stale);
    assert_eq!(rechecked.report.plan.status, PlanStatus::Complete);
    assert_eq!(
        rechecked.assignments, detail.assignments,
        "Entwurf wird nicht verändert"
    );

    let applied = apply_draft(&mut connection, &detail.draft.id, false).unwrap();
    assert_eq!(
        applied.outcome,
        ApplyOutcome::Applied,
        "{}",
        applied.message
    );
}

#[test]
fn opening_a_draft_detects_changed_base_data() {
    let mut connection = database("open-stale");
    let detail = generate(&mut connection, 4);
    insert_shift(&connection, "boss", d(2026, 11, 30), "Früh", "");

    let reopened = get_draft(&connection, &detail.draft.id).unwrap();
    assert!(reopened.draft.is_stale);
}

#[test]
fn revalidation_with_new_collision_is_invalid_and_draft_unchanged() {
    let mut connection = database("collision");
    let detail = generate(&mut connection, 5);
    let target = detail
        .assignments
        .iter()
        .find(|a| a.employee_id == "e07")
        .unwrap()
        .clone();
    insert_shift(&connection, "e07", target.date, "Krank", "");

    let rechecked = revalidate_draft(&mut connection, &detail.draft.id).unwrap();
    assert!(!rechecked.draft.is_stale);
    assert_eq!(rechecked.report.plan.status, PlanStatus::Invalid);
    assert_eq!(
        rechecked.assignments, detail.assignments,
        "keine automatische Entfernung"
    );

    let before = shifts_snapshot(&connection);
    let result = apply_draft(&mut connection, &detail.draft.id, true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Invalid);
    assert_eq!(shifts_snapshot(&connection), before);

    // Benutzer entfernt den kollidierenden Dienst selbst → Lücke → Incomplete.
    let edited =
        update_draft_assignment(&connection, &detail.draft.id, "e07", target.date, None).unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Incomplete);

    let refused = apply_draft(&mut connection, &detail.draft.id, false).unwrap();
    assert_eq!(refused.outcome, ApplyOutcome::IncompleteNotAcknowledged);
    assert_eq!(shifts_snapshot(&connection), before);

    let applied = apply_draft(&mut connection, &detail.draft.id, true).unwrap();
    assert_eq!(
        applied.outcome,
        ApplyOutcome::Applied,
        "{}",
        applied.message
    );
    assert_eq!(applied.inserted, 270);
}

#[test]
fn manual_edits_respect_exclusion_fixed_cells_and_report_violations() {
    let mut connection = database("edit");
    insert_employee(&connection, "spaet", "Nur Spät", true, false);
    insert_shift(&connection, "e02", d(2026, 12, 9), "Urlaub", "");
    let detail = generate(&mut connection, 6);
    let id = detail.draft.id.clone();

    // Ausgeschlossener Mitarbeiter: gesperrt.
    let excluded = update_draft_assignment(
        &connection,
        &id,
        "boss",
        d(2026, 12, 4),
        Some(ShiftKind::Early),
    );
    assert!(excluded.unwrap_err().contains("ausgeschlossen"));
    // Fixierte Zelle: gesperrt.
    let fixed = update_draft_assignment(
        &connection,
        &id,
        "e02",
        d(2026, 12, 9),
        Some(ShiftKind::Early),
    );
    assert!(fixed.is_err());
    // Außerhalb des Monats: gesperrt.
    assert!(update_draft_assignment(
        &connection,
        &id,
        "e03",
        d(2027, 1, 2),
        Some(ShiftKind::Early)
    )
    .is_err());

    // Profilverstoß durch manuelle Änderung → Invalid (nicht übernehmbar).
    let free_day = (1..=31)
        .map(|day| d(2026, 12, day))
        .find(|date| {
            !detail
                .assignments
                .iter()
                .any(|a| a.employee_id == "spaet" && a.date == *date)
        })
        .unwrap();
    let edited =
        update_draft_assignment(&connection, &id, "spaet", free_day, Some(ShiftKind::Night))
            .unwrap();
    assert_eq!(edited.report.plan.status, PlanStatus::Invalid);
    assert!(edited.assignments.iter().any(|a| a.employee_id == "spaet"
        && a.date == free_day
        && a.source == super::model::Source::Manual));

    let result = apply_draft(&mut connection, &id, true).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::Invalid);
}

#[test]
fn discard_and_delete_rules() {
    let mut connection = database("delete");
    let applied = generate(&mut connection, 7);
    apply_draft(&mut connection, &applied.draft.id, true).unwrap();
    assert!(
        delete_draft(&connection, &applied.draft.id).is_err(),
        "übernommene Entwürfe bleiben"
    );
    assert!(discard_draft(&connection, &applied.draft.id).is_err());

    let other = generate(&mut connection, 8);
    let discarded = discard_draft(&connection, &other.draft.id).unwrap();
    assert_eq!(discarded.status, STATUS_DISCARDED);
    assert!(
        update_draft_assignment(&connection, &other.draft.id, "e01", d(2026, 12, 1), None).is_err()
    );
    let before = shifts_snapshot(&connection);
    assert_eq!(
        apply_draft(&mut connection, &other.draft.id, true)
            .unwrap()
            .outcome,
        ApplyOutcome::NotDraft
    );
    assert_eq!(shifts_snapshot(&connection), before);

    delete_draft(&connection, &other.draft.id).unwrap();
    assert!(get_draft(&connection, &other.draft.id).is_err());
    let remaining: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM schedule_draft_assignments WHERE draft_id = ?1",
            params![other.draft.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
}

#[test]
fn insert_collision_rolls_back_whole_transaction() {
    let mut connection = database("rollback");
    let detail = generate(&mut connection, 9);
    let last = detail.assignments.last().unwrap().clone();
    insert_shift(&connection, &last.employee_id, last.date, "Frei", "");
    let before = shifts_snapshot(&connection);

    {
        let transaction = connection.transaction().unwrap();
        let result = insert_assignments(
            &transaction,
            &detail.draft.id,
            &detail.assignments,
            &Default::default(),
        );
        assert!(result.is_err());
        // Drop ohne Commit → Rollback.
    }
    assert_eq!(shifts_snapshot(&connection), before);
}

#[test]
fn fingerprint_covers_window_only() {
    let connection = database("window");
    let context = MonthContext::new(2026, 12).unwrap();
    let base = fingerprint(&connection, &context).unwrap();

    insert_shift(&connection, "e01", d(2026, 10, 1), "Früh", "");
    assert_eq!(
        fingerprint(&connection, &context).unwrap(),
        base,
        "außerhalb des Fensters"
    );

    insert_shift(&connection, "e01", d(2027, 1, 5), "Früh", "");
    assert_ne!(
        fingerprint(&connection, &context).unwrap(),
        base,
        "Folgemonat im Fenster"
    );
}

#[test]
fn planning_input_reads_flags_and_auto_free_entries() {
    let connection = database("input");
    connection
        .execute(
            "DELETE FROM employee_position_permissions WHERE employee_id = 'e15' \
             AND position_id NOT IN (SELECT id FROM positions WHERE code = 'IK3')",
            [],
        )
        .unwrap();
    insert_shift(
        &connection,
        "e01",
        d(2026, 12, 24),
        "Frei",
        "Automatisch aus Freiwunsch",
    );
    insert_shift(&connection, "e02", d(2026, 12, 24), "Frei", "");
    connection
        .execute(
            "INSERT INTO free_requests (id, employee_id, request_date, request_type, priority) \
             VALUES ('w1', 'e03', '2026-12-31', 'Frei', 'Fest')",
            [],
        )
        .unwrap();

    let input = load_planning_input(&connection, 2026, 12, Default::default()).unwrap();
    let boss = input.employees.iter().find(|e| e.id == "boss").unwrap();
    assert!(boss.excluded && !boss.is_plannable());
    let e15 = input.employees.iter().find(|e| e.id == "e15").unwrap();
    assert_eq!(e15.allowed.kinds(), vec![ShiftKind::Day]);
    assert!(input
        .fixed
        .iter()
        .any(|f| f.employee_id == "e01" && f.auto_from_wish));
    assert!(input
        .fixed
        .iter()
        .any(|f| f.employee_id == "e02" && !f.auto_from_wish));
    assert_eq!(input.wishes.len(), 1);
}

#[test]
fn wish_markers_survive_edit_revalidation_and_reopen() {
    let mut connection = database("wish-marker");
    connection
        .execute_batch(
            "INSERT INTO free_requests (id, employee_id, request_date, request_type, priority) VALUES \
             ('wn', 'e01', '2026-12-10', 'Frei', 'Normal'), \
             ('wf', 'e02', '2026-12-11', 'Frei', 'Fest');",
        )
        .unwrap();
    let has_markers = |detail: &DraftDetail| {
        let ids: Vec<&str> = detail.wishes.iter().map(|wish| wish.id.as_str()).collect();
        ids.contains(&"wn") && ids.contains(&"wf")
    };

    let detail = generate(&mut connection, 12);
    assert!(has_markers(&detail));
    assert!(detail.report.plan.wishes.iter().all(|wish| wish.fulfilled));

    // Manuell einen Dienst auf den Normal-Wunsch legen → Wunsch nicht erfüllt,
    // Markierung bleibt erhalten.
    let edited = update_draft_assignment(
        &connection,
        &detail.draft.id,
        "e01",
        d(2026, 12, 10),
        Some(ShiftKind::Day),
    )
    .unwrap();
    assert!(has_markers(&edited));
    let normal = edited
        .report
        .plan
        .wishes
        .iter()
        .find(|wish| wish.wish_id == "wn")
        .unwrap();
    assert!(!normal.fulfilled);

    let rechecked = revalidate_draft(&mut connection, &detail.draft.id).unwrap();
    assert!(has_markers(&rechecked));

    let reopened = get_draft(&connection, &detail.draft.id).unwrap();
    assert!(has_markers(&reopened));
    assert!(
        !reopened
            .report
            .plan
            .wishes
            .iter()
            .find(|wish| wish.wish_id == "wn")
            .unwrap()
            .fulfilled
    );
    // Die Markierung erzeugt keinen Eintrag in shifts oder im Entwurf.
    assert!(!reopened
        .fixed
        .iter()
        .any(|cell| cell.date == d(2026, 12, 11) && cell.employee_id == "e02"));
}
