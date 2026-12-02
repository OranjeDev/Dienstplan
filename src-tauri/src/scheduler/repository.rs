//! SQLite-Anbindung des Generators: Planungsdaten laden, Fingerprint,
//! Entwürfe speichern, bearbeiten, prüfen, übernehmen, verwerfen, löschen.
//!
//! Alle Funktionen arbeiten auf einer `rusqlite::Connection` und sind damit
//! mit temporären Datenbanken testbar. Der produktive Dienstplan (`shifts`)
//! wird ausschließlich in [`apply_draft`] verändert – transaktional und nur
//! nach bestandener Prüfung.

use super::calendar::MonthContext;
use super::catalog::{PlanningCatalog, PLANNING_MODEL_POSITIONS};
use super::catalog_repository;
use super::distribution::DistributionReport;
use super::feasibility::{check_feasibility, FeasibilityReport};
use super::generator::{diagnose_assignments, generate, SlotDiagnosis};
use super::model::Severity;
use super::model::{
    shift_kind_for_name, Assignment, EntryKind, FixedEntry, PlanEmployee, PlannerConfig,
    PlanningInput, Progress, ShiftKind, ShiftSet, Source, Wish, WishPriority,
};
use super::planning_settings::{PlanningSettings, SettingsSnapshot};
use super::position_generator::{
    diagnose_position_assignments, generate_positions, PositionSearchConfig, PositionSlotDiagnosis,
};
use super::position_validate::{
    validate_positions, PositionAssignment, PositionEntryKind, PositionFixedEntry,
    PositionPlanReport, PositionPlanningInput, PositionRules,
};
use super::quality::{analyze_plan, QualityReport};
use super::settings_repository::load_planning_settings;
use super::validate::{validate, EmployeeStats, PlanReport, PlanStatus};
use super::{GENERATOR_VERSION, POSITION_GENERATOR_VERSION};
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const STATUS_DRAFT: &str = "Entwurf";
pub const STATUS_APPLIED: &str = "Übernommen";
pub const STATUS_DISCARDED: &str = "Verworfen";

/// Übergangsmodell (Entscheidung T1): Schichttypen Früh/Tag/Spät/Nacht nach
/// Schema v2, erzeugt vom bisherigen Generator, bis die positionsbasierte
/// Planung fertig ist. Bearbeitbar, prüfbar und übernehmbar.
pub const PLANNING_MODEL_TRANSITIONAL: i64 = 3;

/// Planungsmodell, das der aktuelle Generator erzeugt (Übergangsbetrieb).
/// Modell 2 bleibt für die positionsbasierte Planung reserviert.
pub const GENERATED_PLANNING_MODEL: i64 = PLANNING_MODEL_TRANSITIONAL;

/// Planungsmodelle, deren Entwürfe bearbeitet, geprüft und übernommen werden
/// dürfen. Modell 1 (vor Schema v2) bleibt gesperrt (E8).
pub fn is_editable_planning_model(model: i64) -> bool {
    model == PLANNING_MODEL_POSITIONS || model == PLANNING_MODEL_TRANSITIONAL
}

pub const LEGACY_MODEL_MESSAGE: &str = "Dieser Entwurf wurde mit dem alten Planungsmodell \
     (Schichttypen ohne Positionen) erstellt. Er kann angesehen, verworfen oder gelöscht, aber nicht \
     mehr bearbeitet, erneut geprüft oder übernommen werden. Bitte nach der Umstellung neu generieren.";

/// Präfix der Notiz automatisch erzeugter Frei-Einträge (siehe `App.tsx`).
const AUTO_FREE_NOTE_PREFIX: &str = "Automatisch aus Freiwunsch";

// ---------------------------------------------------------------------------
// Datentypen für das Frontend
// ---------------------------------------------------------------------------

