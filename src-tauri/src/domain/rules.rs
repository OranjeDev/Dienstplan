//! Planungszustand des Generators und inkrementelle Prüfung der harten Regeln.
//!
//! Diese Prüfungen werden ausschließlich vom Generator verwendet. Die
//! unabhängige Validierung (`validate.rs`) prüft dieselben fachlichen Regeln
//! mit einer eigenen Implementierung über den vollständigen Plan.

use super::calendar::{iso_week, shift_end_minute, shift_start_minute, MonthContext};
use super::model::{
    EntryKind, PlanEmployee, PlannerConfig, PlanningInput, ShiftKind, Source, WishPriority,
};
use super::targets::{compute_target, EmployeeTarget};
use serde::{Deserialize, Serialize};

/// Zustand einer Zelle (Mitarbeiter × Tag im Ladefenster).
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    /// Bestehender Eintrag aus `shifts` – wird nie verändert.
    Fixed(EntryKind),
    /// Fest-Freiwunsch ohne bestehenden Eintrag – darf nicht belegt werden.
    Blocked,
    /// Entwurfsdienst.
    Assigned(ShiftKind, Source),
}

impl Cell {
    pub fn work(&self) -> Option<ShiftKind> {
        match self {
            Cell::Fixed(EntryKind::Work(kind)) => Some(*kind),
            Cell::Assigned(kind, _) => Some(*kind),
            _ => None,
        }
    }

    pub fn is_assigned(&self) -> bool {
        matches!(self, Cell::Assigned(..))
    }
}

/// Grund, warum ein Mitarbeiter eine Stelle nicht übernehmen kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RejectReason {
    NotPlannable,
    NotAllowed,
    Absence,
    FestWish,
    Occupied,
    CapReached,
    RestTime,
    NightBlockRest,
    ConsecutiveDays,
    ConsecutiveNights,
    WeeklyShifts,
    OutsideMonth,
}

