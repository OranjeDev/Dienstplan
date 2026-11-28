//! Monatssoll, Gutschrift für Urlaub/Krankheit, Restsoll und Obergrenze.
//!
//! Positionsbasiertes Modell (2): einheitlich 176 h je aktivem Mitarbeiter
//! (`position_monthly_target`). Übergangsmodell (3) unverändert:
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
use super::planning_settings::PlanningSettings;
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

// ---------------------------------------------------------------------------
// Positionsbasiertes Modell (2): einheitliches Monatsziel (Phase 6, Schritt 8)
// ---------------------------------------------------------------------------

/// Einheitliches Monatsziel je aktivem Mitarbeiter im positionsbasierten
/// Modell – unabhängig von Monatslänge und Wochenstunden.
pub const POSITION_MONTHLY_TARGET_H: f64 = 176.0;

/// Kennung der Sollregel von Modell 2; Teil des Modell-2-Fingerprints, damit
/// Entwürfe nach einer Regeländerung als veraltet erkannt werden.
///
/// Phase 7 (Spezifikation Abschnitt 25): Die Kennung steht für die
/// **Dienst-Zielbereiche** (Februar 20–21, übrige Monate 25–26) und ersetzt die
/// frühere Kennung `soll-176h-aktiv-v1`. Offene Modell-2-Entwürfe gelten damit
/// als veraltet. Die Bewertung selbst (Stundenziel, Obergrenze, Generator)
/// wird erst in den Phasen 2 und 3 umgestellt; bis dahin rechnen
/// `position_monthly_target` und die bestehende Validierung unverändert.
/// Jede Änderung der Zielbereiche muss diese Kennung ändern.
///
/// Abschnitt 26: `v2` nimmt die weichen Mindeststunden (Standard 173 h) auf und
/// ersetzt `dienstziel-v1-feb20-21-sonst25-26`. Offene Modell-2-Entwürfe, die
/// noch ohne Mindeststunden erzeugt wurden, gelten damit als veraltet.
/// Jede Änderung einer Standardregel muss diese Kennung ändern.
pub const POSITION_TARGET_RULE: &str = "dienstziel-v2-feb20-21-sonst25-26-min173";
/// Vorherige Kennung (ohne Mindeststunden), nur für Tests des Veraltens.
#[cfg(test)]
pub const PREVIOUS_POSITION_TARGET_RULE: &str = "dienstziel-v1-feb20-21-sonst25-26";

// ---------------------------------------------------------------------------
// Dienst-Zielbereiche (Phase 7, Spezifikation Abschnitt 25)
// ---------------------------------------------------------------------------

/// Zielbereich der Dienste je Person und Monat. Ein **weicher** Zielbereich:
/// weder die untere noch die obere Grenze ist eine harte Regel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DutyTargetRange {
    pub min: u32,
    pub max: u32,
}

/// Februar: 20–21 Dienste – bei 28 **und** bei 29 Tagen.
pub const DUTY_TARGET_FEBRUARY: DutyTargetRange = DutyTargetRange { min: 20, max: 21 };

/// Alle übrigen Monate: 25–26 Dienste.
pub const DUTY_TARGET_OTHER_MONTHS: DutyTargetRange = DutyTargetRange { min: 25, max: 26 };

/// Einzige Berechnungsstelle des Dienst-Zielbereichs (Modell 2).
///
/// Der Februar wird **allein an der Monatsnummer** erkannt; Monatslänge und
/// Schaltjahr ändern den Zielbereich nicht. Der Bereich gilt einheitlich für
/// alle aktiven Mitarbeitenden (keine individuellen Ausnahmen).
///
/// Diese Funktion liefert die **Standardwerte** (Referenz der Tests); Generator,
/// Validierung und Anzeige nutzen `PlanningSettings::duty_target` mit den
/// gespeicherten Einstellungen (gleiche Regel).
#[cfg(test)]
pub fn position_duty_target(context: &MonthContext) -> DutyTargetRange {
    PlanningSettings::default().duty_target(context)
}

/// Planungsziel eines Mitarbeiters im Modell 2 (einzige Berechnungsstelle):
/// 176 h für aktive Mitarbeiter, kein Ziel (0 h) für inaktive.
pub fn position_monthly_target(employee: &PlanEmployee) -> f64 {
    if employee.active {
        POSITION_MONTHLY_TARGET_H
    } else {
        0.0
    }
}

/// Harte Stundenobergrenze eines Mitarbeiters im Modell 2 (einzige
/// Berechnungsstelle für Generator und Prüfbericht): für aktive Mitarbeiter
/// die eingestellte Obergrenze (Standard 184 h), für inaktive (nicht planbar,
/// kein Planungsziel) unverändert Ziel 0 h + 8 h Toleranz.
pub fn position_max_total_h(employee: &PlanEmployee, settings: &PlanningSettings) -> f64 {
    if employee.active {
        settings.max_monthly_hours
    } else {
        position_monthly_target(employee) + PlanningSettings::default().over_target_tolerance_h()
    }
}