/// Gespeicherter Prüfbericht eines Entwurfs (`schedule_drafts.report_json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftReport {
    pub plan: PlanReport,
    pub unfilled: Vec<SlotDiagnosis>,
    pub feasibility: Option<FeasibilityReport>,
    /// Vollständiger positionsbasierter Bericht (nur Planungsmodell 2).
    #[serde(default)]
    pub position: Option<PositionPlanReport>,
    /// Begründungen offener Positionen (nur Planungsmodell 2).
    #[serde(default)]
    pub position_unfilled: Vec<PositionSlotDiagnosis>,
    /// Verteilungsübersicht (Stunden, Nacht, Wochenende, Positionen,
    /// Dienstfolgen; nur Planungsmodell 2, Phase 7). Ältere Entwürfe haben sie
    /// nicht und zeigen sie nach „Erneut prüfen“.
    #[serde(default)]
    pub distribution: Option<DistributionReport>,
    /// Qualitäts- und Belastungsanalyse (nur Planungsmodell 2, Phase 7
    /// Schritt 2). Reine Auswertung; ältere Entwürfe haben sie nicht.
    #[serde(default)]
    pub quality: Option<QualityReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSummary {
    pub id: String,
    pub year: i32,
    pub month: u32,
    /// Lebenszyklus: Entwurf | Übernommen | Verworfen
    pub status: String,
    pub title: String,
    pub seed: u64,
    pub generator_version: String,
    pub is_stale: bool,
    pub stale_since: Option<String>,
    pub validated_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub applied_at: Option<String>,
    pub plan_status: Option<PlanStatus>,
    pub open_slots: u32,
    pub errors: u32,
    pub draft_slots: u32,
    /// 1 = altes Modell (Schichttypen), 2 = positionsbasiert (Phase 6).
    pub planning_model: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftEmployee {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub plannable: bool,
    pub excluded: bool,
    pub exclusion_note: String,
    pub allowed: Vec<ShiftKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixedCell {
    pub employee_id: String,
    pub date: NaiveDate,
    /// Wert aus `shifts.shift_type` (z. B. „Früh“, „Urlaub“, „Frei“).
    pub label: String,
    pub auto_from_wish: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftDetail {
    pub draft: DraftSummary,
    pub employees: Vec<DraftEmployee>,
    pub fixed: Vec<FixedCell>,
    pub assignments: Vec<Assignment>,
    pub report: DraftReport,
    /// Entwurfsdienste mit Position (nur Planungsmodell 2; sonst leer).
    #[serde(default)]
    pub position_assignments: Vec<PositionAssignment>,
    /// Freiwünsche des Monats, bei jedem Laden live aus `free_requests`.
    /// Grundlage der Wunschfrei-Markierung (🌴) – rein visuell, unabhängig
    /// von der Erfüllung.
    pub wishes: Vec<Wish>,
    /// Einstellungsschnappschuss eines Modell-2-Entwurfs (Stand von Erzeugung
    /// bzw. letzter „Neu prüfen“-Bewertung); `None` bei älteren Entwürfen und
    /// anderen Planungsmodellen.
    #[serde(default)]
    pub settings_snapshot: Option<SettingsSnapshot>,
    /// Bank-/Versicherungsfeiertage rund um den Monat (aktueller Stand), für
    /// die Vorprüfung im Entwurfseditor.
    #[serde(default)]
    pub bank_holidays: Vec<super::bank_holidays::BankHoliday>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApplyOutcome {
    Applied,
    /// Ausgangsdaten haben sich geändert → Entwurf veraltet.
    BaseChanged,
    /// Entwurf ist bereits als veraltet markiert.
    Stale,
    Invalid,
    IncompleteNotAcknowledged,
    Collision,
    NotDraft,
    /// Entwurf im alten Planungsmodell (E8) – nicht übernehmbar.
    LegacyModel,
    /// Der Monat ist freigegeben: keine Übernahme eines anderen Entwurfs.
    MonthLocked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub outcome: ApplyOutcome,
    pub inserted: u32,
    pub message: String,
    pub report: Option<PlanReport>,
}

// ---------------------------------------------------------------------------
// Planungsdaten laden
// ---------------------------------------------------------------------------

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

/// Erlaubte Schichttypen je Mitarbeiter: mindestens eine Positionsfreigabe auf
/// einer aktiven Position einer aktiven Katalogschicht gleichen Namens.
fn load_allowed_shifts(connection: &Connection) -> Result<BTreeMap<String, ShiftSet>, String> {
    let error = |error| format!("Positionsfreigaben konnten nicht geladen werden: {error}");
    let mut statement = connection
        .prepare(
            r#"
            SELECT p.employee_id, s.name
            FROM employee_position_permissions p
            JOIN positions o ON o.id = p.position_id
            JOIN shift_definitions s ON s.id = o.shift_id
            WHERE p.allowed = 1 AND o.active = 1 AND s.active = 1
            "#,
        )
        .map_err(error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(error)?;
    let mut allowed: BTreeMap<String, ShiftSet> = BTreeMap::new();
    for row in rows {
        let (employee_id, shift_name) = row.map_err(error)?;
        if let Some(kind) = shift_kind_for_name(&shift_name) {
            allowed.entry(employee_id).or_default().insert(kind);
        }
    }
    Ok(allowed)
}

pub fn load_employees(connection: &Connection) -> Result<Vec<PlanEmployee>, String> {
    let allowed = load_allowed_shifts(connection)?;
    let mut statement = connection
        .prepare(
            r#"
            SELECT id, first_name, last_name, active,
                   contract_type, exclude_from_auto_planning, auto_planning_note
            FROM employees
            ORDER BY id
            "#,
        )
        .map_err(|error| format!("Mitarbeiter konnten nicht geladen werden: {error}"))?;

    let rows = statement
        .query_map([], |row| {
            let id: String = row.get(0)?;
            let first: String = row.get(1)?;
            let last: String = row.get(2)?;
            Ok(PlanEmployee {
                allowed: allowed.get(&id).copied().unwrap_or_default(),
                id,
                display_name: format!("{first} {last}").trim().to_string(),
                active: row.get(3)?,
                contract_type: row.get(4)?,
                excluded: row.get(5)?,
                exclusion_note: row.get(6)?,
            })
        })
        .map_err(|error| format!("Mitarbeiter konnten nicht geladen werden: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Mitarbeiter konnten nicht verarbeitet werden: {error}"))
}

/// Bestehende Einträge im Ladefenster (Rohdaten, sortiert).
fn load_shift_rows(
    connection: &Connection,
    context: &MonthContext,
) -> Result<Vec<(String, String, String, String)>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT employee_id, shift_date, shift_type, note
            FROM shifts
            WHERE shift_date BETWEEN ?1 AND ?2
            ORDER BY employee_id, shift_date, shift_type
            "#,
        )
        .map_err(|error| format!("Dienste konnten nicht geladen werden: {error}"))?;
    let rows = statement
        .query_map(
            params![
                context.window_start.to_string(),
                context.window_end.to_string()
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|error| format!("Dienste konnten nicht geladen werden: {error}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Dienste konnten nicht verarbeitet werden: {error}"))
}

pub fn load_fixed_entries(
    connection: &Connection,
    context: &MonthContext,
) -> Result<Vec<FixedEntry>, String> {
    Ok(load_shift_rows(connection, context)?
        .into_iter()
        .filter_map(|(employee_id, date, label, note)| {
            Some(FixedEntry {
                employee_id,
                date: parse_date(&date)?,
                auto_from_wish: label == "Frei" && note.starts_with(AUTO_FREE_NOTE_PREFIX),
                kind: EntryKind::from_label(&label),
            })
        })
        .collect())
}

pub fn load_wishes(connection: &Connection, context: &MonthContext) -> Result<Vec<Wish>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT id, employee_id, request_date, priority
            FROM free_requests
            WHERE request_type = 'Frei' AND request_date BETWEEN ?1 AND ?2
            ORDER BY request_date, employee_id
            "#,
        )
        .map_err(|error| format!("Freiwünsche konnten nicht geladen werden: {error}"))?;
    let rows = statement
        .query_map(
            params![context.first.to_string(), context.last.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .map_err(|error| format!("Freiwünsche konnten nicht geladen werden: {error}"))?;

    let mut wishes = Vec::new();
    for row in rows {
        let (id, employee_id, date, priority) =
            row.map_err(|error| format!("Freiwünsche konnten nicht verarbeitet werden: {error}"))?;
        if let Some(date) = parse_date(&date) {
            wishes.push(Wish {
                id,
                employee_id,
                date,
                priority: WishPriority::from_label(&priority),
            });
        }
    }
    Ok(wishes)
}

/// Genehmigter Urlaub als feste Abwesenheit auch im Übergangsmodell (Modell 3):
/// gleiche Regeln wie in Modell 2 – bestehende Produktiveinträge haben Vorrang
/// (kein Dienst wird überschrieben, keine Doppelgutschrift), ein „Frei“ weicht.
/// Gezählte Tage geben 8 h Gutschrift, die übrigen Tage der Spanne nicht.
fn add_approved_vacation_transitional(
    connection: &Connection,
    context: &MonthContext,
    fixed: &mut Vec<FixedEntry>,
) -> Result<(), String> {
    let days = super::vacation_repository::approved_days(
        connection,
        context.window_start,
        context.window_end,
    )?;
    for day in days {
        let existing = fixed
            .iter()
            .position(|entry| entry.employee_id == day.employee_id && entry.date == day.date);
        match existing {
            Some(index) if matches!(fixed[index].kind, EntryKind::Free) => {
                fixed.remove(index);
            }
            Some(_) => continue,
            None => {}
        }
        fixed.push(FixedEntry {
            employee_id: day.employee_id,
            date: day.date,
            kind: if day.counted {
                EntryKind::Vacation
            } else {
                EntryKind::VacationUncredited
            },
            auto_from_wish: false,
        });
    }
    Ok(())
}

pub fn load_planning_input(
    connection: &Connection,
    year: i32,
    month: u32,
    mut config: PlannerConfig,
) -> Result<PlanningInput, String> {
    let context = MonthContext::new(year, month)?;
    // Immer der aktuelle Stand, auch bei gespeicherten Entwurfskonfigurationen.
    // Obergrenze = eingestellte Höchststunden (Toleranz über dem Monatsziel).
    config.over_target_tolerance_h = load_planning_settings(connection)?.over_target_tolerance_h();
    config.bank_holidays =
        super::bank_holidays::between(connection, context.window_start, context.window_end)?
            .into_iter()
            .map(|day| day.date)
            .collect();
    let mut fixed = load_fixed_entries(connection, &context)?;
    add_approved_vacation_transitional(connection, &context, &mut fixed)?;
    Ok(PlanningInput {
        year,
        month,
        employees: load_employees(connection)?,
        fixed,
        wishes: load_wishes(connection, &context)?,
        config,
    })
}

/// SHA-256 über alle Einträge in `shifts` im Ladefenster (inkl. Position)
/// sowie über die Schicht- und Positionsdefinitionen (E11).
pub fn fingerprint(connection: &Connection, context: &MonthContext) -> Result<String, String> {
    let mut hasher = Sha256::new();
    hasher.update(format!(
        "{}..{}\n",
        context.window_start, context.window_end
    ));
    for (employee_id, date, label, _) in load_shift_rows(connection, context)? {
        hasher.update(employee_id.as_bytes());
        hasher.update([0x1f]);
        hasher.update(date.as_bytes());
        hasher.update([0x1f]);
        hasher.update(label.as_bytes());
        hasher.update([0x1e]);
    }
    let mut statement = connection
        .prepare(
            r#"
            SELECT 'P', employee_id || '|' || shift_date || '|' || COALESCE(position_id, '')
            FROM shifts WHERE shift_date BETWEEN ?1 AND ?2
            UNION ALL
            SELECT 'S', id || '|' || name || '|' || color || '|' || start_min || '|' || end_min || '|'
                || workdays || '|' || night_rules || '|' || active
            FROM shift_definitions
            UNION ALL
            SELECT 'O', id || '|' || code || '|' || shift_id || '|' || COALESCE(color, '') || '|'
                || demand || '|' || active
            FROM positions
            ORDER BY 1, 2
            "#,
        )
        .map_err(|error| format!("Fingerprint konnte nicht berechnet werden: {error}"))?;
    let rows = statement
        .query_map(
            params![
                context.window_start.to_string(),
                context.window_end.to_string()
            ],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(|error| format!("Fingerprint konnte nicht berechnet werden: {error}"))?;
    for row in rows {
        let (kind, value) =
            row.map_err(|error| format!("Fingerprint konnte nicht berechnet werden: {error}"))?;
        hasher.update(kind.as_bytes());
        hasher.update(value.as_bytes());
        hasher.update([0x1e]);
    }
    // Genehmigter Urlaub im Ladefenster: Änderungen lassen Entwürfe veralten.
    // Ohne Urlaub bleibt der Fingerprint unverändert (ältere Entwürfe).
    let vacation = super::vacation_repository::approved_days(
        connection,
        context.window_start,
        context.window_end,
    )?;
    if !vacation.is_empty() {
        hasher.update(b"V");
        for day in vacation {
            hasher.update(format!("{}|{}|{}", day.employee_id, day.date, day.counted).as_bytes());
            hasher.update([0x1e]);
        }
    }
    // Bank-/Versicherungsfeiertage ändern den Bedarf; ohne sie unverändert.
    let bank_holidays =
        super::bank_holidays::between(connection, context.window_start, context.window_end)?;
    if !bank_holidays.is_empty() {
        hasher.update(b"K");
        for day in bank_holidays {
            hasher.update(day.date.to_string().as_bytes());
            hasher.update([0x1e]);
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub(super) fn new_id(connection: &Connection) -> Result<String, String> {
    connection
        .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
        .map_err(|error| format!("ID konnte nicht erzeugt werden: {error}"))
}

// ---------------------------------------------------------------------------
// Entwürfe lesen
// ---------------------------------------------------------------------------

pub(super) struct DraftRow {
    pub(super) summary: DraftSummary,
    pub(super) config: PlannerConfig,
    pub(super) settings_snapshot: Option<SettingsSnapshot>,
    pub(super) base_fingerprint: String,
    pub(super) report: Option<DraftReport>,
}

pub(super) fn read_draft_row(connection: &Connection, draft_id: &str) -> Result<DraftRow, String> {
    connection
        .query_row(
            r#"
            SELECT id, plan_year, plan_month, status, title, seed, generator_version,
                   is_stale, stale_since, validated_at, created_at, updated_at, applied_at,
                   config_json, base_fingerprint, report_json, planning_model
            FROM schedule_drafts WHERE id = ?1
            "#,
            params![draft_id],
            |row| {
                let config_json: String = row.get(13)?;
                let report_json: String = row.get(15)?;
                let seed: i64 = row.get(5)?;
                Ok((
                    DraftSummary {
                        id: row.get(0)?,
                        year: row.get(1)?,
                        month: row.get(2)?,
                        status: row.get(3)?,
                        title: row.get(4)?,
                        seed: seed as u64,
                        generator_version: row.get(6)?,
                        is_stale: row.get(7)?,
                        stale_since: row.get(8)?,
                        validated_at: row.get(9)?,
                        created_at: row.get(10)?,
                        updated_at: row.get(11)?,
                        applied_at: row.get(12)?,
                        plan_status: None,
                        open_slots: 0,
                        errors: 0,
                        draft_slots: 0,
                        planning_model: row.get(16)?,
                    },
                    config_json,
                    row.get::<_, String>(14)?,
                    report_json,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Entwurf konnte nicht geladen werden: {error}"))?
        .ok_or_else(|| format!("Entwurf '{draft_id}' wurde nicht gefunden."))
        .and_then(
            |(mut summary, config_json, base_fingerprint, report_json)| {
                let config: PlannerConfig = serde_json::from_str(&config_json)
                    .map_err(|error| format!("Entwurfskonfiguration ist fehlerhaft: {error}"))?;
                let settings_snapshot = read_settings_snapshot(&config_json);
                let report: Option<DraftReport> = serde_json::from_str(&report_json).ok();
                if let Some(report) = &report {
                    fill_summary(&mut summary, report);
                }
                Ok(DraftRow {
                    summary,
                    config,
                    settings_snapshot,
                    base_fingerprint,
                    report,
                })
            },
        )
}

/// Entwürfe im alten Planungsmodell (1) sind gesperrt (E8).
pub(super) fn ensure_current_model(row: &DraftRow) -> Result<(), String> {
    if !is_editable_planning_model(row.summary.planning_model) {
        Err(LEGACY_MODEL_MESSAGE.to_string())
    } else {
        Ok(())
    }
}

fn fill_summary(summary: &mut DraftSummary, report: &DraftReport) {
    summary.plan_status = Some(report.plan.status);
    summary.open_slots = report.plan.summary.open_slots;
    summary.errors = report.plan.summary.errors;
    summary.draft_slots = report.plan.summary.draft_slots;
}

pub fn load_assignments(
    connection: &Connection,
    draft_id: &str,
) -> Result<Vec<Assignment>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT employee_id, shift_date, shift_type, source
            FROM schedule_draft_assignments
            WHERE draft_id = ?1
            ORDER BY shift_date, employee_id
            "#,
        )
        .map_err(|error| format!("Entwurfsdienste konnten nicht geladen werden: {error}"))?;
    let rows = statement
        .query_map(params![draft_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| format!("Entwurfsdienste konnten nicht geladen werden: {error}"))?;

    let mut result = Vec::new();
    for row in rows {
        let (employee_id, date, label, source) = row.map_err(|error| {
            format!("Entwurfsdienste konnten nicht verarbeitet werden: {error}")
        })?;
        let date =
            parse_date(&date).ok_or_else(|| format!("Ungültiges Datum im Entwurf: {date}"))?;
        let shift = ShiftKind::from_label(&label)
            .ok_or_else(|| format!("Ungültiger Diensttyp im Entwurf: {label}"))?;
        result.push(Assignment {
            employee_id,
            date,
            shift,
            source: Source::from_label(&source),
        });
    }
    Ok(result)
}

pub fn list_drafts(
    connection: &Connection,
    year: Option<i32>,
    month: Option<u32>,
) -> Result<Vec<DraftSummary>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT id FROM schedule_drafts
            WHERE (?1 IS NULL OR plan_year = ?1) AND (?2 IS NULL OR plan_month = ?2)
            ORDER BY created_at DESC, id DESC
            "#,
        )
        .map_err(|error| format!("Entwürfe konnten nicht geladen werden: {error}"))?;
    let ids = statement
        .query_map(params![year, month], |row| row.get::<_, String>(0))
        .map_err(|error| format!("Entwürfe konnten nicht geladen werden: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Entwürfe konnten nicht verarbeitet werden: {error}"))?;

    ids.iter()
        .map(|id| read_draft_row(connection, id).map(|row| row.summary))
        .collect()
}

pub(super) fn mark_stale(connection: &Connection, draft_id: &str) -> Result<(), String> {
    connection
        .execute(
            r#"
            UPDATE schedule_drafts
            SET is_stale = 1,
                stale_since = COALESCE(stale_since, CURRENT_TIMESTAMP),
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1 AND status = ?2
            "#,
            params![draft_id, STATUS_DRAFT],
        )
        .map(|_| ())
        .map_err(|error| format!("Entwurf konnte nicht als veraltet markiert werden: {error}"))
}

/// Entwurf laden. Weicht der Fingerprint ab, wird ein offener Entwurf als
/// veraltet markiert (Planstatus bleibt unverändert).
pub fn get_draft(connection: &Connection, draft_id: &str) -> Result<DraftDetail, String> {
    let row = read_draft_row(connection, draft_id)?;
    let context = MonthContext::new(row.summary.year, row.summary.month)?;

    if row.summary.status == STATUS_DRAFT
        && !row.summary.is_stale
        && fingerprint_for_model(connection, &context, row.summary.planning_model)?
            != row.base_fingerprint
    {
        mark_stale(connection, draft_id)?;
    }
    let row = read_draft_row(connection, draft_id)?;

    let input = load_planning_input(
        connection,
        row.summary.year,
        row.summary.month,
        row.config.clone(),
    )?;
    let positional = row.summary.planning_model == PLANNING_MODEL_POSITIONS;
    let (assignments, position_assignments) = if positional {
        (Vec::new(), load_position_assignments(connection, draft_id)?)
    } else {
        (load_assignments(connection, draft_id)?, Vec::new())
    };

    let report = match row.report {
        Some(mut report) => {
            if positional && !row.summary.is_stale {
                complete_analysis(
                    connection,
                    row.summary.year,
                    row.summary.month,
                    &position_assignments,
                    &mut report,
                )?;
            }
            report
        }
        None if positional => build_position_report(
            &load_position_planning_input(connection, row.summary.year, row.summary.month)?,
            &position_assignments,
        )?,
        None => build_report(&input, &assignments, None)?,
    };

    Ok(DraftDetail {
        employees: draft_employees(&input),
        fixed: fixed_cells(connection, &context)?,
        wishes: input.wishes.clone(),
        assignments,
        position_assignments,
        report,
        settings_snapshot: row.settings_snapshot,
        draft: row.summary,
        bank_holidays: super::bank_holidays::between(
            connection,
            context.window_start,
            context.window_end,
        )?,
    })
}

/// Ergänzt Verteilungsübersicht und Qualitätsanalyse bei älteren (nicht
/// veralteten) Positionsentwürfen. Rein lesend und nur im Speicher: Der
/// gespeicherte Bericht und der Plan bleiben unverändert; die Auswertung nutzt
/// den gespeicherten Validierungsbericht.
fn complete_analysis(
    connection: &Connection,
    year: i32,
    month: u32,
    assignments: &[PositionAssignment],
    report: &mut DraftReport,
) -> Result<(), String> {
    if report.distribution.is_some() && report.quality.is_some() {
        return Ok(());
    }
    let Some(position) = report.position.as_ref() else {
        return Ok(());
    };
    let input = load_position_planning_input(connection, year, month)?;
    let (distribution, quality) = analyze_plan(&input, assignments, position)?;
    report.distribution.get_or_insert(distribution);
    report.quality.get_or_insert(quality);
    Ok(())
}

fn draft_employees(input: &PlanningInput) -> Vec<DraftEmployee> {
    let mut employees: Vec<DraftEmployee> = input
        .employees
        .iter()
        .map(|employee| DraftEmployee {
            id: employee.id.clone(),
            name: employee.display_name.clone(),
            active: employee.active,
            plannable: employee.is_plannable(),
            excluded: employee.excluded,
            exclusion_note: employee.exclusion_note.clone(),
            allowed: employee.allowed.kinds(),
        })
        .collect();
    employees.sort_by_key(|employee| employee.name.to_lowercase());
    employees
}

fn fixed_cells(connection: &Connection, context: &MonthContext) -> Result<Vec<FixedCell>, String> {
    let mut cells: Vec<FixedCell> = load_shift_rows(connection, context)?
        .into_iter()
        .filter_map(|(employee_id, date, label, note)| {
            let date = parse_date(&date)?;
            context.contains(date).then(|| FixedCell {
                employee_id,
                date,
                auto_from_wish: label == "Frei" && note.starts_with(AUTO_FREE_NOTE_PREFIX),
                label,
            })
        })
        .collect();
    // Genehmigter Urlaub erscheint im Entwurf als feste Abwesenheit (gleiche
    // Vorrangregel wie bei der Planung: Produktiveinträge gehen vor, „Frei“ weicht).
    for day in super::vacation_repository::approved_days(connection, context.first, context.last)? {
        match cells
            .iter()
            .position(|cell| cell.employee_id == day.employee_id && cell.date == day.date)
        {
            Some(index) if cells[index].label == "Frei" => {
                cells.remove(index);
            }
            Some(_) => continue,
            None => {}
        }
        cells.push(FixedCell {
            employee_id: day.employee_id,
            date: day.date,
            label: "Urlaub".to_string(),
            auto_from_wish: false,
        });
    }
    Ok(cells)
}

fn build_report(
    input: &PlanningInput,
    assignments: &[Assignment],
    feasibility: Option<FeasibilityReport>,
) -> Result<DraftReport, String> {
    Ok(DraftReport {
        plan: validate(input, assignments)?,
        unfilled: diagnose_assignments(input, assignments)?,
        feasibility,
        position: None,
        position_unfilled: Vec::new(),
        distribution: None,
        quality: None,
    })
}

fn store_report(
    connection: &Connection,
    draft_id: &str,
    report: &DraftReport,
) -> Result<(), String> {
    let json = serde_json::to_string(report)
        .map_err(|error| format!("Bericht nicht speicherbar: {error}"))?;
    connection
        .execute(
            r#"
            UPDATE schedule_drafts
            SET report_json = ?2, validated_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1
            "#,
            params![draft_id, json],
        )
        .map(|_| ())
        .map_err(|error| format!("Prüfbericht konnte nicht gespeichert werden: {error}"))
}

// ---------------------------------------------------------------------------
// Generieren
// ---------------------------------------------------------------------------

/// Machbarkeitsprüfung mit aktuellen Daten (nur lesend).
pub fn feasibility(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<FeasibilityReport, String> {
    let input = load_planning_input(connection, year, month, PlannerConfig::default())?;
    check_feasibility(&input)
}

/// Erzeugt einen neuen Entwurf. Schreibt ausschließlich in die Entwurfstabellen.
pub fn generate_draft(
    connection: &mut Connection,
    year: i32,
    month: u32,
    seed: u64,
    progress: &mut dyn FnMut(Progress),
) -> Result<DraftDetail, String> {
    let context = MonthContext::new(year, month)?;
    super::release::ensure_generation_allowed(connection, year, month)?;
    let config = PlannerConfig {
        seed,
        ..PlannerConfig::default()
    };

    progress(Progress {
        phase: "laden".into(),
        percent: 1,
        message: "Daten aus SQLite laden".into(),
    });
    let input = load_planning_input(connection, year, month, config.clone())?;
    let base_fingerprint = fingerprint_for_model(connection, &context, GENERATED_PLANNING_MODEL)?;

    progress(Progress {
        phase: "machbarkeit".into(),
        percent: 3,
        message: "Machbarkeit prüfen".into(),
    });
    let feasibility = check_feasibility(&input)?;

    let plan = generate(&input, progress)?;

    progress(Progress {
        phase: "validierung".into(),
        percent: 96,
        message: "Unabhängige Validierung".into(),
    });
    let report = DraftReport {
        plan: validate(&input, &plan.assignments)?,
        unfilled: plan.unfilled.clone(),
        feasibility: Some(feasibility),
        position: None,
        position_unfilled: Vec::new(),
        distribution: None,
        quality: None,
    };

    progress(Progress {
        phase: "speichern".into(),
        percent: 98,
        message: "Entwurf speichern".into(),
    });
    let draft_id = new_id(connection)?;
    let config_json =
        serde_json::to_string(&config).map_err(|error| format!("Konfiguration: {error}"))?;
    let report_json =
        serde_json::to_string(&report).map_err(|error| format!("Bericht: {error}"))?;

    let transaction = connection
        .transaction()
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;
    let draft_count: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM schedule_drafts WHERE plan_year = ?1 AND plan_month = ?2",
            params![year, month],
            |row| row.get(0),
        )
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;
    transaction
        .execute(
            r#"
            INSERT INTO schedule_drafts (id, plan_year, plan_month, status, title, generator_version,
                seed, config_json, report_json, base_fingerprint, validated_at, planning_model)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, CURRENT_TIMESTAMP, ?11)
            "#,
            params![
                draft_id,
                year,
                month,
                STATUS_DRAFT,
                format!("Entwurf {} {:02}/{}", draft_count + 1, month, year),
                GENERATOR_VERSION,
                seed as i64,
                config_json,
                report_json,
                base_fingerprint,
                GENERATED_PLANNING_MODEL,
            ],
        )
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;
    for assignment in &plan.assignments {
        let id: String = transaction
            .query_row("SELECT lower(hex(randomblob(16)))", [], |row| row.get(0))
            .map_err(|error| format!("ID konnte nicht erzeugt werden: {error}"))?;
        transaction
            .execute(
                r#"
                INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, source)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
                params![
                    id,
                    draft_id,
                    assignment.employee_id,
                    assignment.date.to_string(),
                    assignment.shift.label(),
                    assignment.source.label(),
                ],
            )
            .map_err(|error| format!("Entwurfsdienst konnte nicht gespeichert werden: {error}"))?;
    }
    transaction
        .commit()
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;

    progress(Progress {
        phase: "fertig".into(),
        percent: 100,
        message: "Entwurf gespeichert".into(),
    });
    get_draft(connection, &draft_id)
}

// ---------------------------------------------------------------------------
// Bearbeiten und prüfen
// ---------------------------------------------------------------------------

/// Setzt (oder entfernt mit `None`) einen Entwurfsdienst und prüft neu.
pub fn update_draft_assignment(
    connection: &Connection,
    draft_id: &str,
    employee_id: &str,
    date: NaiveDate,
    shift: Option<ShiftKind>,
) -> Result<DraftDetail, String> {
    let row = read_draft_row(connection, draft_id)?;
    if row.summary.status != STATUS_DRAFT {
        return Err(format!(
            "Der Entwurf hat den Status „{}“ und kann nicht bearbeitet werden.",
            row.summary.status
        ));
    }
    ensure_current_model(&row)?;
    if row.summary.planning_model == PLANNING_MODEL_POSITIONS {
        return Err(
            "Positionsbasierte Entwürfe werden über die Positionsauswahl bearbeitet \
             (Position, Mitarbeiter, Tag)."
                .into(),
        );
    }
    let context = MonthContext::new(row.summary.year, row.summary.month)?;
    if !context.contains(date) {
        return Err("Das Datum liegt außerhalb des Planungsmonats.".into());
    }

    let employees = load_employees(connection)?;
    let employee = employees
        .iter()
        .find(|employee| employee.id == employee_id)
        .ok_or_else(|| format!("Mitarbeiter '{employee_id}' wurde nicht gefunden."))?;

    if shift.is_some() {
        // Spezifikation O6: ausgeschlossene Mitarbeiter auch manuell gesperrt.
        if employee.excluded {
            return Err(format!(
                "{} ist von der automatischen Dienstplanung ausgeschlossen und kann im Entwurf nicht eingeplant werden.",
                employee.display_name
            ));
        }
        let mut fixed = load_fixed_entries(connection, &context)?;
        add_approved_vacation_transitional(connection, &context, &mut fixed)?;
        if let Some(entry) = fixed
            .iter()
            .find(|entry| entry.employee_id == employee_id && entry.date == date)
        {
            let label = match &entry.kind {
                EntryKind::Work(kind) => kind.label().to_string(),
                EntryKind::Free => "Frei".into(),
                EntryKind::Vacation | EntryKind::VacationUncredited => "Urlaub".into(),
                EntryKind::Sick => "Krank".into(),
                EntryKind::Unknown(label) => label.clone(),
            };
            return Err(format!(
                "Für {} ist am {} bereits „{label}“ im Dienstplan eingetragen (fixiert).",
                employee.display_name,
                date.format("%d.%m.%Y")
            ));
        }
    }

    match shift {
        Some(kind) => {
            let id = new_id(connection)?;
            connection
                .execute(
                    r#"
                    INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, source)
                    VALUES (?1, ?2, ?3, ?4, ?5, 'manuell')
                    ON CONFLICT (draft_id, employee_id, shift_date)
                    DO UPDATE SET shift_type = excluded.shift_type, source = 'manuell',
                                  updated_at = CURRENT_TIMESTAMP
                    "#,
                    params![id, draft_id, employee_id, date.to_string(), kind.label()],
                )
                .map_err(|error| format!("Entwurfsdienst konnte nicht gespeichert werden: {error}"))?;
        }
        None => {
            connection
                .execute(
                    "DELETE FROM schedule_draft_assignments WHERE draft_id = ?1 AND employee_id = ?2 AND shift_date = ?3",
                    params![draft_id, employee_id, date.to_string()],
                )
                .map_err(|error| format!("Entwurfsdienst konnte nicht entfernt werden: {error}"))?;
        }
    }

    validate_draft(connection, draft_id)?;
    get_draft(connection, draft_id)
}

/// Fachliche Prüfung gegen die aktuellen Daten; speichert nur den Bericht.
/// Die Aktualität (Fingerprint) bleibt unverändert.
pub fn validate_draft(connection: &Connection, draft_id: &str) -> Result<DraftReport, String> {
    let row = read_draft_row(connection, draft_id)?;
    ensure_current_model(&row)?;
    let report = if row.summary.planning_model == PLANNING_MODEL_POSITIONS {
        build_position_report(
            &load_position_planning_input(connection, row.summary.year, row.summary.month)?,
            &load_position_assignments(connection, draft_id)?,
        )?
    } else {
        let input = load_planning_input(
            connection,
            row.summary.year,
            row.summary.month,
            row.config.clone(),
        )?;
        let assignments = load_assignments(connection, draft_id)?;
        let feasibility = row.report.and_then(|report| report.feasibility);
        build_report(&input, &assignments, feasibility)?
    };
    store_report(connection, draft_id, &report)?;
    Ok(report)
}

/// „Erneut prüfen“: Validierung gegen die aktuellen Daten, danach gilt der
/// Entwurf wieder als aktuell. Der Entwurf selbst wird nicht verändert.
pub fn revalidate_draft(
    connection: &mut Connection,
    draft_id: &str,
) -> Result<DraftDetail, String> {
    let row = read_draft_row(connection, draft_id)?;
    if row.summary.status != STATUS_DRAFT {
        return Err(format!(
            "Der Entwurf hat den Status „{}“.",
            row.summary.status
        ));
    }
    ensure_current_model(&row)?;
    let context = MonthContext::new(row.summary.year, row.summary.month)?;

    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Prüfung fehlgeschlagen: {error}"))?;
    let report = if row.summary.planning_model == PLANNING_MODEL_POSITIONS {
        build_position_report(
            &load_position_planning_input(&transaction, row.summary.year, row.summary.month)?,
            &load_position_assignments(&transaction, draft_id)?,
        )?
    } else {
        let input = load_planning_input(
            &transaction,
            row.summary.year,
            row.summary.month,
            row.config.clone(),
        )?;
        let assignments = load_assignments(&transaction, draft_id)?;
        let feasibility = check_feasibility(&input)?;
        build_report(&input, &assignments, Some(feasibility))?
    };
    store_report(&transaction, draft_id, &report)?;
    let current = fingerprint_for_model(&transaction, &context, row.summary.planning_model)?;
    transaction
        .execute(
            r#"
            UPDATE schedule_drafts
            SET base_fingerprint = ?2, is_stale = 0, stale_since = NULL, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1
            "#,
            params![draft_id, current],
        )
        .map_err(|error| format!("Prüfung fehlgeschlagen: {error}"))?;
    if row.summary.planning_model == PLANNING_MODEL_POSITIONS {
        // Der neue Basisstand bezieht sich auf die aktuellen Einstellungen.
        let settings = load_planning_settings(&transaction)?;
        transaction
            .execute(
                "UPDATE schedule_drafts SET config_json = ?2 WHERE id = ?1",
                params![draft_id, position_config_json(&row.config, &settings)?],
            )
            .map_err(|error| format!("Prüfung fehlgeschlagen: {error}"))?;
    }
    transaction
        .commit()
        .map_err(|error| format!("Prüfung fehlgeschlagen: {error}"))?;

    get_draft(connection, draft_id)
}

// ---------------------------------------------------------------------------
// Übernehmen, verwerfen, löschen
// ---------------------------------------------------------------------------

fn rejected(
    outcome: ApplyOutcome,
    message: impl Into<String>,
    report: Option<PlanReport>,
) -> ApplyResult {
    ApplyResult {
        outcome,
        inserted: 0,
        message: message.into(),
        report,
    }
}

/// Übernimmt einen Entwurf transaktional in den produktiven Dienstplan.
///
/// Es gibt bewusst keinen Parameter, um die Fingerprint-Prüfung zu umgehen.
pub fn apply_draft(
    connection: &mut Connection,
    draft_id: &str,
    acknowledged_incomplete: bool,
) -> Result<ApplyResult, String> {
    let result = apply_in_transaction(connection, draft_id, acknowledged_incomplete)?;
    if result.outcome == ApplyOutcome::BaseChanged {
        // Eigene kurze Schreibtransaktion nach dem Rollback.
        mark_stale(connection, draft_id)?;
    }
    Ok(result)
}

fn apply_in_transaction(
    connection: &mut Connection,
    draft_id: &str,
    acknowledged_incomplete: bool,
) -> Result<ApplyResult, String> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Übernahme konnte nicht gestartet werden: {error}"))?;
    match apply_body(&transaction, draft_id, acknowledged_incomplete)? {
        ApplyStep::Rejected(result) => Ok(result),
        ApplyStep::Ready {
            row,
            inserted,
            report,
        } => finish_apply(transaction, &row, draft_id, inserted, report),
    }
}

/// Zwischenergebnis der Übernahme: abgelehnt oder bereit zum Abschluss
/// (Dienste sind bereits in der noch offenen Transaktion geschrieben).
#[allow(clippy::large_enum_variant)]
pub(super) enum ApplyStep {
    Rejected(ApplyResult),
    Ready {
        row: DraftRow,
        inserted: u32,
        report: PlanReport,
    },
}

/// Prüfung und Schreiben der Übernahme innerhalb einer offenen Transaktion.
/// Wird von der normalen Übernahme und der Freigabe gemeinsam genutzt (keine
/// zweite Übernahmelogik).
pub(super) fn apply_body(
    transaction: &Connection,
    draft_id: &str,
    acknowledged_incomplete: bool,
) -> Result<ApplyStep, String> {
    let row = read_draft_row(transaction, draft_id)?;
    if row.summary.status != STATUS_DRAFT {
        return Ok(ApplyStep::Rejected(rejected(
            ApplyOutcome::NotDraft,
            format!(
                "Der Entwurf hat den Status „{}“ und kann nicht übernommen werden.",
                row.summary.status
            ),
            None,
        )));
    }
    if let Err(message) = ensure_current_model(&row) {
        return Ok(ApplyStep::Rejected(rejected(
            ApplyOutcome::LegacyModel,
            message,
            None,
        )));
    }
    if let Some(release) =
        super::release::active_release(transaction, row.summary.year, row.summary.month)?
    {
        return Ok(ApplyStep::Rejected(rejected(
            ApplyOutcome::MonthLocked,
            super::release::locked_message(&release),
            None,
        )));
    }
    if row.summary.is_stale {
        return Ok(ApplyStep::Rejected(rejected(
            ApplyOutcome::Stale,
            "Der Entwurf ist veraltet. Bitte zuerst „Erneut prüfen“ oder neu generieren.",
            None,
        )));
    }

    let context = MonthContext::new(row.summary.year, row.summary.month)?;
    if fingerprint_for_model(transaction, &context, row.summary.planning_model)?
        != row.base_fingerprint
    {
        return Ok(ApplyStep::Rejected(rejected(
            ApplyOutcome::BaseChanged,
            "Der Dienstplan wurde seit der Erstellung des Entwurfs geändert. Der Entwurf ist jetzt \
             veraltet und muss erneut geprüft werden. Es wurde nichts übernommen.",
            None,
        )));
    }

    // Positionsbasiert (Modell 2): eigene unabhängige Prüfung, Übernahme mit Positionsbezug.
    if row.summary.planning_model == PLANNING_MODEL_POSITIONS {
        let input = load_position_planning_input(transaction, row.summary.year, row.summary.month)?;
        let assignments = load_position_assignments(transaction, draft_id)?;
        let report = to_plan_report(&validate_positions(&input, &assignments)?);
        if let Some(rejection) = check_applicable(&report, acknowledged_incomplete) {
            return Ok(ApplyStep::Rejected(rejection));
        }
        let inserted = match insert_position_assignments(
            transaction,
            draft_id,
            &assignments,
            &input.catalog,
        ) {
            Ok(count) => count,
            Err(message) => {
                return Ok(ApplyStep::Rejected(rejected(
                    ApplyOutcome::Collision,
                    message,
                    Some(report),
                )))
            }
        };
        return Ok(ApplyStep::Ready {
            row,
            inserted,
            report,
        });
    }

    let input = load_planning_input(
        transaction,
        row.summary.year,
        row.summary.month,
        row.config.clone(),
    )?;
    let assignments = load_assignments(transaction, draft_id)?;
    let report = validate(&input, &assignments)?;
    if let Some(rejection) = check_applicable(&report, acknowledged_incomplete) {
        return Ok(ApplyStep::Rejected(rejection));
    }

    let inserted = match insert_assignments(transaction, draft_id, &assignments, &row.config) {
        Ok(count) => count,
        Err(message) => {
            return Ok(ApplyStep::Rejected(rejected(
                ApplyOutcome::Collision,
                message,
                Some(report),
            )))
        }
    };
    Ok(ApplyStep::Ready {
        row,
        inserted,
        report,
    })
}

/// Ungültig → abgelehnt; unvollständig ohne Bestätigung → abgelehnt.
fn check_applicable(report: &PlanReport, acknowledged_incomplete: bool) -> Option<ApplyResult> {
    match report.status {
        PlanStatus::Invalid => Some(rejected(
            ApplyOutcome::Invalid,
            format!("Der Entwurf ist ungültig ({} Fehler) und kann nicht übernommen werden.", report.summary.errors),
            Some(report.clone()),
        )),
        PlanStatus::Incomplete if !acknowledged_incomplete => Some(rejected(
            ApplyOutcome::IncompleteNotAcknowledged,
            format!(
                "{} Stelle(n) sind unbesetzt. Die Übernahme erfordert die ausdrückliche Bestätigung.",
                report.summary.open_slots
            ),
            Some(report.clone()),
        )),
        _ => None,
    }
}

/// Gemeinsamer Abschluss der Übernahme: Status setzen, andere offene
/// Entwürfe des Monats veralten lassen, Commit.
fn finish_apply(
    transaction: rusqlite::Transaction,
    row: &DraftRow,
    draft_id: &str,
    inserted: u32,
    report: PlanReport,
) -> Result<ApplyResult, String> {
    mark_applied(&transaction, row, draft_id)?;
    transaction
        .commit()
        .map_err(|error| format!("Übernahme fehlgeschlagen: {error}"))?;

    Ok(ApplyResult {
        outcome: ApplyOutcome::Applied,
        inserted,
        message: format!("{inserted} Dienste wurden in den Dienstplan übernommen."),
        report: Some(report),
    })
}

/// Setzt den Entwurf auf „Übernommen“ und lässt die anderen offenen Entwürfe
/// des Monats veralten (innerhalb der Übernahmetransaktion).
pub(super) fn mark_applied(
    transaction: &Connection,
    row: &DraftRow,
    draft_id: &str,
) -> Result<(), String> {
    transaction
        .execute(
            r#"
            UPDATE schedule_drafts
            SET status = ?2, applied_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1
            "#,
            params![draft_id, STATUS_APPLIED],
        )
        .map_err(|error| format!("Übernahme fehlgeschlagen: {error}"))?;
    transaction
        .execute(
            r#"
            UPDATE schedule_drafts
            SET is_stale = 1, stale_since = COALESCE(stale_since, CURRENT_TIMESTAMP),
                updated_at = CURRENT_TIMESTAMP
            WHERE plan_year = ?1 AND plan_month = ?2 AND status = ?3 AND id <> ?4
            "#,
            params![row.summary.year, row.summary.month, STATUS_DRAFT, draft_id],
        )
        .map_err(|error| format!("Übernahme fehlgeschlagen: {error}"))?;
    Ok(())
}

/// Fügt Entwurfsdienste in `shifts` ein. Bei einem bestehenden Eintrag
/// (UNIQUE employee_id, shift_date) wird abgebrochen; der Aufrufer rollt
/// die Transaktion zurück. Es wird nie überschrieben.
pub(crate) fn insert_assignments(
    transaction: &Connection,
    draft_id: &str,
    assignments: &[Assignment],
    config: &PlannerConfig,
) -> Result<u32, String> {
    let mut inserted = 0;
    for assignment in assignments {
        let id = new_id(transaction)?;
        // Historische Angaben (T2/E10): Kürzel und Zeiten des Schichttyps;
        // keine Positionszuordnung im Übergangsbetrieb (position_id = NULL).
        let definition = config.shift_def(assignment.shift);
        transaction
            .execute(
                r#"
                INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, position_id,
                    snapshot_code, snapshot_start_min, snapshot_duration_min, snapshot_night_rules)
                VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?4, ?6, ?7, ?8)
                "#,
                params![
                    id,
                    assignment.employee_id,
                    assignment.date.to_string(),
                    assignment.shift.label(),
                    format!("Generator-Entwurf {draft_id}"),
                    definition.start_min,
                    definition.duration_min,
                    assignment.shift == ShiftKind::Night,
                ],
            )
            .map_err(|error| {
                format!(
                    "Für Mitarbeiter {} existiert am {} bereits ein Eintrag – Übernahme vollständig \
                     abgebrochen, nichts wurde geändert ({error}).",
                    assignment.employee_id,
                    assignment.date.format("%d.%m.%Y")
                )
            })?;
        inserted += 1;
    }
    Ok(inserted)
}

pub fn discard_draft(connection: &Connection, draft_id: &str) -> Result<DraftSummary, String> {
    let affected = connection
        .execute(
            "UPDATE schedule_drafts SET status = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = ?3",
            params![draft_id, STATUS_DISCARDED, STATUS_DRAFT],
        )
        .map_err(|error| format!("Entwurf konnte nicht verworfen werden: {error}"))?;
    if affected == 0 {
        let row = read_draft_row(connection, draft_id)?;
        return Err(format!(
            "Der Entwurf hat den Status „{}“ und kann nicht verworfen werden.",
            row.summary.status
        ));
    }
    Ok(read_draft_row(connection, draft_id)?.summary)
}

pub fn delete_draft(connection: &Connection, draft_id: &str) -> Result<(), String> {
    let row = read_draft_row(connection, draft_id)?;
    if row.summary.status == STATUS_APPLIED {
        return Err(
            "Übernommene Entwürfe bleiben als Nachweis erhalten und können nicht gelöscht werden."
                .into(),
        );
    }
    connection
        .execute(
            "DELETE FROM schedule_drafts WHERE id = ?1 AND status IN (?2, ?3)",
            params![draft_id, STATUS_DRAFT, STATUS_DISCARDED],
        )
        .map(|_| ())
        .map_err(|error| format!("Entwurf konnte nicht gelöscht werden: {error}"))
}

// ---------------------------------------------------------------------------
// Positionsbasiertes Planungsmodell (Modell 2) – Phase 6, Schritt 5
// ---------------------------------------------------------------------------

/// Lädt alle Daten für die positionsbasierte Validierung aus SQLite.
pub fn load_position_planning_input(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<PositionPlanningInput, String> {
    let context = MonthContext::new(year, month)?;
    let catalog = catalog_repository::load_catalog(connection)?;
    let mut fixed = load_position_fixed_entries(connection, &context, &catalog)?;
    add_approved_vacation(connection, &context, &mut fixed)?;
    let calendar = super::vacation_repository::load_calendar(connection)?;
    let holidays = calendar.between(context.window_start, context.window_end);
    let settings = load_planning_settings(connection)?;
    let history = load_fairness_history(
        connection,
        &calendar,
        &catalog,
        year,
        month,
        settings.fairness_history_months,
    )?;
    Ok(PositionPlanningInput {
        history,
        holidays,
        bank_holidays: super::bank_holidays::between(
            connection,
            context.window_start,
            context.window_end,
        )?,
        year,
        month,
        employees: load_employees(connection)?,
        permissions: catalog_repository::load_permissions(connection)?,
        fixed,
        wishes: load_wishes(connection, &context)?,
        rules: PositionRules::default(),
        settings,
        catalog,
    })
}

/// Sonntags- und Feiertagsdienste der Vormonate aus den **übernommenen**
/// Diensten (`shifts`). Entwürfe zählen nicht. Arbeitsdienste werden wie im
/// Planungsmonat klassifiziert (Positions-Snapshot, Position, alter Schichttyp).
pub fn load_fairness_history(
    connection: &Connection,
    calendar: &super::holidays::HolidayCalendar,
    catalog: &PlanningCatalog,
    year: i32,
    month: u32,
    months: u32,
) -> Result<super::fairness_history::FairnessHistory, String> {
    use super::fairness_history::{count_history, lookback, FairnessHistory};
    let mut history = FairnessHistory {
        months,
        holiday_state: calendar.state.is_some(),
        ..FairnessHistory::default()
    };
    let Some((from, to)) = lookback(year, month, months) else {
        return Ok(history);
    };
    history.from = Some(from);
    history.to = Some(to);
    let mut statement = connection
        .prepare(
            "SELECT employee_id, shift_date, shift_type, position_id, snapshot_code, \
                    snapshot_start_min, snapshot_duration_min, snapshot_night_rules \
             FROM shifts WHERE shift_date BETWEEN ?1 AND ?2 ORDER BY shift_date",
        )
        .map_err(|error| format!("Dienste der Vormonate konnten nicht geladen werden: {error}"))?;
    type Row = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<i64>,
        Option<i64>,
        Option<bool>,
    );
    let rows: Vec<Row> = statement
        .query_map(params![from.to_string(), to.to_string()], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
            ))
        })
        .map_err(|error| format!("Dienste der Vormonate konnten nicht geladen werden: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            format!("Dienste der Vormonate konnten nicht verarbeitet werden: {error}")
        })?;
    let work: Vec<(String, NaiveDate)> = rows
        .into_iter()
        .filter_map(
            |(employee_id, date, label, position, code, start, duration, night)| {
                let kind = PositionEntryKind::from_row(
                    &label, position, code, start, duration, night, catalog,
                );
                matches!(kind, PositionEntryKind::Work { .. })
                    .then_some(())
                    .and_then(|_| parse_date(&date))
                    .map(|date| (employee_id, date))
            },
        )
        .collect();
    history.first_data = work.iter().map(|(_, date)| *date).min();
    let holidays: Vec<NaiveDate> = calendar
        .between(from, to)
        .into_iter()
        .map(|holiday| holiday.date)
        .collect();
    let bank: Vec<NaiveDate> = super::bank_holidays::between(connection, from, to)?
        .into_iter()
        .map(|day| day.date)
        .collect();
    history.employees = count_history(&work, &holidays, &bank);
    Ok(history)
}