impl RejectReason {
    pub fn label(self) -> &'static str {
        match self {
            RejectReason::NotPlannable => "nicht planbar (ausgeschlossen/inaktiv/0 h)",
            RejectReason::NotAllowed => "keine Berechtigung",
            RejectReason::Absence => "Urlaub/Krank",
            RejectReason::FestWish => "Fest-Freiwunsch",
            RejectReason::Occupied => "bereits eingeteilt/fixiert",
            RejectReason::CapReached => "Stundenobergrenze erreicht",
            RejectReason::RestTime => "11-h-Ruhezeit",
            RejectReason::NightBlockRest => "2 freie Tage nach Nachtblock",
            RejectReason::ConsecutiveDays => "max. Arbeitstage am Stück",
            RejectReason::ConsecutiveNights => "max. Nächte am Stück",
            RejectReason::WeeklyShifts => "max. Dienste pro ISO-Woche",
            RejectReason::OutsideMonth => "außerhalb des Planungsmonats",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlanState {
    pub context: MonthContext,
    pub config: PlannerConfig,
    pub employees: Vec<PlanEmployee>,
    pub targets: Vec<EmployeeTarget>,
    /// `cells[e][i]`: Mitarbeiter `e`, Fensterindex `i`.
    pub cells: Vec<Vec<Cell>>,
    /// Weiche Freiwünsche (Normal/Wichtig) je Mitarbeiter und Fensterindex.
    pub soft_wishes: Vec<Vec<Option<WishPriority>>>,
    /// Anzahl Entwurfsdienste im Monat je Mitarbeiter.
    pub planned: Vec<u32>,
    /// Höchstzahl neuer Dienste je Mitarbeiter (Obergrenze Soll + 8 h).
    pub max_new: Vec<u32>,
    /// Besetzung (fixiert + Entwurf) je Monatstag und Schicht.
    pub coverage: Vec<[u32; 4]>,
    /// ISO-Woche je Fensterindex.
    iso_weeks: Vec<(i32, u32)>,
}

impl PlanState {
    pub fn new(input: &PlanningInput) -> Result<PlanState, String> {
        let context = MonthContext::new(input.year, input.month)?;
        let window = context.window_len();

        let mut employees = input.employees.clone();
        employees.sort_by(|a, b| a.id.cmp(&b.id));

        let targets: Vec<EmployeeTarget> = employees
            .iter()
            .map(|employee| compute_target(employee, &context, &input.fixed, &input.config))
            .collect();

        let shift_hours = input.config.shift_def(ShiftKind::Early).hours();
        let max_new = targets
            .iter()
            .map(|target| target.max_new_shifts(shift_hours))
            .collect();

        let mut cells = vec![vec![Cell::Empty; window]; employees.len()];
        let mut soft_wishes = vec![vec![None; window]; employees.len()];
        let mut coverage = vec![[0u32; 4]; context.days_in_month];

        let index_of_employee = |id: &str| employees.iter().position(|employee| employee.id == id);

        for entry in &input.fixed {
            let (Some(e), Some(i)) = (
                index_of_employee(&entry.employee_id),
                context.index_of(entry.date),
            ) else {
                continue;
            };
            cells[e][i] = Cell::Fixed(entry.kind.clone());
            if let (EntryKind::Work(kind), true) = (&entry.kind, context.contains(entry.date)) {
                coverage[i - context.month_start_index()][kind.index()] += 1;
            }
        }

        for wish in &input.wishes {
            let (Some(e), Some(i)) = (
                index_of_employee(&wish.employee_id),
                context.index_of(wish.date),
            ) else {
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

        let iso_weeks = (0..window).map(|i| iso_week(context.date_at(i))).collect();

        Ok(PlanState {
            context,
            config: input.config.clone(),
            employees,
            targets,
            cells,
            soft_wishes,
            planned: vec![0; input.employees.len()],
            max_new,
            coverage,
            iso_weeks,
        })
    }

    pub fn window_len(&self) -> usize {
        self.context.window_len()
    }

    pub fn is_month_index(&self, i: usize) -> bool {
        self.context.month_indices().contains(&i)
    }

    pub fn work(&self, e: usize, i: isize) -> Option<ShiftKind> {
        if i < 0 || i as usize >= self.window_len() {
            return None;
        }
        self.cells[e][i as usize].work()
    }

    fn is_night(&self, e: usize, i: isize) -> bool {
        self.work(e, i) == Some(ShiftKind::Night)
    }

    /// Setzt eine Zelle und pflegt Zähler und Besetzung.
    /// Darf nur zwischen `Empty` und `Assigned` wechseln.
    pub fn set_cell(&mut self, e: usize, i: usize, cell: Cell) {
        debug_assert!(matches!(self.cells[e][i], Cell::Empty | Cell::Assigned(..)));
        debug_assert!(matches!(cell, Cell::Empty | Cell::Assigned(..)));
        let month_offset = i.checked_sub(self.context.month_start_index());

        if let Cell::Assigned(kind, _) = self.cells[e][i] {
            self.planned[e] -= 1;
            if let Some(day) = month_offset {
                self.coverage[day][kind.index()] -= 1;
            }
        }
        if let Cell::Assigned(kind, _) = cell {
            self.planned[e] += 1;
            if let Some(day) = month_offset {
                self.coverage[day][kind.index()] += 1;
            }
        }
        self.cells[e][i] = cell;
    }

    /// Fehlende Besetzung einer Schicht an einem Fensterindex (Monatstag).
    pub fn missing(&self, i: usize, kind: ShiftKind) -> u32 {
        let day = i - self.context.month_start_index();
        self.config
            .demand_on(kind, self.context.date_at(i))
            .saturating_sub(self.coverage[day][kind.index()])
    }

    pub fn total_missing(&self) -> u32 {
        self.context
            .month_indices()
            .map(|i| {
                ShiftKind::ALL
                    .iter()
                    .map(|kind| self.missing(i, *kind))
                    .sum::<u32>()
            })
            .sum()
    }

    /// Prüft, ob Mitarbeiter `e` an Index `i` die Schicht `kind` neu erhalten darf.
    pub fn check_assign(
        &mut self,
        e: usize,
        i: usize,
        kind: ShiftKind,
    ) -> Result<(), RejectReason> {
        if !self.is_month_index(i) {
            return Err(RejectReason::OutsideMonth);
        }
        let employee = &self.employees[e];
        if !employee.is_plannable() {
            return Err(RejectReason::NotPlannable);
        }
        if !employee.allowed.contains(kind) {
            return Err(RejectReason::NotAllowed);
        }
        match &self.cells[e][i] {
            Cell::Empty => {}
            Cell::Fixed(entry) if entry.is_absence() => return Err(RejectReason::Absence),
            Cell::Blocked => return Err(RejectReason::FestWish),
            _ => return Err(RejectReason::Occupied),
        }
        if self.planned[e] >= self.max_new[e] {
            return Err(RejectReason::CapReached);
        }

        self.cells[e][i] = Cell::Assigned(kind, Source::Generated);
        let violation = self.entry_violation(e, i);
        self.cells[e][i] = Cell::Empty;

        match violation {
            Some(reason) => Err(reason),
            None => Ok(()),
        }
    }

    /// Prüft alle zeitlichen Regeln, an denen der Arbeitseintrag an `i` beteiligt ist.
    pub fn entry_violation(&self, e: usize, i: usize) -> Option<RejectReason> {
        let config = &self.config;
        let ii = i as isize;
        let kind = self.cells[e][i].work()?;
        let date = self.context.date_at(i);
        let def = config.shift_def(kind);

        // 1. Mindestruhezeit zu Vor- und Folgetag (absolute Minutenachse).
        if let Some(previous) = self.work(e, ii - 1) {
            let previous_end =
                shift_end_minute(self.context.date_at(i - 1), &config.shift_def(previous));
            if shift_start_minute(date, &def) - previous_end < config.min_rest_min {
                return Some(RejectReason::RestTime);
            }
        }
        if let Some(next) = self.work(e, ii + 1) {
            let next_start =
                shift_start_minute(self.context.date_at(i + 1), &config.shift_def(next));
            if next_start - shift_end_minute(date, &def) < config.min_rest_min {
                return Some(RejectReason::RestTime);
            }
        }

        // 2. Freie Tage nach dem letzten Nachtdienst eines Blocks.
        let free_days = config.free_days_after_night_block as isize;
        if kind == ShiftKind::Night && !self.is_night(e, ii + 1) {
            for k in 1..=free_days {
                if self.work(e, ii + k).is_some() {
                    return Some(RejectReason::NightBlockRest);
                }
            }
        }
        for k in 1..=free_days {
            let block_end = ii - k;
            if self.is_night(e, block_end) && !self.is_night(e, block_end + 1) {
                return Some(RejectReason::NightBlockRest);
            }
        }

        // 3. Nächte am Stück.
        if kind == ShiftKind::Night {
            let mut run = 1;
            let mut k = ii - 1;
            while self.is_night(e, k) {
                run += 1;
                k -= 1;
            }
            k = ii + 1;
            while self.is_night(e, k) {
                run += 1;
                k += 1;
            }
            if run > config.max_consecutive_nights {
                return Some(RejectReason::ConsecutiveNights);
            }
        }

        // 4. Arbeitstage am Stück.
        let mut run = 1;
        let mut k = ii - 1;
        while self.work(e, k).is_some() {
            run += 1;
            k -= 1;
        }
        k = ii + 1;
        while self.work(e, k).is_some() {
            run += 1;
            k += 1;
        }
        if run > config.max_consecutive_days {
            return Some(RejectReason::ConsecutiveDays);
        }

        // 5. Dienste pro ISO-Woche.
        let week = self.iso_weeks[i];
        let count = (0..self.window_len())
            .filter(|&j| self.iso_weeks[j] == week && self.cells[e][j].work().is_some())
            .count() as u32;
        if count > config.max_shifts_per_iso_week {
            return Some(RejectReason::WeeklyShifts);
        }

        None
    }

    /// Alle Entwurfsdienste von `e` im Bereich [lo, hi] verletzen keine Regel.
    pub fn range_ok(&self, e: usize, lo: isize, hi: isize) -> bool {
        let lo = lo.max(0) as usize;
        let hi = (hi.max(0) as usize).min(self.window_len() - 1);
        (lo..=hi).all(|i| !self.cells[e][i].is_assigned() || self.entry_violation(e, i).is_none())
    }

    /// Ermittelt, warum eine Stelle nicht besetzt werden kann
    /// (Anzahl der Mitarbeiter je Ablehnungsgrund).
    pub fn diagnose_slot(&mut self, i: usize, kind: ShiftKind) -> Vec<(RejectReason, u32)> {
        let mut counts: std::collections::BTreeMap<RejectReason, u32> = Default::default();
        for e in 0..self.employees.len() {
            if !self.employees[e].active {
                continue;
            }
            if let Err(reason) = self.check_assign(e, i, kind) {
                *counts.entry(reason).or_default() += 1;
            }
        }
        counts.into_iter().collect()
    }

    /// Alle Entwurfsdienste im Planungsmonat.
    pub fn assignments(&self) -> Vec<super::model::Assignment> {
        let mut result = Vec::new();
        for (e, employee) in self.employees.iter().enumerate() {
            for i in self.context.month_indices() {
                if let Cell::Assigned(shift, source) = self.cells[e][i] {
                    result.push(super::model::Assignment {
                        employee_id: employee.id.clone(),
                        date: self.context.date_at(i),
                        shift,
                        source,
                    });
                }
            }
        }
        result
    }
}

pub fn describe_reasons(reasons: &[(RejectReason, u32)]) -> String {
    if reasons.is_empty() {
        return "keine aktiven Mitarbeiter".to_string();
    }
    reasons
        .iter()
        .map(|(reason, count)| format!("{count}× {}", reason.label()))
        .collect::<Vec<_>>()
        .join(", ")
}
