//! Dienstplanfreigabe und Freigabehistorie (Phase 7 / Schritt 5).
//!
//! Die Freigabe führt **keine eigene Planungs- oder Prüflogik** ein: Sie nutzt
//! die vorhandene Validierung (`validate` / `validate_positions`), die
//! Qualitätsanalyse (`analyze_plan`) und die bestehende Übernahme
//! (`apply_body`) und fasst deren Ergebnisse zu einer Freigabeprüfung mit
//! blockierenden Fehlern, Warnungen und Informationen zusammen.
//!
//! Ablauf: Ein offener, aktueller Entwurf wird in **einer** Schreibtransaktion
//! neu geprüft, in den Dienstplan übernommen, als Version des Monats
//! festgehalten und damit gesperrt. Zurückziehen archiviert die Freigabe
//! (die Dienste bleiben), danach ist der Monat wieder bearbeitbar; eine
//! Korrekturversion entsteht durch erneutes Freigeben mit Verweis auf die
//! vorherige Version. Die Historie ist per Datenbank-Trigger unveränderlich.

use super::calendar::MonthContext;
use super::catalog::PLANNING_MODEL_POSITIONS;
use super::position_validate::{PositionAssignment, PositionPlanningInput};
pub use super::release_lock::{active_release, load_releases, locked_message};
use super::release_lock::{db, release_by_id};
#[cfg(test)]
pub use super::release_lock::{
    ensure_date_unlocked, ensure_employee_deletable, ensure_generation_allowed,
};
use super::release_rules::{
    add_month_context, closed_draft_check, compare_with_release, content_hash, evaluate_positional,
    evaluate_transitional, month_label, split_production_duties, Item, ItemFacts, MonthFacts,
};
pub use super::release_rules::{ImpactItem, ReleaseCheck, ReleaseRecord, ReleaseSource};
use super::repository::{
    apply_body, ensure_current_model, fingerprint_for_model, load_assignments, load_planning_input,
    load_position_assignments, load_position_planning_input, mark_applied, mark_stale, new_id,
    read_draft_row, ApplyOutcome, ApplyStep, STATUS_DRAFT,
};
use super::vacation_repository as vr;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

const LOCAL_AUDIT_ACTOR: &str = "Lokale Planung";

