//! Bewertungsfunktion (weiche Ziele). Niedrigere Kosten = besserer Plan.
//!
//! Gesamt = Σ lokale Kosten je Mitarbeiter + globale Fairness-Terme
//!        + unbesetzte Stellen × Gewicht.

use super::calendar::is_weekend;
use super::model::{ShiftKind, WishPriority};
use super::rules::{Cell, PlanState};
use chrono::{Datelike, Weekday};

/// Kennzahlen je Mitarbeiter für die globalen Terme.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Aggregate {
    pub plannable: bool,
    pub night_eligible: bool,
    pub target_h: f64,
    pub total_h: f64,
    pub shifts: u32,
    pub nights: u32,
    pub weekends: u32,
}

pub fn aggregate(state: &PlanState, e: usize) -> Aggregate {
    let employee = &state.employees[e];
    let target = &state.targets[e];
    let shift_hours = state.config.shift_def(ShiftKind::Early).hours();

    let mut shifts = 0;
    let mut nights = 0;
    let mut weekends = 0;
    for i in state.context.month_indices() {
        if let Some(kind) = state.cells[e][i].work() {
            shifts += 1;
            if kind == ShiftKind::Night {
                nights += 1;
            }
        }
        let date = state.context.date_at(i);
        if date.weekday() == Weekday::Sat {
            let saturday = state.cells[e][i].work().is_some();
            let sunday = i + 1 < state.window_len() && state.cells[e][i + 1].work().is_some();
            if saturday || sunday {
                weekends += 1;
            }
        }
    }

    Aggregate {
        plannable: employee.is_plannable(),
        night_eligible: employee.allowed.contains(ShiftKind::Night),
        target_h: target.monthly_target_h,
        total_h: target.absence_credit_h
            + target.fixed_work_h
            + state.planned[e] as f64 * shift_hours,
        shifts,
        nights,
        weekends,
    }
}

/// Kosten, die nur von einem Mitarbeiter abhängen.
pub fn local_cost(state: &PlanState, e: usize, aggregate: &Aggregate) -> f64 {
    if !aggregate.plannable {
        return 0.0;
    }
    let weights = &state.config.weights;
    let employee = &state.employees[e];
    let mut cost = 0.0;

    // Abweichung vom Soll.
    cost += (aggregate.total_h - aggregate.target_h).max(0.0) * weights.over_target_per_hour;
    cost += (aggregate.target_h - aggregate.total_h).max(0.0) * weights.under_target_per_hour;

    // Schichtmix relativ zum Bedarf der erlaubten Schichten.
    let allowed = employee.allowed.kinds();
    // Monatsbedarf je Schicht (berücksichtigt Arbeitstage, z. B. Tag nur Mo–Fr).
    let month_demand = |kind: ShiftKind| -> u32 {
        state
            .context
            .month_dates()
            .iter()
            .map(|date| state.config.demand_on(kind, *date))
            .sum()
    };
    let allowed_demand: u32 = allowed.iter().map(|kind| month_demand(*kind)).sum();
    if allowed_demand > 0 {
        let mut counts = [0u32; 4];
        for i in state.context.month_indices() {
            if let Some(kind) = state.cells[e][i].work() {
                counts[kind.index()] += 1;
            }
        }
        let total: u32 = counts.iter().sum();
        for kind in &allowed {
            let expected = total as f64 * month_demand(*kind) as f64 / allowed_demand as f64;
            let diff = counts[kind.index()] as f64 - expected;
            cost += diff * diff * weights.shift_mix;
        }
    }

    let work = |i: isize| state.work(e, i);
    let night = |i: isize| work(i) == Some(ShiftKind::Night);

    for i in state.context.month_indices() {
        let ii = i as isize;
        let current = work(ii);
        let assigned_here = state.cells[e][i].is_assigned();

        // Weiche Freiwünsche (nur durch Entwurfsdienste verletzbar).
        if assigned_here {
            match state.soft_wishes[e][i] {
                Some(WishPriority::Wichtig) => cost += weights.wish_important,
                Some(WishPriority::Normal) => cost += weights.wish_normal,
                _ => {}
            }
        }

        if let Some(kind) = current {
            if let Some(next) = work(ii + 1) {
                if kind == ShiftKind::Day && next == ShiftKind::Early {
                    cost += weights.backward_rotation;
                }
                if kind != next {
                    cost += weights.shift_change;
                }
            }
            if kind == ShiftKind::Night && !night(ii - 1) && !night(ii + 1) {
                cost += weights.single_night;
            }
            if kind == ShiftKind::Night && night(ii - 1) && night(ii - 2) {
                cost += weights.third_night;
            }
            if work(ii - 1).is_none() && work(ii + 1).is_none() {
                cost += weights.isolated_work_day;
            }
            let mut run = 1;
            while run < 7 && work(ii - run as isize).is_some() {
                run += 1;
            }
            if run == 6 {
                cost += weights.sixth_day;
            }
        } else {
            let absent = matches!(&state.cells[e][i], Cell::Fixed(entry) if entry.is_absence());
            if !absent && work(ii - 1).is_some() && work(ii + 1).is_some() {
                cost += weights.isolated_free_day;
            }
        }

        // Geteiltes Wochenende.
        let date = state.context.date_at(i);
        if date.weekday() == Weekday::Sat && is_weekend(date) {
            let saturday = current.is_some();
            let sunday = work(ii + 1).is_some();
            if saturday != sunday {
                cost += weights.split_weekend;
            }
        }
    }

    cost
}

