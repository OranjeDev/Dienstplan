//! Regeln der Dienstplanfreigabe ohne Datenbank- oder Tauri-Bezug: Datentypen
//! der Prüfung, Einstufung der Befunde, Inhaltsprüfsumme und Vergleich mit dem
//! freigegebenen Stand. Laden und Schreiben: [`crate::scheduler::release`] und
//! [`crate::scheduler::release_lock`].

use super::calendar::MonthContext;
use super::model::{Assignment, ConflictCode, PlanningInput, Severity, Source};
use super::position_validate::{
    validate_positions, PositionAssignment, PositionEntryKind, PositionPlanningInput,
};
use super::quality::{analyze_plan, FindingClass, TeamQuality};
use super::vacation::{VacationEntry, VacationStatus};
use super::validate::{validate, Summary};
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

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
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            ReleaseSource::Draft => "entwurf",
            ReleaseSource::Plan => "dienstplan",
        }
    }
    pub(crate) fn from_db(value: &str) -> ReleaseSource {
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
    pub(crate) fn new(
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

    pub(crate) fn push(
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

    pub(crate) fn block(&mut self, code: &str, message: impl Into<String>) {
        self.push(FindingLevel::Blocking, code, message, None, None);
    }

    pub(crate) fn finish(mut self, stale: bool) -> ReleaseCheck {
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

pub(crate) const MONTH_NAMES: [&str; 12] = [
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

pub(crate) fn month_label(year: i32, month: u32) -> String {
    format!("{} {year}", MONTH_NAMES[(month.clamp(1, 12) - 1) as usize])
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

pub(crate) fn fmt(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// Einstufung eines Validierungsbefunds: Fehler und offene Pflichtplätze
/// blockieren, alle anderen Warnungen bleiben Warnungen, Hinweise Informationen.
pub(crate) fn classify(code: ConflictCode, severity: Severity) -> FindingLevel {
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

pub(crate) fn code_name(code: ConflictCode) -> String {
    serde_json::to_value(code)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{code:?}"))
}

pub(crate) fn take_coverage(check: &mut ReleaseCheck, summary: &Summary) {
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

/// Prüfergebnis eines Entwurfs, der nicht mehr offen ist. `of_draft` ist die aus
/// ihm entstandene Freigabe, falls es eine gibt.
pub(crate) fn closed_draft_check(
    mut check: ReleaseCheck,
    status: &str,
    of_draft: Option<&ReleaseRecord>,
) -> ReleaseCheck {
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
                    status
                ),
            );
            check.finish(false)
        }
    };
    finished.state = match of_draft {
        Some(r) if r.status == "freigegeben" => "freigegeben",
        Some(_) => "zurueckgezogen",
        None if status == "Verworfen" => "verworfen",
        None => "entwurf",
    }
    .to_string();
    finished
}

/// Angaben für die Hinweise zu Urlaub und Feiertagen.
pub(crate) struct MonthFacts {
    pub(crate) context: MonthContext,
    pub(crate) names: BTreeMap<String, String>,
    pub(crate) holiday_dates: BTreeSet<NaiveDate>,
    pub(crate) duty_dates: Vec<(String, NaiveDate)>,
}

/// Informationen und Hinweise zu Urlaub und Feiertagen des Monats.
pub(crate) fn add_month_context(
    check: &mut ReleaseCheck,
    context: &MonthContext,
    entries: &[(VacationEntry, Option<u32>)],
    names: &BTreeMap<String, String>,
    holiday_dates: &BTreeSet<NaiveDate>,
    duty_dates: &[(String, NaiveDate)],
) {
    for (entry, _) in entries {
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
}

pub(crate) fn evaluate_positional(
    check: &mut ReleaseCheck,
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> Result<MonthFacts, String> {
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
    Ok(MonthFacts {
        context,
        names,
        holiday_dates,
        duty_dates,
    })
}

pub(crate) fn evaluate_transitional(
    check: &mut ReleaseCheck,
    input: &PlanningInput,
    assignments: &[Assignment],
) -> Result<MonthFacts, String> {
    let context = MonthContext::new(input.year, input.month)?;
    let report = validate(input, assignments)?;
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
    Ok(MonthFacts {
        context,
        names,
        holiday_dates: BTreeSet::new(),
        duty_dates: Vec::new(),
    })
}

/// Arbeitsdienste des Monats mit Position werden zu Zuweisungen; alles Übrige
/// bleibt fester Eintrag.
pub(crate) fn split_production_duties(
    input: &mut PositionPlanningInput,
    context: &MonthContext,
) -> Vec<PositionAssignment> {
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
    assignments
}

pub(crate) struct Item {
    pub(crate) employee_id: String,
    pub(crate) employee_name: String,
    pub(crate) date: String,
    pub(crate) label: String,
    pub(crate) position_id: Option<String>,
}

pub(crate) fn content_hash(items: &[Item]) -> String {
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

/// Aktueller Stand zu einem freigegebenen Dienst (vom Datenzugriff geliefert).
pub(crate) struct ItemFacts {
    /// Berechtigungswert der Position; `None` ohne Position oder ohne Zeile.
    pub(crate) allowed: Option<i64>,
    /// `active` des Mitarbeiters; `None`, wenn er gelöscht ist.
    pub(crate) active: Option<i64>,
    /// Genehmigter Urlaub am Diensttag.
    pub(crate) vacation: bool,
}

/// Vergleicht den freigegebenen Stand mit dem aktuellen Dienstplan.
pub(crate) fn compare_with_release(
    snapshot: &[Item],
    current: &[Item],
    mut lookup: impl FnMut(&Item, Option<NaiveDate>) -> Result<ItemFacts, String>,
) -> Result<Vec<ImpactItem>, String> {
    let mut now_by_key: BTreeMap<(String, String), &Item> = current
        .iter()
        .map(|i| ((i.employee_id.clone(), i.date.clone()), i))
        .collect();
    let mut impact = Vec::new();
    let parse = |value: &str| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok();
    for item in snapshot {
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
        let facts = lookup(item, date)?;
        if item.position_id.is_some() {
            if facts.allowed != Some(1) {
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
        if facts.active != Some(1) {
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
        if date.is_some() {
            if facts.vacation {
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
