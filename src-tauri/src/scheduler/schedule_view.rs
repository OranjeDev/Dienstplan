//! Positionsbasierte Monatsansicht des produktiven Dienstplans
//! (Phase 6, Schritt 7).
//!
//! Stellt alle Daten eines Monats in **einem** Paket bereit: Kalendertage,
//! Zellen je Mitarbeiter und Tag (Position mit Farbe, Altdienst, Abwesenheit),
//! Wunschfrei-Markierungen, Besetzung je Position und Soll/Ist je Mitarbeiter.
//!
//! Keine eigene Berechnung von Besetzung oder Stunden: beides stammt aus der
//! bestehenden positionsbasierten Validierung (`validate_positions`), die hier
//! ausschließlich über die produktiven Dienste (ohne Entwurf) läuft. Damit
//! gelten dieselben Regeln wie überall: Bedarf nur an Arbeitstagen aktiver
//! Positionen, Altdienste ohne Position zählen nicht, einheitliches Monatsziel
//! 176 h je aktivem Mitarbeiter, Urlaub/Krank mit 8 h.

use super::calendar::MonthContext;
use super::catalog::{is_valid_color, PlanningCatalog};
use super::distribution::build_distribution;
use super::free_days::FreeDays;
use super::model::WishPriority;
use super::planning_settings::FreeDaysRange;
use super::position_balance::HOURS_PER_DUTY;
use super::position_validate::{validate_positions, PositionEntryKind, PositionPlanningInput};
use super::targets::{round2, DutyTargetRange};
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayKind {
    Weekday,
    Saturday,
    Sunday,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewDay {
    pub date: NaiveDate,
    pub day: u32,
    /// „Mo“ … „So“
    pub weekday: String,
    pub kind: DayKind,
    /// Name des gesetzlichen Feiertags – unabhängig von Wochentag und Dienst.
    /// Ein Feiertag am Samstag oder Sonntag bleibt als Feiertag erkennbar.
    pub holiday: Option<String>,
    /// Bank-/Versicherungsfeiertag (Name); `kind` bleibt der echte Wochentag.
    #[serde(default)]
    pub bank_holiday: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CellKind {
    /// Dienst mit Positionszuordnung.
    Position,
    /// Arbeitsdienst ohne Position (Altdienst, E9).
    Legacy,
    Free,
    Vacation,
    /// Tag einer genehmigten Urlaubsspanne ohne Abzug und Gutschrift.
    VacationUncredited,
    Sick,
    /// Unbekannter Eintragstyp.
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewCell {
    pub employee_id: String,
    pub date: NaiveDate,
    pub kind: CellKind,
    /// Positionskürzel bzw. Eintragstyp (historische Angabe hat Vorrang).
    pub label: String,
    /// Positionsfarbe, sonst Schichtfarbe; `None` = neutraler Fallback.
    pub color: Option<String>,
    pub position_id: Option<String>,
    pub shift_name: Option<String>,
    pub start_min: Option<i64>,
    pub duration_min: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewWish {
    pub employee_id: String,
    pub date: NaiveDate,
    pub priority: WishPriority,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCoverage {
    pub date: NaiveDate,
    pub required: u32,
    pub assigned: u32,
}

/// Besetzung einer Position im Monat (nur Tage mit Bedarf oder Besetzung).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionCoverageRow {
    pub position_id: String,
    pub code: String,
    pub shift_name: String,
    pub color: Option<String>,
    /// Position und Schicht aktiv (aktueller Bedarf).
    pub active: bool,
    pub days: Vec<DayCoverage>,
    pub required: u32,
    pub assigned: u32,
    pub open: u32,
    pub over: u32,
}

/// Tagessumme über alle Positionen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub date: NaiveDate,
    pub required: u32,
    /// Besetzte Pflichtplätze (Überbesetzung zählt nicht doppelt).
    pub filled: u32,
    pub open: u32,
    pub over: u32,
}

/// Soll/Ist je Mitarbeiter im Monat (aus der bestehenden Sollberechnung).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeHours {
    pub employee_id: String,
    pub monthly_target_h: f64,
    pub absence_credit_h: f64,
    /// Stunden aus Arbeitsdiensten im Monat (tatsächliche Dauer).
    pub worked_h: f64,
    /// Gearbeitet + Gutschrift.
    pub total_h: f64,
    /// Gesamt − Soll (negativ = verbleibend, positiv = überschritten).
    pub difference_h: f64,
    pub legacy_entries: u32,
    /// Unterdeckung / Soll erreicht / Überschreitung / kein Planungsziel.
    pub target_status: String,
    /// Dienste im Monat und Lage gegenüber dem Dienst-Zielbereich (Spezifikation 25).
    pub duties: u32,
    pub duty_target: Option<DutyTargetRange>,
    pub duty_deviation: i32,
    pub duty_status: String,
    /// Weiche Mindeststunden (Einstellung, Standard 173 h); 0 für inaktive.
    pub min_total_h: f64,
    /// Fehlstunden bis zu den Mindeststunden (0 = erreicht).
    pub min_shortfall_h: f64,
    /// Ursache der Fehlstunden; leer ohne Fehlstunden.
    pub min_shortfall_reason: String,
    /// Freie Tage im Monat (Urlaub/Krank zählen nicht als frei).
    pub free_days: FreeDays,
    pub free_days_per_week: f64,
    pub free_days_status: String,
}

/// Sonntags- und Feiertagsdienste je Mitarbeiter: Monat, Vormonate und
/// fairer Anteil (monatsübergreifend korrigiert).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FairnessRow {
    pub employee_id: String,
    pub sundays: u32,
    pub sundays_expected: Option<f64>,
    pub sundays_history: Option<u32>,
    pub sundays_carry: f64,
    pub holidays: u32,
    pub holidays_expected: Option<f64>,
    pub holidays_history: Option<u32>,
    pub holidays_carry: f64,
    pub months_history: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthView {
    pub year: i32,
    pub month: u32,
    pub days: Vec<ViewDay>,
    pub cells: Vec<ViewCell>,
    pub wishes: Vec<ViewWish>,
    pub positions: Vec<PositionCoverageRow>,
    pub day_totals: Vec<DayTotal>,
    pub hours: Vec<EmployeeHours>,
    /// Vorgemerkter (noch nicht genehmigter) Urlaub – nur Anzeige, keine
    /// feste Abwesenheit und ohne Wirkung auf die Planung.
    pub planned_vacation: Vec<ViewPlanned>,
    /// Zielbereich freie Tage je Woche (Einstellung).
    pub free_days_range: FreeDaysRange,
    pub fairness: Vec<FairnessRow>,
    /// Hinweise zur Sonntags-/Feiertagsfairness: fehlende Historie oder Einstellung.
    pub fairness_notes: Vec<String>,
    /// Widersprüche zwischen den Planungseinstellungen in diesem Monat.
    pub rule_conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewPlanned {
    pub employee_id: String,
    pub date: NaiveDate,
}

const WEEKDAY_SHORT: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

/// Kalendertage des Monats mit Wochentag und Farbkategorie.
pub fn month_days(context: &MonthContext) -> Vec<ViewDay> {
    context
        .month_dates()
        .into_iter()
        .map(|date| ViewDay {
            date,
            day: date.day(),
            weekday: WEEKDAY_SHORT[date.weekday().num_days_from_monday() as usize].to_string(),
            kind: match date.weekday() {
                Weekday::Sat => DayKind::Saturday,
                Weekday::Sun => DayKind::Sunday,
                _ => DayKind::Weekday,
            },
            holiday: None,
            bank_holiday: None,
        })
        .collect()
}

/// Wirksame Farbe einer Position (Positionsfarbe → Schichtfarbe → keine).
pub fn position_color(catalog: &PlanningCatalog, position_id: &str) -> Option<String> {
    let position = catalog.position(position_id)?;
    let own = position
        .color
        .as_deref()
        .filter(|color| is_valid_color(color));
    let shift = catalog
        .shift_of(position)
        .map(|shift| shift.color.as_str())
        .filter(|color| is_valid_color(color));
    own.or(shift).map(str::to_lowercase)
}

/// Baut die Monatsansicht aus den produktiven Daten (keine Entwurfsdienste).
pub fn month_view(input: &PositionPlanningInput) -> Result<MonthView, String> {
    let context = MonthContext::new(input.year, input.month)?;
    let catalog = &input.catalog;

    // Besetzung und Stunden aus der bestehenden Validierung (ohne Entwurf).
    let report = validate_positions(input, &[])?;

    let mut cells = Vec::new();
    for entry in &input.fixed {
        if !context.contains(entry.date) {
            continue;
        }
        let cell = |kind: CellKind, label: &str| ViewCell {
            employee_id: entry.employee_id.clone(),
            date: entry.date,
            kind,
            label: label.to_string(),
            color: None,
            position_id: None,
            shift_name: None,
            start_min: None,
            duration_min: None,
        };
        cells.push(match &entry.kind {
            PositionEntryKind::Work {
                position_id,
                code,
                start_min,
                duration_min,
                ..
            } => {
                let position = position_id.as_deref().and_then(|id| catalog.position(id));
                ViewCell {
                    kind: if position_id.is_some() {
                        CellKind::Position
                    } else {
                        CellKind::Legacy
                    },
                    color: position_id
                        .as_deref()
                        .and_then(|id| position_color(catalog, id)),
                    position_id: position_id.clone(),
                    shift_name: position
                        .and_then(|p| catalog.shift_of(p))
                        .map(|shift| shift.name.clone()),
                    start_min: Some(*start_min),
                    duration_min: Some(*duration_min),
                    ..cell(CellKind::Position, code)
                }
            }
            PositionEntryKind::Free => cell(CellKind::Free, "Frei"),
            PositionEntryKind::Vacation => cell(CellKind::Vacation, "Urlaub"),
            PositionEntryKind::VacationUncredited => cell(CellKind::VacationUncredited, "Urlaub"),
            PositionEntryKind::Sick => cell(CellKind::Sick, "Krank"),
            PositionEntryKind::Unknown { label } => cell(CellKind::Other, label),
        });
    }

    // Besetzung je Position (Zeilen in Katalogreihenfolge).
    let mut rows: Vec<PositionCoverageRow> = Vec::new();
    for position in catalog.ordered_positions() {
        let days: Vec<DayCoverage> = report
            .coverage
            .iter()
            .filter(|item| item.position_id == position.id)
            .map(|item| DayCoverage {
                date: item.date,
                required: item.required,
                assigned: item.assigned,
            })
            .collect();
        let active = catalog.is_plannable(position);
        if !active && days.is_empty() {
            continue;
        }
        let required: u32 = days.iter().map(|day| day.required).sum();
        let assigned: u32 = days.iter().map(|day| day.assigned).sum();
        let open: u32 = days
            .iter()
            .map(|day| day.required.saturating_sub(day.assigned))
            .sum();
        let over: u32 = days
            .iter()
            .map(|day| day.assigned.saturating_sub(day.required))
            .sum();
        rows.push(PositionCoverageRow {
            position_id: position.id.clone(),
            code: position.code.clone(),
            shift_name: catalog
                .shift_of(position)
                .map(|shift| shift.name.clone())
                .unwrap_or_default(),
            color: position_color(catalog, &position.id),
            active,
            days,
            required,
            assigned,
            open,
            over,
        });
    }

    let day_totals = context
        .month_dates()
        .into_iter()
        .map(|date| {
            // Nur aktive Positionen; Dienste auf inaktiven Positionen bleiben
            // in der Zeile ihrer Position sichtbar, zählen hier aber nicht.
            let items = report.coverage.iter().filter(|item| {
                item.date == date
                    && catalog
                        .position(&item.position_id)
                        .is_some_and(|p| catalog.is_plannable(p))
            });
            let (mut required, mut filled, mut over) = (0, 0, 0);
            for item in items {
                required += item.required;
                filled += item.assigned.min(item.required);
                over += item.assigned.saturating_sub(item.required);
            }
            DayTotal {
                date,
                required,
                filled,
                open: required - filled,
                over,
            }
        })
        .collect();

    let hours = report
        .employees
        .iter()
        .map(|stats| EmployeeHours {
            employee_id: stats.employee_id.clone(),
            monthly_target_h: stats.target.monthly_target_h,
            absence_credit_h: stats.target.absence_credit_h,
            worked_h: stats.target.fixed_work_h,
            total_h: stats.total_hours,
            difference_h: stats.deviation_hours,
            legacy_entries: stats.legacy_entries,
            target_status: stats.target_status.clone(),
            duties: stats.duties,
            duty_target: stats.duty_target,
            duty_deviation: stats.duty_deviation,
            duty_status: stats.duty_status.clone(),
            min_total_h: stats.min_total_h,
            min_shortfall_h: stats.min_shortfall_h,
            min_shortfall_reason: stats.min_shortfall_reason.clone(),
            free_days: stats.free_days,
            free_days_per_week: stats.free_days_per_week,
            free_days_status: stats.free_days_status.clone(),
        })
        .collect();

    // Sonntage/Feiertage aus derselben Verteilungsrechnung wie die Übersicht.
    let distribution = build_distribution(input, &[], &report)?;
    let fairness = distribution
        .employees
        .iter()
        .filter(|row| row.active)
        .map(|row| FairnessRow {
            employee_id: row.employee_id.clone(),
            sundays: row.sundays,
            sundays_expected: row.sundays_expected.map(round2),
            sundays_history: row.sundays_history,
            sundays_carry: row.sundays_carry,
            holidays: row.holidays,
            holidays_expected: row.holidays_expected.map(round2),
            holidays_history: row.holidays_history,
            holidays_carry: row.holidays_carry,
            months_history: row.months_history,
        })
        .collect();
    let month_has_holiday = input
        .holidays
        .iter()
        .any(|holiday| context.contains(holiday.date));

    let wishes = input
        .wishes
        .iter()
        .filter(|wish| context.contains(wish.date))
        .map(|wish| ViewWish {
            employee_id: wish.employee_id.clone(),
            date: wish.date,
            priority: wish.priority,
        })
        .collect();

    Ok(MonthView {
        free_days_range: input.settings.free_days_per_week,
        fairness,
        fairness_notes: input.history.notes(month_has_holiday),
        rule_conflicts: input.settings.rule_conflicts(
            input.month,
            context.days_in_month as u32,
            HOURS_PER_DUTY,
        ),
        year: input.year,
        month: input.month,
        days: {
            let mut days = month_days(&context);
            for day in &mut days {
                day.holiday = input
                    .holidays
                    .iter()
                    .find(|holiday| holiday.date == day.date)
                    .map(|holiday| holiday.name.clone());
                day.bank_holiday = input
                    .bank_holidays
                    .iter()
                    .find(|bank| bank.date == day.date)
                    .map(|bank| bank.name.clone());
            }
            days
        },
        cells,
        wishes,
        positions: rows,
        day_totals,
        hours,
        planned_vacation: Vec::new(),
    })
}