/// Weiche Mindeststunden eines Mitarbeiters im Modell 2 (einzige
/// Berechnungsstelle für Generator und Prüfbericht): für aktive Mitarbeiter
/// die eingestellten Mindeststunden (Standard 173 h), für inaktive keine.
pub fn position_min_total_h(employee: &PlanEmployee, settings: &PlanningSettings) -> f64 {
    if employee.active {
        settings.min_monthly_hours
    } else {
        0.0
    }
}

/// Stundenlage gegenüber dem Monatsziel (Modell 2).
pub const STATUS_UNDER: &str = "Unterdeckung";
pub const STATUS_REACHED: &str = "Soll erreicht";
pub const STATUS_OVER: &str = "Überschreitung";
pub const STATUS_NO_TARGET: &str = "kein Planungsziel";

/// Unter 176 h = Unterdeckung, genau 176 h = Soll erreicht, darüber =
/// Überschreitung; inaktive Mitarbeiter haben kein Planungsziel. Reine
/// Auswertungsgröße – beeinflusst den Planstatus nicht.
pub fn position_target_status(active: bool, total_h: f64, target_h: f64) -> &'static str {
    if !active {
        return STATUS_NO_TARGET;
    }
    let difference = round2(total_h - target_h);
    if difference < 0.0 {
        STATUS_UNDER
    } else if difference > 0.0 {
        STATUS_OVER
    } else {
        STATUS_REACHED
    }
}

/// Lage der Dienstzahl gegenüber dem Zielbereich (Modell 2, Spezifikation 25.3).
pub const DUTY_STATUS_UNDER: &str = "unter dem Zielbereich";
pub const DUTY_STATUS_WITHIN: &str = "im Zielbereich";
pub const DUTY_STATUS_OVER: &str = "über dem Zielbereich";

/// Status einer Person: unter, im oder über dem Zielbereich; inaktive
/// Personen haben kein Planungsziel. Reine Auswertungsgröße – weder eine
/// Mindest- noch eine Höchstgrenze und ohne Einfluss auf Planstatus oder Freigabe.
pub fn duty_target_status(active: bool, duties: u32, range: DutyTargetRange) -> &'static str {
    if !active {
        STATUS_NO_TARGET
    } else if duties < range.min {
        DUTY_STATUS_UNDER
    } else if duties > range.max {
        DUTY_STATUS_OVER
    } else {
        DUTY_STATUS_WITHIN
    }
}