/// Genehmigter Urlaub als feste Abwesenheit (nur Modell 2). Bestehende
/// Produktiveinträge desselben Tages haben Vorrang – so wird Urlaub nie doppelt
/// gutgeschrieben und kein Dienst überschrieben. Gezählte Arbeitstage werden
/// zu „Urlaub“ (8 h Gutschrift), die übrigen Tage der Spanne blockieren die
/// Planung ohne Gutschrift.
fn add_approved_vacation(
    connection: &Connection,
    context: &MonthContext,
    fixed: &mut Vec<PositionFixedEntry>,
) -> Result<(), String> {
    let days = super::vacation_repository::approved_days(
        connection,
        context.window_start,
        context.window_end,
    )?;
    for day in days {
        // Bestehende Produktiveinträge haben Vorrang (kein Dienst wird
        // überschrieben, nichts doppelt gutgeschrieben) – nur ein „Frei“
        // (z. B. automatisch aus einem Wunsch) weicht dem genehmigten Urlaub.
        let existing = fixed
            .iter()
            .position(|entry| entry.employee_id == day.employee_id && entry.date == day.date);
        match existing {
            Some(index) if matches!(fixed[index].kind, PositionEntryKind::Free) => {
                fixed.remove(index);
            }
            Some(_) => continue,
            None => {}
        }
        fixed.push(PositionFixedEntry {
            employee_id: day.employee_id,
            date: day.date,
            kind: if day.counted {
                PositionEntryKind::Vacation
            } else {
                PositionEntryKind::VacationUncredited
            },
            auto_from_wish: false,
        });
    }
    Ok(())
}

