//! Tests der Dienstplanfreigabe (Phase 7 / Schritt 5).
//! Nur erfundene Daten und temporäre Datenbanken – nie die echte Datenbank.

use super::release::*;
use super::repository::*;
use super::vacation::VacationStatus;
use super::vacation_planning_tests::{database, dd, entry, set_nrw};
use super::vacation_repository as vr;
use crate::database::{insert_shift, save_shift, Shift};
use rusqlite::{params, Connection};

const MON_FRI: u8 = 0b001_1111;

fn draft(c: &mut Connection, month: u32, seed: u64) -> String {
    generate_position_draft(c, 2026, month, seed, &mut |_| {})
        .unwrap()
        .draft
        .id
}

fn shift_count(c: &Connection) -> i64 {
    c.query_row("SELECT COUNT(*) FROM shifts", [], |r| r.get(0))
        .unwrap()
}

fn release_rows(c: &Connection) -> i64 {
    c.query_row("SELECT COUNT(*) FROM schedule_releases", [], |r| r.get(0))
        .unwrap()
}

fn status_of(c: &Connection, id: &str) -> String {
    c.query_row(
        "SELECT status FROM schedule_drafts WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )
    .unwrap()
}

fn plain_shift(id: &str, employee: &str, date: &str, position: &str) -> Shift {
    Shift {
        id: id.into(),
        employee_id: employee.into(),
        date: date.into(),
        shift_type: "x".into(),
        note: String::new(),
        position_id: Some(position.into()),
    }
}

fn clean(mut check: ReleaseCheck) -> ReleaseCheck {
    check.checked_at.clear();
    check
}

fn approve(c: &mut Connection, id: &str) -> ReleaseOutcome {
    approve_draft(c, id, true).unwrap()
}

// ---------------------------------------------------------------------------
// Freigabe und Prüfung
// ---------------------------------------------------------------------------

#[test]
fn a_clean_draft_can_be_released_and_locks_the_month() {
    let mut c = database("rel-ok");
    let id = draft(&mut c, 12, 1);
    let check = check_draft(&c, &id).unwrap();
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    assert_eq!(check.state, "pruefbereit");
    assert_eq!(check.coverage.open, 0);
    assert_eq!(check.coverage.rate_percent, 100.0);
    assert!(check.duties > 0 && check.employees_in_plan > 0);
    assert!(
        check.quality.is_some(),
        "bestehende Qualitätsanalyse genutzt"
    );

    let outcome = approve(&mut c, &id);
    assert_eq!(
        outcome.outcome,
        ReleaseOutcomeKind::Released,
        "{}",
        outcome.message
    );
    let release = outcome.release.unwrap();
    assert_eq!(
        (release.version, release.status.as_str()),
        (1, "freigegeben")
    );
    assert_eq!(release.approved_by, "Lokale Planung");
    assert!(!release.identity_verified);
    assert_eq!(release.approved_by_role, None);
    assert!(release.previous_release_id.is_none());
    assert_eq!(
        release.duties as i64,
        shift_count(&c),
        "alle Dienste übernommen"
    );
    assert_eq!(status_of(&c, &id), "Übernommen");
    let months = month_releases(&c, 2026, 12).unwrap();
    assert!(months.locked && months.impact.is_empty());
    assert_eq!(months.events.len(), 1);
    assert_eq!(months.events[0].kind, "freigegeben");
    // Der freigegebene Entwurf erscheint als „freigegeben“.
    assert_eq!(check_draft(&c, &id).unwrap().state, "freigegeben");
}

#[test]
fn a_blocking_rule_error_prevents_the_release_and_changes_nothing() {
    let mut c = database("rel-error");
    let id = draft(&mut c, 12, 2);
    c.pragma_update(None, "foreign_keys", "OFF").unwrap();
    c.execute(
        "UPDATE schedule_draft_assignments SET position_id = 'gibt-es-nicht' WHERE rowid = \
         (SELECT MIN(rowid) FROM schedule_draft_assignments WHERE draft_id = ?1)",
        params![id],
    )
    .unwrap();
    let check = check_draft(&c, &id).unwrap();
    assert!(!check.can_release);
    assert!(
        check.blocking.iter().any(|f| f.code == "UNKNOWN_POSITION"),
        "{:?}",
        check.blocking
    );
    let outcome = approve(&mut c, &id);
    assert_eq!(outcome.outcome, ReleaseOutcomeKind::Rejected);
    assert_eq!(shift_count(&c), 0);
    assert_eq!(release_rows(&c), 0);
    assert_eq!(status_of(&c, &id), "Entwurf");
}

#[test]
fn warnings_do_not_block_the_release() {
    let mut c = database("rel-warn");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    // Vorgemerkter Urlaub: Hinweis, keine Blockade, keine Wirkung auf den Plan.
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    let id = draft(&mut c, 12, 3);
    let check = check_draft(&c, &id).unwrap();
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    assert!(
        check.warnings.iter().any(|w| w.code == "plannedVacation"),
        "{:?}",
        check.warnings
    );
    assert!(check.can_release);
    assert_eq!(approve(&mut c, &id).outcome, ReleaseOutcomeKind::Released);
}

#[test]
fn a_stale_draft_cannot_be_released_and_changes_between_check_and_release_are_detected() {
    let mut c = database("rel-stale");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    let id = draft(&mut c, 12, 4);
    assert!(check_draft(&c, &id).unwrap().can_release);
    // Änderung nach der Prüfung (Urlaub genehmigt) → Basis geändert.
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 14),
            dd(2026, 12, 15),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    let outcome = approve(&mut c, &id);
    assert_eq!(outcome.outcome, ReleaseOutcomeKind::Rejected);
    assert!(outcome
        .check
        .blocking
        .iter()
        .any(|f| f.code == "baseChanged"));
    assert_eq!(outcome.check.state, "veraltet");
    assert_eq!(shift_count(&c), 0, "nichts übernommen");
    assert_eq!(release_rows(&c), 0);
    // Danach als veraltet markiert; jede weitere Freigabe scheitert an „stale“.
    let again = check_draft(&c, &id).unwrap();
    assert!(again.blocking.iter().any(|f| f.code == "stale"));
    assert_eq!(approve(&mut c, &id).outcome, ReleaseOutcomeKind::Rejected);
}