/// Abweichung in Diensten als Abstand zum Zielbereich: unter dem Bereich
/// negativ (Dienste − untere Grenze), über dem Bereich positiv (Dienste −
/// obere Grenze), im Bereich 0 (bestätigte Definition, Spezifikation 25.10).
pub fn duty_deviation(duties: u32, range: DutyTargetRange) -> i32 {
    if duties < range.min {
        duties as i32 - range.min as i32
    } else if duties > range.max {
        duties as i32 - range.max as i32
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Übergangsmodell (3) und Altmodell: Soll aus Wochenstunden (unverändert)
// ---------------------------------------------------------------------------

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

#[cfg(test)]
mod tests {
    use super::*;

    fn range(year: i32, month: u32) -> DutyTargetRange {
        position_duty_target(&MonthContext::new(year, month).unwrap())
    }

    #[test]
    fn february_with_28_days_targets_20_to_21_duties() {
        let context = MonthContext::new(2027, 2).unwrap();
        assert_eq!(context.days_in_month, 28);
        assert_eq!(
            position_duty_target(&context),
            DutyTargetRange { min: 20, max: 21 }
        );
    }

    #[test]
    fn february_with_29_days_targets_the_same_20_to_21_duties() {
        let context = MonthContext::new(2028, 2).unwrap();
        assert_eq!(context.days_in_month, 29);
        assert_eq!(
            position_duty_target(&context),
            DutyTargetRange { min: 20, max: 21 }
        );
    }

    #[test]
    fn february_in_every_leap_and_non_leap_year_is_identical() {
        // 2024, 2028 und 2032 sind Schaltjahre; 2026, 2027, 2100 nicht (2100 ist kein Schaltjahr).
        for (year, days) in [
            (2024, 29),
            (2026, 28),
            (2027, 28),
            (2028, 29),
            (2032, 29),
            (2100, 28),
        ] {
            let context = MonthContext::new(year, 2).unwrap();
            assert_eq!(context.days_in_month, days, "{year}");
            assert_eq!(
                position_duty_target(&context),
                DUTY_TARGET_FEBRUARY,
                "{year}"
            );
        }
    }

    #[test]
    fn months_with_30_days_target_25_to_26_duties() {
        for month in [4, 6, 9, 11] {
            let context = MonthContext::new(2027, month).unwrap();
            assert_eq!(context.days_in_month, 30, "Monat {month}");
            assert_eq!(
                position_duty_target(&context),
                DutyTargetRange { min: 25, max: 26 },
                "Monat {month}"
            );
        }
    }

    #[test]
    fn months_with_31_days_target_25_to_26_duties() {
        for month in [1, 3, 5, 7, 8, 10, 12] {
            let context = MonthContext::new(2027, month).unwrap();
            assert_eq!(context.days_in_month, 31, "Monat {month}");
            assert_eq!(
                position_duty_target(&context),
                DutyTargetRange { min: 25, max: 26 },
                "Monat {month}"
            );
        }
    }

    #[test]
    fn only_the_month_number_decides_not_the_year_or_the_length() {
        for year in 2024..=2032 {
            for month in 1..=12 {
                let expected = if month == 2 {
                    DUTY_TARGET_FEBRUARY
                } else {
                    DUTY_TARGET_OTHER_MONTHS
                };
                assert_eq!(range(year, month), expected, "{year}-{month}");
            }
        }
    }

    #[test]
    fn the_ranges_are_well_formed_and_soft_bounds_are_not_hard_limits() {
        for target in [DUTY_TARGET_FEBRUARY, DUTY_TARGET_OTHER_MONTHS] {
            assert!(target.min <= target.max);
        }
        // Hinweis: Die Spezifikation macht die Bereiche ausdrücklich nicht zu harten Grenzen;
        // diese Phase führt noch keine Prüfung gegen sie ein.
        assert_eq!(
            (DUTY_TARGET_FEBRUARY.min, DUTY_TARGET_FEBRUARY.max),
            (20, 21)
        );
        assert_eq!(
            (DUTY_TARGET_OTHER_MONTHS.min, DUTY_TARGET_OTHER_MONTHS.max),
            (25, 26)
        );
    }

    #[test]
    fn status_is_under_within_or_over_the_range() {
        let r = DUTY_TARGET_OTHER_MONTHS;
        assert_eq!(duty_target_status(true, 24, r), DUTY_STATUS_UNDER);
        assert_eq!(duty_target_status(true, 25, r), DUTY_STATUS_WITHIN);
        assert_eq!(duty_target_status(true, 26, r), DUTY_STATUS_WITHIN);
        assert_eq!(duty_target_status(true, 27, r), DUTY_STATUS_OVER);
        assert_eq!(duty_target_status(true, 0, r), DUTY_STATUS_UNDER);
        let f = DUTY_TARGET_FEBRUARY;
        assert_eq!(duty_target_status(true, 19, f), DUTY_STATUS_UNDER);
        assert_eq!(duty_target_status(true, 20, f), DUTY_STATUS_WITHIN);
        assert_eq!(duty_target_status(true, 21, f), DUTY_STATUS_WITHIN);
        assert_eq!(duty_target_status(true, 22, f), DUTY_STATUS_OVER);
        assert_eq!(
            duty_target_status(false, 30, r),
            STATUS_NO_TARGET,
            "inaktiv: kein Ziel"
        );
    }

    #[test]
    fn deviation_is_the_distance_to_the_range() {
        let r = DUTY_TARGET_OTHER_MONTHS;
        assert_eq!(duty_deviation(21, r), -4);
        assert_eq!(duty_deviation(24, r), -1);
        assert_eq!(duty_deviation(25, r), 0);
        assert_eq!(duty_deviation(26, r), 0);
        assert_eq!(duty_deviation(27, r), 1);
        assert_eq!(duty_deviation(30, r), 4);
        assert_eq!(duty_deviation(0, r), -25);
        assert_eq!(duty_deviation(19, DUTY_TARGET_FEBRUARY), -1);
        assert_eq!(duty_deviation(22, DUTY_TARGET_FEBRUARY), 1);
    }

    #[test]
    fn the_rule_identifier_names_the_duty_targets_and_replaces_the_hours_rule() {
        assert_eq!(
            POSITION_TARGET_RULE,
            "dienstziel-v2-feb20-21-sonst25-26-min173"
        );
        assert_ne!(POSITION_TARGET_RULE, PREVIOUS_POSITION_TARGET_RULE);
        assert_ne!(POSITION_TARGET_RULE, "soll-176h-aktiv-v1");
        // Phase 1 ändert die Stundenberechnung nicht.
        assert_eq!(POSITION_MONTHLY_TARGET_H, 176.0);
    }
}
