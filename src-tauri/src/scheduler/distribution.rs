//! Verteilungsübersicht für den Prüfbericht (Phase 7 / Schritt 1).
//!
//! Wird **unabhängig vom Generator** aus dem fertigen Plan berechnet (fixierte
//! Dienste + Entwurf) und verwendet dieselben Vergleichsgruppen und
//! Erwartungswerte wie die Bewertung (`position_balance`). Sie zeigt, wie
//! ausgewogen die Verteilung ist – ohne Gleichverteilung vorzutäuschen: Wer in
//! einer Gruppe nicht vergleichbar ist (keine Berechtigung, nicht verfügbar),
//! wird dort ausdrücklich nicht mitgezählt.

use super::calendar::MonthContext;
use super::model::PlanEmployee;
use super::position_balance::PoolHistory;
use super::position_balance::{
    dimension_costs, sequence_events, Counts, DimensionCosts, Duty, PoolSpec, Pools, SequenceEvents,
};
use super::position_validate::{
    PositionAssignment, PositionEntryKind, PositionPlanReport, PositionPlanningInput,
};
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

/// Dienste eines Mitarbeiters an einer Position.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionCount {
    pub position_id: String,
    pub code: String,
    pub count: u32,
    /// Ausdrückliche Berechtigung vorhanden (nur dann vergleichbar).
    pub permitted: bool,
    /// Erwartete Dienste bei fairer Verteilung unter den Berechtigten
    /// (nach Verfügbarkeit); `None`, wenn nicht berechtigt.
    pub expected: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeDistribution {
    pub employee_id: String,
    pub name: String,
    pub active: bool,
    pub plannable: bool,
    /// Gesamtstunden inkl. Gutschrift und fixierter Dienste.
    pub total_hours: f64,
    /// Differenz zum Monatsziel (Gesamt − Ziel).
    pub difference_h: f64,
    pub shifts: u32,
    pub nights: u32,
    pub saturdays: u32,
    pub sundays: u32,
    /// Dienste an gesetzlichen Feiertagen – eigene Kategorie. Fällt ein
    /// Feiertag auf einen Sonntag, zählt derselbe Dienst unter `sundays` und
    /// `holidays`, aber nur einmal in `shifts` und in den Stunden.
    #[serde(default)]
    pub holidays: u32,
    /// Erwartete Nacht-/Samstags-/Sonntagsdienste bei fairer Verteilung unter
    /// den Vergleichbaren; `None`, wenn der Mitarbeiter nicht dazugehört.
    pub nights_expected: Option<f64>,
    pub saturdays_expected: Option<f64>,
    pub sundays_expected: Option<f64>,
    #[serde(default)]
    pub holidays_expected: Option<f64>,
    pub in_hours_group: bool,
    pub in_night_group: bool,
    pub in_saturday_group: bool,
    pub in_sunday_group: bool,
    #[serde(default)]
    pub in_holiday_group: bool,
    /// Sonntags-/Feiertagsdienste der Vormonate (übernommene Dienste im
    /// Rückblick); `None` ohne Rückblick.
    #[serde(default)]
    pub sundays_history: Option<u32>,
    #[serde(default)]
    pub holidays_history: Option<u32>,
    /// Monate des Rückblicks mit mindestens einem Arbeitsdienst.
    #[serde(default)]
    pub months_history: Option<u32>,
    /// Rückstand (positiv) bzw. Vorsprung (negativ) aus den Vormonaten, um den
    /// der erwartete Anteil dieses Monats verschoben ist.
    #[serde(default)]
    pub sundays_carry: f64,
    #[serde(default)]
    pub holidays_carry: f64,
    pub positions: Vec<PositionCount>,
    pub events: SequenceEvents,
}

/// Streuung einer Kennzahl innerhalb ihrer Vergleichsgruppe.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spread {
    /// Größe der Vergleichsgruppe.
    pub members: u32,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    /// Größte − kleinste Abweichung.
    pub range: f64,
    /// Summe der Werte über die Gruppe.
    pub total: f64,
}

