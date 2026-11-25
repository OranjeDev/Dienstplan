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
use super::model::{ConflictCode, Severity, Source};
use super::position_validate::{
    validate_positions, PositionAssignment, PositionEntryKind, PositionPlanningInput,
};
use super::quality::{analyze_plan, FindingClass, TeamQuality};
use super::repository::{
    apply_body, ensure_current_model, fingerprint_for_model, load_assignments, load_planning_input,
    load_position_assignments, load_position_planning_input, mark_applied, mark_stale, new_id,
    read_draft_row, ApplyOutcome, ApplyStep, STATUS_DRAFT,
};
use super::vacation::VacationStatus;
use super::vacation_repository as vr;
use super::validate::{validate, Summary};
use crate::security::access::{Actor, Role};
use crate::security::users;
use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// Datentypen
// ---------------------------------------------------------------------------

/// Einstufung eines Prüfergebnisses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FindingLevel {
    /// Verhindert die Freigabe.
    Blocking,
    /// Sichtbar, verhindert die Freigabe nicht.
    Warning,
    /// Übersicht.
    Info,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseFinding {
    pub level: FindingLevel,
    /// Maschinenlesbarer Schlüssel (z. B. `stale`, `AbsenceOverlap`).
    pub code: String,
    pub message: String,
    pub employee_id: Option<String>,
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub required: u32,
    pub filled: u32,
    pub open: u32,
    /// Besetzungsgrad in Prozent (100, wenn kein Bedarf besteht).
    pub rate_percent: f64,
}

/// Quelle der Freigabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReleaseSource {
    /// Offener Entwurf (wird bei der Freigabe übernommen).
    Draft,
    /// Aktueller produktiver Dienstplan des Monats (Korrekturversion).
    Plan,
}

impl ReleaseSource {
    fn as_db(self) -> &'static str {
        match self {
            ReleaseSource::Draft => "entwurf",
            ReleaseSource::Plan => "dienstplan",
        }
    }
    fn from_db(value: &str) -> ReleaseSource {
        if value == "dienstplan" {
            ReleaseSource::Plan
        } else {
            ReleaseSource::Draft
        }
    }
}

/// Ergebnis der Freigabeprüfung. Reine Auswertung, ohne Schreibzugriff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseCheck {
    pub source: ReleaseSource,
    pub year: i32,
    pub month: u32,
    pub draft_id: Option<String>,
    pub planning_model: i64,
    /// `entwurf` | `pruefbereit` | `veraltet` | `freigegeben` | `zurueckgezogen` | `verworfen`
    pub state: String,
    pub can_release: bool,
    pub blocking: Vec<ReleaseFinding>,
    pub warnings: Vec<ReleaseFinding>,
    pub infos: Vec<ReleaseFinding>,
    pub coverage: Coverage,
    /// Teamqualität der bestehenden Qualitätsanalyse (nur Modell 2).
    pub quality: Option<TeamQuality>,
    pub duties: u32,
    pub employees_in_plan: u32,
    /// Zeitpunkt der Prüfung (UTC, ISO).
    pub checked_at: String,
    pub fingerprint: String,
}

impl ReleaseCheck {
    fn new(
        source: ReleaseSource,
        year: i32,
        month: u32,
        draft_id: Option<&str>,
        model: i64,
        checked_at: String,
    ) -> ReleaseCheck {
        ReleaseCheck {
            source,
            year,
            month,
            draft_id: draft_id.map(str::to_string),
            planning_model: model,
            state: "entwurf".into(),
            can_release: false,
            blocking: Vec::new(),
            warnings: Vec::new(),
            infos: Vec::new(),
            coverage: Coverage {
                required: 0,
                filled: 0,
                open: 0,
                rate_percent: 100.0,
            },
            quality: None,
            duties: 0,
            employees_in_plan: 0,
            checked_at,
            fingerprint: String::new(),
        }
    }

