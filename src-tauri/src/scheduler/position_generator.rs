//! Positionsbasierter Generator (Planungsmodell 2, Phase 6 / Schritt 6).
//!
//! Arbeitet vollständig dynamisch auf dem Katalog (aktive Schichten und
//! Positionen, Zeiten, Bedarf, Arbeitstage, Nachtregeln) und den
//! Einsatzberechtigungen. Es gibt keine fest hinterlegten Schichten,
//! Positionen, IDs oder Mitarbeiter.
//!
//! Verfahren: deterministische Konstruktion (Tag für Tag, knappste Position
//! zuerst, Kandidat mit minimalen Grenzkosten) und lokale Suche (Simulated
//! Annealing mit Verschieben, Tauschen, Blocktausch, Reparatur, Wunschzug und –
//! seit Phase 7 – gezielten Fairnesszügen). Harte Zeitregeln werden mit
//! demselben Modul geprüft wie in der Validierung (`sequence_rules`); das
//! Ergebnis wird anschließend unabhängig durch `position_validate` bestätigt.
//!
//! Bewertung: Standardprofil `Balanced` (Phase 7, siehe `position_balance`:
//! Stunden, Nacht, Wochenende, Positionen gleichwertig + Ergonomie). Das
//! Profil `Baseline` ist die bis Phase 6 verwendete Bewertung und nur für den
//! Vorher-Nachher-Vergleich erhalten.

use super::calendar::{is_weekend, MonthContext};
use super::free_days::{DayUse, FreeDays};
use super::model::{PlanEmployee, Progress, Source, WishPriority};
use super::planning_settings::FreeDaysRange;
use super::position_balance::{
    dimension_costs, sequence_events, Counts, Duty, PoolSpec, Pools, Scoring, ScoringProfile,
    HOURS_PER_DUTY,
};
use super::position_validate::{PositionAssignment, PositionEntryKind, PositionPlanningInput};
use super::sequence_rules::{
    absolute_minute, check_sequence, involves_draft, SequenceLimits, TimedWork,
};
use super::targets::{position_max_total_h, position_min_total_h, position_monthly_target};
use chrono::{Datelike, NaiveDate, Weekday};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Ergebnis
// ---------------------------------------------------------------------------

/// Begründung für eine offene Position (Anzahl Mitarbeiter je Grund).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionSlotDiagnosis {
    pub date: NaiveDate,
    pub position_id: String,
    pub code: String,
    pub missing: u32,
    pub reasons: Vec<(String, u32)>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionGeneratedPlan {
    pub assignments: Vec<PositionAssignment>,
    pub unfilled: Vec<PositionSlotDiagnosis>,
    pub iterations: u32,
    pub cost: f64,
    pub seed: u64,
}

/// Steuerung der Suche (Standard wie im Übergangsgenerator).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionSearchConfig {
    pub seed: u64,
    pub max_iterations: u32,
    pub time_budget_ms: u64,
}

impl Default for PositionSearchConfig {
    fn default() -> Self {
        PositionSearchConfig {
            seed: 1,
            max_iterations: 30_000,
            time_budget_ms: 10_000,
        }
    }
}

// ---------------------------------------------------------------------------
// Gewichte (weiche Ziele)
// ---------------------------------------------------------------------------

const W_UNFILLED: f64 = 100_000.0;
const W_FAIRNESS: f64 = 1_000.0;
const W_OVER_TARGET_PER_HOUR: f64 = 40.0;
const W_UNDER_TARGET_PER_HOUR: f64 = 2.0;
const W_POSITION_BALANCE: f64 = 15.0;
const W_NIGHT_SHARE: f64 = 60.0;
const W_WEEKEND_BALANCE: f64 = 50.0;
const W_SPLIT_WEEKEND: f64 = 40.0;
const W_WISH_IMPORTANT: f64 = 5_000.0;
const W_WISH_NORMAL: f64 = 800.0;
const W_SHIFT_CHANGE: f64 = 10.0;
const W_POSITION_CHANGE: f64 = 6.0;
const W_BACKWARD_ROTATION: f64 = 30.0;
const W_SINGLE_NIGHT: f64 = 120.0;
const W_THIRD_NIGHT: f64 = 150.0;
const W_ISOLATED_WORK: f64 = 25.0;
const W_ISOLATED_FREE: f64 = 15.0;
const W_SIXTH_DAY: f64 = 60.0;

/// Abkühlung der lokalen Suche im Profil Balanced, relativ zur Fairnessskala
/// (`ScoreWeights::unit`): Anfangs werden Verschlechterungen bis etwa 4 % einer
/// Einheit häufig akzeptiert, am Ende nur noch Bruchteile davon.
const T_START_FRACTION: f64 = 0.04;
const T_END_FRACTION: f64 = 0.0002;
/// Strafe je offener Position im Profil Balanced: größer als jede mögliche
/// Fairnesssumme – der tatsächliche Bedarf hat immer Vorrang (lexikografisch).
const W_UNFILLED_BALANCED: f64 = 1.0e9;
/// Wunschgewichte im Profil Balanced als Vielfaches von `ScoreWeights::unit`.
const W_WISH_NORMAL_FRACTION: f64 = 4.0;
const W_WISH_IMPORTANT_FRACTION: f64 = 16.0;
/// Weiche Mindeststunden (Profil Balanced) als Vielfaches von
/// `ScoreWeights::unit` je **quadrierter** Fehlmenge in Diensten (8 h), gemittelt
/// über die Stundengruppe wie die Stundenfairness (je Person also doppelt so
/// stark wie dieselbe Abweichung vom Teammittel).
/// Reicht der Bedarf rechnerisch für alle (Teammittel ≥ Mindeststunden), wird
/// die Fehlmenge unter den Mindeststunden bewertet. Sonst (struktureller
/// Engpass) teilt die Stundenfairness die Fehlmenge gleichmäßig; eine
/// zusätzliche Strafe entfällt, niemand wird über den fairen Anteil gezogen. Rangordnung:
/// Besetzung des Bedarfs (`W_UNFILLED_BALANCED`) weit davor; harte Regeln und
/// Obergrenze gelten immer; es entstehen keine Dienste über den Bedarf hinaus.
const W_MIN_HOURS_FRACTION: f64 = 2.0;
/// Freie Tage je Woche (Profil Balanced) als Vielfaches von
/// `ScoreWeights::unit` je **quadrierter** Abweichung in Tagen vom Zielbereich
/// (Monatsdurchschnitt, siehe [`super::free_days`]), gemittelt über die
/// Stundengruppe wie die Mindeststunden. Weich: Besetzung des Bedarfs und alle
/// harten Regeln (Ruhezeit, Folgen, Obergrenze) gehen vor. Zu viele freie Tage
/// werden nur bewertet, wenn der Bedarf rechnerisch für die Mindeststunden
/// reicht – sonst sind zusätzliche freie Tage strukturell und werden fair über
/// die Stundenfairness geteilt.
const W_FREE_DAYS_FRACTION: f64 = 2.0;
/// Anteil der gezielten Fairnesszüge an allen Suchzügen (Profil Balanced).
const FAIRNESS_MOVE_SHARE: f64 = 0.25;

// ---------------------------------------------------------------------------
// Planungszustand
// ---------------------------------------------------------------------------