fn spread(values: &[f64]) -> Spread {
    if values.is_empty() {
        return Spread::default();
    }
    let min = values.iter().cloned().fold(f64::MAX, f64::min);
    let max = values.iter().cloned().fold(f64::MIN, f64::max);
    let total: f64 = values.iter().sum();
    Spread {
        members: values.len() as u32,
        min,
        max,
        mean: total / values.len() as f64,
        range: max - min,
        total,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionSpread {
    pub position_id: String,
    pub code: String,
    /// Berechtigte, planbare Mitarbeiter.
    pub pool: u32,
    pub total: u32,
    pub min: u32,
    pub max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistributionSummary {
    pub hours: Spread,
    pub nights: Spread,
    pub saturdays: Spread,
    pub sundays: Spread,
    /// Feiertagsdienste (leer, wenn der Monat keinen Feiertag hat).
    #[serde(default)]
    pub holidays: Spread,
    /// Anzahl gesetzlicher Feiertage im Planungsmonat.
    #[serde(default)]
    pub holiday_count: u32,
    pub positions: Vec<PositionSpread>,
    /// Summe der Ereignisse über alle Mitarbeiter.
    pub events: SequenceEvents,
    /// Gewichtete Ergonomiekosten (Summe der Ereigniskosten).
    pub ergonomic_cost: f64,
    /// Rohkosten je Fairnessbereich (mittlere quadratische Abweichung in Diensten²).
    pub costs: DimensionCosts,
    /// Planbare Mitarbeiter insgesamt (Vergleichsgröße für die Gruppen).
    pub plannable_employees: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistributionReport {
    pub employees: Vec<EmployeeDistribution>,
    pub summary: DistributionSummary,
    /// Erklärungen, warum Unterschiede ggf. unvermeidbar sind.
    pub notes: Vec<String>,
}

/// Aufbereitete Planungsdaten (gleiche Indizes wie im Generator).
pub(crate) struct Model {
    pub context: MonthContext,
    /// Alle Mitarbeiter nach ID sortiert.
    pub employees: Vec<PlanEmployee>,
    /// Planbare Positionen in Katalogreihenfolge.
    pub position_ids: Vec<String>,
    pub position_codes: Vec<String>,
    pub position_shift: Vec<usize>,
    pub position_night: Vec<bool>,
    pub position_start: Vec<i64>,
    pub position_hours: Vec<f64>,
    /// Gutschrift (Urlaub/Krank) und fixierte Dienste ohne planbare Position.
    pub static_hours: Vec<f64>,
    pub demand: Vec<Vec<u32>>,
    /// Gesetzlicher Feiertag je Monatstag.
    pub holiday: Vec<bool>,
    /// Monatstage nach ihren Wochentagsregeln (Bankfeiertag = Sonntag).
    pub rule_dates: Vec<NaiveDate>,
    pub permitted: Vec<Vec<bool>>,
    pub unavailable: Vec<Vec<bool>>,
    pub shift_ids: Vec<String>,
    /// Sonntags-/Feiertagsdienste der Vormonate je Mitarbeiterindex.
    pub history: Option<PoolHistory>,
}

impl Model {
    pub(crate) fn new(input: &PositionPlanningInput) -> Result<Model, String> {
        let context = MonthContext::new(input.year, input.month)?;
        let catalog = &input.catalog;
        let mut employees = input.employees.clone();
        employees.sort_by(|a, b| a.id.cmp(&b.id));
        let dates = context.month_dates();

        let shift_ids: Vec<String> = catalog.shifts.iter().map(|s| s.id.clone()).collect();
        let plannable: Vec<_> = catalog
            .ordered_positions()
            .into_iter()
            .filter(|position| catalog.is_plannable(position))
            .filter(|position| catalog.shift_of(position).is_some())
            .collect();
        let mut model = Model {
            history: input
                .history
                .pool_history(employees.iter().map(|employee| employee.id.as_str())),
            position_ids: plannable.iter().map(|p| p.id.clone()).collect(),
            position_codes: plannable.iter().map(|p| p.code.clone()).collect(),
            position_shift: plannable
                .iter()
                .map(|p| {
                    shift_ids
                        .iter()
                        .position(|id| *id == p.shift_id)
                        .unwrap_or(0)
                })
                .collect(),
            position_night: plannable
                .iter()
                .map(|p| catalog.shift_of(p).is_some_and(|s| s.night_rules))
                .collect(),
            position_start: plannable
                .iter()
                .map(|p| catalog.shift_of(p).map_or(0, |s| s.start_min))
                .collect(),
            position_hours: plannable
                .iter()
                .map(|p| {
                    catalog
                        .shift_of(p)
                        .map_or(0.0, |s| s.duration_min() as f64 / 60.0)
                })
                .collect(),
            static_hours: vec![0.0; employees.len()],
            demand: plannable
                .iter()
                .map(|p| dates.iter().map(|d| input.demand_on(p, *d)).collect())
                .collect(),
            holiday: dates
                .iter()
                .map(|date| input.holidays.iter().any(|h| h.date == *date))
                .collect(),
            rule_dates: dates.iter().map(|date| input.rule_date(*date)).collect(),
            permitted: Vec::new(),
            unavailable: vec![vec![false; dates.len()]; employees.len()],
            shift_ids,
            employees,
            context,
        };
        model.permitted = model
            .employees
            .iter()
            .map(|employee| {
                model
                    .position_ids
                    .iter()
                    .map(|id| {
                        input.permissions.iter().any(|permission| {
                            permission.allowed
                                && permission.employee_id == employee.id
                                && permission.position_id == *id
                        })
                    })
                    .collect()
            })
            .collect();

        let index_of = |id: &str| {
            model
                .employees
                .iter()
                .position(|employee| employee.id == id)
        };
        let mut unavailable = model.unavailable.clone();
        let mut static_hours = vec![0.0; model.employees.len()];
        for entry in &input.fixed {
            let (Some(e), true) = (
                index_of(&entry.employee_id),
                model.context.contains(entry.date),
            ) else {
                continue;
            };
            match &entry.kind {
                PositionEntryKind::Work {
                    position_id,
                    duration_min,
                    ..
                } => {
                    let in_pool = position_id
                        .as_deref()
                        .is_some_and(|id| model.position_ids.iter().any(|p| p == id));
                    if !in_pool {
                        static_hours[e] += *duration_min as f64 / 60.0;
                    }
                }
                kind => {
                    unavailable[e][(entry.date - model.context.first).num_days() as usize] = true;
                    if kind.is_absence() {
                        static_hours[e] += input.rules.absence_credit_h;
                    }
                }
            }
        }
        model.static_hours = static_hours;
        for wish in &input.wishes {
            let (Some(e), true) = (
                index_of(&wish.employee_id),
                model.context.contains(wish.date),
            ) else {
                continue;
            };
            if wish.priority == super::model::WishPriority::Fest {
                let day = (wish.date - model.context.first).num_days() as usize;
                // Fest-Freiwunsch sperrt nur freie Tage (wie im Generator).
                let has_entry = input
                    .fixed
                    .iter()
                    .any(|entry| entry.employee_id == wish.employee_id && entry.date == wish.date);
                if !has_entry {
                    unavailable[e][day] = true;
                }
            }
        }
        model.unavailable = unavailable;
        Ok(model)
    }

    pub(crate) fn pools(&self) -> Pools {
        let plannable: Vec<bool> = self.employees.iter().map(|e| e.is_plannable()).collect();
        Pools::build(&PoolSpec {
            plannable: &plannable,
            permitted: &self.permitted,
            night_position: &self.position_night,
            position_hours: &self.position_hours,
            static_hours: &self.static_hours,
            holiday: &self.holiday,
            demand: &self.demand,
            dates: &self.rule_dates,
            unavailable: &self.unavailable,
            history: self.history.as_ref(),
        })
    }
}

/// Zeitleisten der Mitarbeiter im Ladefenster (fixierte Dienste + Entwurf):
/// Grundlage der Dienstfolgen-Auswertung. Wird von der Verteilungsübersicht und
/// der Qualitätsanalyse gemeinsam genutzt (eine Berechnung, keine zweite Logik).
pub(crate) struct Timelines {
    pub model: Model,
    pub dates: Vec<NaiveDate>,
    pub duties: Vec<Vec<Option<Duty>>>,
    pub absent: Vec<Vec<bool>>,
}

/// Verteilungsübersicht für einen Plan (fixierte Dienste + Entwurf).
#[cfg_attr(not(test), allow(dead_code))]
pub fn build_distribution(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
    report: &PositionPlanReport,
) -> Result<DistributionReport, String> {
    analyze_distribution(input, assignments, report).map(|(distribution, _)| distribution)
}

/// Wie `build_distribution`, liefert zusätzlich die Zeitleisten.
pub(crate) fn analyze_distribution(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
    report: &PositionPlanReport,
) -> Result<(DistributionReport, Timelines), String> {
    let model = Model::new(input)?;
    let context = model.context;
    let window = context.window_len();
    let dates: Vec<NaiveDate> = (0..window).map(|i| context.date_at(i)).collect();
    let n = model.employees.len();
    let positions = model.position_ids.len();
    let pools = model.pools();

    let index_of = |id: &str| model.employees.iter().position(|e| e.id == id);
    let position_index = |id: &str| {
        model
            .position_ids
            .iter()
            .position(|position| position == id)
    };

    // Dienstfolgen im Ladefenster und Zähler im Monat.
    let mut duties: Vec<Vec<Option<Duty>>> = vec![vec![None; window]; n];
    let mut absent: Vec<Vec<bool>> = vec![vec![false; window]; n];
    let mut counts: Vec<Counts> = (0..n)
        .map(|_| Counts {
            positions: vec![0; positions],
            ..Counts::default()
        })
        .collect();
    let mut shifts = vec![0u32; n];

    let mut count_duty = |e: usize, date: NaiveDate, night: bool, position: Option<usize>| {
        if !context.contains(date) {
            return;
        }
        shifts[e] += 1;
        if night {
            counts[e].nights += 1;
        }
        match model.rule_dates[(date - context.first).num_days() as usize].weekday() {
            Weekday::Sat => counts[e].saturdays += 1,
            Weekday::Sun => counts[e].sundays += 1,
            _ => {}
        }
        if model.holiday[(date - context.first).num_days() as usize] {
            counts[e].holidays += 1;
        }
        if let Some(p) = position {
            counts[e].positions[p] += 1;
        }
    };

    for entry in &input.fixed {
        let (Some(e), Some(i)) = (index_of(&entry.employee_id), context.index_of(entry.date))
        else {
            continue;
        };
        match &entry.kind {
            PositionEntryKind::Work {
                position_id,
                start_min,
                night_rules,
                ..
            } => {
                let position = position_id.as_deref().and_then(position_index);
                let shift = position_id
                    .as_deref()
                    .and_then(|id| input.catalog.position(id))
                    .and_then(|p| model.shift_ids.iter().position(|id| *id == p.shift_id));
                duties[e][i] = Some(Duty {
                    shift,
                    position,
                    start_min: *start_min,
                    night: *night_rules,
                });
                count_duty(e, entry.date, *night_rules, position);
            }
            kind => absent[e][i] = kind.is_absence(),
        }
    }
    for assignment in assignments {
        let (Some(e), Some(i), Some(p)) = (
            index_of(&assignment.employee_id),
            context.index_of(assignment.date),
            position_index(&assignment.position_id),
        ) else {
            continue;
        };
        duties[e][i] = Some(Duty {
            shift: Some(model.position_shift[p]),
            position: Some(p),
            start_min: model.position_start[p],
            night: model.position_night[p],
        });
        count_duty(e, assignment.date, model.position_night[p], Some(p));
    }

    // Stunden aus der unabhängigen Validierung.
    for stats in &report.employees {
        if let Some(e) = index_of(&stats.employee_id) {
            counts[e].total_h = stats.total_hours;
        }
    }

    let costs = dimension_costs(&pools, &counts);
    let events: Vec<SequenceEvents> = (0..n)
        .map(|e| sequence_events(&duties[e], &absent[e], &dates, context.month_indices()))
        .collect();

    // Erwartungswerte = faire Anteile (nur für Mitglieder der Vergleichsgruppe).
    let expected_of = |member: &[bool], fair: &[f64]| -> Vec<Option<f64>> {
        (0..n).map(|e| member[e].then_some(fair[e])).collect()
    };
    let night_expected = expected_of(&pools.night, &pools.fair_nights);
    let sat_expected = expected_of(&pools.saturday, &pools.fair_saturdays);
    let sun_expected = expected_of(&pools.sunday, &pools.fair_sundays);
    let holiday_expected = expected_of(&pools.holiday, &pools.fair_holidays);
    let position_expected: Vec<Vec<Option<f64>>> = (0..positions)
        .map(|p| {
            let mut result = vec![None; n];
            for &e in &pools.position_pool[p] {
                result[e] = Some(pools.fair_position[p][e]);
            }
            result
        })
        .collect();

    // Vormonate: (Sonntage, Feiertage, Monate mit Diensten); ohne Rückblick `None`.
    let history_of = |id: &str| -> Option<(u32, u32, u32)> {
        input.history.from?;
        Some(
            input
                .history
                .of(id)
                .map_or((0, 0, 0), |h| (h.sundays, h.holidays, h.months_worked)),
        )
    };
    // Zeilen (aktive Mitarbeiter und inaktive mit Einträgen – wie die Validierung).
    let mut rows = Vec::new();
    for stats in &report.employees {
        let Some(e) = index_of(&stats.employee_id) else {
            continue;
        };
        rows.push(EmployeeDistribution {
            employee_id: stats.employee_id.clone(),
            name: stats.name.clone(),
            active: model.employees[e].active,
            plannable: stats.plannable,
            total_hours: stats.total_hours,
            difference_h: stats.deviation_hours,
            shifts: shifts[e],
            nights: counts[e].nights,
            saturdays: counts[e].saturdays,
            sundays: counts[e].sundays,
            nights_expected: night_expected[e],
            saturdays_expected: sat_expected[e],
            sundays_expected: sun_expected[e],
            holidays: counts[e].holidays,
            holidays_expected: holiday_expected[e],
            in_holiday_group: pools.holiday[e],
            sundays_history: history_of(&stats.employee_id).map(|h| h.0),
            holidays_history: history_of(&stats.employee_id).map(|h| h.1),
            months_history: history_of(&stats.employee_id).map(|h| h.2),
            sundays_carry: super::targets::round2(pools.carry_sundays[e]),
            holidays_carry: super::targets::round2(pools.carry_holidays[e]),
            in_hours_group: pools.hours[e],
            in_night_group: pools.night[e],
            in_saturday_group: pools.saturday[e],
            in_sunday_group: pools.sunday[e],
            positions: (0..positions)
                .map(|p| PositionCount {
                    position_id: model.position_ids[p].clone(),
                    code: model.position_codes[p].clone(),
                    count: counts[e].positions[p],
                    permitted: model.permitted[e][p],
                    expected: position_expected[p][e],
                })
                .collect(),
            events: events[e],
        });
    }

    let group_values = |member: &[bool], count: &dyn Fn(usize) -> f64| -> Vec<f64> {
        (0..n).filter(|&e| member[e]).map(count).collect()
    };
    let hours_values = group_values(&pools.hours, &|e| counts[e].total_h);
    let mut total_events = SequenceEvents::default();
    for (e, ev) in events.iter().enumerate() {
        if model.employees[e].active || shifts[e] > 0 {
            total_events.add(ev);
        }
    }
    let position_spreads: Vec<PositionSpread> = (0..positions)
        .filter(|&p| !pools.position_pool[p].is_empty())
        .map(|p| {
            let values: Vec<u32> = pools.position_pool[p]
                .iter()
                .map(|&e| counts[e].positions[p])
                .collect();
            PositionSpread {
                position_id: model.position_ids[p].clone(),
                code: model.position_codes[p].clone(),
                pool: values.len() as u32,
                total: values.iter().sum(),
                min: values.iter().cloned().min().unwrap_or(0),
                max: values.iter().cloned().max().unwrap_or(0),
            }
        })
        .collect();
    let summary = DistributionSummary {
        hours: spread(&hours_values),
        nights: spread(&group_values(&pools.night, &|e| counts[e].nights as f64)),
        saturdays: spread(&group_values(&pools.saturday, &|e| {
            counts[e].saturdays as f64
        })),
        sundays: spread(&group_values(&pools.sunday, &|e| counts[e].sundays as f64)),
        holidays: spread(&group_values(&pools.holiday, &|e| {
            counts[e].holidays as f64
        })),
        holiday_count: model.holiday.iter().filter(|&&h| h).count() as u32,
        positions: position_spreads,
        ergonomic_cost: total_events.cost(),
        events: total_events,
        costs,
        plannable_employees: model.employees.iter().filter(|e| e.is_plannable()).count() as u32,
    };

    let mut notes = Vec::new();
    let plannable = summary.plannable_employees;
    let note = |label: &str, members: u32| {
        format!(
            "{label}: verglichen werden nur die {members} von {plannable} planbaren Mitarbeitern, die dafür berechtigt und verfügbar sind."
        )
    };
    notes.push(note("Stunden", summary.hours.members));
    if summary.nights.members > 0 {
        notes.push(note("Nachtdienste", summary.nights.members));
    }
    if summary.saturdays.members > 0 {
        notes.push(note("Samstagsdienste", summary.saturdays.members));
    }
    if summary.sundays.members > 0 {
        notes.push(note("Sonntagsdienste", summary.sundays.members));
    }
    let outside: Vec<&str> = rows
        .iter()
        .filter(|row| row.plannable && !row.in_hours_group)
        .map(|row| row.name.as_str())
        .collect();
    if !outside.is_empty() {
        notes.push(format!(
            "Ohne Einsatzberechtigung (nicht in der Stundenverteilung verglichen): {}.",
            outside.join(", ")
        ));
    }
    if let (Some(from), Some(to)) = (input.history.from, input.history.to) {
        notes.push(format!(
            "Sonntage und Feiertage werden monatsübergreifend ausgeglichen: Grundlage sind die übernommenen Dienste {}–{}. Wer im Rückblick je Monat mit Diensten weniger Sonntags- bzw. Feiertagsdienste hatte als das Team, bekommt in diesem Monat einen höheren erwarteten Anteil (und umgekehrt). Ein Feiertag an einem Sonntag zählt in beiden Kategorien.",
            from.format("%m/%Y"),
            to.format("%m/%Y")
        ));
    }
    let month_has_holiday = model.holiday.iter().any(|&h| h);
    notes.extend(input.history.notes(month_has_holiday));
    notes.push(
        "Unterschiede sind nicht automatisch ein Fehler: Berechtigungen, feste Dienste, Urlaub und der tatsächliche Bedarf können sie unvermeidbar machen. Erwartet wird jeweils ein fairer Anteil nach Verfügbarkeit, nicht Gleichheit."
            .to_string(),
    );

    Ok((
        DistributionReport {
            employees: rows,
            summary,
            notes,
        },
        Timelines {
            model,
            dates,
            duties,
            absent,
        },
    ))
}
