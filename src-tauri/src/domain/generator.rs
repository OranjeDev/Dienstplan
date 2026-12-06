//! Generator: deterministische Greedy-Konstruktion + lokale Suche
//! (Simulated Annealing mit Move, Swap, Block-Swap und Repair).
//!
//! Der Generator verändert niemals fixierte Einträge und vergibt nur Dienste
//! an planbare Mitarbeiter. Das Ergebnis wird anschließend unabhängig durch
//! `validate.rs` geprüft.

use super::model::{Assignment, PlanningInput, Progress, ShiftKind, Source};
use super::rules::{describe_reasons, Cell, PlanState, RejectReason};
use super::scoring::Evaluator;
use chrono::NaiveDate;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotDiagnosis {
    pub date: NaiveDate,
    pub shift: ShiftKind,
    pub missing: u32,
    pub reasons: Vec<(RejectReason, u32)>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedPlan {
    pub assignments: Vec<Assignment>,
    pub unfilled: Vec<SlotDiagnosis>,
    pub iterations: u32,
    pub cost: f64,
    pub stopped_by_time_budget: bool,
    pub seed: u64,
}

pub fn generate(
    input: &PlanningInput,
    progress: &mut dyn FnMut(Progress),
) -> Result<GeneratedPlan, String> {
    let mut report = |phase: &str, percent: u8, message: String| {
        progress(Progress {
            phase: phase.to_string(),
            percent,
            message,
        })
    };

    report("laden", 5, "Planungsdaten vorbereiten".into());
    let mut state = PlanState::new(input)?;
    let mut rng = ChaCha8Rng::seed_from_u64(input.config.seed);

    construct(&mut state, &mut rng, &mut report);

    let (iterations, stopped) = improve(&mut state, &mut rng, &mut report);

    report("abschluss", 95, "Ergebnis zusammenstellen".into());
    let evaluator = Evaluator::new(&state);
    let cost = evaluator.total(&state);
    let unfilled = diagnose_unfilled(&mut state);

    Ok(GeneratedPlan {
        assignments: state.assignments(),
        unfilled,
        iterations,
        cost,
        stopped_by_time_budget: stopped,
        seed: input.config.seed,
    })
}

/// Begründung für alle unbesetzten Stellen eines Plans.
pub fn diagnose_unfilled(state: &mut PlanState) -> Vec<SlotDiagnosis> {
    let mut result = Vec::new();
    for i in state.context.month_indices() {
        for kind in ShiftKind::ALL {
            let missing = state.missing(i, kind);
            if missing == 0 {
                continue;
            }
            let reasons = state.diagnose_slot(i, kind);
            result.push(SlotDiagnosis {
                date: state.context.date_at(i),
                shift: kind,
                missing,
                message: describe_reasons(&reasons),
                reasons,
            });
        }
    }
    result
}

/// Begründungen für die offenen Stellen eines beliebigen (auch manuell
/// bearbeiteten) Entwurfs.
pub fn diagnose_assignments(
    input: &PlanningInput,
    assignments: &[Assignment],
) -> Result<Vec<SlotDiagnosis>, String> {
    let mut state = PlanState::new(input)?;
    for assignment in assignments {
        let (Some(e), Some(i)) = (
            state
                .employees
                .iter()
                .position(|employee| employee.id == assignment.employee_id),
            state.context.index_of(assignment.date),
        ) else {
            continue;
        };
        if state.cells[e][i] == Cell::Empty && state.is_month_index(i) {
            state.set_cell(e, i, Cell::Assigned(assignment.shift, assignment.source));
        }
    }
    Ok(diagnose_unfilled(&mut state))
}

// ---------------------------------------------------------------------------
// Konstruktion
// ---------------------------------------------------------------------------

fn construct(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    report: &mut dyn FnMut(&str, u8, String),
) {
    let mut evaluator = Evaluator::new(state);
    let month: Vec<usize> = state.context.month_indices().collect();
    let days = month.len().max(1);

    for (position, &i) in month.iter().enumerate() {
        let percent = 10 + (position * 45 / days) as u8;
        report(
            "konstruktion",
            percent,
            format!("Tag {} von {}", position + 1, days),
        );

        let mut stuck = [false; 4];
        loop {
            // Knappste Schicht zuerst: Kandidaten / Restbedarf aufsteigend.
            let mut best_shift: Option<(ShiftKind, Vec<usize>, f64)> = None;
            for kind in ShiftKind::ALL {
                let missing = state.missing(i, kind);
                if missing == 0 || stuck[kind.index()] {
                    continue;
                }
                let candidates: Vec<usize> = (0..state.employees.len())
                    .filter(|&e| state.check_assign(e, i, kind).is_ok())
                    .collect();
                let scarcity = candidates.len() as f64 / missing as f64;
                if best_shift
                    .as_ref()
                    .is_none_or(|(_, _, best)| scarcity < *best)
                {
                    best_shift = Some((kind, candidates, scarcity));
                }
            }

            let Some((kind, mut candidates, _)) = best_shift else {
                break;
            };
            if candidates.is_empty() {
                stuck[kind.index()] = true;
                continue;
            }

            candidates.shuffle(rng);
            let before = evaluator.total(state);
            let mut best: Option<(usize, f64)> = None;
            for &e in &candidates {
                state.set_cell(e, i, Cell::Assigned(kind, Source::Generated));
                evaluator.refresh(state, e);
                let delta = evaluator.total(state) - before;
                state.set_cell(e, i, Cell::Empty);
                evaluator.refresh(state, e);
                if best.is_none_or(|(_, best_delta)| delta < best_delta) {
                    best = Some((e, delta));
                }
            }

            let (e, _) = best.expect("Kandidaten vorhanden");
            state.set_cell(e, i, Cell::Assigned(kind, Source::Generated));
            evaluator.refresh(state, e);
        }
    }
}

// ---------------------------------------------------------------------------
// Lokale Suche
// ---------------------------------------------------------------------------

/// Änderungsprotokoll für einen Suchzug (zum Zurücknehmen).
struct Change {
    log: Vec<(usize, usize, Cell)>,
}

impl Change {
    fn new() -> Self {
        Change { log: Vec::new() }
    }

    fn set(&mut self, state: &mut PlanState, e: usize, i: usize, cell: Cell) {
        self.log.push((e, i, state.cells[e][i].clone()));
        state.set_cell(e, i, cell);
    }

    fn employees(&self) -> Vec<usize> {
        let mut employees: Vec<usize> = self.log.iter().map(|(e, _, _)| *e).collect();
        employees.sort_unstable();
        employees.dedup();
        employees
    }

    /// Alle geänderten Mitarbeiter halten alle harten Regeln ein.
    fn is_valid(&self, state: &PlanState) -> bool {
        for &e in &self.employees() {
            if state.planned[e] > state.max_new[e] {
                return false;
            }
            let indices: Vec<usize> = self
                .log
                .iter()
                .filter(|(x, _, _)| *x == e)
                .map(|(_, i, _)| *i)
                .collect();
            let lo = *indices.iter().min().unwrap() as isize - 7;
            let hi = *indices.iter().max().unwrap() as isize + 7;
            if !state.range_ok(e, lo, hi) {
                return false;
            }
            for &i in &indices {
                if let Cell::Assigned(kind, _) = state.cells[e][i] {
                    let employee = &state.employees[e];
                    if !employee.is_plannable()
                        || !employee.allowed.contains(kind)
                        || !state.is_month_index(i)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn revert(self, state: &mut PlanState) {
        for (e, i, cell) in self.log.into_iter().rev() {
            state.set_cell(e, i, cell);
        }
    }
}

fn improve(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    report: &mut dyn FnMut(&str, u8, String),
) -> (u32, bool) {
    let max_iterations = state.config.max_iterations;
    let started = Instant::now();
    let budget = std::time::Duration::from_millis(state.config.time_budget_ms);

    let mut evaluator = Evaluator::new(state);
    let mut current = evaluator.total(state);
    let mut best_cost = current;
    let mut best_cells = state.cells.clone();

    let employee_count = state.employees.len();
    let month: Vec<usize> = state.context.month_indices().collect();
    if employee_count < 2 || month.is_empty() {
        return (0, false);
    }

    let t_start: f64 = 60.0;
    let t_end: f64 = 0.5;
    let mut stopped = false;
    let mut iteration = 0;

    while iteration < max_iterations {
        if iteration % 500 == 0 {
            let percent = 55 + (iteration as u64 * 40 / max_iterations.max(1) as u64) as u8;
            report(
                "optimierung",
                percent,
                format!("Iteration {iteration} von {max_iterations}"),
            );
            if started.elapsed() > budget {
                stopped = true;
                break;
            }
        }
        let progress = iteration as f64 / max_iterations.max(1) as f64;
        let temperature = t_start * (t_end / t_start).powf(progress);
        iteration += 1;

        let mut change = Change::new();
        let roll: f64 = rng.random();
        let missing = state.total_missing();

        let wish_cells = violated_soft_wishes(state, &month);
        let built = if missing > 0 && roll < 0.25 {
            repair_move(state, rng, &month, &mut change)
        } else if !wish_cells.is_empty() && roll < 0.35 {
            wish_move(state, rng, &wish_cells, &mut change)
        } else if roll < 0.55 {
            move_move(state, rng, &month, &mut change)
        } else if roll < 0.80 {
            swap_move(state, rng, &month, &mut change)
        } else {
            block_swap_move(state, rng, &month, &mut change)
        };

        if !built || change.log.is_empty() {
            change.revert(state);
            continue;
        }
        if !change.is_valid(state) {
            change.revert(state);
            continue;
        }

        let touched = change.employees();
        for &e in &touched {
            evaluator.refresh(state, e);
        }
        let candidate = evaluator.total(state);
        let delta = candidate - current;
        let accept = delta <= 0.0 || rng.random::<f64>() < (-delta / temperature).exp();

        if accept {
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

    // Besten gefundenen Stand wiederherstellen.
    restore_cells(state, best_cells);
    (iteration, stopped)
}

fn restore_cells(state: &mut PlanState, cells: Vec<Vec<Cell>>) {
    for e in 0..state.employees.len() {
        for i in state.context.month_indices() {
            if state.cells[e][i] != cells[e][i] {
                state.set_cell(e, i, Cell::Empty);
                if let Cell::Assigned(..) = cells[e][i] {
                    state.set_cell(e, i, cells[e][i].clone());
                }
            }
        }
    }
}

fn random_assigned(
    state: &PlanState,
    rng: &mut ChaCha8Rng,
    month: &[usize],
) -> Option<(usize, usize, ShiftKind)> {
    for _ in 0..20 {
        let e = rng.random_range(0..state.employees.len());
        let i = month[rng.random_range(0..month.len())];
        if let Cell::Assigned(kind, Source::Generated) = state.cells[e][i] {
            return Some((e, i, kind));
        }
    }
    None
}

/// Dienst eines Tages auf einen anderen, freien Mitarbeiter verschieben.
/// Entwurfsdienste, die einen weichen Freiwunsch (Normal/Wichtig) verletzen.
fn violated_soft_wishes(state: &PlanState, month: &[usize]) -> Vec<(usize, usize, ShiftKind)> {
    let mut cells = Vec::new();
    for e in 0..state.employees.len() {
        for &i in month {
            if let (Cell::Assigned(kind, Source::Generated), Some(_)) =
                (&state.cells[e][i], state.soft_wishes[e][i])
            {
                cells.push((e, i, *kind));
            }
        }
    }
    cells
}

/// Gezielter Zug: Dienst auf einem Wunschtag an einen anderen, an diesem Tag
/// freien Mitarbeiter abgeben. Die harten Regeln prüft `Change::is_valid`.
fn wish_move(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    cells: &[(usize, usize, ShiftKind)],
    change: &mut Change,
) -> bool {
    let Some(&(e, i, kind)) = cells.choose(rng) else {
        return false;
    };
    let candidates: Vec<usize> = (0..state.employees.len())
        .filter(|&f| f != e && state.cells[f][i] == Cell::Empty)
        .collect();
    let Some(&f) = candidates.choose(rng) else {
        return false;
    };
    change.set(state, e, i, Cell::Empty);
    change.set(state, f, i, Cell::Assigned(kind, Source::Generated));
    true
}

fn move_move(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let Some((e, i, kind)) = random_assigned(state, rng, month) else {
        return false;
    };
    let f = rng.random_range(0..state.employees.len());
    if f == e || state.cells[f][i] != Cell::Empty {
        return false;
    }
    change.set(state, e, i, Cell::Empty);
    change.set(state, f, i, Cell::Assigned(kind, Source::Generated));
    true
}

/// Zwei Mitarbeiter tauschen am selben Tag ihre Schichten (oder Dienst ↔ frei).
fn swap_move(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let Some((e, i, kind)) = random_assigned(state, rng, month) else {
        return false;
    };
    let f = rng.random_range(0..state.employees.len());
    if f == e {
        return false;
    }
    match state.cells[f][i].clone() {
        Cell::Assigned(other, Source::Generated) if other != kind => {
            change.set(state, e, i, Cell::Assigned(other, Source::Generated));
            change.set(state, f, i, Cell::Assigned(kind, Source::Generated));
            true
        }
        _ => false,
    }
}

/// Zwei Mitarbeiter tauschen ihre Dienste an 2–3 aufeinanderfolgenden Tagen.
fn block_swap_move(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let e = rng.random_range(0..state.employees.len());
    let f = rng.random_range(0..state.employees.len());
    if e == f {
        return false;
    }
    let length = rng.random_range(2..=3usize);
    if month.len() < length {
        return false;
    }
    let start = month[rng.random_range(0..=month.len() - length)];
    let range = start..start + length;

    let swappable =
        |cell: &Cell| matches!(cell, Cell::Empty | Cell::Assigned(_, Source::Generated));
    if !range
        .clone()
        .all(|i| swappable(&state.cells[e][i]) && swappable(&state.cells[f][i]))
    {
        return false;
    }
    if range
        .clone()
        .all(|i| state.cells[e][i] == state.cells[f][i])
    {
        return false;
    }
    for i in range {
        let a = state.cells[e][i].clone();
        let b = state.cells[f][i].clone();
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

/// Offene Stelle besetzen, ggf. über eine Verdrängungskette der Tiefe 1.
fn repair_move(
    state: &mut PlanState,
    rng: &mut ChaCha8Rng,
    month: &[usize],
    change: &mut Change,
) -> bool {
    let open: Vec<(usize, ShiftKind)> = month
        .iter()
        .flat_map(|&i| ShiftKind::ALL.iter().map(move |kind| (i, *kind)))
        .filter(|(i, kind)| state.missing(*i, *kind) > 0)
        .collect();
    let Some(&(i, kind)) = open.choose(rng) else {
        return false;
    };

    let mut employees: Vec<usize> = (0..state.employees.len()).collect();
    employees.shuffle(rng);

    // Direkt besetzbar?
    for &f in &employees {
        if state.check_assign(f, i, kind).is_ok() {
            change.set(state, f, i, Cell::Assigned(kind, Source::Generated));
            return true;
        }
    }

    // Verdrängung: f gibt einen nahen eigenen Dienst ab, der neu vergeben wird.
    for &f in &employees {
        let employee = &state.employees[f];
        if !employee.is_plannable()
            || !employee.allowed.contains(kind)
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
            if state.check_assign(f, i, kind).is_ok() {
                change.set(state, f, i, Cell::Assigned(kind, Source::Generated));
                // Freigewordene Stelle neu vergeben, falls möglich.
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
            // Rückgängig und nächsten Kandidaten versuchen.
            let (e, idx, cell) = change.log.pop().expect("gerade gesetzt");
            state.set_cell(e, idx, cell);
        }
    }
    false
}