/// Planbare Position mit aufgelösten Zeiten.
#[derive(Debug, Clone)]
struct PositionInfo {
    id: String,
    code: String,
    shift_id: String,
    /// Index der Schicht in `State::shift_ids`.
    shift_index: usize,
    start_min: i64,
    duration_min: i64,
    night: bool,
    /// Bedarf je Monatstag.
    demand: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
enum Cell {
    Empty,
    /// Fixierter Arbeitsdienst (Zeiten aus Historie/Katalog). `position`: Index
    /// in `positions`, falls eine planbare Position zugeordnet ist.
    FixedWork {
        start_min: i64,
        duration_min: i64,
        night: bool,
        position: Option<usize>,
        shift_id: Option<String>,
    },
    /// Fixierter Nicht-Arbeitseintrag (Frei, Urlaub, Krank, unbekannt).
    FixedOff {
        absence: bool,
    },
    /// Fest-Freiwunsch ohne Eintrag.
    Blocked,
    Assigned(usize, Source),
}

impl Cell {
    fn is_assigned(&self) -> bool {
        matches!(self, Cell::Assigned(..))
    }
}

#[derive(Debug, Clone)]
struct State {
    context: MonthContext,
    limits: SequenceLimits,
    employees: Vec<PlanEmployee>,
    positions: Vec<PositionInfo>,
    /// `permitted[e][p]`
    permitted: Vec<Vec<bool>>,
    cells: Vec<Vec<Cell>>,
    soft_wishes: Vec<Vec<Option<WishPriority>>>,
    target_h: Vec<f64>,
    /// Gutschrift + fixierte Stunden im Monat.
    base_h: Vec<f64>,
    max_total_h: Vec<f64>,
    /// Wirksame weiche Mindeststunden je Mitarbeiter: Einstellung (Standard
    /// 173 h), höchstens das Teammittel der Stundengruppe.
    min_total_h: Vec<f64>,
    /// Geplante Entwurfsminuten im Monat.
    planned_min: Vec<i64>,
    /// Besetzung je Monatstag und Position (fixiert + Entwurf).
    coverage: Vec<Vec<u32>>,
    scoring: Scoring,
    /// Vergleichsgruppen der Fairnessbereiche (Phase 7).
    pools: Pools,
    /// Schicht-IDs des Katalogs (Index für die Dienstfolgen-Bewertung).
    shift_ids: Vec<String>,
    /// Kalendertage des Ladefensters.
    dates: Vec<NaiveDate>,
    /// Gesetzlicher Feiertag je Fensterindex (eigene Fairnesskategorie).
    is_holiday: Vec<bool>,
    /// Wochentag je Fenstertag für die Fairnesszählung (Bankfeiertag = So).
    rule_weekdays: Vec<Weekday>,
    /// `excluded[e][Fensterindex]`: Urlaub/Krank/Unbekannt – weder frei noch
    /// Teil des Bezugszeitraums der freien Tage.
    excluded: Vec<Vec<bool>>,
    /// Zielbereich freie Tage je Woche (Einstellung).
    free_range: FreeDaysRange,
    /// Zu viele freie Tage bewerten (Bedarf reicht für die Mindeststunden).
    free_above_active: bool,
}

impl State {
    fn new(input: &PositionPlanningInput, scoring: Scoring) -> Result<State, String> {
        let context = MonthContext::new(input.year, input.month)?;
        let window = context.window_len();
        let catalog = &input.catalog;

        let mut employees = input.employees.clone();
        employees.sort_by(|a, b| a.id.cmp(&b.id));

        let shift_ids: Vec<String> = catalog.shifts.iter().map(|s| s.id.clone()).collect();
        let positions: Vec<PositionInfo> = catalog
            .ordered_positions()
            .into_iter()
            .filter(|position| catalog.is_plannable(position))
            .filter_map(|position| {
                let shift = catalog.shift_of(position)?;
                Some(PositionInfo {
                    id: position.id.clone(),
                    code: position.code.clone(),
                    shift_id: shift.id.clone(),
                    shift_index: shift_ids.iter().position(|id| *id == shift.id).unwrap_or(0),
                    start_min: shift.start_min,
                    duration_min: shift.duration_min(),
                    night: shift.night_rules,
                    demand: context
                        .month_dates()
                        .iter()
                        .map(|date| input.demand_on(position, *date))
                        .collect(),
                })
            })
            .collect();

        let permitted: Vec<Vec<bool>> = employees
            .iter()
            .map(|employee| {
                positions
                    .iter()
                    .map(|position| {
                        input.permissions.iter().any(|permission| {
                            permission.allowed
                                && permission.employee_id == employee.id
                                && permission.position_id == position.id
                        })
                    })
                    .collect()
            })
            .collect();

        let index_of = |id: &str| employees.iter().position(|employee| employee.id == id);
        let mut cells = vec![vec![Cell::Empty; window]; employees.len()];
        let mut excluded = vec![vec![false; window]; employees.len()];
        let mut coverage = vec![vec![0u32; positions.len()]; context.days_in_month];
        let mut absence_days = vec![0u32; employees.len()];
        let mut fixed_min = vec![0i64; employees.len()];
        // Fixierte Arbeitsminuten ohne planbare Position (Altdienste).
        let mut static_min = vec![0i64; employees.len()];

        for entry in &input.fixed {
            let (Some(e), Some(i)) = (index_of(&entry.employee_id), context.index_of(entry.date))
            else {
                continue;
            };
            let in_month = context.contains(entry.date);
            excluded[e][i] = entry.kind.day_use() == DayUse::Excluded;
            cells[e][i] = match &entry.kind {
                PositionEntryKind::Work {
                    position_id,
                    start_min,
                    duration_min,
                    night_rules,
                    ..
                } => {
                    let position = position_id
                        .as_deref()
                        .and_then(|id| positions.iter().position(|p| p.id == id));
                    let shift_id = position_id
                        .as_deref()
                        .and_then(|id| catalog.position(id))
                        .map(|position| position.shift_id.clone());
                    if in_month {
                        fixed_min[e] += duration_min;
                        match position {
                            Some(p) => coverage[i - context.month_start_index()][p] += 1,
                            None => static_min[e] += duration_min,
                        }
                    }
                    Cell::FixedWork {
                        start_min: *start_min,
                        duration_min: *duration_min,
                        night: *night_rules,
                        position,
                        shift_id,
                    }
                }
                kind => {
                    if in_month && kind.is_absence() {
                        absence_days[e] += 1;
                    }
                    Cell::FixedOff {
                        absence: kind.is_absence(),
                    }
                }
            };
        }

        let mut soft_wishes = vec![vec![None; window]; employees.len()];
        for wish in &input.wishes {
            let (Some(e), Some(i)) = (index_of(&wish.employee_id), context.index_of(wish.date))
            else {
                continue;
            };
            match wish.priority {
                WishPriority::Fest => {
                    if cells[e][i] == Cell::Empty {
                        cells[e][i] = Cell::Blocked;
                    }
                }
                priority => soft_wishes[e][i] = Some(priority),
            }
        }

        let rules = &input.rules;
        let target_h: Vec<f64> = employees.iter().map(position_monthly_target).collect();
        let base_h: Vec<f64> = (0..employees.len())
            .map(|e| absence_days[e] as f64 * rules.absence_credit_h + fixed_min[e] as f64 / 60.0)
            .collect();
        // Harte Stundenobergrenze aus den Einstellungen (Standard 184 h).
        let max_total_h = employees
            .iter()
            .map(|employee| position_max_total_h(employee, &input.settings))
            .collect();
        let min_total_h: Vec<f64> = employees
            .iter()
            .map(|employee| position_min_total_h(employee, &input.settings))
            .collect();

        // Vergleichsgruppen (nur für das Profil Balanced bewertungsrelevant).
        let month_dates = context.month_dates();
        let month_start = context.month_start_index();
        let plannable_flags: Vec<bool> = employees.iter().map(|e| e.is_plannable()).collect();
        let night_flags: Vec<bool> = positions.iter().map(|p| p.night).collect();
        let demand: Vec<Vec<u32>> = positions.iter().map(|p| p.demand.clone()).collect();
        let unavailable: Vec<Vec<bool>> = (0..employees.len())
            .map(|e| {
                (0..context.days_in_month)
                    .map(|day| {
                        matches!(
                            cells[e][month_start + day],
                            Cell::FixedOff { .. } | Cell::Blocked
                        )
                    })
                    .collect()
            })
            .collect();
        let position_hours: Vec<f64> = positions
            .iter()
            .map(|p| p.duration_min as f64 / 60.0)
            .collect();
        let static_hours: Vec<f64> = (0..employees.len())
            .map(|e| absence_days[e] as f64 * rules.absence_credit_h + static_min[e] as f64 / 60.0)
            .collect();
        let pools = Pools::build(&PoolSpec {
            plannable: &plannable_flags,
            permitted: &permitted,
            night_position: &night_flags,
            position_hours: &position_hours,
            static_hours: &static_hours,
            holiday: &(0..context.days_in_month)
                .map(|day| {
                    let date = context.date_at(month_start + day);
                    input.holidays.iter().any(|h| h.date == date)
                })
                .collect::<Vec<bool>>(),
            demand: &demand,
            dates: &month_dates
                .iter()
                .map(|date| input.rule_date(*date))
                .collect::<Vec<_>>(),
            unavailable: &unavailable,
            history: input
                .history
                .pool_history(employees.iter().map(|employee| employee.id.as_str()))
                .as_ref(),
        });
        let dates: Vec<NaiveDate> = (0..window).map(|i| context.date_at(i)).collect();
        let is_holiday: Vec<bool> = dates
            .iter()
            .map(|date| input.holidays.iter().any(|h| h.date == *date))
            .collect();

        // Wirksame Mindeststunden: Reicht der Bedarf (Teammittel) für die
        // Mindeststunden, gelten sie unverändert. Sonst ist der faire Anteil das
        // Teammittel, auf das die Stundenfairness bereits ausgleicht – die
        // Fehlstunden werden dadurch fair geteilt, ohne Nacht-, Wochenend- und
        // Positionsfairness zu verdrängen.
        let free_above_active = pools.mean_hours + 1e-9 >= input.settings.min_monthly_hours;
        let min_total_h: Vec<f64> = min_total_h
            .iter()
            .map(|&min: &f64| effective_min_hours(min, pools.mean_hours))
            .collect();

        Ok(State {
            excluded,
            free_range: input.settings.free_days_per_week,
            free_above_active,
            scoring,
            pools,
            shift_ids,
            dates,
            is_holiday,
            rule_weekdays: (0..window)
                .map(|i| input.rule_date(context.date_at(i)).weekday())
                .collect(),
            limits: SequenceLimits {
                min_rest_min: rules.min_rest_min,
                max_consecutive_days: rules.max_consecutive_days,
                max_consecutive_nights: rules.max_consecutive_nights,
                max_shifts_per_iso_week: rules.max_shifts_per_iso_week,
                free_days_after_night_block: rules.free_days_after_night_block,
            },
            planned_min: vec![0; employees.len()],
            context,
            positions,
            permitted,
            cells,
            soft_wishes,
            target_h,
            base_h,
            max_total_h,
            min_total_h,
            coverage,
            employees,
        })
    }

