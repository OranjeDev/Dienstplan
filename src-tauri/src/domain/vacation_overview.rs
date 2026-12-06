//! Regeln der Urlaubsverwaltung für Übersicht, Prüfung und Planung, ohne
//! Datenbank- oder Tauri-Bezug. Die Urlaubsrechnung selbst steht in
//! [`super::vacation`]; Laden und Speichern in [`crate::scheduler::vacation_repository`].

use super::holidays::{Holiday, HolidayCalendar, HolidayOptions};
use super::vacation::{
    balance, calculate, overlapping_pairs, DayDecision, SpecialDay, VacationBalance,
    VacationCalculation, VacationEntry, VacationStatus, WorkWeek,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HolidaySettings {
    /// Kürzel des Bundeslandes; `None` = nicht festgelegt (keine Feiertage).
    pub state: Option<String>,
    pub state_name: Option<String>,
    pub options: HolidayOptions,
}

/// Vorschau einer Urlaubsberechnung inklusive Überschneidungen und
/// Konflikten mit bestehenden Einträgen. Schreibt nichts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationPreview {
    pub calculation: VacationCalculation,
    pub work_week_label: String,
    pub holidays_configured: bool,
    /// Aktive Einträge desselben Mitarbeiters, die sich überschneiden.
    pub overlaps: Vec<VacationEntry>,
    /// Bestehende Dienste/Abwesenheiten im Zeitraum (Datum, Beschreibung).
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub entry: VacationEntry,
    /// Aktuell berechnete Tage (nach Arbeitstagen und Feiertagskalender).
    pub counted: Option<u32>,
    /// Beim Speichern berechnete Tage.
    pub stored_counted: Option<u32>,
    pub days: Vec<DayDecision>,
    /// Fehlermeldung, falls die Berechnung nicht möglich ist (z. B. Arbeitstage fehlen).
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeVacation {
    pub employee_id: String,
    pub name: String,
    pub active: bool,
    pub contract_type: String,
    pub work_week: u8,
    pub work_week_label: String,
    pub work_week_set: bool,
    pub balance: VacationBalance,
    pub entries: Vec<EntryView>,
    /// Fehlende Stammdaten (nur aktive Mitarbeiter): `workWeek`, `entitlement`,
    /// `carryOver` (Übertrag für das Jahr noch nicht eingetragen/geprüft).
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationIssue {
    pub employee_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationOverview {
    pub year: i32,
    pub settings: HolidaySettings,
    pub holidays: Vec<Holiday>,
    pub special_days: Vec<SpecialDay>,
    pub employees: Vec<EmployeeVacation>,
    /// Konsistenzprüfung (Überschneidungen, Dienste im genehmigten Urlaub, …).
    pub issues: Vec<VacationIssue>,
}

/// Ein Tag genehmigten Urlaubs für die Planung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedDay {
    pub employee_id: String,
    pub date: NaiveDate,
    /// Gezählter Urlaubstag (8 h Gutschrift) – sonst Tag der Spanne ohne
    /// Abzug und Gutschrift (frei, Feiertag).
    pub counted: bool,
}

/// Urlaub (gleiche Abwesenheit) und „Frei“ (weicht dem Urlaub) sind kein Konflikt.
pub(crate) fn blocks_vacation(entry_label: &str) -> bool {
    entry_label != "Urlaub" && entry_label != "Frei"
}

pub(crate) fn conflict_text(date: NaiveDate, entry_label: &str) -> String {
    format!(
        "{}: bereits „{entry_label}“ eingetragen",
        date.format("%d.%m.%Y")
    )
}

/// Aktive Einträge desselben Mitarbeiters, die sich mit `probe` überschneiden.
pub(crate) fn overlapping_active(
    entries: Vec<(VacationEntry, Option<u32>)>,
    probe: &VacationEntry,
    exclude_id: Option<&str>,
) -> Vec<VacationEntry> {
    entries
        .into_iter()
        .map(|(entry, _)| entry)
        .filter(|entry| {
            entry.employee_id == probe.employee_id
                && entry.is_active()
                && Some(entry.id.as_str()) != exclude_id
                && entry.overlaps(probe)
        })
        .collect()
}

/// Ein Eintrag darf sich nicht überschneiden; genehmigter Urlaub verdrängt nie
/// stillschweigend Dienste.
pub(crate) fn check_entry(status: VacationStatus, preview: &VacationPreview) -> Result<(), String> {
    if status != VacationStatus::Cancelled {
        if let Some(overlap) = preview.overlaps.first() {
            return Err(format!(
                "Der Zeitraum überschneidet sich mit einem bestehenden Urlaub ({} – {}).",
                overlap.start.format("%d.%m.%Y"),
                overlap.end.format("%d.%m.%Y")
            ));
        }
    }
    // Genehmigter Urlaub darf nie stillschweigend Dienste verdrängen: Bei
    // Kollisionen wird nichts gespeichert und nichts gelöscht.
    if status == VacationStatus::Approved && !preview.conflicts.is_empty() {
        let shown: Vec<&str> = preview
            .conflicts
            .iter()
            .take(5)
            .map(String::as_str)
            .collect();
        let more = preview.conflicts.len().saturating_sub(shown.len());
        return Err(format!(
            "Der Urlaub kann nicht genehmigt werden, weil im Zeitraum bereits Dienste oder Abwesenheiten eingetragen sind: {}{}. Bitte diese Einträge zuerst im Dienstplan ändern oder löschen – es wird nichts automatisch gelöscht oder verschoben. Als „vorgemerkt“ kann der Urlaub gespeichert werden.",
            shown.join("; "),
            if more > 0 { format!(" (und {more} weitere)") } else { String::new() }
        ));
    }
    Ok(())
}

/// Stammzeile eines Mitarbeiters für die Jahresübersicht.
pub(crate) struct StaffRow {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) contract_type: String,
}

/// Berechnet Urlaubseinträge und Konto eines Mitarbeiters. `entitlement` liefert
/// (Anspruch, Übertrag); Hinweise werden an `issues` angehängt.
#[allow(clippy::too_many_arguments)]
pub(crate) fn employee_overview(
    staff: StaffRow,
    weeks: &BTreeMap<String, WorkWeek>,
    entries: &[(VacationEntry, Option<u32>)],
    calendar: &HolidayCalendar,
    year: i32,
    today: NaiveDate,
    entitlement: impl FnOnce(&str) -> Result<(Option<f64>, Option<f64>), String>,
    issues: &mut Vec<VacationIssue>,
) -> Result<EmployeeVacation, String> {
    let StaffRow {
        id,
        name,
        active,
        contract_type,
    } = staff;
    let first = NaiveDate::from_ymd_opt(year, 1, 1).ok_or("Ungültiges Jahr")?;
    let last = NaiveDate::from_ymd_opt(year, 12, 31).ok_or("Ungültiges Jahr")?;
    let week = weeks.get(&id).copied().unwrap_or(WorkWeek::UNSET);
    let mut views = Vec::new();
    let mut calculated: Vec<(VacationEntry, VacationCalculation)> = Vec::new();
    for (entry, stored) in entries.iter().filter(|(e, _)| e.employee_id == id) {
        match calculate(entry.start, entry.end, week, calendar) {
            Ok(calculation) => {
                views.push(EntryView {
                    entry: entry.clone(),
                    counted: Some(calculation.counted),
                    stored_counted: *stored,
                    days: calculation.days.clone(),
                    error: None,
                });
                if entry.is_active() && stored.is_some() && *stored != Some(calculation.counted) {
                    issues.push(VacationIssue {
                        employee_id: id.clone(),
                        message: format!(
                            "{name}: Urlaub {}–{} wurde mit {} Tagen gespeichert, nach den aktuellen Arbeitstagen/Feiertagen sind es {}.",
                            entry.start.format("%d.%m."),
                            entry.end.format("%d.%m.%Y"),
                            stored.unwrap_or(0),
                            calculation.counted
                        ),
                    });
                }
                calculated.push((entry.clone(), calculation));
            }
            Err(error) => {
                views.push(EntryView {
                    entry: entry.clone(),
                    counted: None,
                    stored_counted: *stored,
                    days: Vec::new(),
                    error: Some(error.clone()),
                });
                if entry.is_active() {
                    issues.push(VacationIssue {
                        employee_id: id.clone(),
                        message: format!("{name}: {error}"),
                    });
                }
            }
        }
    }
    // Nur Einträge, die das Jahr berühren, in der Jahresansicht.
    views.retain(|v| v.entry.start <= last && v.entry.end >= first);
    let (entitlement, carry) = entitlement(&id)?;
    Ok(EmployeeVacation {
        employee_id: id,
        name,
        active,
        contract_type,
        work_week: week.0,
        work_week_label: week.label(),
        work_week_set: week.is_set(),
        balance: balance(year, entitlement, carry, today, &calculated),
        entries: views,
        missing: if active {
            let mut missing = Vec::new();
            if !week.is_set() {
                missing.push("workWeek".to_string());
            }
            if entitlement.is_none() {
                missing.push("entitlement".to_string());
            }
            if carry.is_none() {
                missing.push("carryOver".to_string());
            }
            missing
        } else {
            Vec::new()
        },
    })
}

/// Name eines Mitarbeiters aus der Übersicht (leer, wenn unbekannt).
fn name_of(employees: &[EmployeeVacation], employee_id: &str) -> String {
    employees
        .iter()
        .find(|e| e.employee_id == employee_id)
        .map(|e| e.name.clone())
        .unwrap_or_default()
}

/// Hinweise auf sich überschneidende Urlaubseinträge.
pub(crate) fn add_overlap_issues(
    employees: &[EmployeeVacation],
    plain: &[VacationEntry],
    issues: &mut Vec<VacationIssue>,
) {
    for (a, b) in overlapping_pairs(plain) {
        if let (Some(x), Some(y)) = (
            plain.iter().find(|e| e.id == a),
            plain.iter().find(|e| e.id == b),
        ) {
            issues.push(VacationIssue {
                employee_id: x.employee_id.clone(),
                message: format!(
                    "{}: Urlaubseinträge {}–{} und {}–{} überschneiden sich.",
                    name_of(employees, &x.employee_id),
                    x.start.format("%d.%m."),
                    x.end.format("%d.%m.%Y"),
                    y.start.format("%d.%m."),
                    y.end.format("%d.%m.%Y")
                ),
            });
        }
    }
}

/// Dienst oder Abwesenheit innerhalb eines genehmigten Urlaubs.
pub(crate) fn conflict_issue(
    employees: &[EmployeeVacation],
    entry: &VacationEntry,
    conflict: &str,
) -> VacationIssue {
    VacationIssue {
        employee_id: entry.employee_id.clone(),
        message: format!(
            "{}: im genehmigten Urlaub ({}–{}) – {conflict}",
            name_of(employees, &entry.employee_id),
            entry.start.format("%d.%m."),
            entry.end.format("%d.%m.%Y")
        ),
    }
}

/// Tage genehmigter Einträge im Zeitraum; ohne Arbeitstage keine Tage.
pub(crate) fn approved_days_of(
    entries: Vec<(VacationEntry, Option<u32>)>,
    weeks: &BTreeMap<String, WorkWeek>,
    calendar: &HolidayCalendar,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<ApprovedDay> {
    let mut result = Vec::new();
    for (entry, _) in entries {
        if entry.status != VacationStatus::Approved || entry.end < from || entry.start > to {
            continue;
        }
        let week = weeks
            .get(&entry.employee_id)
            .copied()
            .unwrap_or(WorkWeek::UNSET);
        let Ok(calculation) = calculate(entry.start, entry.end, week, calendar) else {
            continue;
        };
        for day in calculation
            .days
            .into_iter()
            .filter(|d| d.date >= from && d.date <= to)
        {
            result.push(ApprovedDay {
                employee_id: entry.employee_id.clone(),
                date: day.date,
                counted: day.counted,
            });
        }
    }
    result
}

/// Einzeltage vorgemerkten Urlaubs im Zeitraum.
pub(crate) fn planned_days_of(
    entries: Vec<(VacationEntry, Option<u32>)>,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<(String, NaiveDate)> {
    let mut result = Vec::new();
    for (entry, _) in entries {
        if entry.status != VacationStatus::Planned || entry.end < from || entry.start > to {
            continue;
        }
        let mut date = entry.start.max(from);
        while date <= entry.end.min(to) {
            result.push((entry.employee_id.clone(), date));
            date += chrono::Duration::days(1);
        }
    }
    result
}
