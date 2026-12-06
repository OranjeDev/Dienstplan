//! Regeln rund um Entwürfe ohne Datenbank- oder Tauri-Bezug: Datentypen,
//! Prüfberichte, Übernahmebedingungen und der Vorrang genehmigten Urlaubs.
//! Laden und Speichern: [`crate::scheduler::repository`].

use super::distribution::DistributionReport;
use super::feasibility::FeasibilityReport;
use super::generator::{diagnose_assignments, SlotDiagnosis};
use super::model::{
    Assignment, EntryKind, FixedEntry, PlannerConfig, PlanningInput, Severity, ShiftKind,
};
use super::planning_settings::{PlanningSettings, SettingsSnapshot};
use super::position_generator::{diagnose_position_assignments, PositionSlotDiagnosis};
use super::position_validate::{
    validate_positions, PositionAssignment, PositionEntryKind, PositionFixedEntry,
    PositionPlanReport, PositionPlanningInput,
};
use super::quality::{analyze_plan, QualityReport};
use super::vacation_overview::ApprovedDay;
use super::validate::{validate, EmployeeStats, PlanReport, PlanStatus};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

/// Genehmigter Urlaub als feste Abwesenheit auch im Übergangsmodell (Modell 3):
/// gleiche Regeln wie in Modell 2 – bestehende Produktiveinträge haben Vorrang
/// (kein Dienst wird überschrieben, keine Doppelgutschrift), ein „Frei“ weicht.
/// Gezählte Tage geben 8 h Gutschrift, die übrigen Tage der Spanne nicht.
pub(crate) fn add_approved_vacation_transitional(
    days: Vec<ApprovedDay>,
    fixed: &mut Vec<FixedEntry>,
) {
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
}

/// Genehmigter Urlaub als feste Abwesenheit (nur Modell 2). Bestehende
/// Produktiveinträge desselben Tages haben Vorrang – so wird Urlaub nie doppelt
/// gutgeschrieben und kein Dienst überschrieben. Gezählte Arbeitstage werden
/// zu „Urlaub“ (8 h Gutschrift), die übrigen Tage der Spanne blockieren die
/// Planung ohne Gutschrift.
pub(crate) fn add_approved_vacation(days: Vec<ApprovedDay>, fixed: &mut Vec<PositionFixedEntry>) {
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
}

/// Genehmigter Urlaub erscheint im Entwurf als feste Abwesenheit (gleiche
/// Vorrangregel wie bei der Planung: Produktiveinträge gehen vor, „Frei“ weicht).
pub(crate) fn add_vacation_cells(days: Vec<ApprovedDay>, cells: &mut Vec<FixedCell>) {
    for day in days {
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
}

pub(crate) fn rejected(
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

/// Ungültig → abgelehnt; unvollständig ohne Bestätigung → abgelehnt.
pub(crate) fn check_applicable(
    report: &PlanReport,
    acknowledged_incomplete: bool,
) -> Option<ApplyResult> {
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

pub(crate) fn fill_summary(summary: &mut DraftSummary, report: &DraftReport) {
    summary.plan_status = Some(report.plan.status);
    summary.open_slots = report.plan.summary.open_slots;
    summary.errors = report.plan.summary.errors;
    summary.draft_slots = report.plan.summary.draft_slots;
}

pub(crate) fn draft_employees(input: &PlanningInput) -> Vec<DraftEmployee> {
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

pub(crate) fn build_report(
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
pub(crate) fn to_plan_report(report: &PositionPlanReport) -> PlanReport {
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
pub(crate) const SETTINGS_SNAPSHOT_FIELD: &str = "planningSettings";

/// `config_json` eines Modell-2-Entwurfs: Generatorkonfiguration wie bisher
/// plus Einstellungsschnappschuss (zusätzliches Feld, keine Schemaänderung;
/// ältere Leser ignorieren es).
pub(crate) fn position_config_json(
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

pub(crate) fn read_settings_snapshot(config_json: &str) -> Option<SettingsSnapshot> {
    let value: serde_json::Value = serde_json::from_str(config_json).ok()?;
    serde_json::from_value(value.get(SETTINGS_SNAPSHOT_FIELD)?.clone()).ok()
}

/// Schlüssel eines harten Fehlers (zum Vergleich vorher/nachher).
pub(crate) fn error_keys(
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