    fn day(&self, i: usize) -> usize {
        i - self.context.month_start_index()
    }

    fn is_month_index(&self, i: usize) -> bool {
        self.context.month_indices().contains(&i)
    }

    fn missing(&self, i: usize, p: usize) -> u32 {
        let day = self.day(i);
        self.positions[p].demand[day].saturating_sub(self.coverage[day][p])
    }

    fn total_missing(&self) -> u32 {
        let mut total = 0;
        for i in self.context.month_indices() {
            for p in 0..self.positions.len() {
                total += self.missing(i, p);
            }
        }
        total
    }

    /// Setzt eine Zelle (nur Empty ↔ Assigned) und pflegt Zähler.
    fn set_cell(&mut self, e: usize, i: usize, cell: Cell) {
        let day = i
            .checked_sub(self.context.month_start_index())
            .filter(|_| self.is_month_index(i));
        if let Cell::Assigned(p, _) = self.cells[e][i] {
            self.planned_min[e] -= self.positions[p].duration_min;
            if let Some(day) = day {
                self.coverage[day][p] -= 1;
            }
        }
        if let Cell::Assigned(p, _) = cell {
            self.planned_min[e] += self.positions[p].duration_min;
            if let Some(day) = day {
                self.coverage[day][p] += 1;
            }
        }
        self.cells[e][i] = cell;
    }

    /// Arbeitseintrag (Beginn-Minute des Tages, Dauer, Nacht, Entwurf?).
    fn work_at(&self, e: usize, i: usize) -> Option<(i64, i64, bool, bool)> {
        match &self.cells[e][i] {
            Cell::FixedWork {
                start_min,
                duration_min,
                night,
                ..
            } => Some((*start_min, *duration_min, *night, false)),
            Cell::Assigned(p, _) => {
                let position = &self.positions[*p];
                Some((
                    position.start_min,
                    position.duration_min,
                    position.night,
                    true,
                ))
            }
            _ => None,
        }
    }

    /// Keine Verletzung der Zeitregeln unter Beteiligung eines Entwurfsdienstes.
    fn sequence_ok(&self, e: usize) -> bool {
        let work: Vec<TimedWork> = (0..self.context.window_len())
            .filter_map(|i| {
                let (start_min, duration_min, night, draft) = self.work_at(e, i)?;
                let start = absolute_minute(self.context.date_at(i), start_min);
                Some(TimedWork {
                    index: i,
                    start,
                    end: start + duration_min,
                    night,
                    draft,
                    label: String::new(),
                })
            })
            .collect();
        check_sequence(&work, &self.context, &self.limits)
            .iter()
            .all(|violation| involves_draft(violation, &work, &self.context) != Some(true))
    }

    fn total_hours(&self, e: usize) -> f64 {
        self.base_h[e] + self.planned_min[e] as f64 / 60.0
    }

    fn within_cap(&self, e: usize) -> bool {
        self.planned_min[e] == 0 || self.total_hours(e) <= self.max_total_h[e] + 1e-9
    }

    /// Harte Vorbedingungen ohne Zeitregeln.
    fn basic_reject(&self, e: usize, i: usize, p: usize) -> Option<&'static str> {
        let employee = &self.employees[e];
        if !employee.is_plannable() {
            return Some("nicht planbar (inaktiv/ausgeschlossen/0 h)");
        }
        if !self.permitted[e][p] {
            return Some("keine Berechtigung");
        }
        if !self.is_month_index(i) || self.positions[p].demand[self.day(i)] == 0 {
            return Some("kein Bedarf an diesem Tag");
        }
        match &self.cells[e][i] {
            Cell::Empty => {}
            Cell::FixedOff { absence: true } => return Some("Urlaub/Krank"),
            Cell::Blocked => return Some("Fest-Freiwunsch"),
            _ => return Some("bereits eingeteilt/fixiert"),
        }
        let hours = self.total_hours(e) + self.positions[p].duration_min as f64 / 60.0;
        if hours > self.max_total_h[e] + 1e-9 {
            return Some("Stundenobergrenze erreicht");
        }
        None
    }