type PositionShiftRow = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<bool>,
);

/// Produktive Einträge im Ladefenster inkl. Positionsbezug und historischer Angaben.
fn load_position_fixed_entries(
    connection: &Connection,
    context: &MonthContext,
    catalog: &PlanningCatalog,
) -> Result<Vec<PositionFixedEntry>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT employee_id, shift_date, shift_type, note, position_id, snapshot_code,
                   snapshot_start_min, snapshot_duration_min, snapshot_night_rules
            FROM shifts
            WHERE shift_date BETWEEN ?1 AND ?2
            ORDER BY employee_id, shift_date
            "#,
        )
        .map_err(|error| format!("Dienste konnten nicht geladen werden: {error}"))?;
    let rows: Vec<PositionShiftRow> = statement
        .query_map(
            params![
                context.window_start.to_string(),
                context.window_end.to_string()
            ],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                ))
            },
        )
        .map_err(|error| format!("Dienste konnten nicht geladen werden: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Dienste konnten nicht verarbeitet werden: {error}"))?;

    Ok(rows
        .into_iter()
        .filter_map(
            |(employee_id, date, label, note, position_id, code, start, duration, night)| {
                Some(PositionFixedEntry {
                    employee_id,
                    date: parse_date(&date)?,
                    auto_from_wish: label == "Frei" && note.starts_with(AUTO_FREE_NOTE_PREFIX),
                    kind: PositionEntryKind::from_row(
                        &label,
                        position_id,
                        code,
                        start,
                        duration,
                        night,
                        catalog,
                    ),
                })
            },
        )
        .collect())
}