    fn push(
        &mut self,
        level: FindingLevel,
        code: &str,
        message: impl Into<String>,
        employee: Option<&str>,
        date: Option<NaiveDate>,
    ) {
        let finding = ReleaseFinding {
            level,
            code: code.to_string(),
            message: message.into(),
            employee_id: employee.map(str::to_string),
            date,
        };
        match level {
            FindingLevel::Blocking => self.blocking.push(finding),
            FindingLevel::Warning => self.warnings.push(finding),
            FindingLevel::Info => self.infos.push(finding),
        }
    }

    fn block(&mut self, code: &str, message: impl Into<String>) {
        self.push(FindingLevel::Blocking, code, message, None, None);
    }

    fn finish(mut self, stale: bool) -> ReleaseCheck {
        self.can_release = self.blocking.is_empty();
        self.state = if stale {
            "veraltet"
        } else if self.can_release {
            "pruefbereit"
        } else {
            "entwurf"
        }
        .to_string();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseRecord {
    pub id: String,
    pub year: i32,
    pub month: u32,
    pub version: i64,
    /// `freigegeben` | `zurückgezogen`
    pub status: String,
    pub source: ReleaseSource,
    pub draft_id: Option<String>,
    pub planning_model: i64,
    pub fingerprint: String,
    pub content_hash: String,
    pub previous_release_id: Option<String>,
    pub approved_by: String,
    pub approved_at: String,
    pub withdrawn_by: Option<String>,
    /// Rolle zum Zeitpunkt der Freigabe bzw. des Zurückziehens (nur bei verifizierter Identität).
    pub approved_by_role: Option<String>,
    pub withdrawn_by_role: Option<String>,
    /// `false` bei historischen Einträgen: „Historischer Eintrag – ursprüngliche Identität nicht verifiziert“.
    pub identity_verified: bool,
    pub withdrawn_at: Option<String>,
    pub withdraw_reason: Option<String>,
    pub duties: u32,
    /// Prüfergebnis zum Zeitpunkt der Freigabe (unveränderlich gespeichert).
    pub check: Option<ReleaseCheck>,
}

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

/// Abweichung des aktuellen Dienstplans von einer freigegebenen Version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactItem {
    /// `missing` | `changed` | `extra` | `permission` | `inactive` | `vacation`
    pub kind: String,
    pub employee_id: String,
    pub employee_name: String,
    pub date: Option<NaiveDate>,
    pub message: String,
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
// Sperre
// ---------------------------------------------------------------------------

const MONTH_NAMES: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

fn month_label(year: i32, month: u32) -> String {
    format!("{} {year}", MONTH_NAMES[(month.clamp(1, 12) - 1) as usize])
}

/// Aktive (freigegebene) Version des Monats.
pub fn active_release(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<Option<ReleaseRecord>, String> {
    Ok(load_releases(connection, year, month)?
        .into_iter()
        .find(|record| record.status == "freigegeben"))
}

pub fn locked_message(release: &ReleaseRecord) -> String {
    format!(
        "Der Dienstplan für {} ist freigegeben (Version {} von {}) und kann nicht verändert werden. \
         Bitte den Plan zuerst zurückziehen.",
        month_label(release.year, release.month),
        release.version,
        release.approved_by
    )
}

/// Fehler, wenn der Kalendermonat des Datums freigegeben ist.
pub fn ensure_date_unlocked(connection: &Connection, date: NaiveDate) -> Result<(), String> {
    match active_release(connection, date.year(), date.month())? {
        Some(release) => Err(locked_message(&release)),
        None => Ok(()),
    }
}

/// Fehler, wenn einer der Monate der Spanne freigegeben ist.
pub fn ensure_span_unlocked(
    connection: &Connection,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<(), String> {
    let mut cursor =
        NaiveDate::from_ymd_opt(start.year(), start.month(), 1).ok_or("Ungültiges Datum")?;
    while cursor <= end {
        if let Some(release) = active_release(connection, cursor.year(), cursor.month())? {
            return Err(format!(
                "{} Genehmigter Urlaub in diesem Zeitraum würde den freigegebenen Plan verändern.",
                locked_message(&release)
            ));
        }
        cursor = if cursor.month() == 12 {
            NaiveDate::from_ymd_opt(cursor.year() + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(cursor.year(), cursor.month() + 1, 1)
        }
        .ok_or("Ungültiges Datum")?;
    }
    Ok(())
}

pub fn ensure_generation_allowed(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<(), String> {
    match active_release(connection, year, month)? {
        Some(release) => Err(format!(
            "{} Es wird nicht automatisch neu generiert.",
            locked_message(&release)
        )),
        None => Ok(()),
    }
}

/// Mitarbeiter mit Diensten in einem freigegebenen Monat dürfen nicht gelöscht
/// werden (das Löschen würde ihre Dienste mitlöschen).
pub fn ensure_employee_deletable(connection: &Connection, employee_id: &str) -> Result<(), String> {
    let months: Vec<(i32, u32)> = {
        let mut statement = connection
            .prepare(
                "SELECT DISTINCT r.plan_year, r.plan_month FROM schedule_releases r \
                 JOIN shifts s ON substr(s.shift_date, 1, 7) = printf('%04d-%02d', r.plan_year, r.plan_month) \
                 WHERE r.status = 'freigegeben' AND s.employee_id = ?1",
            )
            .map_err(db("Freigaben konnten nicht geprüft werden"))?;
        let rows = statement
            .query_map(params![employee_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(db("Freigaben konnten nicht geprüft werden"))?;
        rows.collect::<Result<_, _>>()
            .map_err(db("Freigaben konnten nicht geprüft werden"))?
    };
    if let Some((year, month)) = months.first() {
        return Err(format!(
            "Der Mitarbeiter hat Dienste im freigegebenen Dienstplan {}. Beim Löschen würden diese Dienste entfernt – bitte den Plan zuerst zurückziehen.",
            month_label(*year, *month)
        ));
    }
    Ok(())
}

fn db(context: &'static str) -> impl Fn(rusqlite::Error) -> String {
    move |error| format!("{context}: {error}")
}

// ---------------------------------------------------------------------------
// Lesen
// ---------------------------------------------------------------------------

fn record_from_row(row: &rusqlite::Row) -> rusqlite::Result<ReleaseRecord> {
    let check_json: String = row.get("check_json")?;
    let source: String = row.get("source")?;
    Ok(ReleaseRecord {
        id: row.get("id")?,
        year: row.get("plan_year")?,
        month: row.get("plan_month")?,
        version: row.get("version")?,
        status: row.get("status")?,
        source: ReleaseSource::from_db(&source),
        draft_id: row.get("draft_id")?,
        planning_model: row.get("planning_model")?,
        fingerprint: row.get("fingerprint")?,
        content_hash: row.get("content_hash")?,
        previous_release_id: row.get("previous_release_id")?,
        approved_by: row.get("approved_by")?,
        approved_at: row.get("approved_at")?,
        withdrawn_by: row.get("withdrawn_by")?,
        approved_by_role: row.get("approved_by_role")?,
        withdrawn_by_role: row.get("withdrawn_by_role")?,
        identity_verified: row.get::<_, i64>("identity_verified")? != 0,
        withdrawn_at: row.get("withdrawn_at")?,
        withdraw_reason: row.get("withdraw_reason")?,
        duties: row.get::<_, i64>("duties")? as u32,
        check: serde_json::from_str(&check_json).ok(),
    })
}

const RECORD_SELECT: &str = "SELECT r.*, (SELECT COUNT(*) FROM schedule_release_items i WHERE i.release_id = r.id) AS duties FROM schedule_releases r";

/// Alle Versionen eines Monats, neueste zuerst.
pub fn load_releases(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<Vec<ReleaseRecord>, String> {
    let mut statement = connection
        .prepare(&format!(
            "{RECORD_SELECT} WHERE r.plan_year = ?1 AND r.plan_month = ?2 ORDER BY r.version DESC"
        ))
        .map_err(db("Freigaben konnten nicht geladen werden"))?;
    let rows = statement
        .query_map(params![year, month], record_from_row)
        .map_err(db("Freigaben konnten nicht geladen werden"))?;
    rows.collect::<Result<_, _>>()
        .map_err(db("Freigaben konnten nicht gelesen werden"))
}

fn release_by_id(connection: &Connection, id: &str) -> Result<ReleaseRecord, String> {
    connection
        .query_row(
            &format!("{RECORD_SELECT} WHERE r.id = ?1"),
            params![id],
            record_from_row,
        )
        .optional()
        .map_err(db("Freigabe konnte nicht geladen werden"))?
        .ok_or_else(|| format!("Freigabe „{id}“ wurde nicht gefunden."))
}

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

fn fmt(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// Einstufung eines Validierungsbefunds: Fehler und offene Pflichtplätze
/// blockieren, alle anderen Warnungen bleiben Warnungen, Hinweise Informationen.
fn classify(code: ConflictCode, severity: Severity) -> FindingLevel {
    match severity {
        Severity::Error => FindingLevel::Blocking,
        Severity::Warning
            if matches!(
                code,
                ConflictCode::UnfilledSlot
                    | ConflictCode::UnfilledPosition
                    | ConflictCode::UnfillableSlot
            ) =>
        {
            FindingLevel::Blocking
        }
        Severity::Warning => FindingLevel::Warning,
        Severity::Info => FindingLevel::Info,
    }
}

fn code_name(code: ConflictCode) -> String {
    serde_json::to_value(code)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{code:?}"))
}

fn take_coverage(check: &mut ReleaseCheck, summary: &Summary) {
    let rate = if summary.required_slots == 0 {
        100.0
    } else {
        (summary.filled_slots as f64 / summary.required_slots as f64 * 1000.0).round() / 10.0
    };
    check.coverage = Coverage {
        required: summary.required_slots,
        filled: summary.filled_slots,
        open: summary.open_slots,
        rate_percent: rate,
    };
}

/// Informationen und Hinweise zu Urlaub und Feiertagen des Monats.
fn add_month_context(
    connection: &Connection,
    check: &mut ReleaseCheck,
    context: &MonthContext,
    names: &BTreeMap<String, String>,
    holiday_dates: &BTreeSet<NaiveDate>,
    duty_dates: &[(String, NaiveDate)],
) -> Result<(), String> {
    for (entry, _) in vr::load_entries(connection)? {
        if !entry.is_active() || entry.end < context.first || entry.start > context.last {
            continue;
        }
        let who = names
            .get(&entry.employee_id)
            .cloned()
            .unwrap_or_else(|| entry.employee_id.clone());
        let span = format!("{}–{}", fmt(entry.start), fmt(entry.end));
        match entry.status {
            VacationStatus::Approved => check.push(
                FindingLevel::Info,
                "approvedVacation",
                format!("Genehmigter Urlaub: {who}, {span}"),
                Some(&entry.employee_id),
                None,
            ),
            VacationStatus::Planned => check.push(
                FindingLevel::Warning,
                "plannedVacation",
                format!("Vorgemerkter Urlaub im Planungszeitraum: {who}, {span} – noch nicht genehmigt, ohne Wirkung auf den Plan."),
                Some(&entry.employee_id),
                None,
            ),
            VacationStatus::Cancelled => {}
        }
    }
    if !holiday_dates.is_empty() {
        let in_month: Vec<&NaiveDate> = holiday_dates
            .iter()
            .filter(|d| context.contains(**d))
            .collect();
        if !in_month.is_empty() {
            let duties: Vec<&(String, NaiveDate)> = duty_dates
                .iter()
                .filter(|(_, d)| in_month.contains(&d))
                .collect();
            let on_sunday = duties
                .iter()
                .filter(|(_, d)| d.weekday() == Weekday::Sun)
                .count();
            check.push(
                FindingLevel::Info,
                "holidays",
                format!(
                    "{} gesetzliche Feiertage im Monat; {} Dienste an Feiertagen (davon {} an Sonntagen – ein Dienst zählt dort in beiden Kategorien, aber nur einmal als Dienst).",
                    in_month.len(),
                    duties.len(),
                    on_sunday
                ),
                None,
                None,
            );
        }
    }
    Ok(())
}

fn evaluate_positional(
    connection: &Connection,
    check: &mut ReleaseCheck,
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> Result<(), String> {
    let context = MonthContext::new(input.year, input.month)?;
    let report = validate_positions(input, assignments)?;
    for conflict in &report.conflicts {
        check.push(
            classify(conflict.code, conflict.severity),
            &code_name(conflict.code),
            conflict.message.clone(),
            conflict.employee_id.as_deref(),
            conflict.date,
        );
    }
    take_coverage(check, &report.summary);
    // Bestehende Qualitätsanalyse: weiche Befunde bleiben Warnungen/Hinweise.
    let (_, quality) = analyze_plan(input, assignments, &report)?;
    for finding in &quality.findings {
        let (level, code) = match finding.class {
            FindingClass::Violation => continue, // schon als Validierungsfehler enthalten
            FindingClass::Notable => (FindingLevel::Warning, "ergonomic"),
            FindingClass::Deviation => (FindingLevel::Warning, "fairShare"),
            FindingClass::Notice => (FindingLevel::Info, "notice"),
        };
        check.push(
            level,
            code,
            finding.message.clone(),
            finding.employee_id.as_deref(),
            finding.date,
        );
    }
    check.quality = Some(quality.team.clone());
    check.duties = assignments.len() as u32;
    let people: BTreeSet<&str> = assignments.iter().map(|a| a.employee_id.as_str()).collect();
    check.employees_in_plan = people.len() as u32;
    let names: BTreeMap<String, String> = input
        .employees
        .iter()
        .map(|e| (e.id.clone(), e.display_name.clone()))
        .collect();
    let holiday_dates: BTreeSet<NaiveDate> = input.holidays.iter().map(|h| h.date).collect();
    let duty_dates: Vec<(String, NaiveDate)> = assignments
        .iter()
        .map(|a| (a.employee_id.clone(), a.date))
        .collect();
    add_month_context(
        connection,
        check,
        &context,
        &names,
        &holiday_dates,
        &duty_dates,
    )
}

fn evaluate_transitional(
    connection: &Connection,
    check: &mut ReleaseCheck,
    year: i32,
    month: u32,
    draft_id: &str,
    config: &super::model::PlannerConfig,
) -> Result<(), String> {
    let context = MonthContext::new(year, month)?;
    let input = load_planning_input(connection, year, month, config.clone())?;
    let assignments = load_assignments(connection, draft_id)?;
    let report = validate(&input, &assignments)?;
    for conflict in &report.conflicts {
        check.push(
            classify(conflict.code, conflict.severity),
            &code_name(conflict.code),
            conflict.message.clone(),
            conflict.employee_id.as_deref(),
            conflict.date,
        );
    }
    take_coverage(check, &report.summary);
    check.duties = assignments.len() as u32;
    let people: BTreeSet<&str> = assignments.iter().map(|a| a.employee_id.as_str()).collect();
    check.employees_in_plan = people.len() as u32;
    let names: BTreeMap<String, String> = input
        .employees
        .iter()
        .map(|e| (e.id.clone(), e.display_name.clone()))
        .collect();
    // Modell 3 kennt keine Feiertagsauswertung.
    add_month_context(connection, check, &context, &names, &BTreeSet::new(), &[])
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
        let mut finished = match of_draft {
            Some(r) if r.status == "freigegeben" => {
                check.block(
                    "released",
                    format!(
                        "Dieser Entwurf wurde als Version {} freigegeben.",
                        r.version
                    ),
                );
                check.finish(false)
            }
            Some(r) => {
                check.block(
                    "withdrawn",
                    format!("Die Freigabe (Version {}) wurde zurückgezogen.", r.version),
                );
                check.finish(false)
            }
            None => {
                check.block(
                    "status",
                    format!(
                        "Der Entwurf hat den Status „{}“ und kann nicht freigegeben werden.",
                        row.summary.status
                    ),
                );
                check.finish(false)
            }
        };
        finished.state = match of_draft {
            Some(r) if r.status == "freigegeben" => "freigegeben",
            Some(_) => "zurueckgezogen",
            None if row.summary.status == "Verworfen" => "verworfen",
            None => "entwurf",
        }
        .to_string();
        return Ok(finished);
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
        evaluate_positional(connection, &mut check, &input, &assignments)?;
    } else {
        evaluate_transitional(connection, &mut check, year, month, draft_id, &row.config)?;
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
    let mut assignments = Vec::new();
    let mut rest = Vec::new();
    for entry in std::mem::take(&mut input.fixed) {
        match &entry.kind {
            PositionEntryKind::Work {
                position_id: Some(position_id),
                ..
            } if context.contains(entry.date) => assignments.push(PositionAssignment {
                employee_id: entry.employee_id.clone(),
                date: entry.date,
                position_id: position_id.clone(),
                source: Source::Manual,
            }),
            _ => rest.push(entry),
        }
    }
    input.fixed = rest;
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
    evaluate_positional(connection, &mut check, &input, &assignments)?;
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

struct Item {
    employee_id: String,
    employee_name: String,
    date: String,
    label: String,
    position_id: Option<String>,
}

fn content_hash(items: &[Item]) -> String {
    let mut lines: Vec<String> = items
        .iter()
        .map(|i| {
            format!(
                "{}|{}|{}|{}",
                i.employee_id,
                i.date,
                i.label,
                i.position_id.clone().unwrap_or_default()
            )
        })
        .collect();
    lines.sort();
    let mut hasher = Sha256::new();
    for line in lines {
        hasher.update(line.as_bytes());
        hasher.update([0x1e]);
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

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
    actor: &Actor,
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
             VALUES (?1, ?2, ?3, ?4, 'freigegeben', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?11, ?15, 1)",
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
                actor.username,
                check.checked_at,
                check_json,
                actor.user_id,
                actor.role.as_db()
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
             VALUES (?1, ?2, 'freigegeben', ?3, '', ?4, ?5, ?6, 1)",
            params![new_id(transaction)?, id, actor.username, check.checked_at, actor.user_id, actor.role.as_db()],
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
    actor: &Actor,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    if !confirmed {
        return Err("Die Freigabe muss ausdrücklich bestätigt werden.".to_string());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db("Freigabe konnte nicht gestartet werden"))?;
    // Die Identität wird in der Transaktion erneut gegen die Datenbank geprüft
    // (aktives Konto, Rolle Objektleiter), nicht nur gegen die Sitzung.
    users::verify_actor_is(&transaction, actor, Role::Objektleiter)?;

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
        actor,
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
    actor: &Actor,
    confirmed: bool,
) -> Result<ReleaseOutcome, String> {
    if !confirmed {
        return Err("Die Freigabe muss ausdrücklich bestätigt werden.".to_string());
    }
    let context = MonthContext::new(year, month)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db("Freigabe konnte nicht gestartet werden"))?;
    users::verify_actor_is(&transaction, actor, Role::Objektleiter)?;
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
        actor,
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
    actor: &Actor,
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
    users::verify_actor_is(&transaction, actor, Role::Objektleiter)?;
    let release = release_by_id(&transaction, release_id)?;
    if release.status != "freigegeben" {
        return Err("Diese Version ist bereits zurückgezogen.".to_string());
    }
    let at = now(&transaction)?;
    transaction
        .execute(
            "UPDATE schedule_releases SET status = 'zurückgezogen', withdrawn_by = ?2, withdrawn_at = ?3, \
             withdraw_reason = ?4, withdrawn_by_user_id = ?5, withdrawn_by_username = ?2, withdrawn_by_role = ?6 \
             WHERE id = ?1 AND status = 'freigegeben'",
            params![release_id, actor.username, at, reason, actor.user_id, actor.role.as_db()],
        )
        .map_err(db("Zurückziehen fehlgeschlagen"))?;
    transaction
        .execute(
            "INSERT INTO schedule_release_events (id, release_id, kind, actor, note, occurred_at, actor_user_id, actor_role, identity_verified) \
             VALUES (?1, ?2, 'zurückgezogen', ?3, ?4, ?5, ?6, ?7, 1)",
            params![new_id(&transaction)?, release_id, actor.username, reason, at, actor.user_id, actor.role.as_db()],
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
    let mut now_by_key: BTreeMap<(String, String), &Item> = current
        .iter()
        .map(|i| ((i.employee_id.clone(), i.date.clone()), i))
        .collect();
    let mut impact = Vec::new();
    let parse = |value: &str| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok();
    for item in &snapshot {
        let date = parse(&item.date);
        let shown = date.map(fmt).unwrap_or_else(|| item.date.clone());
        match now_by_key.remove(&(item.employee_id.clone(), item.date.clone())) {
            None => impact.push(ImpactItem {
                kind: "missing".into(),
                employee_id: item.employee_id.clone(),
                employee_name: item.employee_name.clone(),
                date,
                message: format!(
                    "{}: Der freigegebene Dienst {} am {shown} fehlt im Dienstplan.",
                    item.employee_name, item.label
                ),
            }),
            Some(now) => {
                if now.label != item.label || now.position_id != item.position_id {
                    impact.push(ImpactItem {
                        kind: "changed".into(),
                        employee_id: item.employee_id.clone(),
                        employee_name: item.employee_name.clone(),
                        date,
                        message: format!(
                            "{}: Der Dienst am {shown} wurde von {} auf {} geändert.",
                            item.employee_name, item.label, now.label
                        ),
                    });
                }
            }
        }
        if let Some(position_id) = &item.position_id {
            let allowed: Option<i64> = connection
                .query_row(
                    "SELECT allowed FROM employee_position_permissions WHERE employee_id = ?1 AND position_id = ?2",
                    params![item.employee_id, position_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db("Berechtigung konnte nicht geprüft werden"))?;
            if allowed != Some(1) {
                impact.push(ImpactItem {
                    kind: "permission".into(),
                    employee_id: item.employee_id.clone(),
                    employee_name: item.employee_name.clone(),
                    date,
                    message: format!(
                        "{}: Für die Position {} (Dienst am {shown}) besteht inzwischen keine Berechtigung mehr.",
                        item.employee_name, item.label
                    ),
                });
            }
        }
        let active: Option<i64> = connection
            .query_row(
                "SELECT active FROM employees WHERE id = ?1",
                params![item.employee_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db("Mitarbeiter konnte nicht geprüft werden"))?;
        if active != Some(1) {
            impact.push(ImpactItem {
                kind: "inactive".into(),
                employee_id: item.employee_id.clone(),
                employee_name: item.employee_name.clone(),
                date,
                message: format!(
                    "{}: Der Mitarbeiter ist inzwischen inaktiv oder gelöscht (Dienst am {shown}).",
                    item.employee_name
                ),
            });
        }
        if let Some(d) = date {
            if vr::has_approved_vacation(connection, &item.employee_id, d)? {
                impact.push(ImpactItem {
                    kind: "vacation".into(),
                    employee_id: item.employee_id.clone(),
                    employee_name: item.employee_name.clone(),
                    date,
                    message: format!(
                        "{}: Am {shown} gibt es inzwischen genehmigten Urlaub, obwohl ein Dienst freigegeben ist.",
                        item.employee_name
                    ),
                });
            }
        }
    }
    for item in now_by_key.values() {
        impact.push(ImpactItem {
            kind: "extra".into(),
            employee_id: item.employee_id.clone(),
            employee_name: item.employee_name.clone(),
            date: parse(&item.date),
            message: format!(
                "{}: Zusätzlicher Dienst {} am {}, der nicht zur freigegebenen Version gehört.",
                item.employee_name,
                item.label,
                parse(&item.date)
                    .map(fmt)
                    .unwrap_or_else(|| item.date.clone())
            ),
        });
    }
    Ok(impact)
}