    fn check_assign(&mut self, e: usize, i: usize, p: usize) -> Result<(), &'static str> {
        if let Some(reason) = self.basic_reject(e, i, p) {
            return Err(reason);
        }
        self.set_cell(e, i, Cell::Assigned(p, Source::Generated));
        let ok = self.sequence_ok(e);
        self.set_cell(e, i, Cell::Empty);
        if ok {
            Ok(())
        } else {
            Err("Ruhezeit/Folgeregeln")
        }
    }

    fn assignments(&self) -> Vec<PositionAssignment> {
        let mut result = Vec::new();
        for i in self.context.month_indices() {
            for (e, employee) in self.employees.iter().enumerate() {
                if let Cell::Assigned(p, source) = self.cells[e][i] {
                    result.push(PositionAssignment {
                        employee_id: employee.id.clone(),
                        date: self.context.date_at(i),
                        position_id: self.positions[p].id.clone(),
                        source,
                    });
                }
            }
        }
        result
    }

    fn diagnose(&mut self) -> Vec<PositionSlotDiagnosis> {
        let mut result = Vec::new();
        for i in self.context.month_indices() {
            for p in 0..self.positions.len() {
                let missing = self.missing(i, p);
                if missing == 0 {
                    continue;
                }
                let mut counts: BTreeMap<&'static str, u32> = BTreeMap::new();
                for e in 0..self.employees.len() {
                    if !self.employees[e].active {
                        continue;
                    }
                    if let Err(reason) = self.check_assign(e, i, p) {
                        *counts.entry(reason).or_default() += 1;
                    }
                }
                let reasons: Vec<(String, u32)> = counts
                    .into_iter()
                    .map(|(reason, count)| (reason.to_string(), count))
                    .collect();
                let message = if reasons.is_empty() {
                    "keine aktiven Mitarbeiter".to_string()
                } else {
                    reasons
                        .iter()
                        .map(|(reason, count)| format!("{count}× {reason}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                result.push(PositionSlotDiagnosis {
                    date: self.context.date_at(i),
                    position_id: self.positions[p].id.clone(),
                    code: self.positions[p].code.clone(),
                    missing,
                    reasons,
                    message,
                });
            }
        }
        result
    }
}

// ---------------------------------------------------------------------------
// Bewertung
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Aggregate {
    plannable: bool,
    night_capable: bool,
    target_h: f64,
    /// Weiche Mindeststunden (nur Profil Balanced bewertet).
    min_h: f64,
    total_h: f64,
    shifts: u32,
    nights: u32,
    /// Wochenenden mit Dienst (Samstag oder Sonntag) – Profil Baseline.
    weekends: u32,
    /// Getrennte Zähler (Profil Balanced).
    saturdays: u32,
    sundays: u32,
    /// Dienste an gesetzlichen Feiertagen.
    holidays: u32,
    /// Dienste je Position (fixiert + Entwurf).
    pos_counts: Vec<u32>,
    /// Freie Tage im Monat (Profil Balanced).
    free: FreeDays,
}

fn aggregate(state: &State, e: usize) -> Aggregate {
    let mut shifts = 0;
    let mut nights = 0;
    let mut weekends = 0;
    let mut saturdays = 0;
    let mut sundays = 0;
    let mut holidays = 0;
    let mut pos_counts = vec![0u32; state.positions.len()];
    for i in state.context.month_indices() {
        if let Some((_, _, night, _)) = state.work_at(e, i) {
            shifts += 1;
            if night {
                nights += 1;
            }
            match state.rule_weekdays[i] {
                Weekday::Sat => saturdays += 1,
                Weekday::Sun => sundays += 1,
                _ => {}
            }
            if state.is_holiday[i] {
                holidays += 1;
            }
        }
        match &state.cells[e][i] {
            Cell::Assigned(p, _)
            | Cell::FixedWork {
                position: Some(p), ..
            } => pos_counts[*p] += 1,
            _ => {}
        }
        if state.context.date_at(i).weekday() == Weekday::Sat {
            let saturday = state.work_at(e, i).is_some();
            let sunday = i + 1 < state.context.window_len() && state.work_at(e, i + 1).is_some();
            if saturday || sunday {
                weekends += 1;
            }
        }
    }
    Aggregate {
        plannable: state.employees[e].is_plannable(),
        night_capable: state
            .positions
            .iter()
            .enumerate()
            .any(|(p, position)| position.night && state.permitted[e][p]),
        target_h: state.target_h[e],
        min_h: state.min_total_h[e],
        total_h: state.total_hours(e),
        shifts,
        nights,
        weekends,
        saturdays,
        sundays,
        holidays,
        pos_counts,
        free: FreeDays::count(state.context.month_indices().map(|i| {
            if state.work_at(e, i).is_some() {
                DayUse::Work
            } else if state.excluded[e][i] {
                DayUse::Excluded
            } else {
                DayUse::Free
            }
        })),
    }
}

fn counts_of(state: &State, e: usize, aggregate: &Aggregate) -> Counts {
    Counts {
        total_h: state.total_hours(e),
        nights: aggregate.nights,
        saturdays: aggregate.saturdays,
        sundays: aggregate.sundays,
        holidays: aggregate.holidays,
        positions: aggregate.pos_counts.clone(),
    }
}

/// Schicht-Kennung eines Arbeitseintrags (für Wechsel-/Rotationsbewertung).
fn shift_key(
    state: &State,
    e: usize,
    i: usize,
) -> Option<(Option<String>, Option<usize>, i64, bool)> {
    match &state.cells[e][i] {
        Cell::FixedWork {
            start_min,
            night,
            position,
            shift_id,
            ..
        } => Some((shift_id.clone(), *position, *start_min, *night)),
        Cell::Assigned(p, _) => {
            let position = &state.positions[*p];
            Some((
                Some(position.shift_id.clone()),
                Some(*p),
                position.start_min,
                position.night,
            ))
        }
        _ => None,
    }
}

/// Arbeitsdienst eines Fensterindex für die Dienstfolgen-Bewertung.
fn duty_at(state: &State, e: usize, i: usize) -> Option<Duty> {
    match &state.cells[e][i] {
        Cell::FixedWork {
            start_min,
            night,
            position,
            shift_id,
            ..
        } => Some(Duty {
            shift: shift_id
                .as_deref()
                .and_then(|id| state.shift_ids.iter().position(|s| s == id)),
            position: *position,
            start_min: *start_min,
            night: *night,
        }),
        Cell::Assigned(p, _) => {
            let position = &state.positions[*p];
            Some(Duty {
                shift: Some(position.shift_index),
                position: Some(*p),
                start_min: position.start_min,
                night: position.night,
            })
        }
        _ => None,
    }
}

/// Wirksame Mindeststunden einer Person (siehe `W_MIN_HOURS_FRACTION`).
fn effective_min_hours(min_h: f64, mean_h: f64) -> f64 {
    if min_h <= 0.0 {
        0.0
    } else if mean_h + 1e-9 >= min_h {
        min_h
    } else {
        // Struktureller Engpass: fairer Anteil = Teammittel (Stundenfairness).
        0.0
    }
}