#[test]
fn open_required_positions_block_the_release() {
    let mut c = database("rel-open");
    let id = draft(&mut c, 12, 5);
    c.execute(
        "DELETE FROM schedule_draft_assignments WHERE rowid = \
         (SELECT MIN(rowid) FROM schedule_draft_assignments WHERE draft_id = ?1)",
        params![id],
    )
    .unwrap();
    let check = check_draft(&c, &id).unwrap();
    assert!(check.coverage.open >= 1 && check.coverage.rate_percent < 100.0);
    assert!(
        check.blocking.iter().any(|f| f.code == "UNFILLED_POSITION"),
        "{:?}",
        check.blocking
    );
    assert_eq!(approve(&mut c, &id).outcome, ReleaseOutcomeKind::Rejected);
    assert_eq!(shift_count(&c), 0);
}

#[test]
fn a_duty_in_approved_vacation_blocks_the_release_but_planned_vacation_does_not() {
    let mut c = database("rel-vac");
    vr::set_work_week(&c, "e03", Some(MON_FRI)).unwrap();
    vr::set_work_week(&c, "e04", Some(MON_FRI)).unwrap();
    vr::create_entry(
        &c,
        entry(
            "e03",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Approved,
        ),
    )
    .unwrap();
    vr::create_entry(
        &c,
        entry(
            "e04",
            dd(2026, 12, 7),
            dd(2026, 12, 11),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    let id = draft(&mut c, 12, 6);
    assert!(check_draft(&c, &id).unwrap().can_release);
    // Ein Dienst im genehmigten Urlaub (Entwurf von Hand verändert).
    c.execute(
        "UPDATE schedule_draft_assignments SET employee_id = 'e03' WHERE rowid = \
         (SELECT MIN(rowid) FROM schedule_draft_assignments WHERE draft_id = ?1 AND shift_date = '2026-12-08' \
          AND employee_id NOT IN ('e03'))",
        params![id],
    )
    .unwrap();
    let check = check_draft(&c, &id).unwrap();
    assert!(
        check.blocking.iter().any(|f| f.code == "ABSENCE_OVERLAP"),
        "{:?}",
        check.blocking
    );
    // Vorgemerkter Urlaub taucht nur als Warnung auf.
    assert!(check.warnings.iter().any(|f| f.code == "plannedVacation"));
    assert!(check.blocking.iter().all(|f| f.code != "plannedVacation"));
    assert_eq!(approve(&mut c, &id).outcome, ReleaseOutcomeKind::Rejected);
    assert_eq!(shift_count(&c), 0);
}

#[test]
fn holiday_duties_are_reported_separately_and_sunday_holidays_count_once() {
    let mut c = database("rel-holiday");
    set_nrw(&c);
    // 1.11.2026 (Allerheiligen, NRW) ist ein Sonntag.
    let id = draft(&mut c, 11, 7);
    let check = check_draft(&c, &id).unwrap();
    let info = check
        .infos
        .iter()
        .find(|f| f.code == "holidays")
        .expect("Feiertagsinformation");
    assert!(info.message.contains("an Sonntagen"), "{}", info.message);
    assert!(info.message.contains("nur einmal"), "{}", info.message);
    let team = check.quality.as_ref().unwrap();
    assert!(
        team.dimensions.iter().any(|d| d.key == "holidays"),
        "Feiertage als eigene Kategorie der Qualitätsanalyse"
    );
    // Jeder Dienst am Feiertag wird nur einmal gezählt: Dienste insgesamt bleiben gleich.
    let duties: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM schedule_draft_assignments WHERE draft_id = ?1",
            params![id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(check.duties as i64, duties);
}

#[test]
fn the_check_is_deterministic() {
    let mut c = database("rel-det");
    let id = draft(&mut c, 12, 8);
    let first = clean(check_draft(&c, &id).unwrap());
    let second = clean(check_draft(&c, &id).unwrap());
    assert_eq!(first, second);
}

// ---------------------------------------------------------------------------
// Schutz freigegebener Pläne
// ---------------------------------------------------------------------------

#[test]
fn a_released_plan_cannot_be_edited_regenerated_or_overwritten() {
    let mut c = database("rel-lock");
    let first = draft(&mut c, 12, 9);
    let second = draft(&mut c, 12, 10);
    assert_eq!(
        approve(&mut c, &first).outcome,
        ReleaseOutcomeKind::Released
    );
    let before: i64 = shift_count(&c);

    // Direkte Bearbeitung: anlegen, ändern, verschieben, löschen.
    let (id, employee, date, position): (String, String, String, String) = c
        .query_row(
            "SELECT id, employee_id, shift_date, position_id FROM shifts ORDER BY shift_date LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    let locked = |error: String| assert!(error.contains("freigegeben"), "{error}");
    locked(save_shift(&c, plain_shift(&id, &employee, &date, &position)).unwrap_err());
    locked(save_shift(&c, plain_shift(&id, &employee, "2027-01-04", &position)).unwrap_err());
    locked(insert_shift(&c, plain_shift("neu", &employee, "2026-12-31", &position)).unwrap_err());
    locked(ensure_date_unlocked_for_test(&c, "2026-12-15").unwrap_err());
    // Keine Neugenerierung, keine Überschreibung durch einen anderen Entwurf.
    let error = generate_position_draft(&mut c, 2026, 12, 11, &mut |_| {})
        .map(|_| ())
        .unwrap_err();
    locked(error);
    let result = apply_draft(&mut c, &second, false).unwrap();
    assert_eq!(result.outcome, ApplyOutcome::MonthLocked);
    assert_eq!(shift_count(&c), before);
    assert_eq!(status_of(&c, &second), "Entwurf");
    // Zweite Freigabe desselben Monats ist unmöglich.
    assert_eq!(
        approve(&mut c, &second).outcome,
        ReleaseOutcomeKind::Rejected
    );
    assert_eq!(release_rows(&c), 1);
    // Genehmigter Urlaub im freigegebenen Monat würde den Plan still verändern.
    vr::set_work_week(&c, "e05", Some(MON_FRI)).unwrap();
    let error = vr::create_entry(
        &c,
        entry(
            "e05",
            dd(2026, 12, 14),
            dd(2026, 12, 15),
            VacationStatus::Approved,
        ),
    )
    .unwrap_err();
    locked(error);
    // Vorgemerkter Urlaub bleibt möglich.
    vr::create_entry(
        &c,
        entry(
            "e05",
            dd(2026, 12, 14),
            dd(2026, 12, 15),
            VacationStatus::Planned,
        ),
    )
    .unwrap();
    // Mitarbeiter mit freigegebenen Diensten sind nicht löschbar.
    locked(ensure_employee_deletable(&c, &employee).unwrap_err());
}

fn ensure_date_unlocked_for_test(c: &Connection, date: &str) -> Result<(), String> {
    ensure_date_unlocked(
        c,
        chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
    )
}

#[test]
fn later_changes_to_master_data_show_up_as_impact_without_touching_the_release() {
    let mut c = database("rel-impact");
    let id = draft(&mut c, 12, 12);
    approve(&mut c, &id);
    let before = month_releases(&c, 2026, 12).unwrap();
    assert!(before.impact.is_empty());
    let (employee, position): (String, String) = c
        .query_row(
            "SELECT employee_id, position_id FROM shifts ORDER BY shift_date, employee_id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    // Berechtigung entzogen, Mitarbeiter deaktiviert.
    c.execute(
        "UPDATE employee_position_permissions SET allowed = 0 WHERE employee_id = ?1 AND position_id = ?2",
        params![employee, position],
    )
    .unwrap();
    c.execute(
        "UPDATE employees SET active = 0 WHERE id = ?1",
        params![employee],
    )
    .unwrap();
    let after = month_releases(&c, 2026, 12).unwrap();
    let kinds: Vec<&str> = after.impact.iter().map(|i| i.kind.as_str()).collect();
    assert!(
        kinds.contains(&"permission") && kinds.contains(&"inactive"),
        "{kinds:?}"
    );
    // Die freigegebene Version selbst bleibt unverändert.
    assert_eq!(before.active, after.active);
    assert!(after.locked);
}

// ---------------------------------------------------------------------------
// Zurückziehen, Versionen, Historie
// ---------------------------------------------------------------------------

#[test]
fn withdrawing_is_traceable_and_keeps_the_duties() {
    let mut c = database("rel-withdraw");
    let id = draft(&mut c, 12, 13);
    let release = approve(&mut c, &id).release.unwrap();
    let duties = shift_count(&c);

    assert!(
        withdraw(&mut c, &release.id, "x", false).is_err(),
        "Bestätigung nötig"
    );
    let months = withdraw(&mut c, &release.id, "Fehler in KW 50", true).unwrap();
    assert!(!months.locked && months.active.is_none());
    let old = &months.history[0];
    assert_eq!(old.status, "zurückgezogen");
    assert_eq!(old.withdrawn_by.as_deref(), Some("Lokale Planung"));
    assert_eq!(old.withdraw_reason.as_deref(), Some("Fehler in KW 50"));
    assert!(old.withdrawn_at.is_some());
    assert_eq!(months.events.len(), 2);
    assert_eq!(months.events[0].kind, "zurückgezogen");
    assert_eq!(shift_count(&c), duties, "Dienste bleiben");
    // Zurückgezogen gilt nicht mehr als aktuell und nicht als freigegeben.
    assert_eq!(check_draft(&c, &id).unwrap().state, "zurueckgezogen");
    assert!(
        withdraw(&mut c, &release.id, "", true).is_err(),
        "nur einmal"
    );
    // Der Monat ist wieder bearbeitbar.
    let (sid, employee, date): (String, String, String) = c
        .query_row(
            "SELECT id, employee_id, shift_date FROM shifts LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let _ = (employee, date);
    c.execute("DELETE FROM shifts WHERE id = ?1", params![sid])
        .unwrap();
}

#[test]
fn withdrawing_unlocks_only_that_month_for_editing_and_correction() {
    let mut c = database("rel-unlock-one");
    let november = draft(&mut c, 11, 3);
    approve(&mut c, &november).release.unwrap();
    let december = draft(&mut c, 12, 13);
    let release = approve(&mut c, &december).release.unwrap();
    let first_of = |c: &Connection, month: &str| -> Shift {
        c.query_row(
            "SELECT id, employee_id, shift_date, shift_type, note, position_id FROM shifts \
             WHERE substr(shift_date, 1, 7) = ?1 ORDER BY shift_date, id LIMIT 1",
            params![month],
            |r| {
                Ok(Shift {
                    id: r.get(0)?,
                    employee_id: r.get(1)?,
                    date: r.get(2)?,
                    shift_type: r.get(3)?,
                    note: r.get(4)?,
                    position_id: r.get(5)?,
                })
            },
        )
        .unwrap()
    };

    // Offiziell freigegeben: gesperrt.
    let own = first_of(&c, "2026-12");
    assert!(save_shift(&c, own.clone())
        .unwrap_err()
        .contains("freigegeben"));

    withdraw(&mut c, &release.id, "Korrektur", true).unwrap();

    // Zurückgezogen: bearbeitbar, ohne Rest-Sperre.
    assert!(!month_releases(&c, 2026, 12).unwrap().locked);
    save_shift(&c, own).unwrap();
    ensure_generation_allowed(&c, 2026, 12).unwrap();

    // Der Dienstplan ist als Korrekturversion prüfbar; der alte Entwurf bleibt Nachweis.
    let correction = check_current_plan(&c, 2026, 12).unwrap();
    assert!(correction.can_release, "{:?}", correction.blocking);
    assert_eq!(check_draft(&c, &december).unwrap().state, "zurueckgezogen");
    assert_eq!(status_of(&c, &december), STATUS_APPLIED);

    // Der andere freigegebene Monat bleibt gesperrt und unverändert.
    assert!(month_releases(&c, 2026, 11).unwrap().locked);
    assert!(save_shift(&c, first_of(&c, "2026-11"))
        .unwrap_err()
        .contains("freigegeben"));
}

#[test]
fn a_correction_version_references_the_old_one_and_leaves_it_unchanged() {
    let mut c = database("rel-version");
    let id = draft(&mut c, 12, 14);
    let v1 = approve(&mut c, &id).release.unwrap();
    withdraw(&mut c, &v1.id, "Korrektur", true).unwrap();
    let v1_before = load_releases(&c, 2026, 12).unwrap().remove(0);
    let snapshot_before: String = c
        .query_row(
            "SELECT group_concat(employee_id || shift_date || label, '|') FROM \
             (SELECT * FROM schedule_release_items WHERE release_id = ?1 ORDER BY shift_date, employee_id)",
            params![v1.id],
            |r| r.get(0),
        )
        .unwrap();

    // Korrektur im (entsperrten) Dienstplan: ein Dienst wird getauscht.
    let mut valid_replacement_found = false;
    let shifts = {
        let mut statement = c
            .prepare(
                "SELECT id, employee_id, shift_date, position_id FROM shifts \
                 WHERE position_id IS NOT NULL ORDER BY shift_date, id",
            )
            .unwrap();
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    };
    for (shift_id, original_employee, date, position) in shifts {
        let candidates = {
            let mut statement = c
                .prepare(
                    "SELECT id FROM employees WHERE id NOT IN \
                     (SELECT employee_id FROM shifts WHERE shift_date = ?1) ORDER BY id",
                )
                .unwrap();
            statement
                .query_map(params![date], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        c.execute("DELETE FROM shifts WHERE id = ?1", params![shift_id])
            .unwrap();
        for employee in candidates {
            insert_shift(&c, plain_shift("korrektur", &employee, &date, &position)).unwrap();
            if check_current_plan(&c, 2026, 12)
                .unwrap()
                .blocking
                .is_empty()
            {
                valid_replacement_found = true;
                break;
            }
            c.execute("DELETE FROM shifts WHERE id = 'korrektur'", [])
                .unwrap();
        }
        if valid_replacement_found {
            break;
        }
        insert_shift(
            &c,
            plain_shift(&shift_id, &original_employee, &date, &position),
        )
        .unwrap();
    }
    assert!(
        valid_replacement_found,
        "eine gültige Tauschkandidatur existiert"
    );
    let check = check_current_plan(&c, 2026, 12).unwrap();
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    let outcome = approve_current_plan(&mut c, 2026, 12, true).unwrap();
    let v2 = outcome.release.expect(&outcome.message);
    assert_eq!(v2.version, 2);
    assert_eq!(v2.previous_release_id.as_deref(), Some(v1.id.as_str()));
    assert_ne!(
        v2.content_hash, v1.content_hash,
        "Inhalt unterscheidet sich"
    );
    assert_eq!(v2.approved_by, "Lokale Planung");
    assert!(month_releases(&c, 2026, 12).unwrap().locked);

    // Alte Version ist unverändert (Datensatz und Stand).
    let history = load_releases(&c, 2026, 12).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[1], v1_before);
    let snapshot_after: String = c
        .query_row(
            "SELECT group_concat(employee_id || shift_date || label, '|') FROM \
             (SELECT * FROM schedule_release_items WHERE release_id = ?1 ORDER BY shift_date, employee_id)",
            params![v1.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(snapshot_before, snapshot_after);
}

#[test]
fn release_history_is_immutable_and_only_one_release_per_month_can_be_active() {
    let mut c = database("rel-history");
    let id = draft(&mut c, 12, 15);
    let release = approve(&mut c, &id).release.unwrap();
    let forbidden = |c: &Connection, sql: &str| {
        let error = c.execute(sql, []).unwrap_err().to_string();
        assert!(error.contains("unveränderlich"), "{sql}: {error}");
    };
    forbidden(&c, "DELETE FROM schedule_releases");
    forbidden(&c, "DELETE FROM schedule_release_items");
    forbidden(&c, "DELETE FROM schedule_release_events");
    forbidden(&c, "UPDATE schedule_release_items SET label = 'X'");
    forbidden(&c, "UPDATE schedule_release_events SET actor = 'X'");
    forbidden(&c, "UPDATE schedule_releases SET approved_by = 'X'");
    forbidden(&c, "UPDATE schedule_releases SET content_hash = 'X'");
    // Eine zweite aktive Freigabe desselben Monats verhindert schon die Datenbank.
    let duplicate = c.execute(
        "INSERT INTO schedule_releases (id, plan_year, plan_month, version, status, source, planning_model, \
         fingerprint, content_hash, approved_by) VALUES ('zweite', 2026, 12, 2, 'freigegeben', 'entwurf', 2, 'f', 'h', 'X')",
        [],
    );
    assert!(duplicate.is_err());
    // Erlaubt ist nur der Übergang freigegeben → zurückgezogen, danach nichts mehr.
    withdraw(&mut c, &release.id, "", true).unwrap();
    forbidden(&c, "UPDATE schedule_releases SET status = 'freigegeben'");
    forbidden(&c, "UPDATE schedule_releases SET withdraw_reason = 'neu'");
}

#[test]
fn release_needs_an_explicit_confirmation() {
    let mut c = database("rel-auth");
    let id = draft(&mut c, 12, 16);
    assert!(approve_draft(&mut c, &id, false).is_err());
    assert_eq!(shift_count(&c), 0);
    assert_eq!(release_rows(&c), 0);
    assert_eq!(status_of(&c, &id), "Entwurf");
}

#[test]
fn two_connections_cannot_release_the_same_month_twice() {
    let mut a = database("rel-parallel");
    let first = draft(&mut a, 12, 17);
    let second = draft(&mut a, 12, 18);
    let path = a.path().unwrap().to_string();
    let mut b = Connection::open(path).unwrap();
    b.pragma_update(None, "foreign_keys", "ON").unwrap();
    assert_eq!(
        approve(&mut a, &first).outcome,
        ReleaseOutcomeKind::Released
    );
    // Die zweite Verbindung sieht den neuen Stand sofort und wird abgewiesen.
    let outcome = approve_draft(&mut b, &second, true).unwrap();
    assert_eq!(outcome.outcome, ReleaseOutcomeKind::Rejected);
    assert_eq!(release_rows(&a), 1);
    // Die Sperre gilt auch für die zweite Verbindung.
    assert!(generate_position_draft(&mut b, 2026, 12, 19, &mut |_| {}).is_err());
}

#[test]
fn a_failed_release_rolls_everything_back() {
    let mut c = database("rel-rollback");
    let id = draft(&mut c, 12, 20);
    // Ein Dienst entsteht von Hand nach der Erstellung des Entwurfs (Basis geändert).
    let position: String = c
        .query_row("SELECT id FROM positions WHERE code = 'LF'", [], |r| {
            r.get(0)
        })
        .unwrap();
    insert_shift(&c, plain_shift("alt", "e01", "2026-12-16", &position)).unwrap();
    let before = shift_count(&c);
    let outcome = approve(&mut c, &id);
    assert_eq!(outcome.outcome, ReleaseOutcomeKind::Rejected);
    assert_eq!(shift_count(&c), before);
    assert_eq!(release_rows(&c), 0);
    let events: i64 = c
        .query_row("SELECT COUNT(*) FROM schedule_release_events", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(events, 0);
}

// ---------------------------------------------------------------------------
// Alte Entwürfe, Modell 1 und 3
// ---------------------------------------------------------------------------

#[test]
fn legacy_model_1_drafts_still_load_but_cannot_be_released() {
    let mut c = database("rel-legacy");
    let id = generate_draft(&mut c, 2026, 12, 23, &mut |_| {})
        .unwrap()
        .draft
        .id;
    // Entwurf aus der Zeit vor Schema v2 (Planungsmodell 1).
    c.execute("UPDATE schedule_drafts SET planning_model = 1", [])
        .unwrap();
    assert!(get_draft(&c, &id).is_ok(), "alte Entwürfe bleiben ladbar");
    let check = check_draft(&c, &id).unwrap();
    assert!(check.blocking.iter().any(|f| f.code == "legacyModel"));
    assert!(!check.can_release);
    assert_eq!(
        approve_draft(&mut c, &id, true).unwrap().outcome,
        ReleaseOutcomeKind::Rejected
    );
    assert_eq!(shift_count(&c), 0);
}

#[test]
fn transitional_model_3_drafts_can_be_checked_and_released() {
    let mut c = database("rel-model3");
    super::grant_all_positions(&c);
    let id = generate_draft(&mut c, 2026, 12, 21, &mut |_| {})
        .unwrap()
        .draft
        .id;
    let check = check_draft(&c, &id).unwrap();
    assert_eq!(check.planning_model, 3);
    assert!(
        check.quality.is_none(),
        "keine Qualitätsanalyse für Modell 3"
    );
    assert!(check.blocking.is_empty(), "{:?}", check.blocking);
    let outcome = approve(&mut c, &id);
    assert_eq!(
        outcome.outcome,
        ReleaseOutcomeKind::Released,
        "{}",
        outcome.message
    );
    assert_eq!(outcome.release.unwrap().planning_model, 3);
    assert!(month_releases(&c, 2026, 12).unwrap().locked);
}

#[test]
fn database_integrity_holds_after_all_release_operations() {
    let mut c = database("rel-integrity");
    let id = draft(&mut c, 12, 22);
    let release = approve(&mut c, &id).release.unwrap();
    withdraw(&mut c, &release.id, "Test", true).unwrap();
    approve_current_plan(&mut c, 2026, 12, true).unwrap();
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
    assert_eq!(violations, 0);
}

#[test]
fn a_release_records_the_local_device_without_a_verified_identity() {
    let mut c = database("rel-identity");
    let id = draft(&mut c, 12, 31);
    let release = approve(&mut c, &id).release.unwrap();
    assert_eq!(release.approved_by, "Lokale Planung");
    assert!(!release.identity_verified);
    let (user, username, role, verified): (Option<String>, Option<String>, Option<String>, i64) = c
        .query_row(
            "SELECT approved_by_user_id, approved_by_username, approved_by_role, identity_verified FROM schedule_releases WHERE id = ?1",
            params![release.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        (user, username.as_deref(), role, verified),
        (None, Some("Lokale Planung"), None, 0)
    );
    let months = withdraw(&mut c, &release.id, "Korrektur", true).unwrap();
    let old = &months.history[0];
    assert_eq!(old.withdrawn_by.as_deref(), Some("Lokale Planung"));
    assert_eq!(old.withdrawn_by_role, None);
    assert!(months
        .events
        .iter()
        .all(|e| !e.identity_verified && e.actor_role.is_none()));
    // Die gespeicherte Identität ist unveränderlich.
    assert!(c
        .execute(
            "UPDATE schedule_releases SET approved_by_role = 'dienstplanverantwortlicher'",
            []
        )
        .is_err());
}

#[test]
fn release_works_without_a_registered_user() {
    let mut c = database("rel-no-user");
    let id = draft(&mut c, 12, 32);
    let release = approve(&mut c, &id).release.unwrap();
    assert_eq!(release.approved_by, "Lokale Planung");
    assert_eq!(
        c.query_row(
            "SELECT status FROM schedule_releases WHERE id = ?1",
            params![release.id],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "freigegeben"
    );
    withdraw(&mut c, &release.id, "x", true).unwrap();
}

// ---------------------------------------------------------------------------
// Dienst-Zielbereiche (Phase 7, Spezifikation Abschnitt 25): Einordnung bei der Freigabe
// ---------------------------------------------------------------------------

#[test]
fn duty_target_hints_never_block_a_release() {
    let mut c = database("rel-duty-hint");
    let id = draft(&mut c, 12, 41);
    let check = check_draft(&c, &id).unwrap();
    // 14 planbare Personen, rund 21 Dienste je Person < 25: ein zusammengefasster Hinweis.
    assert!(
        check.infos.iter().any(|f| f.code == "STRUCTURAL_DUTY_GAP"),
        "{:?}",
        check.infos
    );
    assert!(!check.blocking.iter().any(|f| f.code.contains("DUTY")));
    assert!(!check.warnings.iter().any(|f| f.code.contains("DUTY")));
    assert!(check.can_release, "{:?}", check.blocking);
    // Die Freigabe selbst bleibt unverändert möglich.
    assert_eq!(approve(&mut c, &id).outcome, ReleaseOutcomeKind::Released);
}

#[test]
fn a_warning_above_the_duty_range_stays_a_warning_and_never_blocks() {
    let c = database("rel-duty-over");
    let position: String = c
        .query_row("SELECT id FROM positions WHERE code = 'LF'", [], |r| {
            r.get(0)
        })
        .unwrap();
    // 27 Dienste (Montag frei, 6 am Stück, 6 je ISO-Woche) für e01 im Dezember 2026.
    let days = [
        1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18, 19, 20, 22, 23, 24, 25, 26, 27, 29,
        30, 31,
    ];
    for (i, day) in days.iter().enumerate() {
        insert_shift(
            &c,
            plain_shift(
                &format!("z{i}"),
                "e01",
                &format!("2026-12-{day:02}"),
                &position,
            ),
        )
        .unwrap();
    }
    let check = check_current_plan(&c, 2026, 12).unwrap();
    assert!(
        check.warnings.iter().any(|f| f.code == "DUTY_TARGET_OVER"),
        "{:?}",
        check.warnings
    );
    assert!(
        !check.blocking.iter().any(|f| f.code.contains("DUTY")),
        "{:?}",
        check.blocking
    );
}

#[test]
fn the_transitional_model_reports_no_duty_target_findings() {
    let mut c = database("rel-model3-duty");
    let detail = generate_draft(&mut c, 2026, 12, 5, &mut |_| {}).unwrap();
    assert_eq!(detail.draft.planning_model, PLANNING_MODEL_TRANSITIONAL);
    let report = serde_json::to_string(&detail.report).unwrap();
    assert!(
        !report.contains("DUTY_TARGET"),
        "Modell 3 kennt keine Dienst-Zielbereiche"
    );
    assert!(!report.contains("STRUCTURAL_DUTY_GAP"));
}