// ---------------------------------------------------------------------------
// Datentypen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseEvent {
    pub release_id: String,
    pub version: i64,
    /// `freigegeben` | `zurückgezogen`
    pub kind: String,
    pub actor: String,
    pub actor_role: Option<String>,
    pub identity_verified: bool,
    pub note: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthReleases {
    pub year: i32,
    pub month: u32,
    pub locked: bool,
    pub active: Option<ReleaseRecord>,
    /// Alle Versionen, neueste zuerst.
    pub history: Vec<ReleaseRecord>,
    pub events: Vec<ReleaseEvent>,
    /// Auswirkungen späterer Änderungen auf die aktive Freigabe.
    pub impact: Vec<ImpactItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReleaseOutcomeKind {
    Released,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseOutcome {
    pub outcome: ReleaseOutcomeKind,
    pub message: String,
    pub check: ReleaseCheck,
    pub release: Option<ReleaseRecord>,
}

// ---------------------------------------------------------------------------
// Lesen
// ---------------------------------------------------------------------------

fn load_events(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<Vec<ReleaseEvent>, String> {
    let mut statement = connection
        .prepare(
            "SELECT e.release_id, r.version, e.kind, e.actor, e.note, e.occurred_at, e.actor_role, e.identity_verified \
             FROM schedule_release_events e JOIN schedule_releases r ON r.id = e.release_id \
             WHERE r.plan_year = ?1 AND r.plan_month = ?2 \
             ORDER BY e.occurred_at DESC, e.rowid DESC",
        )
        .map_err(db("Freigabeverlauf konnte nicht geladen werden"))?;
    let rows = statement
        .query_map(params![year, month], |row| {
            Ok(ReleaseEvent {
                release_id: row.get(0)?,
                version: row.get(1)?,
                kind: row.get(2)?,
                actor: row.get(3)?,
                actor_role: row.get(6)?,
                identity_verified: row.get::<_, i64>(7)? != 0,
                note: row.get(4)?,
                occurred_at: row.get(5)?,
            })
        })
        .map_err(db("Freigabeverlauf konnte nicht geladen werden"))?;
    rows.collect::<Result<_, _>>()
        .map_err(db("Freigabeverlauf konnte nicht gelesen werden"))
}

pub fn month_releases(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<MonthReleases, String> {
    MonthContext::new(year, month)?;
    let history = load_releases(connection, year, month)?;
    let active = history.iter().find(|r| r.status == "freigegeben").cloned();
    let impact = match &active {
        Some(release) => impact_of(connection, release)?,
        None => Vec::new(),
    };
    Ok(MonthReleases {
        year,
        month,
        locked: active.is_some(),
        active,
        history,
        events: load_events(connection, year, month)?,
        impact,
    })
}

// ---------------------------------------------------------------------------
// Prüfung (nutzt die bestehende Validierung und Qualitätsanalyse)
// ---------------------------------------------------------------------------

fn now(connection: &Connection) -> Result<String, String> {
    connection
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |row| {
            row.get(0)
        })
        .map_err(db("Zeit konnte nicht gelesen werden"))
}

/// Hinweise zu Urlaub und Feiertagen mit den aktuellen Urlaubseinträgen ergänzen.
fn add_vacation_context(
    connection: &Connection,
    check: &mut ReleaseCheck,
    facts: MonthFacts,
) -> Result<(), String> {
    let entries = vr::load_entries(connection)?;
    add_month_context(
        check,
        &facts.context,
        &entries,
        &facts.names,
        &facts.holiday_dates,
        &facts.duty_dates,
    );
    Ok(())
}

/// Freigabeprüfung eines Entwurfs. Schreibt nichts.
pub fn check_draft(connection: &Connection, draft_id: &str) -> Result<ReleaseCheck, String> {
    let row = read_draft_row(connection, draft_id)?;
    let (year, month, model) = (
        row.summary.year,
        row.summary.month,
        row.summary.planning_model,
    );
    let context = MonthContext::new(year, month)?;
    let mut check = ReleaseCheck::new(
        ReleaseSource::Draft,
        year,
        month,
        Some(draft_id),
        model,
        now(connection)?,
    );
    check.fingerprint = fingerprint_for_model(connection, &context, model)?;

    if row.summary.status != STATUS_DRAFT {
        let releases = load_releases(connection, year, month)?;
        let of_draft = releases
            .iter()
            .find(|r| r.draft_id.as_deref() == Some(draft_id));
        return Ok(closed_draft_check(check, &row.summary.status, of_draft));
    }
    if let Err(message) = ensure_current_model(&row) {
        check.block("legacyModel", message);
        return Ok(check.finish(false));
    }
    if let Some(release) = active_release(connection, year, month)? {
        check.block("monthReleased", locked_message(&release));
        return Ok(check.finish(false));
    }
    if row.summary.is_stale {
        check.block(
            "stale",
            "Der Entwurf ist veraltet (Ausgangsdaten haben sich geändert). Bitte neu generieren oder erneut prüfen.",
        );
        return Ok(check.finish(true));
    }
    if check.fingerprint != row.base_fingerprint {
        check.block(
            "baseChanged",
            "Der Dienstplan, Urlaub oder die Stammdaten wurden seit der Erstellung des Entwurfs geändert. Der Entwurf ist veraltet.",
        );
        return Ok(check.finish(true));
    }

    if model == PLANNING_MODEL_POSITIONS {
        let input = load_position_planning_input(connection, year, month)?;
        let assignments = load_position_assignments(connection, draft_id)?;
        let facts = evaluate_positional(&mut check, &input, &assignments)?;
        add_vacation_context(connection, &mut check, facts)?;
    } else {
        let input = load_planning_input(connection, year, month, row.config.clone())?;
        let assignments = load_assignments(connection, draft_id)?;
        let facts = evaluate_transitional(&mut check, &input, &assignments)?;
        add_vacation_context(connection, &mut check, facts)?;
    }
    if check.duties == 0 {
        check.block("empty", "Der Entwurf enthält keine Dienste.");
    }
    Ok(check.finish(false))
}

/// Produktive Arbeitsdienste des Monats als Zuweisungen (nur mit Position);
/// Altdienste ohne Position bleiben feste Einträge.
fn production_input(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<(PositionPlanningInput, Vec<PositionAssignment>), String> {
    let context = MonthContext::new(year, month)?;
    let mut input = load_position_planning_input(connection, year, month)?;
    let assignments = split_production_duties(&mut input, &context);
    Ok((input, assignments))
}

/// Freigabeprüfung des aktuellen Dienstplans (Korrekturversion). Nur für
/// positionsbasierte Pläne.
pub fn check_current_plan(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<ReleaseCheck, String> {
    let context = MonthContext::new(year, month)?;
    let mut check = ReleaseCheck::new(
        ReleaseSource::Plan,
        year,
        month,
        None,
        PLANNING_MODEL_POSITIONS,
        now(connection)?,
    );
    check.fingerprint = fingerprint_for_model(connection, &context, PLANNING_MODEL_POSITIONS)?;
    if let Some(release) = active_release(connection, year, month)? {
        check.block("monthReleased", locked_message(&release));
        return Ok(check.finish(false));
    }
    let (input, assignments) = production_input(connection, year, month)?;
    let facts = evaluate_positional(&mut check, &input, &assignments)?;
    add_vacation_context(connection, &mut check, facts)?;
    if check.duties == 0 {
        check.block(
            "empty",
            "Im Dienstplan sind für diesen Monat keine Dienste mit Position eingetragen.",
        );
    }
    Ok(check.finish(false))
}

// ---------------------------------------------------------------------------
// Freigeben und Zurückziehen
// ---------------------------------------------------------------------------

fn read_items(
    connection: &Connection,
    sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<Vec<Item>, String> {
    let mut statement = connection
        .prepare(sql)
        .map_err(db("Dienste konnten nicht gelesen werden"))?;
    let rows = statement
        .query_map(args, |row| {
            Ok(Item {
                employee_id: row.get(0)?,
                employee_name: row.get(1)?,
                date: row.get(2)?,
                label: row.get(3)?,
                position_id: row.get(4)?,
            })
        })
        .map_err(db("Dienste konnten nicht gelesen werden"))?;
    rows.collect::<Result<_, _>>()
        .map_err(db("Dienste konnten nicht verarbeitet werden"))
}

fn draft_items(connection: &Connection, draft_id: &str) -> Result<Vec<Item>, String> {
    read_items(
        connection,
        "SELECT a.employee_id, TRIM(e.first_name || ' ' || e.last_name), a.shift_date, \
                COALESCE(p.code, a.shift_type), a.position_id \
         FROM schedule_draft_assignments a \
         JOIN employees e ON e.id = a.employee_id \
         LEFT JOIN positions p ON p.id = a.position_id \
         WHERE a.draft_id = ?1 ORDER BY a.shift_date, a.employee_id",
        &[&draft_id],
    )
}

fn plan_items(connection: &Connection, context: &MonthContext) -> Result<Vec<Item>, String> {
    let (first, last) = (context.first.to_string(), context.last.to_string());
    read_items(
        connection,
        "SELECT s.employee_id, TRIM(e.first_name || ' ' || e.last_name), s.shift_date, \
                s.shift_type, s.position_id \
         FROM shifts s JOIN employees e ON e.id = s.employee_id \
         WHERE s.shift_date BETWEEN ?1 AND ?2 AND s.shift_type NOT IN ('Frei', 'Urlaub', 'Krank') \
         ORDER BY s.shift_date, s.employee_id",
        &[&first, &last],
    )
}

fn rejected(message: impl Into<String>, check: ReleaseCheck) -> ReleaseOutcome {
    ReleaseOutcome {
        outcome: ReleaseOutcomeKind::Rejected,
        message: message.into(),
        check,
        release: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn write_release(
    transaction: &Connection,
    year: i32,
    month: u32,
    source: ReleaseSource,
    draft_id: Option<&str>,
    model: i64,
    check: &ReleaseCheck,
    items: &[Item],
) -> Result<ReleaseRecord, String> {
    let previous: Option<(String, i64)> = transaction
        .query_row(
            "SELECT id, version FROM schedule_releases WHERE plan_year = ?1 AND plan_month = ?2 \
             ORDER BY version DESC LIMIT 1",
            params![year, month],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(db("Vorherige Version konnte nicht gelesen werden"))?;
    let id = new_id(transaction)?;
    let version = previous.as_ref().map(|(_, v)| v + 1).unwrap_or(1);
    let check_json =
        serde_json::to_string(check).map_err(|error| format!("Prüfbericht: {error}"))?;
    transaction
        .execute(
            "INSERT INTO schedule_releases (id, plan_year, plan_month, version, status, source, draft_id, \
             planning_model, fingerprint, content_hash, previous_release_id, approved_by, approved_at, check_json, \
             approved_by_user_id, approved_by_username, approved_by_role, identity_verified) \
             VALUES (?1, ?2, ?3, ?4, 'freigegeben', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL, ?11, NULL, 0)",
            params![
                id,
                year,
                month,
                version,
                source.as_db(),
                draft_id,
                model,
                check.fingerprint,
                content_hash(items),
                previous.as_ref().map(|(p, _)| p.clone()),
                LOCAL_AUDIT_ACTOR,
                check.checked_at,
                check_json
            ],
        )
        .map_err(db("Freigabe konnte nicht gespeichert werden"))?;
    for item in items {
        transaction
            .execute(
                "INSERT INTO schedule_release_items (release_id, employee_id, employee_name, shift_date, label, position_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, item.employee_id, item.employee_name, item.date, item.label, item.position_id],
            )
            .map_err(db("Freigabestand konnte nicht gespeichert werden"))?;
    }
    transaction
        .execute(
            "INSERT INTO schedule_release_events (id, release_id, kind, actor, note, occurred_at, actor_user_id, actor_role, identity_verified) \
             VALUES (?1, ?2, 'freigegeben', ?3, '', ?4, NULL, NULL, 0)",
            params![new_id(transaction)?, id, LOCAL_AUDIT_ACTOR, check.checked_at],
        )
        .map_err(db("Freigabeverlauf konnte nicht gespeichert werden"))?;
    release_by_id(transaction, &id)
}

/// Gibt einen Entwurf frei: Prüfung, Übernahme in den Dienstplan, Version und
/// Sperre in **einer** Schreibtransaktion. Es gibt keine Möglichkeit, die
/// Prüfung zu umgehen; ein Fehler macht alles rückgängig.
pub fn approve_draft(
    connection: &mut Connection,
    draft_id: &str,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    if !confirmed {
        return Err("Die Freigabe muss ausdrücklich bestätigt werden.".to_string());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db("Freigabe konnte nicht gestartet werden"))?;

    let check = check_draft(&transaction, draft_id)?;
    if !check.can_release {
        let base_changed = check.blocking.iter().any(|f| f.code == "baseChanged");
        let message = format!(
            "Die Freigabe ist nicht möglich: {} blockierende(r) Fehler. Es wurde nichts geändert.",
            check.blocking.len()
        );
        drop(transaction);
        if base_changed {
            mark_stale(connection, draft_id)?;
        }
        return Ok(rejected(message, check));
    }
    let row = read_draft_row(&transaction, draft_id)?;
    let (year, month, model) = (
        row.summary.year,
        row.summary.month,
        row.summary.planning_model,
    );

    // Bestehende, gemeinsame Übernahme – ohne Bestätigung für offene Plätze.
    let (row, report_inserted) = match apply_body(&transaction, draft_id, false)? {
        ApplyStep::Rejected(result) => {
            let mut check = check;
            check.block("apply", result.message.clone());
            let check = check.finish(matches!(
                result.outcome,
                ApplyOutcome::Stale | ApplyOutcome::BaseChanged
            ));
            return Ok(rejected(result.message, check));
        }
        ApplyStep::Ready { row, inserted, .. } => (row, inserted),
    };
    let items = draft_items(&transaction, draft_id)?;
    debug_assert_eq!(items.len() as u32, report_inserted);
    let release = write_release(
        &transaction,
        year,
        month,
        ReleaseSource::Draft,
        Some(draft_id),
        model,
        &check,
        &items,
    )?;
    mark_applied(&transaction, &row, draft_id)?;
    transaction
        .commit()
        .map_err(db("Freigabe konnte nicht abgeschlossen werden"))?;
    Ok(ReleaseOutcome {
        outcome: ReleaseOutcomeKind::Released,
        message: format!(
            "Der Dienstplan {} wurde als Version {} freigegeben und gesperrt.",
            month_label(year, month),
            release.version
        ),
        check,
        release: Some(release),
    })
}

/// Gibt den aktuellen Dienstplan des Monats frei (Korrekturversion nach einer
/// Zurückziehung oder von Hand erstellter Plan). Nur Modell 2.
pub fn approve_current_plan(
    connection: &mut Connection,
    year: i32,
    month: u32,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    if !confirmed {
        return Err("Die Freigabe muss ausdrücklich bestätigt werden.".to_string());
    }
    let context = MonthContext::new(year, month)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db("Freigabe konnte nicht gestartet werden"))?;
    let check = check_current_plan(&transaction, year, month)?;
    if !check.can_release {
        let message = format!(
            "Die Freigabe ist nicht möglich: {} blockierende(r) Fehler. Es wurde nichts geändert.",
            check.blocking.len()
        );
        return Ok(rejected(message, check));
    }
    let items = plan_items(&transaction, &context)?;
    let release = write_release(
        &transaction,
        year,
        month,
        ReleaseSource::Plan,
        None,
        PLANNING_MODEL_POSITIONS,
        &check,
        &items,
    )?;
    // Offene Entwürfe des Monats gelten nach der Freigabe als veraltet.
    transaction
        .execute(
            "UPDATE schedule_drafts SET is_stale = 1, stale_since = COALESCE(stale_since, CURRENT_TIMESTAMP), \
             updated_at = CURRENT_TIMESTAMP WHERE plan_year = ?1 AND plan_month = ?2 AND status = ?3",
            params![year, month, STATUS_DRAFT],
        )
        .map_err(db("Entwürfe konnten nicht aktualisiert werden"))?;
    transaction
        .commit()
        .map_err(db("Freigabe konnte nicht abgeschlossen werden"))?;
    Ok(ReleaseOutcome {
        outcome: ReleaseOutcomeKind::Released,
        message: format!(
            "Der Dienstplan {} wurde als Version {} freigegeben und gesperrt.",
            month_label(year, month),
            release.version
        ),
        check,
        release: Some(release),
    })
}

/// Zieht eine Freigabe zurück: archiviert sie mit Person, Zeit und Grund und
/// entsperrt den Monat. Dienste und Version bleiben unverändert erhalten.
pub fn withdraw(
    connection: &mut Connection,
    release_id: &str,
    reason: &str,
    confirmed: bool,
) -> Result<MonthReleases, String> {
    if !confirmed {
        return Err("Das Zurückziehen muss ausdrücklich bestätigt werden.".to_string());
    }
    let reason = reason.trim();
    if reason.chars().count() > 500 {
        return Err("Der Grund darf höchstens 500 Zeichen lang sein.".to_string());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db("Zurückziehen konnte nicht gestartet werden"))?;
    let release = release_by_id(&transaction, release_id)?;
    if release.status != "freigegeben" {
        return Err("Diese Version ist bereits zurückgezogen.".to_string());
    }
    let at = now(&transaction)?;
    transaction
        .execute(
            "UPDATE schedule_releases SET status = 'zurückgezogen', withdrawn_by = ?2, withdrawn_at = ?3, \
             withdraw_reason = ?4, withdrawn_by_user_id = NULL, withdrawn_by_username = ?2, withdrawn_by_role = NULL \
             WHERE id = ?1 AND status = 'freigegeben'",
            params![release_id, LOCAL_AUDIT_ACTOR, at, reason],
        )
        .map_err(db("Zurückziehen fehlgeschlagen"))?;
    transaction
        .execute(
            "INSERT INTO schedule_release_events (id, release_id, kind, actor, note, occurred_at, actor_user_id, actor_role, identity_verified) \
             VALUES (?1, ?2, 'zurückgezogen', ?3, ?4, ?5, NULL, NULL, 0)",
            params![new_id(&transaction)?, release_id, LOCAL_AUDIT_ACTOR, reason, at],
        )
        .map_err(db("Freigabeverlauf konnte nicht gespeichert werden"))?;
    transaction
        .commit()
        .map_err(db("Zurückziehen konnte nicht abgeschlossen werden"))?;
    month_releases(connection, release.year, release.month)
}

// ---------------------------------------------------------------------------
// Auswirkungen späterer Änderungen
// ---------------------------------------------------------------------------

/// Vergleicht den aktuellen Dienstplan mit der freigegebenen Version und
/// meldet Abweichungen und nachträgliche Änderungen an Stammdaten, Rechten
/// und Urlaub. Rein lesend – nichts wird geändert.
fn impact_of(connection: &Connection, release: &ReleaseRecord) -> Result<Vec<ImpactItem>, String> {
    let context = MonthContext::new(release.year, release.month)?;
    let snapshot = read_items(
        connection,
        "SELECT employee_id, employee_name, shift_date, label, position_id \
         FROM schedule_release_items WHERE release_id = ?1 ORDER BY shift_date, employee_id",
        &[&release.id],
    )?;
    let current = plan_items(connection, &context)?;
    compare_with_release(&snapshot, &current, |item, date| {
        let allowed: Option<i64> = match &item.position_id {
            Some(position_id) => connection
                .query_row(
                    "SELECT allowed FROM employee_position_permissions WHERE employee_id = ?1 AND position_id = ?2",
                    params![item.employee_id, position_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db("Berechtigung konnte nicht geprüft werden"))?,
            None => None,
        };
        let active: Option<i64> = connection
            .query_row(
                "SELECT active FROM employees WHERE id = ?1",
                params![item.employee_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db("Mitarbeiter konnte nicht geprüft werden"))?;
        let vacation = match date {
            Some(d) => vr::has_approved_vacation(connection, &item.employee_id, d)?,
            None => false,
        };
        Ok(ItemFacts {
            allowed,
            active,
            vacation,
        })
    })
}
