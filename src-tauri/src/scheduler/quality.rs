//! Qualitäts- und Belastungsanalyse eines fertigen Plans
//! (Phase 7 / Schritt 2). Reine Auswertung – ändert niemals Dienste.
//!
//! Baut ausschließlich auf vorhandenen Bausteinen auf, es gibt keine zweite
//! Prüf- oder Fairnesslogik:
//!
//! - Regelverletzungen, Warnungen, offene Positionen, Stunden und Monatsziel
//!   stammen aus der unabhängigen Validierung (`position_validate`).
//! - Ist-Werte, faire Anteile, Vergleichsgruppen und Streuung stammen aus der
//!   Verteilungsübersicht (`distribution`, Fair-Share aus `position_balance`).
//! - Dienstfolgen stammen aus der Ereignisbestimmung von `position_balance`
//!   (dieselbe wie in der Bewertung des Generators); Nachtblöcke und
//!   Erholungstage zählen wie in `sequence_rules`.
//!
//! Strikte Trennung der Klassen:
//!
//! | Klasse | Bedeutung |
//! |---|---|
//! | Regelverletzung | harter Fehler der Validierung (Plan ungültig) |
//! | Ergonomische Auffälligkeit | zulässig, aber stark belastend (weiches Ziel) |
//! | Weniger günstige Dienstfolge | zulässig, nur zusammengezählt (weiches Ziel) |
//! | Abweichung | Abstand zum fairen Anteil – kein Fehler |
//! | Hinweis | Erklärung, z. B. fehlende Vergleichbarkeit |

use super::distribution::{
    analyze_distribution, DistributionReport, EmployeeDistribution, Timelines,
};
use super::model::Severity;
use super::position_balance::{
    sequence_event_list, SequenceEvent, SequenceEventKind, SequenceEvents,
};
use super::position_validate::{PositionAssignment, PositionPlanReport, PositionPlanningInput};
use super::validate::PlanStatus;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Bis zu dieser Abweichung vom fairen Anteil (in Diensten) gilt ein Wert als
/// ausgewogen, bis zur zweiten Grenze als leicht ungleich, darüber als deutlich.
pub const LEVEL_SLIGHT: f64 = 1.0;
pub const LEVEL_CLEAR: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QualityLevel {
    Balanced,
    Slight,
    Clear,
}

/// Einordnung einer Abweichung in Diensten (Betrag).
pub fn level_of(deviation: f64) -> QualityLevel {
    let amount = deviation.abs();
    if amount <= LEVEL_SLIGHT + 1e-9 {
        QualityLevel::Balanced
    } else if amount <= LEVEL_CLEAR + 1e-9 {
        QualityLevel::Slight
    } else {
        QualityLevel::Clear
    }
}

fn worse(a: Option<QualityLevel>, b: Option<QualityLevel>) -> Option<QualityLevel> {
    let rank = |level: Option<QualityLevel>| match level {
        None => 0,
        Some(QualityLevel::Balanced) => 1,
        Some(QualityLevel::Slight) => 2,
        Some(QualityLevel::Clear) => 3,
    };
    if rank(b) > rank(a) {
        b
    } else {
        a
    }
}

/// Ist-Wert, fairer Anteil und Abweichung (nur für vergleichbare Mitarbeiter).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deviation {
    pub actual: f64,
    pub expected: f64,
    pub deviation: f64,
    pub level: QualityLevel,
}