/// Kosten eines Mitarbeiters im Profil Balanced: Abweichung vom Monatsziel,
/// Fehlstunden unter den Mindeststunden, Wünsche und ergonomische Dienstfolgen (die Fairness zwischen Mitarbeitern
/// steckt in `global_cost`).
fn local_cost_balanced(state: &State, e: usize, aggregate: &Aggregate) -> f64 {
    if !aggregate.plannable {
        return 0.0;
    }
    let unit = state.scoring.weights.unit;
    let mut cost = (aggregate.total_h - aggregate.target_h).max(0.0) * W_OVER_TARGET_PER_HOUR
        + (aggregate.target_h - aggregate.total_h).max(0.0) * W_UNDER_TARGET_PER_HOUR;
    // Weiche Mindeststunden: quadratische Fehlmenge in Diensten.
    // Gleiche Skala wie die Stundenfairness (Mittel über die Stundengruppe).
    let shortfall = (aggregate.min_h - aggregate.total_h).max(0.0) / HOURS_PER_DUTY;
    let members = state.pools.hours.iter().filter(|&&m| m).count().max(1) as f64;
    cost += shortfall * shortfall * W_MIN_HOURS_FRACTION * unit / members;
    // Freie Tage je Woche: quadratische Abweichung vom Zielbereich in Tagen.
    let below = aggregate.free.below(state.free_range);
    let above = if state.free_above_active {
        aggregate.free.above(state.free_range)
    } else {
        0.0
    };
    cost += (below * below + above * above) * W_FREE_DAYS_FRACTION * unit / members;
    for i in state.context.month_indices() {
        if state.cells[e][i].is_assigned() {
            // Wunschgewichte relativ zur Fairnessskala, damit Wünsche gegenüber der
            // Verteilung nicht an Gewicht verlieren (Wichtig bleibt vor Normal).
            match state.soft_wishes[e][i] {
                Some(WishPriority::Wichtig) => cost += W_WISH_IMPORTANT_FRACTION * unit,
                Some(WishPriority::Normal) => cost += W_WISH_NORMAL_FRACTION * unit,
                _ => {}
            }
        }
    }
    let window = state.context.window_len();
    let duties: Vec<Option<Duty>> = (0..window).map(|i| duty_at(state, e, i)).collect();
    let absent: Vec<bool> = (0..window)
        .map(|i| matches!(state.cells[e][i], Cell::FixedOff { absence: true }))
        .collect();
    let events = sequence_events(
        &duties,
        &absent,
        &state.dates,
        state.context.month_indices(),
    );
    cost + events.cost() * state.scoring.weights.ergonomics
}

fn local_cost(state: &State, e: usize, aggregate: &Aggregate) -> f64 {
    match state.scoring.profile {
        ScoringProfile::Baseline => local_cost_baseline(state, e, aggregate),
        ScoringProfile::Balanced => local_cost_balanced(state, e, aggregate),
    }
}

/// Bewertung bis Phase 6 (unverändert erhalten für den Vorher-Nachher-Vergleich).
fn local_cost_baseline(state: &State, e: usize, aggregate: &Aggregate) -> f64 {
    if !aggregate.plannable {
        return 0.0;
    }
    let mut cost = (aggregate.total_h - aggregate.target_h).max(0.0) * W_OVER_TARGET_PER_HOUR
        + (aggregate.target_h - aggregate.total_h).max(0.0) * W_UNDER_TARGET_PER_HOUR;

    // Gleichmäßige Verteilung über die berechtigten Positionen.
    let permitted: Vec<usize> = (0..state.positions.len())
        .filter(|&p| state.permitted[e][p])
        .collect();
    if permitted.len() > 1 {
        let mut counts = vec![0u32; state.positions.len()];
        for i in state.context.month_indices() {
            match &state.cells[e][i] {
                Cell::Assigned(p, _) => counts[*p] += 1,
                Cell::FixedWork {
                    position: Some(p), ..
                } => counts[*p] += 1,
                _ => {}
            }
        }
        let total: u32 = permitted.iter().map(|&p| counts[p]).sum();
        let mean = total as f64 / permitted.len() as f64;
        for &p in &permitted {
            let diff = counts[p] as f64 - mean;
            cost += diff * diff * W_POSITION_BALANCE;
        }
    }

    let window = state.context.window_len() as isize;
    let work =
        |i: isize| -> bool { i >= 0 && i < window && state.work_at(e, i as usize).is_some() };
    let night = |i: isize| -> bool {
        i >= 0
            && i < window
            && state
                .work_at(e, i as usize)
                .is_some_and(|(_, _, night, _)| night)
    };

    for i in state.context.month_indices() {
        let ii = i as isize;
        if state.cells[e][i].is_assigned() {
            match state.soft_wishes[e][i] {
                Some(WishPriority::Wichtig) => cost += W_WISH_IMPORTANT,
                Some(WishPriority::Normal) => cost += W_WISH_NORMAL,
                _ => {}
            }
        }
        if let Some((shift, position, start, is_night)) = shift_key(state, e, i) {
            if let Some((next_shift, next_position, next_start, next_night)) = (i + 1
                < state.context.window_len())
            .then(|| shift_key(state, e, i + 1))
            .flatten()
            {
                if shift != next_shift {
                    cost += W_SHIFT_CHANGE;
                } else if position != next_position {
                    cost += W_POSITION_CHANGE;
                }
                if !is_night && !next_night && next_start < start {
                    cost += W_BACKWARD_ROTATION;
                }
            }
            if is_night && !night(ii - 1) && !night(ii + 1) {
                cost += W_SINGLE_NIGHT;
            }
            if is_night && night(ii - 1) && night(ii - 2) {
                cost += W_THIRD_NIGHT;
            }
            if !work(ii - 1) && !work(ii + 1) {
                cost += W_ISOLATED_WORK;
            }
            let mut run = 1;
            while run < 7 && work(ii - run as isize) {
                run += 1;
            }
            if run == 6 {
                cost += W_SIXTH_DAY;
            }
        } else {
            let absent = matches!(state.cells[e][i], Cell::FixedOff { absence: true });
            if !absent && work(ii - 1) && work(ii + 1) {
                cost += W_ISOLATED_FREE;
            }
        }
        let date = state.context.date_at(i);
        if date.weekday() == Weekday::Sat && is_weekend(date) && work(ii) != work(ii + 1) {
            cost += W_SPLIT_WEEKEND;
        }
    }
    cost
}

fn global_cost(state: &State, aggregates: &[Aggregate], counts: &[Counts]) -> f64 {
    match state.scoring.profile {
        ScoringProfile::Baseline => global_cost_baseline(aggregates),
        ScoringProfile::Balanced => {
            dimension_costs(&state.pools, counts).weighted(&state.pools, &state.scoring.weights)
        }
    }
}

