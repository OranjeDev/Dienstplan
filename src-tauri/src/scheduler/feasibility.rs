//! Machbarkeitsprüfung vor der Generierung (nur lesend, keine Planung).

use super::model::{
    Conflict, ConflictCode, EntryKind, PlanningInput, Severity, ShiftKind, KNOWN_PROFILES,
};
use super::rules::{Cell, PlanState};
use super::targets::round2;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedEmployee {
    pub employee_id: String,
    pub name: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShiftFigures {
    pub shift: ShiftKind,
    pub demand_per_day: u32,
    pub eligible_employees: u32,
    pub required_slots: u32,
    pub fixed_slots: u32,
    pub open_slots: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuaranteedGap {
    pub date: NaiveDate,
    pub shift: ShiftKind,
    pub open: u32,
    pub candidates: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeasibilityReport {
    pub year: i32,
    pub month: u32,
    pub days_in_month: u32,
    pub weekdays: u32,
    pub active_employees: u32,
    pub inactive_employees: u32,
    pub excluded: Vec<ExcludedEmployee>,
    pub zero_hour_employees: u32,
    pub plannable_employees: u32,
    pub shifts: Vec<ShiftFigures>,
    pub required_slots: u32,
    pub fixed_slots: u32,
    pub open_slots: u32,
    /// Stunden, die durch offene Stellen verteilt werden können.
    pub distributable_hours: f64,
    /// Summe der Restsollstunden aller planbaren Mitarbeiter.
    pub remaining_target_hours: f64,
    /// Summe der noch zulässigen Stunden bis zur Obergrenze.
    pub cap_hours: f64,
    pub absence_days: u32,
    pub absence_credit_hours: f64,
    pub blocked_days: u32,
    pub fixed_work_hours: f64,
    pub guaranteed_gaps: Vec<GuaranteedGap>,
    /// Ohne Engpass erkennbar vollständig besetzbar (keine Garantie).
    pub looks_feasible: bool,
    pub conflicts: Vec<Conflict>,
}

pub fn check_feasibility(input: &PlanningInput) -> Result<FeasibilityReport, String> {
    let mut state = PlanState::new(input)?;
    let context = state.context;
    let config = state.config.clone();
    let shift_hours = config.shift_def(ShiftKind::Early).hours();
    let mut conflicts = Vec::new();

    let active = state.employees.iter().filter(|e| e.active).count() as u32;
    let inactive = state.employees.len() as u32 - active;
    let excluded: Vec<ExcludedEmployee> = state
        .employees
        .iter()
        .filter(|e| e.active && e.excluded)
        .map(|e| ExcludedEmployee {
            employee_id: e.id.clone(),
            name: e.display_name.clone(),
            note: e.exclusion_note.clone(),
        })
        .collect();
    let zero_hours = state
        .employees
        .iter()
        .filter(|e| e.active && !e.excluded && e.weekly_hours <= 0.0)
        .count() as u32;
    let plannable: Vec<usize> = (0..state.employees.len())
        .filter(|&e| state.employees[e].is_plannable())
        .collect();

    for item in &excluded {
        let note = if item.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", item.note)
        };
        conflicts.push(
            Conflict::new(
                ConflictCode::ExcludedInfo,
                Severity::Info,
                format!(
                    "{} ist von der automatischen Planung ausgeschlossen{note}.",
                    item.name
                ),
            )
            .employee(&item.employee_id),
        );
    }
    for &e in &plannable {
        let employee = &state.employees[e];
        if !KNOWN_PROFILES.contains(&employee.shift_profile.as_str()) || employee.allowed.is_empty()
        {
            conflicts.push(
                Conflict::new(
                    ConflictCode::UnknownProfile,
                    Severity::Warning,
                    format!(
                        "{}: Dienstprofil „{}“ erlaubt keine Schicht – wird nicht eingeplant.",
                        employee.display_name, employee.shift_profile
                    ),
                )
                .employee(&employee.id),
            );
        }
    }

    // Schichtkennzahlen und garantierte Lücken.
    let mut shifts = Vec::new();
    let mut guaranteed_gaps = Vec::new();
    for kind in ShiftKind::ALL {
        let demand = config.demand(kind);
        let eligible = plannable
            .iter()
            .filter(|&&e| state.employees[e].allowed.contains(kind))
            .count() as u32;
        let required: u32 = context
            .month_dates()
            .iter()
            .map(|date| config.demand_on(kind, *date))
            .sum();
        let mut open = 0;
        for i in context.month_indices() {
            let missing = state.missing(i, kind);
            open += missing;
            if missing > 0 {
                let candidates = (0..state.employees.len())
                    .filter(|&e| state.check_assign(e, i, kind).is_ok())
                    .count() as u32;
                if candidates < missing {
                    guaranteed_gaps.push(GuaranteedGap {
                        date: context.date_at(i),
                        shift: kind,
                        open: missing,
                        candidates,
                    });
                }
            }
        }
        if eligible == 0 && demand > 0 {
            conflicts.push(
                Conflict::new(
                    ConflictCode::NoEligibleEmployees,
                    Severity::Warning,
                    format!(
                        "Kein planbarer Mitarbeiter ist für {} berechtigt.",
                        kind.label()
                    ),
                )
                .shift(kind),
            );
        }
        shifts.push(ShiftFigures {
            shift: kind,
            demand_per_day: demand,
            eligible_employees: eligible,
            required_slots: required,
            fixed_slots: required - open,
            open_slots: open,
        });
    }

    for gap in &guaranteed_gaps {
        conflicts.push(
            Conflict::new(
                ConflictCode::UnfillableSlot,
                Severity::Warning,
                format!(
                    "{} {}: {} offene Stelle(n), aber nur {} verfügbare(r) Mitarbeiter.",
                    gap.date.format("%d.%m.%Y"),
                    gap.shift.label(),
                    gap.open,
                    gap.candidates
                ),
            )
            .date(gap.date)
            .shift(gap.shift),
        );
    }

    // Tageskapazität: freie planbare Mitarbeiter vs. offene Stellen des Tages.
    for i in context.month_indices() {
        let open_today: u32 = ShiftKind::ALL
            .iter()
            .map(|kind| state.missing(i, *kind))
            .sum();
        if open_today == 0 {
            continue;
        }
        let available = plannable
            .iter()
            .filter(|&&e| {
                state.cells[e][i] == Cell::Empty && !state.employees[e].allowed.is_empty()
            })
            .count() as u32;
        if available < open_today {
            let date = context.date_at(i);
            conflicts.push(
                Conflict::new(
                    ConflictCode::DayCapacityShortage,
                    Severity::Warning,
                    format!(
                        "{}: {open_today} offene Stellen, aber nur {available} Mitarbeiter verfügbar.",
                        date.format("%d.%m.%Y")
                    ),
                )
                .date(date),
            );
        }
    }

    // Nachtpool: höchstens 3 Nächte je 5 Tage (3 Nächte + 2 freie Tage).
    let night_open = shifts[ShiftKind::Night.index()].open_slots;
    let night_capacity: u32 = plannable
        .iter()
        .filter(|&&e| state.employees[e].allowed.contains(ShiftKind::Night))
        .map(|&e| {
            let cycle = config.max_consecutive_nights + config.free_days_after_night_block;
            let by_rule = (context.days_in_month as u32 * config.max_consecutive_nights)
                .div_ceil(cycle.max(1));
            by_rule.min(state.max_new[e])
        })
        .sum();
    if night_capacity < night_open {
        conflicts.push(Conflict::new(
            ConflictCode::NightPoolShortage,
            Severity::Warning,
            format!(
                "Nachtdienste: {night_open} offene Stellen, rechnerisch höchstens {night_capacity} \
                 durch berechtigte Mitarbeiter besetzbar."
            ),
        ));
    }

    // Stunden.
    let open_slots: u32 = shifts.iter().map(|s| s.open_slots).sum();
    let required_slots: u32 = shifts.iter().map(|s| s.required_slots).sum();
    let distributable = open_slots as f64 * shift_hours;
    let remaining_target: f64 = plannable
        .iter()
        .map(|&e| state.targets[e].remaining_target_h)
        .sum();
    let cap_hours: f64 = plannable
        .iter()
        .map(|&e| state.max_new[e] as f64 * shift_hours)
        .sum();

    if remaining_target > distributable + 1e-9 {
        conflicts.push(Conflict::new(
            ConflictCode::StructuralTargetGap,
            Severity::Info,
            format!(
                "Strukturelle Unterdeckung der Sollstunden: {:.0} h Restsoll, aber nur {:.0} h \
                 durch offene Stellen verteilbar (Ø {:.1} h Fehlbetrag je planbarem Mitarbeiter). \
                 Es werden keine Dienste über den Bedarf hinaus erzeugt.",
                remaining_target,
                distributable,
                (remaining_target - distributable) / plannable.len().max(1) as f64
            ),
        ));
    }
    if cap_hours + 1e-9 < distributable {
        conflicts.push(Conflict::new(
            ConflictCode::DayCapacityShortage,
            Severity::Warning,
            format!(
                "Die Stundenobergrenzen (Soll + {:.0} h) erlauben nur {:.0} h, benötigt werden {:.0} h.",
                config.over_target_tolerance_h, cap_hours, distributable
            ),
        ));
    }

    for &e in &plannable {
        let target = &state.targets[e];
        if target.fixed_over_cap {
            conflicts.push(
                Conflict::new(
                    ConflictCode::PreexistingConflict,
                    Severity::Warning,
                    format!(
                        "{}: Bereits fixierte Dienste und Gutschriften ({:.0} h) liegen über der \
                         Obergrenze von {:.0} h – keine weiteren Dienste.",
                        state.employees[e].display_name,
                        target.fixed_work_h + target.absence_credit_h,
                        target.max_total_h
                    ),
                )
                .employee(&state.employees[e].id),
            );
        }
    }

    // Fixierte Überbesetzung und unbekannte Eintragstypen.
    for i in context.month_indices() {
        let date = context.date_at(i);
        let day = i - context.month_start_index();
        for kind in ShiftKind::ALL {
            let covered = state.coverage[day][kind.index()];
            if covered > config.demand_on(kind, date) {
                conflicts.push(
                    Conflict::new(
                        ConflictCode::OverstaffedFixed,
                        Severity::Warning,
                        format!(
                            "{} {}: bereits {covered} fixierte Dienste bei Bedarf {}.",
                            date.format("%d.%m.%Y"),
                            kind.label(),
                            config.demand_on(kind, date)
                        ),
                    )
                    .date(date)
                    .shift(kind),
                );
            }
        }
    }
    for entry in input
        .fixed
        .iter()
        .filter(|entry| context.contains(entry.date))
    {
        if let EntryKind::Unknown(label) = &entry.kind {
            conflicts.push(
                Conflict::new(
                    ConflictCode::UnknownEntryType,
                    Severity::Warning,
                    format!("Unbekannter Diensttyp „{label}“ – wird als fixierter freier Eintrag behandelt."),
                )
                .employee(&entry.employee_id)
                .date(entry.date),
            );
        }
    }

    conflicts.push(Conflict::new(
        ConflictCode::HolidaysNotConsidered,
        Severity::Info,
        "Feiertage werden bei der Sollberechnung nicht berücksichtigt (keine Feiertagsverwaltung).",
    ));

    let absence_days: u32 = plannable
        .iter()
        .map(|&e| state.targets[e].absence_days)
        .sum();
    let blocked_days = plannable
        .iter()
        .map(|&e| {
            context
                .month_indices()
                .filter(|&i| {
                    matches!(
                        state.cells[e][i],
                        Cell::Blocked | Cell::Fixed(EntryKind::Free)
                    )
                })
                .count() as u32
        })
        .sum();

    let looks_feasible = guaranteed_gaps.is_empty()
        && !conflicts.iter().any(|c| {
            matches!(
                c.code,
                ConflictCode::DayCapacityShortage
                    | ConflictCode::NightPoolShortage
                    | ConflictCode::NoEligibleEmployees
            )
        });

    Ok(FeasibilityReport {
        year: context.year,
        month: context.month,
        days_in_month: context.days_in_month as u32,
        weekdays: super::calendar::weekdays_in_month(&context),
        active_employees: active,
        inactive_employees: inactive,
        excluded,
        zero_hour_employees: zero_hours,
        plannable_employees: plannable.len() as u32,
        required_slots,
        fixed_slots: required_slots - open_slots,
        open_slots,
        shifts,
        distributable_hours: round2(distributable),
        remaining_target_hours: round2(remaining_target),
        cap_hours: round2(cap_hours),
        absence_days,
        absence_credit_hours: round2(absence_days as f64 * config.absence_credit_h),
        blocked_days,
        fixed_work_hours: round2(
            plannable
                .iter()
                .map(|&e| state.targets[e].fixed_work_h)
                .sum(),
        ),
        guaranteed_gaps,
        looks_feasible,
        conflicts,
    })
}