fn deviation(actual: f64, expected: Option<f64>) -> Option<Deviation> {
    expected.map(|expected| Deviation {
        actual,
        expected,
        deviation: actual - expected,
        level: level_of(actual - expected),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoursQuality {
    pub worked_h: f64,
    /// Gutschrift für Urlaub und Krankheit (8 h je Tag, Frei 0 h).
    pub credit_h: f64,
    pub total_h: f64,
    /// Monatsziel; 0 bei inaktiven Mitarbeitern (kein Planungsziel).
    pub target_h: f64,
    pub difference_h: f64,
    /// „Unterdeckung“, „Soll erreicht“, „Überschreitung“, „kein Planungsziel“
    /// (aus der Validierung).
    pub status: String,
    /// Abstand zum Teammittel in Diensten; nur in der Stundengruppe.
    pub team_deviation: Option<Deviation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionQuality {
    pub code: String,
    pub count: u32,
    /// Ausdrückliche Berechtigung vorhanden.
    pub permitted: bool,
    /// Nur für berechtigte Positionen.
    pub deviation: Option<Deviation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceEntry {
    pub date: NaiveDate,
    pub kind: SequenceEventKind,
    /// Ergonomische Auffälligkeit (sonst: zulässige, weniger günstige Folge).
    pub notable: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeQuality {
    pub employee_id: String,
    pub name: String,
    pub active: bool,
    pub plannable: bool,
    pub hours: HoursQuality,
    pub nights: Option<Deviation>,
    pub saturdays: Option<Deviation>,
    pub sundays: Option<Deviation>,
    /// Feiertagsdienste – eigene Kategorie neben Sonntag; `None` außerhalb der
    /// Vergleichsgruppe oder ohne Feiertag im Monat.
    #[serde(default)]
    pub holidays: Option<Deviation>,
    pub positions: Vec<PositionQuality>,
    /// Schlechteste Einordnung über alle vergleichbaren Positionen.
    pub positions_level: Option<QualityLevel>,
    pub events: SequenceEvents,
    pub sequence: Vec<SequenceEntry>,
}

/// Erholung nach einem Nachtblock (Regel: mindestens N freie Kalendertage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Recovery {
    /// Weniger freie Tage als vorgeschrieben – Regelverletzung (siehe Fehler).
    Violation,
    /// Genau die vorgeschriebenen freien Tage, danach sofort wieder Dienst.
    Minimum,
    /// Mehr als die vorgeschriebenen Tage oder kein weiterer Dienst im Fenster.
    Comfortable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightBlock {
    pub employee_id: String,
    pub name: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub length: u32,
    /// Freie Kalendertage nach der letzten Nacht (bis zum nächsten Dienst).
    pub free_days_after: u32,
    pub followed_by_duty: bool,
    pub required_free_days: u32,
    pub recovery: Recovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FindingClass {
    Violation,
    Notable,
    Deviation,
    Notice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub class: FindingClass,
    pub employee_id: Option<String>,
    pub employee_name: Option<String>,
    pub date: Option<NaiveDate>,
    /// „hours“, „nights“, „saturdays“, „sundays“, „positions“ bei Abweichungen.
    pub dimension: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DimensionQuality {
    /// „hours“, „nights“, „saturdays“, „sundays“, „holidays“, „positions“
    pub key: String,
    /// Größe der Vergleichsgruppe (bei Positionen: Summe der Positionspools).
    pub members: u32,
    /// Typische Abweichung vom fairen Anteil in Diensten (Wurzel der
    /// vorhandenen mittleren quadratischen Abweichung).
    pub rms_deviation: f64,
    pub level: QualityLevel,
    /// Mitarbeiter mit deutlicher Abweichung in diesem Bereich.
    pub flagged: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamQuality {
    pub status: PlanStatus,
    /// Echte Regelverletzungen (harte Fehler der Validierung).
    pub violations: u32,
    pub warnings: u32,
    pub open_positions: u32,
    /// Ergonomische Auffälligkeiten (weich).
    pub notable: u32,
    /// Zulässige, aber weniger günstige Dienstfolgen (weich).
    pub unfavourable: u32,
    pub flagged_employees: u32,
    pub dimensions: Vec<DimensionQuality>,
    /// Gesetzliche Feiertage im Planungsmonat (leer ohne Bundesland).
    #[serde(default)]
    pub holidays_in_month: Vec<HolidayInfo>,
}

/// Gesetzlicher Feiertag im Planungsmonat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HolidayInfo {
    pub date: NaiveDate,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityReport {
    pub team: TeamQuality,
    pub employees: Vec<EmployeeQuality>,
    pub night_blocks: Vec<NightBlock>,
    pub findings: Vec<Finding>,
    pub notes: Vec<String>,
}

fn fmt_date(date: NaiveDate) -> String {
    date.format("%d.%m.").to_string()
}

fn num(value: f64) -> String {
    format!("{value:.1}").replace('.', ",")
}

fn signed(value: f64) -> String {
    format!("{value:+.1}").replace('.', ",")
}

fn event_message(kind: SequenceEventKind, date: NaiveDate) -> String {
    let next = date + chrono::Duration::days(1);
    match kind {
        SequenceEventKind::ShiftChange => {
            format!("Schichtwechsel {} → {}", fmt_date(date), fmt_date(next))
        }
        SequenceEventKind::NightDayChange => {
            format!(
                "Wechsel Nacht ↔ Tag {} → {}",
                fmt_date(date),
                fmt_date(next)
            )
        }
        SequenceEventKind::PositionChange => {
            format!("Positionswechsel {} → {}", fmt_date(date), fmt_date(next))
        }
        SequenceEventKind::BackwardRotation => format!(
            "Rückwärtsrotation (früherer Beginn) {} → {}",
            fmt_date(date),
            fmt_date(next)
        ),
        SequenceEventKind::SingleNight => format!("Einzelne Nacht am {}", fmt_date(date)),
        SequenceEventKind::ThirdNight => format!("Dritte Nacht in Folge am {}", fmt_date(date)),
        SequenceEventKind::IsolatedWork => {
            format!(
                "Einzelner Arbeitstag zwischen freien Tagen am {}",
                fmt_date(date)
            )
        }
        SequenceEventKind::IsolatedFree => {
            format!(
                "Einzelner freier Tag zwischen Diensten am {}",
                fmt_date(date)
            )
        }
        SequenceEventKind::SixthDay => {
            format!("Sechster Arbeitstag in Folge am {}", fmt_date(date))
        }
        SequenceEventKind::SplitWeekend => format!(
            "Nur ein Wochenendtag gearbeitet (Wochenende ab {})",
            fmt_date(date)
        ),
    }
}

fn kind_label(kind: SequenceEventKind) -> &'static str {
    match kind {
        SequenceEventKind::SingleNight => "einzelne Nächte",
        SequenceEventKind::ThirdNight => "dritte Nächte in Folge",
        SequenceEventKind::SixthDay => "sechste Arbeitstage in Folge",
        SequenceEventKind::NightDayChange => "Wechsel Nacht ↔ Tag",
        SequenceEventKind::ShiftChange => "Schichtwechsel",
        SequenceEventKind::PositionChange => "Positionswechsel",
        SequenceEventKind::BackwardRotation => "Rückwärtsrotationen",
        SequenceEventKind::IsolatedWork => "einzelne Arbeitstage",
        SequenceEventKind::IsolatedFree => "einzelne freie Tage",
        SequenceEventKind::SplitWeekend => "getrennte Wochenenden",
    }
}

fn employee_quality(
    row: &EmployeeDistribution,
    report: &PositionPlanReport,
    distribution: &DistributionReport,
    sequence: Vec<SequenceEntry>,
) -> EmployeeQuality {
    let stats = report
        .employees
        .iter()
        .find(|stats| stats.employee_id == row.employee_id);
    let (worked_h, credit_h, target_h, status) =
        stats.map_or((0.0, 0.0, 0.0, String::new()), |s| {
            (
                s.target.fixed_work_h + s.draft_hours,
                s.target.absence_credit_h,
                s.target.monthly_target_h,
                s.target_status.clone(),
            )
        });
    let hours_mean = distribution.summary.hours.mean;
    let positions: Vec<PositionQuality> = row
        .positions
        .iter()
        .map(|position| PositionQuality {
            code: position.code.clone(),
            count: position.count,
            permitted: position.permitted,
            deviation: deviation(position.count as f64, position.expected),
        })
        .collect();
    let positions_level = positions
        .iter()
        .fold(None, |level, p| worse(level, p.deviation.map(|d| d.level)));
    EmployeeQuality {
        employee_id: row.employee_id.clone(),
        name: row.name.clone(),
        active: row.active,
        plannable: row.plannable,
        hours: HoursQuality {
            worked_h,
            credit_h,
            total_h: row.total_hours,
            target_h,
            difference_h: row.difference_h,
            status,
            team_deviation: row.in_hours_group.then(|| {
                let duties =
                    (row.total_hours - hours_mean) / super::position_balance::HOURS_PER_DUTY;
                Deviation {
                    actual: row.total_hours,
                    expected: hours_mean,
                    deviation: duties,
                    level: level_of(duties),
                }
            }),
        },
        nights: deviation(row.nights as f64, row.nights_expected),
        saturdays: deviation(row.saturdays as f64, row.saturdays_expected),
        sundays: deviation(row.sundays as f64, row.sundays_expected),
        holidays: deviation(row.holidays as f64, row.holidays_expected),
        positions,
        positions_level,
        events: row.events,
        sequence,
    }
}

/// Nachtblöcke eines Mitarbeiters, die den Planungsmonat berühren.
fn night_blocks(
    timelines: &Timelines,
    e: usize,
    id: &str,
    name: &str,
    required: u32,
) -> Vec<NightBlock> {
    let duties = &timelines.duties[e];
    let window = duties.len();
    let month = timelines.model.context.month_indices();
    let is_night = |i: usize| duties[i].as_ref().is_some_and(|d| d.night);
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < window {
        if !is_night(i) {
            i += 1;
            continue;
        }
        let start = i;
        while i < window && is_night(i) {
            i += 1;
        }
        let last = i - 1;
        // Blöcke, deren Erholungstage in den Monat reichen, gehören dazu.
        if last + 1 < month.start || start >= month.end {
            continue;
        }
        let mut free = 0u32;
        let mut index = last + 1;
        while index < window && duties[index].is_none() {
            free += 1;
            index += 1;
        }
        let followed_by_duty = index < window;
        let recovery = if followed_by_duty && free < required {
            Recovery::Violation
        } else if followed_by_duty && free == required {
            Recovery::Minimum
        } else {
            Recovery::Comfortable
        };
        blocks.push(NightBlock {
            employee_id: id.to_string(),
            name: name.to_string(),
            start: timelines.dates[start],
            end: timelines.dates[last],
            length: (last - start + 1) as u32,
            free_days_after: free,
            followed_by_duty,
            required_free_days: required,
            recovery,
        });
    }
    blocks
}

/// Verteilungsübersicht und Qualitätsanalyse eines Plans in einem Durchgang
/// (gemeinsame Zeitleisten, keine doppelte Berechnung). Nur lesend.
pub fn analyze_plan(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
    report: &PositionPlanReport,
) -> Result<(DistributionReport, QualityReport), String> {
    let (distribution, timelines) = analyze_distribution(input, assignments, report)?;
    let quality = build_quality(input, report, &distribution, &timelines);
    Ok((distribution, quality))
}

/// Qualitätsanalyse aus vorhandenen Ergebnissen (nur lesend).
fn build_quality(
    input: &PositionPlanningInput,
    report: &PositionPlanReport,
    distribution: &DistributionReport,
    timelines: &Timelines,
) -> QualityReport {
    let model = &timelines.model;
    let month = model.context.month_indices();
    let required = input.rules.free_days_after_night_block;
    let mut employees = Vec::new();
    let mut blocks = Vec::new();

    for row in &distribution.employees {
        let Some(e) = model.employees.iter().position(|x| x.id == row.employee_id) else {
            continue;
        };
        let list: Vec<SequenceEvent> = sequence_event_list(
            &timelines.duties[e],
            &timelines.absent[e],
            &timelines.dates,
            month.clone(),
        );
        let sequence: Vec<SequenceEntry> = list
            .iter()
            .map(|event| SequenceEntry {
                date: timelines.dates[event.index],
                kind: event.kind,
                notable: event.kind.is_notable(),
                message: event_message(event.kind, timelines.dates[event.index]),
            })
            .collect();
        blocks.extend(night_blocks(
            timelines,
            e,
            &row.employee_id,
            &row.name,
            required,
        ));
        employees.push(employee_quality(row, report, distribution, sequence));
    }
    employees.sort_by_key(|e| e.name.to_lowercase());
    blocks.sort_by_key(|b| (b.name.to_lowercase(), b.start));

    // Teamkennzahlen: Streuung aus den vorhandenen Kosten (Wurzel = typische
    // Abweichung in Diensten), Stufen aus derselben Einordnung.
    let summary = &distribution.summary;
    let flagged = |pick: &dyn Fn(&EmployeeQuality) -> Option<QualityLevel>| {
        employees
            .iter()
            .filter(|e| pick(e) == Some(QualityLevel::Clear))
            .count() as u32
    };
    let dimension = |key: &str, members: u32, cost: f64, flagged: u32| {
        let rms = cost.max(0.0).sqrt();
        DimensionQuality {
            key: key.to_string(),
            members,
            rms_deviation: rms,
            level: level_of(rms),
            flagged,
        }
    };
    let position_members: u32 = summary.positions.iter().map(|p| p.pool).sum();
    let mut dimensions = vec![
        dimension(
            "hours",
            summary.hours.members,
            summary.costs.hours,
            flagged(&|e| e.hours.team_deviation.map(|d| d.level)),
        ),
        dimension(
            "nights",
            summary.nights.members,
            summary.costs.nights,
            flagged(&|e| e.nights.map(|d| d.level)),
        ),
        dimension(
            "saturdays",
            summary.saturdays.members,
            summary.costs.saturdays,
            flagged(&|e| e.saturdays.map(|d| d.level)),
        ),
        dimension(
            "sundays",
            summary.sundays.members,
            summary.costs.sundays,
            flagged(&|e| e.sundays.map(|d| d.level)),
        ),
        dimension(
            "positions",
            position_members,
            summary.costs.positions,
            flagged(&|e| e.positions_level),
        ),
    ];
    // Feiertage sind eine eigene Kategorie (nicht in Sonntagen enthalten) und
    // erscheinen nur, wenn der Monat einen gesetzlichen Feiertag hat.
    if summary.holiday_count > 0 {
        dimensions.insert(
            4,
            dimension(
                "holidays",
                summary.holidays.members,
                summary.costs.holidays,
                flagged(&|e| e.holidays.map(|d| d.level)),
            ),
        );
    }

    let ev = &summary.events;
    let notable = ev.single_nights + ev.third_nights + ev.sixth_days + ev.night_day_changes;
    let unfavourable = ev.shift_changes
        + ev.position_changes
        + ev.backward_rotations
        + ev.isolated_work
        + ev.isolated_free
        + ev.split_weekends;
    let flagged_employees = employees
        .iter()
        .filter(|e| {
            [
                e.hours.team_deviation.map(|d| d.level),
                e.nights.map(|d| d.level),
                e.saturdays.map(|d| d.level),
                e.sundays.map(|d| d.level),
                e.holidays.map(|d| d.level),
                e.positions_level,
            ]
            .contains(&Some(QualityLevel::Clear))
        })
        .count() as u32;

    let findings = build_findings(report, &employees);
    let team = TeamQuality {
        status: report.status,
        violations: report.summary.errors,
        warnings: report.summary.warnings,
        open_positions: report.summary.open_slots,
        notable,
        unfavourable,
        flagged_employees,
        dimensions,
        holidays_in_month: input
            .holidays
            .iter()
            .filter(|h| model.context.contains(h.date))
            .map(|h| HolidayInfo {
                date: h.date,
                name: h.name.clone(),
            })
            .collect(),
    };
    QualityReport {
        team,
        employees,
        night_blocks: blocks,
        findings,
        notes: vec![
            "Regelverletzungen sind harte Fehler der unabhängigen Validierung. Ergonomische Auffälligkeiten, weniger günstige Dienstfolgen und Abweichungen vom fairen Anteil sind weiche Ziele und keine Fehler.".to_string(),
            format!(
                "Einordnung der Abweichung vom fairen Anteil: bis {} Dienst ausgewogen, bis {} leicht ungleich, darüber deutlich. Verglichen werden nur berechtigte und verfügbare Mitarbeiter.",
                LEVEL_SLIGHT as u32, LEVEL_CLEAR as u32
            ),
        ],
    }
}

fn build_findings(report: &PositionPlanReport, employees: &[EmployeeQuality]) -> Vec<Finding> {
    let name_of = |id: &str| {
        employees
            .iter()
            .find(|e| e.employee_id == id)
            .map(|e| e.name.clone())
    };
    let mut findings = Vec::new();

    // Echte Regelverletzungen: harte Fehler der Validierung.
    for conflict in report
        .conflicts
        .iter()
        .filter(|c| c.severity == Severity::Error)
    {
        findings.push(Finding {
            class: FindingClass::Violation,
            employee_id: conflict.employee_id.clone(),
            employee_name: conflict.employee_id.as_deref().and_then(name_of),
            date: conflict.date,
            dimension: None,
            message: conflict.message.clone(),
        });
    }

    // Ergonomische Auffälligkeiten: je Mitarbeiter und Art zusammengefasst.
    for employee in employees {
        let mut kinds: Vec<SequenceEventKind> = Vec::new();
        for entry in employee.sequence.iter().filter(|e| e.notable) {
            if !kinds.contains(&entry.kind) {
                kinds.push(entry.kind);
            }
        }
        for kind in kinds {
            let dates: Vec<NaiveDate> = employee
                .sequence
                .iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.date)
                .collect();
            let list: Vec<String> = dates.iter().take(4).map(|d| fmt_date(*d)).collect();
            findings.push(Finding {
                class: FindingClass::Notable,
                employee_id: Some(employee.employee_id.clone()),
                employee_name: Some(employee.name.clone()),
                date: dates.first().copied(),
                dimension: None,
                message: format!(
                    "{}: {}× {} ({}{})",
                    employee.name,
                    dates.len(),
                    kind_label(kind),
                    list.join(", "),
                    if dates.len() > list.len() {
                        ", …"
                    } else {
                        ""
                    }
                ),
            });
        }
    }

    // Deutliche Abweichungen vom fairen Anteil (kein Fehler).
    let mut deviations: Vec<(f64, Finding)> = Vec::new();
    let mut push =
        |employee: &EmployeeQuality, dimension: &str, label: &str, d: Deviation, unit: &str| {
            if d.level == QualityLevel::Clear {
                deviations.push((
                    d.deviation.abs(),
                    Finding {
                        class: FindingClass::Deviation,
                        employee_id: Some(employee.employee_id.clone()),
                        employee_name: Some(employee.name.clone()),
                        date: None,
                        dimension: Some(dimension.to_string()),
                        message: format!(
                            "{}: {} {} {unit}, fairer Anteil {} ({} Dienste)",
                            employee.name,
                            label,
                            num(d.actual),
                            num(d.expected),
                            signed(d.deviation)
                        ),
                    },
                ));
            }
        };
    for employee in employees {
        if let Some(d) = employee.hours.team_deviation {
            push(employee, "hours", "Stunden", d, "h");
        }
        if let Some(d) = employee.nights {
            push(employee, "nights", "Nachtdienste", d, "");
        }
        if let Some(d) = employee.saturdays {
            push(employee, "saturdays", "Samstagsdienste", d, "");
        }
        if let Some(d) = employee.sundays {
            push(employee, "sundays", "Sonntagsdienste", d, "");
        }
        if let Some(d) = employee.holidays {
            push(employee, "holidays", "Feiertagsdienste", d, "");
        }
        for position in &employee.positions {
            if let Some(d) = position.deviation {
                push(
                    employee,
                    "positions",
                    &format!("Position {}", position.code),
                    d,
                    "",
                );
            }
        }
    }
    deviations.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    findings.extend(deviations.into_iter().map(|(_, finding)| finding));

    // Hinweise: fehlende Vergleichbarkeit.
    for employee in employees {
        if employee.plannable && employee.hours.team_deviation.is_none() {
            findings.push(Finding {
                class: FindingClass::Notice,
                employee_id: Some(employee.employee_id.clone()),
                employee_name: Some(employee.name.clone()),
                date: None,
                dimension: None,
                message: format!(
                    "{}: keine Einsatzberechtigung – wird in den Verteilungen nicht verglichen.",
                    employee.name
                ),
            });
        }
    }
    findings
}