/// Bewertung bis Phase 6 (unverändert erhalten für den Vorher-Nachher-Vergleich).
fn global_cost_baseline(aggregates: &[Aggregate]) -> f64 {
    let plannable: Vec<&Aggregate> = aggregates
        .iter()
        .filter(|a| a.plannable && a.target_h > 0.0)
        .collect();
    if plannable.is_empty() {
        return 0.0;
    }
    let mut cost = 0.0;
    let quotas: Vec<f64> = plannable.iter().map(|a| a.total_h / a.target_h).collect();
    let mean = quotas.iter().sum::<f64>() / quotas.len() as f64;
    for (aggregate, quota) in plannable.iter().zip(&quotas) {
        let shifts_off = (quota - mean) * aggregate.target_h / 8.0;
        cost += shifts_off * shifts_off * W_FAIRNESS;
    }
    let pool: Vec<&&Aggregate> = plannable.iter().filter(|a| a.night_capable).collect();
    let pool_shifts: u32 = pool.iter().map(|a| a.shifts).sum();
    let pool_nights: u32 = pool.iter().map(|a| a.nights).sum();
    if pool_shifts > 0 {
        let ratio = pool_nights as f64 / pool_shifts as f64;
        for aggregate in &pool {
            let diff = aggregate.nights as f64 - aggregate.shifts as f64 * ratio;
            cost += diff * diff * W_NIGHT_SHARE;
        }
    }
    let mean_weekends =
        plannable.iter().map(|a| a.weekends as f64).sum::<f64>() / plannable.len() as f64;
    for aggregate in &plannable {
        let diff = aggregate.weekends as f64 - mean_weekends;
        cost += diff * diff * W_WEEKEND_BALANCE;
    }
    cost
}

#[derive(Debug, Clone)]
struct Evaluator {
    aggregates: Vec<Aggregate>,
    counts: Vec<Counts>,
    locals: Vec<f64>,
}

impl Evaluator {
    fn new(state: &State) -> Evaluator {
        let aggregates: Vec<Aggregate> = (0..state.employees.len())
            .map(|e| aggregate(state, e))
            .collect();
        let counts = (0..state.employees.len())
            .map(|e| counts_of(state, e, &aggregates[e]))
            .collect();
        let locals = (0..state.employees.len())
            .map(|e| local_cost(state, e, &aggregates[e]))
            .collect();
        Evaluator {
            aggregates,
            counts,
            locals,
        }
    }

    fn refresh(&mut self, state: &State, e: usize) {
        self.aggregates[e] = aggregate(state, e);
        self.counts[e] = counts_of(state, e, &self.aggregates[e]);
        self.locals[e] = local_cost(state, e, &self.aggregates[e]);
    }

    fn total(&self, state: &State) -> f64 {
        self.locals.iter().sum::<f64>()
            + global_cost(state, &self.aggregates, &self.counts)
            + state.total_missing() as f64
                * match state.scoring.profile {
                    ScoringProfile::Baseline => W_UNFILLED,
                    ScoringProfile::Balanced => W_UNFILLED_BALANCED,
                }
    }
}

// ---------------------------------------------------------------------------
// Generierung
// ---------------------------------------------------------------------------

/// Standardgenerierung mit dem ausgewogenen Bewertungsprofil.
pub fn generate_positions(
    input: &PositionPlanningInput,
    search: &PositionSearchConfig,
    progress: &mut dyn FnMut(Progress),
) -> Result<PositionGeneratedPlan, String> {
    generate_positions_with(input, search, &Scoring::default(), progress)
}

/// Generierung mit wählbarem Bewertungsprofil und Gewichten (Tests,
/// Vorher-Nachher-Vergleich).
pub fn generate_positions_with(
    input: &PositionPlanningInput,
    search: &PositionSearchConfig,
    scoring: &Scoring,
    progress: &mut dyn FnMut(Progress),
) -> Result<PositionGeneratedPlan, String> {
    let mut report = |phase: &str, percent: u8, message: String| {
        progress(Progress {
            phase: phase.to_string(),
            percent,
            message,
        })
    };
    report(
        "laden",
        5,
        "Positionen und Berechtigungen vorbereiten".into(),
    );
    let mut state = State::new(input, *scoring)?;
    let mut rng = ChaCha8Rng::seed_from_u64(search.seed);

    construct(&mut state, &mut rng, &mut report);
    let iterations = improve(&mut state, &mut rng, search, &mut report);

    report("abschluss", 95, "Ergebnis zusammenstellen".into());
    let cost = Evaluator::new(&state).total(&state);
    let unfilled = state.diagnose();
    Ok(PositionGeneratedPlan {
        assignments: state.assignments(),
        unfilled,
        iterations,
        cost,
        seed: search.seed,
    })
}