/// Entwurfsdienste eines positionsbasierten Entwurfs. Zeilen ohne Position
/// werden mit leerer Position geliefert und von der Validierung als
/// `UNKNOWN_POSITION` erkannt.
pub fn load_position_assignments(
    connection: &Connection,
    draft_id: &str,
) -> Result<Vec<PositionAssignment>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT employee_id, shift_date, COALESCE(position_id, ''), source
            FROM schedule_draft_assignments
            WHERE draft_id = ?1
            ORDER BY shift_date, employee_id
            "#,
        )
        .map_err(|error| format!("Entwurfsdienste konnten nicht geladen werden: {error}"))?;
    let rows = statement
        .query_map(params![draft_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| format!("Entwurfsdienste konnten nicht geladen werden: {error}"))?;
    let mut result = Vec::new();
    for row in rows {
        let (employee_id, date, position_id, source) = row.map_err(|error| {
            format!("Entwurfsdienste konnten nicht verarbeitet werden: {error}")
        })?;
        let date =
            parse_date(&date).ok_or_else(|| format!("Ungültiges Datum im Entwurf: {date}"))?;
        result.push(PositionAssignment {
            employee_id,
            date,
            position_id,
            source: Source::from_label(&source),
        });
    }
    Ok(result)
}

/// Bericht für einen positionsbasierten Entwurf. `plan` enthält die
/// Zusammenfassung im bisherigen Format für die vorhandene Oberfläche, die
/// vollständigen Positionsdetails stehen in `position`.
pub fn build_position_report(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> Result<DraftReport, String> {
    let position = validate_positions(input, assignments)?;
    let (distribution, quality) = analyze_plan(input, assignments, &position)?;
    Ok(DraftReport {
        plan: to_plan_report(&position),
        unfilled: Vec::new(),
        feasibility: None,
        position_unfilled: diagnose_position_assignments(input, assignments)?,
        distribution: Some(distribution),
        quality: Some(quality),
        position: Some(position),
    })
}

/// Zusammenfassung im bisherigen Berichtsformat (Status, Kennzahlen,
/// Stunden, Wünsche, Konflikte); die Schichttypen-Besetzung entfällt.
pub(super) fn to_plan_report(report: &PositionPlanReport) -> PlanReport {
    PlanReport {
        status: report.status,
        year: report.year,
        month: report.month,
        summary: report.summary.clone(),
        employees: report
            .employees
            .iter()
            .map(|stats| EmployeeStats {
                employee_id: stats.employee_id.clone(),
                name: stats.name.clone(),
                plannable: stats.plannable,
                excluded: stats.excluded,
                exclusion_note: stats.exclusion_note.clone(),
                target: stats.target.clone(),
                draft_shifts: stats.draft_shifts,
                draft_hours: stats.draft_hours,
                total_hours: stats.total_hours,
                deviation_hours: stats.deviation_hours,
                target_status: stats.target_status.clone(),
                per_shift: [0; 4],
                weekends_worked: 0,
                longest_night_block: 0,
            })
            .collect(),
        coverage: Vec::new(),
        open_slots: Vec::new(),
        wishes: report.wishes.clone(),
        conflicts: report.conflicts.clone(),
    }
}

/// Feldname des Einstellungsschnappschusses in `schedule_drafts.config_json`.
const SETTINGS_SNAPSHOT_FIELD: &str = "planningSettings";

/// `config_json` eines Modell-2-Entwurfs: Generatorkonfiguration wie bisher
/// plus Einstellungsschnappschuss (zusätzliches Feld, keine Schemaänderung;
/// ältere Leser ignorieren es).
fn position_config_json(
    config: &PlannerConfig,
    settings: &PlanningSettings,
) -> Result<String, String> {
    let mut value =
        serde_json::to_value(config).map_err(|error| format!("Konfiguration: {error}"))?;
    let snapshot = serde_json::to_value(SettingsSnapshot::of(settings))
        .map_err(|error| format!("Konfiguration: {error}"))?;
    match value.as_object_mut() {
        Some(object) => {
            object.insert(SETTINGS_SNAPSHOT_FIELD.to_string(), snapshot);
        }
        None => return Err("Konfiguration: unerwartetes Format".into()),
    }
    serde_json::to_string(&value).map_err(|error| format!("Konfiguration: {error}"))
}

fn read_settings_snapshot(config_json: &str) -> Option<SettingsSnapshot> {
    let value: serde_json::Value = serde_json::from_str(config_json).ok()?;
    serde_json::from_value(value.get(SETTINGS_SNAPSHOT_FIELD)?.clone()).ok()
}

/// Fingerprint je Planungsmodell. Modell 3 (und 1) unverändert wie bisher.
/// Modell 2 berücksichtigt zusätzlich Einsatzberechtigungen und die
/// planungsrelevanten Mitarbeiterdaten.
pub fn fingerprint_for_model(
    connection: &Connection,
    context: &MonthContext,
    model: i64,
) -> Result<String, String> {
    let base = fingerprint(connection, context)?;
    if model == PLANNING_MODEL_TRANSITIONAL {
        // Wirksame Schichttyp-Freigaben: Änderungen lassen Entwürfe veralten.
        let mut hasher = Sha256::new();
        hasher.update(base.as_bytes());
        let max_hours = load_planning_settings(connection)?.max_monthly_hours;
        hasher.update(format!("176h|{max_hours}").as_bytes());
        hasher.update([0x1e]);
        for (employee_id, set) in load_allowed_shifts(connection)? {
            let kinds: Vec<&str> = set.kinds().iter().map(|kind| kind.label()).collect();
            hasher.update(format!("{employee_id}|{}", kinds.join(",")).as_bytes());
            hasher.update([0x1e]);
        }
        return Ok(hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect());
    }
    if model != PLANNING_MODEL_POSITIONS {
        return Ok(base);
    }
    let mut hasher = Sha256::new();
    hasher.update(base.as_bytes());
    // Sollregel (Schritt 8): Regeländerungen lassen Modell-2-Entwürfe veralten.
    hasher.update(super::targets::POSITION_TARGET_RULE.as_bytes());
    hasher.update([0x1e]);
    // Planungseinstellungen: Jede Änderung lässt offene Modell-2-Entwürfe
    // veralten. Mit Standardwerten (nichts gespeichert) bleibt der Fingerprint
    // unverändert, damit bestehende Entwürfe nicht ohne Änderung veralten.
    let settings = load_planning_settings(connection)?;
    if !settings.is_default() {
        hasher.update(b"S");
        hasher.update(settings.hash().as_bytes());
        hasher.update([0x1e]);
    }
    let mut statement = connection
        .prepare(
            r#"
            SELECT 'B', employee_id || '|' || position_id || '|' || allowed FROM employee_position_permissions
            UNION ALL
            SELECT 'M', id || '|' || active || '|' || exclude_from_auto_planning FROM employees
            ORDER BY 1, 2
            "#,
        )
        .map_err(|error| format!("Fingerprint konnte nicht berechnet werden: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| format!("Fingerprint konnte nicht berechnet werden: {error}"))?;
    for row in rows {
        let (kind, value) =
            row.map_err(|error| format!("Fingerprint konnte nicht berechnet werden: {error}"))?;
        hasher.update(kind.as_bytes());
        hasher.update(value.as_bytes());
        hasher.update([0x1e]);
    }
    // Feiertage beeinflussen die Fairness (nur Modell 2); Änderungen der
    // Feiertagsregion lassen Entwürfe veralten. Ohne Feiertage unverändert.
    let holidays = super::vacation_repository::load_calendar(connection)?
        .between(context.window_start, context.window_end);
    if !holidays.is_empty() {
        hasher.update(b"H");
        for holiday in holidays {
            hasher.update(format!("{}|{}", holiday.date, holiday.key).as_bytes());
            hasher.update([0x1e]);
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Fügt positionsbasierte Entwurfsdienste mit Positionsbezug und
/// historischen Angaben (E10) ein; es wird nie überschrieben.
fn insert_position_assignments(
    transaction: &Connection,
    draft_id: &str,
    assignments: &[PositionAssignment],
    catalog: &PlanningCatalog,
) -> Result<u32, String> {
    let mut inserted = 0;
    for assignment in assignments {
        let position = catalog.position(&assignment.position_id).ok_or_else(|| {
            format!(
                "Unbekannte Position „{}“ – Übernahme abgebrochen.",
                assignment.position_id
            )
        })?;
        let shift = catalog.shift_of(position).ok_or_else(|| {
            format!(
                "Position {} ohne Schicht – Übernahme abgebrochen.",
                position.code
            )
        })?;
        let id = new_id(transaction)?;
        transaction
            .execute(
                r#"
                INSERT INTO shifts (id, employee_id, shift_date, shift_type, note, position_id,
                    snapshot_code, snapshot_start_min, snapshot_duration_min, snapshot_night_rules)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?4, ?7, ?8, ?9)
                "#,
                params![
                    id,
                    assignment.employee_id,
                    assignment.date.to_string(),
                    position.code,
                    format!("Generator-Entwurf {draft_id}"),
                    position.id,
                    shift.start_min,
                    shift.duration_min(),
                    shift.night_rules,
                ],
            )
            .map_err(|error| {
                format!(
                    "Für Mitarbeiter {} existiert am {} bereits ein Eintrag – Übernahme vollständig \
                     abgebrochen, nichts wurde geändert ({error}).",
                    assignment.employee_id,
                    assignment.date.format("%d.%m.%Y")
                )
            })?;
        inserted += 1;
    }
    Ok(inserted)
}

// ---------------------------------------------------------------------------
// Positionsbasierter Generator und Bearbeitung (Modell 2) – Phase 6, Schritt 6
// ---------------------------------------------------------------------------

/// Erzeugt einen positionsbasierten Entwurf (planning_model = 2). Schreibt
/// ausschließlich in die Entwurfstabellen; das Ergebnis wird unabhängig
/// validiert.
pub fn generate_position_draft(
    connection: &mut Connection,
    year: i32,
    month: u32,
    seed: u64,
    progress: &mut dyn FnMut(Progress),
) -> Result<DraftDetail, String> {
    let context = MonthContext::new(year, month)?;
    super::release::ensure_generation_allowed(connection, year, month)?;
    progress(Progress {
        phase: "laden".into(),
        percent: 1,
        message: "Daten aus SQLite laden".into(),
    });
    let input = load_position_planning_input(connection, year, month)?;
    let base_fingerprint = fingerprint_for_model(connection, &context, PLANNING_MODEL_POSITIONS)?;
    let search = PositionSearchConfig {
        seed,
        ..PositionSearchConfig::default()
    };

    let plan = generate_positions(&input, &search, progress)?;

    progress(Progress {
        phase: "validierung".into(),
        percent: 96,
        message: "Unabhängige Validierung".into(),
    });
    let report = build_position_report(&input, &plan.assignments)?;

    progress(Progress {
        phase: "speichern".into(),
        percent: 98,
        message: "Entwurf speichern".into(),
    });
    let config = PlannerConfig {
        seed,
        ..PlannerConfig::default()
    };
    let draft_id = new_id(connection)?;
    let config_json = position_config_json(&config, &input.settings)?;
    let report_json =
        serde_json::to_string(&report).map_err(|error| format!("Bericht: {error}"))?;
    let codes: BTreeMap<&str, &str> = input
        .catalog
        .positions
        .iter()
        .map(|position| (position.id.as_str(), position.code.as_str()))
        .collect();

    let transaction = connection
        .transaction()
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;
    let draft_count: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM schedule_drafts WHERE plan_year = ?1 AND plan_month = ?2",
            params![year, month],
            |row| row.get(0),
        )
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;
    transaction
        .execute(
            r#"
            INSERT INTO schedule_drafts (id, plan_year, plan_month, status, title, generator_version,
                seed, config_json, report_json, base_fingerprint, validated_at, planning_model)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, CURRENT_TIMESTAMP, ?11)
            "#,
            params![
                draft_id,
                year,
                month,
                STATUS_DRAFT,
                format!("Positionsentwurf {} {:02}/{}", draft_count + 1, month, year),
                POSITION_GENERATOR_VERSION,
                seed as i64,
                config_json,
                report_json,
                base_fingerprint,
                PLANNING_MODEL_POSITIONS,
            ],
        )
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;
    for assignment in &plan.assignments {
        write_position_assignment(
            &transaction,
            &draft_id,
            assignment,
            codes.get(assignment.position_id.as_str()).copied(),
        )?;
    }
    transaction
        .commit()
        .map_err(|error| format!("Entwurf konnte nicht gespeichert werden: {error}"))?;

    progress(Progress {
        phase: "fertig".into(),
        percent: 100,
        message: "Entwurf gespeichert".into(),
    });
    get_draft(connection, &draft_id)
}

/// Schreibt (oder ersetzt) einen positionsbasierten Entwurfsdienst.
fn write_position_assignment(
    connection: &Connection,
    draft_id: &str,
    assignment: &PositionAssignment,
    code: Option<&str>,
) -> Result<(), String> {
    let id = new_id(connection)?;
    connection
        .execute(
            r#"
            INSERT INTO schedule_draft_assignments (id, draft_id, employee_id, shift_date, shift_type, source, position_id)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT (draft_id, employee_id, shift_date)
            DO UPDATE SET shift_type = excluded.shift_type, source = excluded.source,
                          position_id = excluded.position_id, updated_at = CURRENT_TIMESTAMP
            "#,
            params![
                id,
                draft_id,
                assignment.employee_id,
                assignment.date.to_string(),
                code.unwrap_or(assignment.position_id.as_str()),
                assignment.source.label(),
                assignment.position_id,
            ],
        )
        .map(|_| ())
        .map_err(|error| format!("Entwurfsdienst konnte nicht gespeichert werden: {error}"))
}

/// Eine manuelle Änderung an einem positionsbasierten Entwurf:
/// `position_id = None` entfernt den Entwurfsdienst des Mitarbeiters an dem Tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionDraftChange {
    pub employee_id: String,
    pub date: NaiveDate,
    pub position_id: Option<String>,
}

/// Schlüssel eines harten Fehlers (zum Vergleich vorher/nachher).
fn error_keys(
    report: &PositionPlanReport,
) -> BTreeMap<(u32, Option<String>, Option<NaiveDate>), String> {
    report
        .conflicts
        .iter()
        .filter(|conflict| conflict.severity == Severity::Error)
        .map(|conflict| {
            (
                (
                    conflict.code as u32,
                    conflict.employee_id.clone(),
                    conflict.date,
                ),
                conflict.message.clone(),
            )
        })
        .collect()
}

/// Wendet manuelle Änderungen atomar an. Die Änderungen werden nur
/// gespeichert, wenn die unabhängige Validierung danach **keinen neuen harten
/// Fehler** findet; sonst wird alles zurückgerollt und abgewiesen.
/// Fixierte produktive Einträge werden nie verändert.
pub fn apply_position_draft_changes(
    connection: &mut Connection,
    draft_id: &str,
    changes: &[PositionDraftChange],
) -> Result<DraftDetail, String> {
    if changes.is_empty() {
        return get_draft(connection, draft_id);
    }
    let row = read_draft_row(connection, draft_id)?;
    if row.summary.status != STATUS_DRAFT {
        return Err(format!(
            "Der Entwurf hat den Status „{}“ und kann nicht bearbeitet werden.",
            row.summary.status
        ));
    }
    ensure_current_model(&row)?;
    if row.summary.planning_model != PLANNING_MODEL_POSITIONS {
        return Err("Dieser Entwurf ist nicht positionsbasiert.".into());
    }
    let context = MonthContext::new(row.summary.year, row.summary.month)?;

    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Änderung konnte nicht gestartet werden: {error}"))?;
    let input = load_position_planning_input(&transaction, row.summary.year, row.summary.month)?;
    let before = validate_positions(&input, &load_position_assignments(&transaction, draft_id)?)?;

    for change in changes {
        if !context.contains(change.date) {
            return Err("Das Datum liegt außerhalb des Planungsmonats.".into());
        }
        let employee = input
            .employees
            .iter()
            .find(|employee| employee.id == change.employee_id)
            .ok_or_else(|| format!("Mitarbeiter '{}' wurde nicht gefunden.", change.employee_id))?;
        let fixed = input
            .fixed
            .iter()
            .any(|entry| entry.employee_id == change.employee_id && entry.date == change.date);
        if fixed {
            return Err(format!(
                "Für {} ist am {} bereits ein fester Eintrag im Dienstplan (fixiert, nicht änderbar).",
                employee.display_name,
                change.date.format("%d.%m.%Y")
            ));
        }
        match &change.position_id {
            Some(position_id) => {
                if employee.excluded {
                    return Err(format!(
                        "{} ist von der automatischen Dienstplanung ausgeschlossen und kann im Entwurf nicht eingeplant werden.",
                        employee.display_name
                    ));
                }
                let position = input
                    .catalog
                    .position(position_id)
                    .ok_or_else(|| format!("Position '{position_id}' wurde nicht gefunden."))?;
                write_position_assignment(
                    &transaction,
                    draft_id,
                    &PositionAssignment {
                        employee_id: change.employee_id.clone(),
                        date: change.date,
                        position_id: position.id.clone(),
                        source: Source::Manual,
                    },
                    Some(&position.code),
                )?;
            }
            None => {
                transaction
                    .execute(
                        "DELETE FROM schedule_draft_assignments WHERE draft_id = ?1 AND employee_id = ?2 AND shift_date = ?3",
                        params![draft_id, change.employee_id, change.date.to_string()],
                    )
                    .map_err(|error| format!("Entwurfsdienst konnte nicht entfernt werden: {error}"))?;
            }
        }
    }

    let assignments = load_position_assignments(&transaction, draft_id)?;
    let after = validate_positions(&input, &assignments)?;
    let previous = error_keys(&before);
    let new_errors: Vec<String> = error_keys(&after)
        .into_iter()
        .filter(|(key, _)| !previous.contains_key(key))
        .map(|(_, message)| message)
        .collect();
    if !new_errors.is_empty() {
        // Transaktion wird ohne Commit verworfen → keine Änderung gespeichert.
        return Err(format!("Änderung abgelehnt: {}", new_errors.join(" · ")));
    }

    let (distribution, quality) = analyze_plan(&input, &assignments, &after)?;
    let report = DraftReport {
        plan: to_plan_report(&after),
        unfilled: Vec::new(),
        feasibility: None,
        position_unfilled: diagnose_position_assignments(&input, &assignments)?,
        distribution: Some(distribution),
        quality: Some(quality),
        position: Some(after),
    };
    store_report(&transaction, draft_id, &report)?;
    transaction
        .commit()
        .map_err(|error| format!("Änderung konnte nicht gespeichert werden: {error}"))?;
    get_draft(connection, draft_id)
}

// ---------------------------------------------------------------------------
// Positionsbasierte Monatsansicht (Phase 6, Schritt 7)
// ---------------------------------------------------------------------------

/// Lädt alle Daten der Monatsansicht in einem Durchgang.
pub fn load_month_view(
    connection: &Connection,
    year: i32,
    month: u32,
) -> Result<super::schedule_view::MonthView, String> {
    let mut view =
        super::schedule_view::month_view(&load_position_planning_input(connection, year, month)?)?;
    // Vorgemerkter Urlaub: nur Anzeige (keine feste Abwesenheit).
    if let (Some(first), Some(last)) = (view.days.first(), view.days.last()) {
        view.planned_vacation =
            super::vacation_repository::planned_days(connection, first.date, last.date)?
                .into_iter()
                .map(|(employee_id, date)| super::schedule_view::ViewPlanned { employee_id, date })
                .collect();
    }
    Ok(view)
}
