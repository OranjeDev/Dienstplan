//! Monatssoll, Gutschrift für Urlaub/Krankheit, Restsoll und Obergrenze.
//!
//! ```text
//! Monatssoll  = weekly_hours / 5 × Werktage (Mo–Fr)
//! Gutschrift  = 8 h × (Urlaubstage + Krankheitstage)
//! Fixiert     = Stunden bestehender Arbeitsdienste im Monat
//! Restsoll    = max(0, Monatssoll − Gutschrift − Fixiert)
//! Obergrenze  = Monatssoll + 8 h − Gutschrift − Fixiert   (für neue Dienste)
//! ```

use super::calendar::{weekdays_in_month, MonthContext};
use super::model::{EntryKind, FixedEntry, PlanEmployee, PlannerConfig};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeTarget {
    pub employee_id: String,
    pub weekly_hours: f64,
    pub weekdays: u32,
    pub monthly_target_h: f64,
    pub absence_days: u32,
    pub absence_credit_h: f64,
    pub fixed_work_h: f64,
    pub fixed_work_shifts: u32,
    pub remaining_target_h: f64,
    /// Stunden, die noch neu vergeben werden dürfen (≥ 0).
    pub cap_h: f64,
    /// Höchstzulässige Gesamtstunden (Soll + Toleranz).
    pub max_total_h: f64,
    /// Fixierte Einträge liegen bereits über der Obergrenze.
    pub fixed_over_cap: bool,
    /// Monatssoll − Orientierungswert (176 h).
    pub orientation_delta_h: f64,
}

impl EmployeeTarget {
    /// Wie viele neue 8-Stunden-Dienste höchstens vergeben werden dürfen.
    pub fn max_new_shifts(&self, shift_hours: f64) -> u32 {
        if shift_hours <= 0.0 {
            return 0;
        }
        ((self.cap_h + 1e-9) / shift_hours).floor().max(0.0) as u32
    }
}

pub fn monthly_target_hours(weekly_hours: f64, context: &MonthContext) -> f64 {
    round2(weekly_hours.max(0.0) / 5.0 * weekdays_in_month(context) as f64)
}

pub fn compute_target(
    employee: &PlanEmployee,
    context: &MonthContext,
    fixed: &[FixedEntry],
    config: &PlannerConfig,
) -> EmployeeTarget {
    let weekdays = weekdays_in_month(context);
    let monthly_target_h = monthly_target_hours(employee.weekly_hours, context);

    let mut absence_days = 0u32;
    let mut fixed_work_h = 0.0;
    let mut fixed_work_shifts = 0u32;

    for entry in fixed
        .iter()
        .filter(|entry| entry.employee_id == employee.id && context.contains(entry.date))
    {
        match &entry.kind {
            EntryKind::Vacation | EntryKind::Sick => absence_days += 1,
            EntryKind::Work(kind) => {
                fixed_work_h += config.shift_def(*kind).hours();
                fixed_work_shifts += 1;
            }
            _ => {}
        }
    }

    let absence_credit_h = absence_days as f64 * config.absence_credit_h;
    let max_total_h = monthly_target_h + config.over_target_tolerance_h;
    let already = absence_credit_h + fixed_work_h;

    EmployeeTarget {
        employee_id: employee.id.clone(),
        weekly_hours: employee.weekly_hours,
        weekdays,
        monthly_target_h,
        absence_days,
        absence_credit_h,
        fixed_work_h,
        fixed_work_shifts,
        remaining_target_h: round2((monthly_target_h - already).max(0.0)),
        cap_h: round2((max_total_h - already).max(0.0)),
        max_total_h: round2(max_total_h),
        fixed_over_cap: already > max_total_h + 1e-9,
        orientation_delta_h: round2(monthly_target_h - config.orientation_target_h),
    }
}

pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