/// Begründungen für offene Positionen eines beliebigen Entwurfs.
pub fn diagnose_position_assignments(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> Result<Vec<PositionSlotDiagnosis>, String> {
    let mut state = State::new(input, Scoring::default())?;
    for assignment in assignments {
        let (Some(e), Some(i), Some(p)) = (
            state
                .employees
                .iter()
                .position(|employee| employee.id == assignment.employee_id),
            state.context.index_of(assignment.date),
            state
                .positions
                .iter()
                .position(|position| position.id == assignment.position_id),
        ) else {
            continue;
        };
        if state.cells[e][i] == Cell::Empty && state.is_month_index(i) {
            state.set_cell(e, i, Cell::Assigned(p, assignment.source));
        }
    }
    Ok(state.diagnose())
}

fn construct(state: &mut State, rng: &mut ChaCha8Rng, report: &mut dyn FnMut(&str, u8, String)) {
    let mut evaluator = Evaluator::new(state);
    let month: Vec<usize> = state.context.month_indices().collect();
    let days = month.len().max(1);

    for (position_in_month, &i) in month.iter().enumerate() {
        report(
            "konstruktion",
            10 + (position_in_month * 45 / days) as u8,
            format!("Tag {} von {days}", position_in_month + 1),
        );
        let mut stuck = vec![false; state.positions.len()];
        loop {
            let mut best: Option<(usize, Vec<usize>, f64)> = None;
            for (p, &is_stuck) in stuck.iter().enumerate() {
                let missing = state.missing(i, p);
                if missing == 0 || is_stuck {
                    continue;
                }
                let candidates: Vec<usize> = (0..state.employees.len())
                    .filter(|&e| state.check_assign(e, i, p).is_ok())
                    .collect();
                let scarcity = candidates.len() as f64 / missing as f64;
                if best.as_ref().is_none_or(|(_, _, b)| scarcity < *b) {
                    best = Some((p, candidates, scarcity));
                }
            }
            let Some((p, mut candidates, _)) = best else {
                break;
            };
            if candidates.is_empty() {
                stuck[p] = true;
                continue;
            }
            candidates.shuffle(rng);
            let before = evaluator.total(state);
            let mut chosen: Option<(usize, f64)> = None;
            for &e in &candidates {
                state.set_cell(e, i, Cell::Assigned(p, Source::Generated));
                evaluator.refresh(state, e);
                let delta = evaluator.total(state) - before;
                state.set_cell(e, i, Cell::Empty);
                evaluator.refresh(state, e);
                if chosen.is_none_or(|(_, d)| delta < d) {
                    chosen = Some((e, delta));
                }
            }
            let (e, _) = chosen.expect("Kandidaten vorhanden");
            state.set_cell(e, i, Cell::Assigned(p, Source::Generated));
            evaluator.refresh(state, e);
        }
    }
}

/// Änderungsprotokoll eines Suchzugs.
struct Change {
    log: Vec<(usize, usize, Cell)>,
}

impl Change {
    fn set(&mut self, state: &mut State, e: usize, i: usize, cell: Cell) {
        self.log.push((e, i, state.cells[e][i].clone()));
        state.set_cell(e, i, cell);
    }

    fn employees(&self) -> Vec<usize> {
        let mut employees: Vec<usize> = self.log.iter().map(|(e, _, _)| *e).collect();
        employees.sort_unstable();
        employees.dedup();
        employees
    }

    fn is_valid(&self, state: &State) -> bool {
        for &e in &self.employees() {
            if !state.within_cap(e) || !state.sequence_ok(e) {
                return false;
            }
            for &(x, i, _) in &self.log {
                if x != e {
                    continue;
                }
                if let Cell::Assigned(p, _) = state.cells[e][i] {
                    if !state.employees[e].is_plannable()
                        || !state.permitted[e][p]
                        || !state.is_month_index(i)
                        || state.positions[p].demand[state.day(i)] == 0
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn revert(self, state: &mut State) {
        for (e, i, cell) in self.log.into_iter().rev() {
            state.set_cell(e, i, cell);
        }
    }
}

fn improve(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    search: &PositionSearchConfig,
    report: &mut dyn FnMut(&str, u8, String),
) -> u32 {
    let month: Vec<usize> = state.context.month_indices().collect();
    if state.employees.len() < 2 || month.is_empty() || state.positions.is_empty() {
        return 0;
    }
    let started = Instant::now();
    let budget = std::time::Duration::from_millis(search.time_budget_ms);
    let mut evaluator = Evaluator::new(state);
    let mut current = evaluator.total(state);
    let mut best_cost = current;
    let mut best_cells = state.cells.clone();
    let balanced = state.scoring.profile == ScoringProfile::Balanced;
    let (t_start, t_end) = if balanced {
        let unit = state.scoring.weights.unit;
        (unit * T_START_FRACTION, unit * T_END_FRACTION)
    } else {
        (60.0f64, 0.5f64)
    };

    let mut iteration = 0;
    while iteration < search.max_iterations {
        if iteration % 500 == 0 {
            let percent = 55 + (iteration as u64 * 40 / search.max_iterations.max(1) as u64) as u8;
            report(
                "optimierung",
                percent,
                format!("Iteration {iteration} von {}", search.max_iterations),
            );
            if started.elapsed() > budget {
                break;
            }
        }
        let temperature = t_start
            * (t_end / t_start).powf(iteration as f64 / search.max_iterations.max(1) as f64);
        iteration += 1;

        let mut change = Change { log: Vec::new() };
        let roll: f64 = rng.random();
        let built = if balanced {
            if state.total_missing() > 0 && roll < 0.20 {
                repair_move(state, rng, &month, &mut change)
            } else if roll < 0.28 {
                wish_move(state, rng, &month, &mut change)
            } else if roll < 0.28 + FAIRNESS_MOVE_SHARE {
                fairness_move(state, &evaluator, rng, &month, &mut change)
            } else if roll < 0.78 {
                move_move(state, rng, &month, &mut change)
            } else if roll < 0.90 {
                swap_move(state, rng, &month, &mut change)
            } else {
                block_swap_move(state, rng, &month, &mut change)
            }
        } else if state.total_missing() > 0 && roll < 0.25 {
            repair_move(state, rng, &month, &mut change)
        } else if roll < 0.35 {
            wish_move(state, rng, &month, &mut change)
        } else if roll < 0.60 {
            move_move(state, rng, &month, &mut change)
        } else if roll < 0.82 {
            swap_move(state, rng, &month, &mut change)
        } else {
            block_swap_move(state, rng, &month, &mut change)
        };
        if !built || change.log.is_empty() || !change.is_valid(state) {
            change.revert(state);
            continue;
        }
        let touched = change.employees();
        for &e in &touched {
            evaluator.refresh(state, e);
        }
        let candidate = evaluator.total(state);
        let delta = candidate - current;
        if delta <= 0.0 || rng.random::<f64>() < (-delta / temperature).exp() {
            current = candidate;
            if current < best_cost - 1e-9 {
                best_cost = current;
                best_cells = state.cells.clone();
            }
        } else {
            change.revert(state);
            for &e in &touched {
                evaluator.refresh(state, e);
            }
        }
    }

    // Besten Stand wiederherstellen.
    for e in 0..state.employees.len() {
        for i in state.context.month_indices() {
            if state.cells[e][i] != best_cells[e][i] {
                state.set_cell(e, i, Cell::Empty);
                if best_cells[e][i].is_assigned() {
                    state.set_cell(e, i, best_cells[e][i].clone());
                }
            }
        }
    }
    iteration
}

fn random_assigned(
    state: &State,
    rng: &mut ChaCha8Rng,
    month: &[usize],
) -> Option<(usize, usize, usize)> {
    for _ in 0..20 {
        let e = rng.random_range(0..state.employees.len());
        let i = month[rng.random_range(0..month.len())];
        if let Cell::Assigned(p, Source::Generated) = state.cells[e][i] {
            return Some((e, i, p));
        }
    }
    None
}

/// Dienst an einen anderen, an diesem Tag freien Mitarbeiter abgeben.
fn move_move(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let Some((e, i, p)) = random_assigned(state, rng, month) else {
        return false;
    };
    let f = rng.random_range(0..state.employees.len());
    if f == e || state.cells[f][i] != Cell::Empty {
        return false;
    }
    change.set(state, e, i, Cell::Empty);
    change.set(state, f, i, Cell::Assigned(p, Source::Generated));
    true
}

/// Zwei Mitarbeiter tauschen am selben Tag ihre Positionen.
fn swap_move(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let Some((e, i, p)) = random_assigned(state, rng, month) else {
        return false;
    };
    let f = rng.random_range(0..state.employees.len());
    if f == e {
        return false;
    }
    match state.cells[f][i] {
        Cell::Assigned(q, Source::Generated) if q != p => {
            change.set(state, e, i, Cell::Assigned(q, Source::Generated));
            change.set(state, f, i, Cell::Assigned(p, Source::Generated));
            true
        }
        _ => false,
    }
}

/// Zwei Mitarbeiter tauschen ihre Dienste an 2–3 aufeinanderfolgenden Tagen.
fn block_swap_move(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let e = rng.random_range(0..state.employees.len());
    let f = rng.random_range(0..state.employees.len());
    let length = rng.random_range(2..=3usize);
    if e == f || month.len() < length {
        return false;
    }
    let start = month[rng.random_range(0..=month.len() - length)];
    let range = start..start + length;
    let swappable =
        |cell: &Cell| matches!(cell, Cell::Empty | Cell::Assigned(_, Source::Generated));
    if !range
        .clone()
        .all(|i| swappable(&state.cells[e][i]) && swappable(&state.cells[f][i]))
        || range
            .clone()
            .all(|i| state.cells[e][i] == state.cells[f][i])
    {
        return false;
    }
    for i in range {
        let (a, b) = (state.cells[e][i].clone(), state.cells[f][i].clone());
        if a != b {
            change.set(state, e, i, Cell::Empty);
            change.set(state, f, i, Cell::Empty);
            if b != Cell::Empty {
                change.set(state, e, i, b);
            }
            if a != Cell::Empty {
                change.set(state, f, i, a);
            }
        }
    }
    true
}

/// Dienst auf einem Wunschtag an einen freien Mitarbeiter abgeben.
fn wish_move(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let mut cells = Vec::new();
    for e in 0..state.employees.len() {
        for &i in month {
            if let (Cell::Assigned(p, Source::Generated), Some(_)) =
                (&state.cells[e][i], state.soft_wishes[e][i])
            {
                cells.push((e, i, *p));
            }
        }
    }
    let Some(&(e, i, p)) = cells.choose(rng) else {
        return false;
    };
    let candidates: Vec<usize> = (0..state.employees.len())
        .filter(|&f| f != e && state.cells[f][i] == Cell::Empty)
        .collect();
    let Some(&f) = candidates.choose(rng) else {
        return false;
    };
    change.set(state, e, i, Cell::Empty);
    change.set(state, f, i, Cell::Assigned(p, Source::Generated));
    true
}

/// Gezielter Fairnesszug (Profil Balanced): Ein Dienst wandert vom Mitarbeiter
/// mit der größten Überlast zum Mitarbeiter mit der größten Unterlast – je
/// nach Zufall in einem der fünf Bereiche (Stunden, Nacht, Samstag, Sonntag,
/// Position), jeweils nur innerhalb der Vergleichsgruppe und gemessen am
/// fairen Anteil nach Verfügbarkeit. Wo beide am selben Tag arbeiten, kann
/// statt einer Verschiebung getauscht werden (Stunden bleiben gleich). Die
/// Gültigkeit (Berechtigung, Regeln, Obergrenze) prüft wie bei jedem Zug
/// `Change::is_valid`.
fn fairness_move(
    state: &mut State,
    ev: &Evaluator,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let n = state.employees.len();
    // Mit Feiertagen im Monat kommt ein sechster Bereich hinzu; ohne Feiertage
    // bleibt der Zufallsstrom (und damit das Ergebnis) unverändert.
    let dimensions = if state.pools.holiday.iter().any(|&m| m) {
        6
    } else {
        5
    };
    let dimension = rng.random_range(0..dimensions);
    let mut focus_position = None;

    // Mitglieder der Vergleichsgruppe und Abweichung vom fairen Anteil (Dienste).
    let (members, deviation): (Vec<usize>, Vec<f64>) = {
        let pools = &state.pools;
        let share = |member: &[bool], fair: &[f64], count: &dyn Fn(usize) -> f64| {
            let list: Vec<usize> = (0..n).filter(|&e| member[e]).collect();
            let dev = list.iter().map(|&e| count(e) - fair[e]).collect();
            (list, dev)
        };
        match dimension {
            0 => {
                let list: Vec<usize> = (0..n).filter(|&e| pools.hours[e]).collect();
                let mean = list.iter().map(|&e| ev.counts[e].total_h).sum::<f64>()
                    / list.len().max(1) as f64;
                let dev = list
                    .iter()
                    .map(|&e| (ev.counts[e].total_h - mean) / HOURS_PER_DUTY)
                    .collect();
                (list, dev)
            }
            1 => share(&pools.night, &pools.fair_nights, &|e| {
                ev.counts[e].nights as f64
            }),
            2 => share(&pools.saturday, &pools.fair_saturdays, &|e| {
                ev.counts[e].saturdays as f64
            }),
            3 => share(&pools.sunday, &pools.fair_sundays, &|e| {
                ev.counts[e].sundays as f64
            }),
            5 => share(&pools.holiday, &pools.fair_holidays, &|e| {
                ev.counts[e].holidays as f64
            }),
            _ => {
                let candidates: Vec<usize> = (0..state.positions.len())
                    .filter(|&p| pools.position_pool[p].len() >= 2)
                    .collect();
                let Some(&p) = candidates.choose(rng) else {
                    return false;
                };
                focus_position = Some(p);
                let list = pools.position_pool[p].clone();
                let dev = list
                    .iter()
                    .map(|&e| ev.counts[e].positions[p] as f64 - pools.fair_position[p][e])
                    .collect();
                (list, dev)
            }
        }
    };
    if members.len() < 2 {
        return false;
    }
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by(|&a, &b| {
        deviation[b]
            .partial_cmp(&deviation[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(members[a].cmp(&members[b]))
    });
    let top = rng.random_range(0..order.len().min(2));
    let bottom = rng.random_range(0..order.len().min(2));
    let (rich_k, poor_k) = (order[top], order[order.len() - 1 - bottom]);
    let (rich, poor) = (members[rich_k], members[poor_k]);
    if rich == poor || deviation[rich_k] - deviation[poor_k] < 0.5 {
        return false;
    }

    // Kandidatentage: Dienste des Überlasteten, die der Unterlastete
    // übernehmen darf (frei) oder per Tausch (nur wo die Stunden gleich bleiben).
    let mut options: Vec<(usize, usize, Option<usize>)> = Vec::new();
    for &i in month {
        let Cell::Assigned(q, Source::Generated) = state.cells[rich][i] else {
            continue;
        };
        let relevant = match dimension {
            0 => true,
            1 => state.positions[q].night,
            2 => state.rule_weekdays[i] == Weekday::Sat,
            3 => state.rule_weekdays[i] == Weekday::Sun,
            5 => state.is_holiday[i],
            _ => Some(q) == focus_position,
        };
        if !relevant || !state.permitted[poor][q] {
            continue;
        }
        match state.cells[poor][i] {
            Cell::Empty => options.push((i, q, None)),
            Cell::Assigned(r, Source::Generated)
                if r != q
                    && state.permitted[rich][r]
                    && match dimension {
                        1 => !state.positions[r].night,
                        4 => true,
                        _ => false,
                    } =>
            {
                options.push((i, q, Some(r)))
            }
            _ => {}
        }
    }
    let Some(&(i, q, other)) = options.choose(rng) else {
        return false;
    };
    change.set(
        state,
        rich,
        i,
        other.map_or(Cell::Empty, |r| Cell::Assigned(r, Source::Generated)),
    );
    change.set(state, poor, i, Cell::Assigned(q, Source::Generated));
    true
}

/// Offene Position besetzen, ggf. über eine Verdrängungskette der Tiefe 1.
fn repair_move(
    state: &mut State,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let open: Vec<(usize, usize)> = month
        .iter()
        .flat_map(|&i| (0..state.positions.len()).map(move |p| (i, p)))
        .filter(|&(i, p)| state.missing(i, p) > 0)
        .collect();
    let Some(&(i, p)) = open.choose(rng) else {
        return false;
    };
    let mut employees: Vec<usize> = (0..state.employees.len()).collect();
    employees.shuffle(rng);

    for &f in &employees {
        if state.check_assign(f, i, p).is_ok() {
            change.set(state, f, i, Cell::Assigned(p, Source::Generated));
            return true;
        }
    }
    for &f in &employees {
        if !state.employees[f].is_plannable()
            || !state.permitted[f][p]
            || state.cells[f][i] != Cell::Empty
        {
            continue;
        }
        let mut nearby: Vec<usize> = month
            .iter()
            .copied()
            .filter(|&j| j != i && (j as isize - i as isize).abs() <= 3)
            .filter(|&j| matches!(state.cells[f][j], Cell::Assigned(_, Source::Generated)))
            .collect();
        nearby.shuffle(rng);
        for j in nearby {
            let Cell::Assigned(released, _) = state.cells[f][j] else {
                continue;
            };
            change.set(state, f, j, Cell::Empty);
            if state.check_assign(f, i, p).is_ok() {
                change.set(state, f, i, Cell::Assigned(p, Source::Generated));
                let mut others: Vec<usize> =
                    (0..state.employees.len()).filter(|&g| g != f).collect();
                others.shuffle(rng);
                for g in others {
                    if state.check_assign(g, j, released).is_ok() {
                        change.set(state, g, j, Cell::Assigned(released, Source::Generated));
                        break;
                    }
                }
                return true;
            }
            let (e, idx, cell) = change.log.pop().expect("gerade gesetzt");
            state.set_cell(e, idx, cell);
        }
    }
    false
}

/// Wochentag als Hilfsfunktion für Tests.
#[cfg(test)]
pub(crate) fn weekday_of(date: NaiveDate) -> Weekday {
    date.weekday()
}