/// Globale Fairness-Terme über alle planbaren Mitarbeiter.
pub fn global_cost(state: &PlanState, aggregates: &[Aggregate]) -> f64 {
    let weights = &state.config.weights;
    let shift_hours = state.config.shift_def(ShiftKind::Early).hours();
    let plannable: Vec<&Aggregate> = aggregates
        .iter()
        .filter(|aggregate| aggregate.plannable && aggregate.target_h > 0.0)
        .collect();
    if plannable.is_empty() {
        return 0.0;
    }
    let mut cost = 0.0;

    // Faire Erfüllungsquote des Solls, ausgedrückt in Diensten.
    let quotas: Vec<f64> = plannable.iter().map(|a| a.total_h / a.target_h).collect();
    let mean_quota = quotas.iter().sum::<f64>() / quotas.len() as f64;
    for (aggregate, quota) in plannable.iter().zip(&quotas) {
        let shifts_off = (quota - mean_quota) * aggregate.target_h / shift_hours;
        cost += shifts_off * shifts_off * weights.fairness;
    }

    // Nachtanteil proportional zur Zahl der Dienste.
    let night_pool: Vec<&&Aggregate> = plannable.iter().filter(|a| a.night_eligible).collect();
    let pool_shifts: u32 = night_pool.iter().map(|a| a.shifts).sum();
    let pool_nights: u32 = night_pool.iter().map(|a| a.nights).sum();
    if pool_shifts > 0 {
        let ratio = pool_nights as f64 / pool_shifts as f64;
        for aggregate in &night_pool {
            let diff = aggregate.nights as f64 - aggregate.shifts as f64 * ratio;
            cost += diff * diff * weights.night_share;
        }
    }

    // Wochenenden gleichmäßig verteilen.
    let mean_weekends =
        plannable.iter().map(|a| a.weekends as f64).sum::<f64>() / plannable.len() as f64;
    for aggregate in &plannable {
        let diff = aggregate.weekends as f64 - mean_weekends;
        cost += diff * diff * weights.weekend_balance;
    }

    cost
}

/// Bewertung mit Zwischenspeicher je Mitarbeiter.
#[derive(Debug, Clone)]
pub struct Evaluator {
    pub aggregates: Vec<Aggregate>,
    pub locals: Vec<f64>,
}

impl Evaluator {
    pub fn new(state: &PlanState) -> Evaluator {
        let aggregates: Vec<Aggregate> = (0..state.employees.len())
            .map(|e| aggregate(state, e))
            .collect();
        let locals = (0..state.employees.len())
            .map(|e| local_cost(state, e, &aggregates[e]))
            .collect();
        Evaluator { aggregates, locals }
    }

    pub fn refresh(&mut self, state: &PlanState, e: usize) {
        self.aggregates[e] = aggregate(state, e);
        self.locals[e] = local_cost(state, e, &self.aggregates[e]);
    }

    pub fn total(&self, state: &PlanState) -> f64 {
        self.locals.iter().sum::<f64>()
            + global_cost(state, &self.aggregates)
            + state.total_missing() as f64 * state.config.weights.unfilled_slot
    }
}
