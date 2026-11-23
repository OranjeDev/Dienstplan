//! Unabhängige Validierung eines Entwurfs.
//!
//! Diese Prüfung verwendet bewusst **nicht** die inkrementellen Regeln des
//! Generators (`rules.rs`), sondern prüft den vollständigen Plan je
//! Mitarbeiter mit einer eigenen Implementierung (Sequenz-Scan).
//! Gemeinsam genutzt werden nur Datendefinitionen (Schichtzeiten, Profile,
//! Kalender, Sollformel).
//!
//! Einstufung:
//! - Verstoß unter Beteiligung eines Entwurfsdienstes → Fehler → `Invalid`
//! - Verstoß ausschließlich in fixierten Einträgen → Warnung (bestehend)

use super::calendar::{iso_week, shift_end_minute, shift_start_minute, MonthContext};
use super::model::{
    Assignment, Conflict, ConflictCode, EntryKind, PlanEmployee, PlanningInput, Severity, ShiftKind,
    WishPriority,
};
use super::targets::{compute_target, round2, EmployeeTarget};
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStatus {
    Complete,
    Incomplete,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub active_employees: u32,
    pub excluded_employees: u32,
    pub plannable_employees: u32,
    pub required_slots: u32,
    pub filled_slots: u32,
    pub fixed_slots: u32,
    pub draft_slots: u32,
    pub open_slots: u32,
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeStats {
    pub employee_id: String,
    pub name: String,
    pub plannable: bool,
    pub excluded: bool,
    pub exclusion_note: String,
    pub target: EmployeeTarget,
    pub draft_shifts: u32,
    pub draft_hours: f64,
    pub total_hours: f64,
    /// Gesamt − Monatssoll.
    pub deviation_hours: f64,
    /// "im Soll" | "unter Soll" | "über Soll" | "über Obergrenze"
    pub target_status: String,
    /// Dienste im Monat (fixiert + Entwurf) je Schicht: Früh, Tag, Spät, Nacht.
    pub per_shift: [u32; 4],
    pub weekends_worked: u32,
    pub longest_night_block: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCoverage {
    pub date: NaiveDate,
    /// Besetzt je Schicht: Früh, Tag, Spät, Nacht.
    pub assigned: [u32; 4],
    pub required: [u32; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSlot {
    pub date: NaiveDate,
    pub shift: ShiftKind,
    pub required: u32,
    pub assigned: u32,
    pub missing: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WishOutcome {
    pub wish_id: String,
    pub employee_id: String,
    pub date: NaiveDate,
    pub priority: WishPriority,
    pub fulfilled: bool,
    /// "fixiert" oder "Entwurf", falls nicht erfüllt.
    pub violated_by: Option<String>,
    pub shift: Option<ShiftKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanReport {
    pub status: PlanStatus,
    pub year: i32,
    pub month: u32,
    pub summary: Summary,
    pub employees: Vec<EmployeeStats>,
    pub coverage: Vec<DayCoverage>,
    pub open_slots: Vec<OpenSlot>,
    pub wishes: Vec<WishOutcome>,
    pub conflicts: Vec<Conflict>,
}

/// Eintrag im Zeitstrahl der Validierung.
#[derive(Debug, Clone)]
struct Slot {
    kind: EntryKind,
    draft: bool,
}

#[derive(Debug, Clone, Copy)]
struct WorkItem {
    index: usize,
    shift: ShiftKind,
    draft: bool,
}

pub fn validate(input: &PlanningInput, assignments: &[Assignment]) -> Result<PlanReport, String> {
    let context = MonthContext::new(input.year, input.month)?;
    let config = &input.config;
    let window = context.window_len();
    let mut conflicts: Vec<Conflict> = Vec::new();

    let mut employees: Vec<&PlanEmployee> = input.employees.iter().collect();
    employees.sort_by(|a, b| a.id.cmp(&b.id));
    let position: BTreeMap<&str, usize> =
        employees.iter().enumerate().map(|(index, e)| (e.id.as_str(), index)).collect();
    let name = |id: &str| {
        position
            .get(id)
            .map(|&index| employees[index].display_name.clone())
            .unwrap_or_else(|| id.to_string())
    };

    // ------------------------------------------------------------------
    // Zeitstrahl aufbauen
    // ------------------------------------------------------------------
    let mut timeline: Vec<Vec<Option<Slot>>> = vec![vec![None; window]; employees.len()];
    for entry in &input.fixed {
        if let (Some(&e), Some(i)) = (position.get(entry.employee_id.as_str()), context.index_of(entry.date)) {
            timeline[e][i] = Some(Slot { kind: entry.kind.clone(), draft: false });
        }
    }

    for assignment in assignments {
        let date = assignment.date;
        let label = assignment.shift.label();
        let Some(&e) = position.get(assignment.employee_id.as_str()) else {
            conflicts.push(
                Conflict::new(
                    ConflictCode::UnknownEmployee,
                    Severity::Error,
                    format!("Entwurfsdienst für unbekannten Mitarbeiter ({}).", assignment.employee_id),
                )
                .date(date)
                .shift(assignment.shift),
            );
            continue;
        };
        let employee = employees[e];
        let who = &employee.display_name;
        let error = |code: ConflictCode, message: String| {
            Conflict::new(code, Severity::Error, message)
                .employee(&employee.id)
                .date(date)
                .shift(assignment.shift)
        };

        if !context.contains(date) {
            conflicts.push(error(
                ConflictCode::OutsidePlanningMonth,
                format!("{who}: {label} am {} liegt außerhalb des Planungsmonats.", fmt(date)),
            ));
            continue;
        }
        if employee.excluded {
            conflicts.push(error(
                ConflictCode::ExcludedEmployeeAssigned,
                format!(
                    "{who} ist von der automatischen Planung ausgeschlossen, hat aber im Entwurf \
                     {label} am {}.",
                    fmt(date)
                ),
            ));
        } else if !employee.active || employee.weekly_hours <= 0.0 {
            conflicts.push(error(
                ConflictCode::NotPlannableAssigned,
                format!("{who} ist inaktiv oder hat 0 Wochenstunden, hat aber {label} am {}.", fmt(date)),
            ));
        }
        if !employee.allowed.contains(assignment.shift) {
            conflicts.push(error(
                ConflictCode::ProfileViolation,
                format!(
                    "{who}: {label} am {} ist im Profil „{}“ nicht erlaubt.",
                    fmt(date),
                    employee.shift_profile
                ),
            ));
        }

        if config.demand_on(assignment.shift, date) == 0 {
            conflicts.push(error(
                ConflictCode::ShiftNotOnWorkday,
                format!("{who}: {label} am {} ist an diesem Wochentag nicht vorgesehen.", fmt(date)),
            ));
        }

        let i = context.index_of(date).expect("Monatstag liegt im Fenster");
        match &timeline[e][i] {
            Some(Slot { draft: false, kind }) => {
                let (code, what) = if kind.is_absence() {
                    (ConflictCode::AbsenceOverlap, "Urlaub/Krankheit")
                } else {
                    (ConflictCode::FixedEntryConflict, "einem bestehenden Eintrag")
                };
                conflicts.push(error(
                    code,
                    format!("{who}: {label} am {} kollidiert mit {what}.", fmt(date)),
                ));
            }
            Some(Slot { draft: true, .. }) => {
                conflicts.push(error(
                    ConflictCode::DoubleAssignment,
                    format!("{who}: mehrere Entwurfsdienste am {}.", fmt(date)),
                ));
            }
            None => {
                timeline[e][i] = Some(Slot { kind: EntryKind::Work(assignment.shift), draft: true });
            }
        }
    }

    // ------------------------------------------------------------------
    // Zeitliche Regeln je Mitarbeiter (vollständiger Sequenz-Scan)
    // ------------------------------------------------------------------
    for (e, employee) in employees.iter().enumerate() {
        let work: Vec<WorkItem> = timeline[e]
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let slot = slot.as_ref()?;
                Some(WorkItem { index, shift: slot.kind.work()?, draft: slot.draft })
            })
            .collect();
        let at = |index: usize| work.iter().find(|item| item.index == index).copied();

        let mut report = |involved: &[WorkItem], code: ConflictCode, rule: String| {
            let touches_month = involved.iter().any(|item| context.contains(context.date_at(item.index)));
            let has_draft = involved.iter().any(|item| item.draft);
            if !has_draft && !touches_month {
                return;
            }
            let anchor = involved
                .iter()
                .find(|item| item.draft)
                .or_else(|| involved.last())
                .copied()
                .expect("mindestens ein Eintrag");
            let date = context.date_at(anchor.index);
            let conflict = if has_draft {
                Conflict::new(code, Severity::Error, format!("{}: {rule}", employee.display_name))
            } else {
                Conflict::new(
                    ConflictCode::PreexistingConflict,
                    Severity::Warning,
                    format!("{}: bestehender Verstoß in fixierten Diensten – {rule}", employee.display_name),
                )
            };
            conflicts.push(conflict.employee(&employee.id).date(date).shift(anchor.shift));
        };

        // Mindestruhezeit zwischen aufeinanderfolgenden Arbeitseinträgen.
        for pair in work.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let end = shift_end_minute(context.date_at(a.index), &config.shift_def(a.shift));
            let start = shift_start_minute(context.date_at(b.index), &config.shift_def(b.shift));
            let rest = start - end;
            if rest < config.min_rest_min {
                report(
                    &[a, b],
                    ConflictCode::RestTimeViolation,
                    format!(
                        "Ruhezeit {:.1} h zwischen {} ({}) und {} ({}) unterschreitet {} h.",
                        rest as f64 / 60.0,
                        a.shift.label(),
                        fmt(context.date_at(a.index)),
                        b.shift.label(),
                        fmt(context.date_at(b.index)),
                        config.min_rest_min / 60
                    ),
                );
            }
        }

        // Nachtblöcke: Länge und freie Tage danach.
        let mut index = 0;
        while index < window {
            let is_night = |i: usize| at(i).map(|item| item.shift) == Some(ShiftKind::Night);
            if !is_night(index) {
                index += 1;
                continue;
            }
            let start = index;
            while index < window && is_night(index) {
                index += 1;
            }
            let block: Vec<WorkItem> = (start..index).filter_map(at).collect();
            let last = *block.last().expect("Block nicht leer");
            if block.len() as u32 > config.max_consecutive_nights {
                report(
                    &block,
                    ConflictCode::MaxConsecutiveNights,
                    format!(
                        "{} Nachtdienste am Stück ab {} (höchstens {}).",
                        block.len(),
                        fmt(context.date_at(start)),
                        config.max_consecutive_nights
                    ),
                );
            }
            for k in 1..=config.free_days_after_night_block as usize {
                if let Some(next) = at(last.index + k) {
                    report(
                        &[last, next],
                        ConflictCode::NightBlockRestViolation,
                        format!(
                            "{} am {} liegt innerhalb der {} freien Tage nach dem Nachtblock (letzte Nacht {}).",
                            next.shift.label(),
                            fmt(context.date_at(next.index)),
                            config.free_days_after_night_block,
                            fmt(context.date_at(last.index))
                        ),
                    );
                }
            }
        }

        // Arbeitstage am Stück.
        let mut run: Vec<WorkItem> = Vec::new();
        for i in 0..=window {
            match (i < window).then(|| at(i)).flatten() {
                Some(item) => run.push(item),
                None => {
                    if run.len() as u32 > config.max_consecutive_days {
                        report(
                            &run,
                            ConflictCode::MaxConsecutiveDays,
                            format!(
                                "{} Arbeitstage am Stück ab {} (höchstens {}).",
                                run.len(),
                                fmt(context.date_at(run[0].index)),
                                config.max_consecutive_days
                            ),
                        );
                    }
                    run.clear();
                }
            }
        }

        // Dienste je ISO-Woche.
        let mut weeks: BTreeMap<(i32, u32), Vec<WorkItem>> = BTreeMap::new();
        for item in &work {
            weeks.entry(iso_week(context.date_at(item.index))).or_default().push(*item);
        }
        for ((year, week), items) in weeks {
            if items.len() as u32 > config.max_shifts_per_iso_week {
                report(
                    &items,
                    ConflictCode::MaxWeeklyShifts,
                    format!(
                        "{} Dienste in KW {week}/{year} (höchstens {}).",
                        items.len(),
                        config.max_shifts_per_iso_week
                    ),
                );
            }
        }
    }

    // ------------------------------------------------------------------
    // Freiwünsche
    // ------------------------------------------------------------------
    let mut wishes = Vec::new();
    for wish in input.wishes.iter().filter(|wish| context.contains(wish.date)) {
        let slot = position
            .get(wish.employee_id.as_str())
            .and_then(|&e| context.index_of(wish.date).and_then(|i| timeline[e][i].clone()));
        let worked = slot.as_ref().and_then(|slot| slot.kind.work().map(|shift| (shift, slot.draft)));
        let who = name(&wish.employee_id);

        if let Some((shift, draft)) = worked {
            let base = Conflict::new(ConflictCode::WishNormalViolated, Severity::Info, "")
                .employee(&wish.employee_id)
                .date(wish.date)
                .shift(shift);
            let conflict = match (draft, wish.priority) {
                (true, WishPriority::Fest) => Conflict {
                    code: ConflictCode::FestWishViolated,
                    severity: Severity::Error,
                    message: format!("{who}: Fest-Freiwunsch am {} durch Entwurfsdienst verletzt.", fmt(wish.date)),
                    ..base
                },
                (true, WishPriority::Wichtig) => Conflict {
                    code: ConflictCode::WishImportantViolated,
                    severity: Severity::Warning,
                    message: format!("{who}: wichtiger Freiwunsch am {} nicht erfüllt.", fmt(wish.date)),
                    ..base
                },
                (true, WishPriority::Normal) => Conflict {
                    message: format!("{who}: Freiwunsch (Normal) am {} nicht erfüllt.", fmt(wish.date)),
                    ..base
                },
                (false, WishPriority::Normal) => Conflict {
                    message: format!(
                        "{who}: Freiwunsch (Normal) am {} durch bestehenden Dienst nicht erfüllt.",
                        fmt(wish.date)
                    ),
                    ..base
                },
                (false, priority) => Conflict {
                    code: ConflictCode::PreexistingConflict,
                    severity: Severity::Warning,
                    message: format!(
                        "{who}: {:?}-Freiwunsch am {} kollidiert mit bestehendem Dienst {}.",
                        priority,
                        fmt(wish.date),
                        shift.label()
                    ),
                    ..base
                },
            };
            conflicts.push(conflict);
        }

        wishes.push(WishOutcome {
            wish_id: wish.id.clone(),
            employee_id: wish.employee_id.clone(),
            date: wish.date,
            priority: wish.priority,
            fulfilled: worked.is_none(),
            violated_by: worked.map(|(_, draft)| if draft { "Entwurf".into() } else { "fixiert".into() }),
            shift: worked.map(|(shift, _)| shift),
        });
    }

    // ------------------------------------------------------------------
    // Besetzung
    // ------------------------------------------------------------------
    let mut coverage = Vec::new();
    let mut open_slots = Vec::new();
    let mut filled = 0u32;
    let mut fixed_filled = 0u32;
    for i in context.month_indices() {
        let date = context.date_at(i);
        let mut assigned = [0u32; 4];
        let mut fixed_count = [0u32; 4];
        for row in &timeline {
            if let Some(slot) = &row[i] {
                if let Some(shift) = slot.kind.work() {
                    assigned[shift.index()] += 1;
                    if !slot.draft {
                        fixed_count[shift.index()] += 1;
                    }
                }
            }
        }
        let mut required = [0u32; 4];
        for shift in ShiftKind::ALL {
            let demand = config.demand_on(shift, date);
            let have = assigned[shift.index()];
            required[shift.index()] = demand;
            filled += have.min(demand);
            fixed_filled += fixed_count[shift.index()].min(demand);
            if have < demand {
                open_slots.push(OpenSlot { date, shift, required: demand, assigned: have, missing: demand - have });
                conflicts.push(
                    Conflict::new(
                        ConflictCode::UnfilledSlot,
                        Severity::Warning,
                        format!("{} {}: {} von {} besetzt.", fmt(date), shift.label(), have, demand),
                    )
                    .date(date)
                    .shift(shift),
                );
            } else if have > demand {
                // Überbesetzung allein durch fixierte Dienste ist bestehend;
                // trägt der Entwurf dazu bei, wird sie gesondert ausgewiesen.
                let code = if fixed_count[shift.index()] > demand {
                    ConflictCode::OverstaffedFixed
                } else {
                    ConflictCode::Overstaffed
                };
                conflicts.push(
                    Conflict::new(
                        code,
                        Severity::Warning,
                        format!("{} {}: {} eingeteilt bei Bedarf {}.", fmt(date), shift.label(), have, demand),
                    )
                    .date(date)
                    .shift(shift),
                );
            }
        }
        coverage.push(DayCoverage { date, assigned, required });
    }

    // ------------------------------------------------------------------
    // Stunden je Mitarbeiter
    // ------------------------------------------------------------------
    let shift_hours = config.shift_def(ShiftKind::Early).hours();
    let mut stats = Vec::new();
    let mut remaining_target_sum = 0.0;
    for (e, employee) in employees.iter().enumerate() {
        let target = compute_target(employee, &context, &input.fixed, config);
        let mut per_shift = [0u32; 4];
        let mut draft_shifts = 0u32;
        let mut weekends = 0u32;
        let mut longest_block = 0u32;
        let mut block = 0u32;
        for i in context.month_indices() {
            let work = timeline[e][i].as_ref().and_then(|slot| slot.kind.work().map(|s| (s, slot.draft)));
            if let Some((shift, draft)) = work {
                per_shift[shift.index()] += 1;
                if draft {
                    draft_shifts += 1;
                }
            }
            if work.map(|(shift, _)| shift) == Some(ShiftKind::Night) {
                block += 1;
                longest_block = longest_block.max(block);
            } else {
                block = 0;
            }
            let date = context.date_at(i);
            if date.weekday() == Weekday::Sat {
                let sunday = timeline[e].get(i + 1).and_then(|slot| slot.as_ref()).and_then(|s| s.kind.work());
                if work.is_some() || sunday.is_some() {
                    weekends += 1;
                }
            }
        }

        let has_entries = per_shift.iter().sum::<u32>() > 0;
        if !employee.active && !has_entries {
            continue;
        }

        let draft_hours = draft_shifts as f64 * shift_hours;
        let total = target.absence_credit_h + target.fixed_work_h + draft_hours;
        let deviation = total - target.monthly_target_h;
        let plannable = employee.is_plannable();

        let status = if total > target.max_total_h + 1e-9 {
            "über Obergrenze"
        } else if deviation > 1e-9 {
            "über Soll"
        } else if deviation < -config.over_target_tolerance_h {
            "unter Soll"
        } else {
            "im Soll"
        };

        if total > target.max_total_h + 1e-9 {
            if draft_shifts > 0 {
                conflicts.push(
                    Conflict::new(
                        ConflictCode::CapExceeded,
                        Severity::Error,
                        format!(
                            "{}: {:.0} h geplant, Obergrenze {:.0} h (Soll {:.0} h + {:.0} h).",
                            employee.display_name,
                            total,
                            target.max_total_h,
                            target.monthly_target_h,
                            config.over_target_tolerance_h
                        ),
                    )
                    .employee(&employee.id),
                );
            } else {
                conflicts.push(
                    Conflict::new(
                        ConflictCode::PreexistingConflict,
                        Severity::Warning,
                        format!(
                            "{}: bestehende Einträge ergeben {:.0} h und liegen über der Obergrenze {:.0} h.",
                            employee.display_name, total, target.max_total_h
                        ),
                    )
                    .employee(&employee.id),
                );
            }
        } else if plannable && deviation < -config.over_target_tolerance_h {
            conflicts.push(
                Conflict::new(
                    ConflictCode::TargetUnder,
                    Severity::Info,
                    format!(
                        "{}: {:.0} h von {:.0} h Soll ({:+.0} h).",
                        employee.display_name, total, target.monthly_target_h, deviation
                    ),
                )
                .employee(&employee.id),
            );
        } else if plannable && deviation > 1e-9 {
            conflicts.push(
                Conflict::new(
                    ConflictCode::TargetOver,
                    Severity::Info,
                    format!(
                        "{}: {:.0} h bei {:.0} h Soll ({:+.0} h, innerhalb der Toleranz).",
                        employee.display_name, total, target.monthly_target_h, deviation
                    ),
                )
                .employee(&employee.id),
            );
        }

        if plannable {
            remaining_target_sum += target.remaining_target_h;
        }
        if employee.active && employee.excluded {
            let note = if employee.exclusion_note.is_empty() {
                String::new()
            } else {
                format!(" ({})", employee.exclusion_note)
            };
            conflicts.push(
                Conflict::new(
                    ConflictCode::ExcludedInfo,
                    Severity::Info,
                    format!("{} ist von der automatischen Planung ausgeschlossen{note}.", employee.display_name),
                )
                .employee(&employee.id),
            );
        }

        stats.push(EmployeeStats {
            employee_id: employee.id.clone(),
            name: employee.display_name.clone(),
            plannable,
            excluded: employee.excluded,
            exclusion_note: employee.exclusion_note.clone(),
            draft_shifts,
            draft_hours: round2(draft_hours),
            total_hours: round2(total),
            deviation_hours: round2(deviation),
            target_status: status.to_string(),
            per_shift,
            weekends_worked: weekends,
            longest_night_block: longest_block,
            target,
        });
    }

    // Qualitätshinweise.
    let night_counts: Vec<u32> = stats
        .iter()
        .filter(|s| s.plannable && position.get(s.employee_id.as_str()).is_some_and(|&e| employees[e].allowed.contains(ShiftKind::Night)))
        .map(|s| s.per_shift[ShiftKind::Night.index()])
        .collect();
    if let (Some(min), Some(max)) = (night_counts.iter().min(), night_counts.iter().max()) {
        if max - min > 2 {
            conflicts.push(Conflict::new(
                ConflictCode::NightImbalance,
                Severity::Info,
                format!("Nachtdienste ungleich verteilt: {min} bis {max} je Mitarbeiter."),
            ));
        }
    }
    let weekend_counts: Vec<u32> = stats.iter().filter(|s| s.plannable).map(|s| s.weekends_worked).collect();
    if let (Some(min), Some(max)) = (weekend_counts.iter().min(), weekend_counts.iter().max()) {
        if max - min > 1 {
            conflicts.push(Conflict::new(
                ConflictCode::WeekendImbalance,
                Severity::Info,
                format!("Wochenenddienste ungleich verteilt: {min} bis {max} Wochenenden je Mitarbeiter."),
            ));
        }
    }

    let required_slots: u32 = context.month_dates().iter().map(|date| config.daily_demand_on(*date)).sum();
    let draft_slots = assignments.iter().filter(|a| context.contains(a.date)).count() as u32;
    let open: u32 = open_slots.iter().map(|slot| slot.missing).sum();

    let open_by_fixed = required_slots - fixed_filled;
    if remaining_target_sum > open_by_fixed as f64 * shift_hours + 1e-9 {
        conflicts.push(Conflict::new(
            ConflictCode::StructuralTargetGap,
            Severity::Info,
            format!(
                "Strukturelle Unterdeckung: {:.0} h Restsoll, aber nur {:.0} h durch den Bedarf verteilbar.",
                remaining_target_sum,
                open_by_fixed as f64 * shift_hours
            ),
        ));
    }
    let off_orientation = stats
        .iter()
        .filter(|s| s.plannable && s.target.orientation_delta_h.abs() > 1e-9)
        .count();
    if off_orientation > 0 {
        conflicts.push(Conflict::new(
            ConflictCode::ContractVsOrientation,
            Severity::Info,
            format!(
                "{off_orientation} planbare(r) Mitarbeiter mit Monatssoll ≠ {:.0} h (Orientierungswert).",
                config.orientation_target_h
            ),
        ));
    }
    conflicts.push(Conflict::new(
        ConflictCode::HolidaysNotConsidered,
        Severity::Info,
        "Feiertage werden bei der Sollberechnung nicht berücksichtigt (keine Feiertagsverwaltung).",
    ));

    let errors = conflicts.iter().filter(|c| c.severity == Severity::Error).count() as u32;
    let warnings = conflicts.iter().filter(|c| c.severity == Severity::Warning).count() as u32;
    let infos = conflicts.iter().filter(|c| c.severity == Severity::Info).count() as u32;

    let status = if errors > 0 {
        PlanStatus::Invalid
    } else if open > 0 {
        PlanStatus::Incomplete
    } else {
        PlanStatus::Complete
    };

    let active = employees.iter().filter(|e| e.active).count() as u32;
    let excluded = employees.iter().filter(|e| e.active && e.excluded).count() as u32;
    let plannable = employees.iter().filter(|e| e.is_plannable()).count() as u32;

    conflicts.sort_by_key(|c| (severity_rank(c.severity), c.date, c.code as u32));

    Ok(PlanReport {
        status,
        year: input.year,
        month: input.month,
        summary: Summary {
            active_employees: active,
            excluded_employees: excluded,
            plannable_employees: plannable,
            required_slots,
            filled_slots: filled,
            fixed_slots: fixed_filled,
            draft_slots,
            open_slots: open,
            errors,
            warnings,
            infos,
        },
        employees: stats,
        coverage,
        open_slots,
        wishes,
        conflicts,
    })
}

fn severity_rank(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

fn fmt(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// Hilfsfunktion für Tests: manuellen Entwurfsdienst anlegen.
#[cfg(test)]
pub fn draft(employee_id: &str, date: NaiveDate, shift: ShiftKind) -> Assignment {
    use super::model::Source;
    Assignment { employee_id: employee_id.to_string(), date, shift, source: Source::Manual }
}
