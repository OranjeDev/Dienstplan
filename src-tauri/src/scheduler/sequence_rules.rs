//! Zeitliche Regeln je Mitarbeiter für die **Validierung** (Sequenz-Scan über
//! den vollständigen Plan). Gemeinsam genutzt von der Validierung des
//! Übergangsmodells (`validate.rs`, Modell 3) und der positionsbasierten
//! Validierung (`position_validate.rs`, Modell 2).
//!
//! Unabhängig von der Generatorlogik (`rules.rs`): Hier wird der fertige Plan
//! geprüft, nicht eine einzelne Zuweisung.
//!
//! Zeiten liegen auf einer absoluten Minutenachse; Dienste über Mitternacht
//! ergeben sich aus Beginn + Dauer. Nachtregeln hängen an `night` (Eigenschaft
//! der Schicht), nicht an einem Schichtnamen.

use super::calendar::{iso_week, MonthContext};
use super::model::ConflictCode;
use chrono::NaiveDate;
use std::collections::BTreeMap;

/// Arbeitseintrag eines Mitarbeiters im Ladefenster (höchstens einer je Tag).
#[derive(Debug, Clone, PartialEq)]
pub struct TimedWork {
    /// Fensterindex des Kalendertags (Tag des Beginns).
    pub index: usize,
    /// Absolute Minute des Beginns.
    pub start: i64,
    /// Absolute Minute des Endes (bei Nacht am Folgetag).
    pub end: i64,
    /// Nachtregeln anwenden.
    pub night: bool,
    /// Entwurfsdienst (sonst fixierter produktiver Eintrag).
    pub draft: bool,
    /// Anzeigename (Schichttyp oder Positionskürzel).
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SequenceLimits {
    pub min_rest_min: i64,
    pub max_consecutive_days: u32,
    pub max_consecutive_nights: u32,
    pub max_shifts_per_iso_week: u32,
    pub free_days_after_night_block: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SequenceViolation {
    pub code: ConflictCode,
    /// Indizes in die übergebene Liste `work`.
    pub involved: Vec<usize>,
    pub message: String,
}

fn fmt(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// Absolute Minute eines Zeitpunkts (Tag + Minuten ab Mitternacht).
pub fn absolute_minute(date: NaiveDate, minute_of_day: i64) -> i64 {
    use chrono::Datelike;
    date.num_days_from_ce() as i64 * 1440 + minute_of_day
}

/// Prüft Ruhezeit, Nachtblöcke, Arbeitstage am Stück und Dienste je ISO-Woche.
/// `work` muss nach `index` aufsteigend sortiert sein.
pub fn check_sequence(
    work: &[TimedWork],
    context: &MonthContext,
    limits: &SequenceLimits,
) -> Vec<SequenceViolation> {
    let mut violations = Vec::new();
    let window = context.window_len();
    let position_of = |index: usize| work.iter().position(|item| item.index == index);
    let is_night = |index: usize| position_of(index).is_some_and(|p| work[p].night);

    // Mindestruhezeit zwischen aufeinanderfolgenden Arbeitseinträgen.
    for p in 1..work.len() {
        let (a, b) = (&work[p - 1], &work[p]);
        let rest = b.start - a.end;
        if rest < limits.min_rest_min {
            violations.push(SequenceViolation {
                code: ConflictCode::RestTimeViolation,
                involved: vec![p - 1, p],
                message: format!(
                    "Ruhezeit {:.1} h zwischen {} ({}) und {} ({}) unterschreitet {} h.",
                    rest as f64 / 60.0,
                    a.label,
                    fmt(context.date_at(a.index)),
                    b.label,
                    fmt(context.date_at(b.index)),
                    limits.min_rest_min / 60
                ),
            });
        }
    }

    // Nachtblöcke: Länge und freie Kalendertage danach.
    let mut index = 0;
    while index < window {
        if !is_night(index) {
            index += 1;
            continue;
        }
        let start = index;
        while index < window && is_night(index) {
            index += 1;
        }
        let block: Vec<usize> = (start..index).filter_map(position_of).collect();
        let last = *block.last().expect("Block nicht leer");
        if block.len() as u32 > limits.max_consecutive_nights {
            violations.push(SequenceViolation {
                code: ConflictCode::MaxConsecutiveNights,
                involved: block.clone(),
                message: format!(
                    "{} Nachtdienste am Stück ab {} (höchstens {}).",
                    block.len(),
                    fmt(context.date_at(start)),
                    limits.max_consecutive_nights
                ),
            });
        }
        for k in 1..=limits.free_days_after_night_block as usize {
            if let Some(next) = position_of(work[last].index + k) {
                violations.push(SequenceViolation {
                    code: ConflictCode::NightBlockRestViolation,
                    involved: vec![last, next],
                    message: format!(
                        "{} am {} liegt innerhalb der {} freien Tage nach dem Nachtblock (letzte Nacht {}).",
                        work[next].label,
                        fmt(context.date_at(work[next].index)),
                        limits.free_days_after_night_block,
                        fmt(context.date_at(work[last].index))
                    ),
                });
            }
        }
    }

    // Arbeitstage am Stück.
    let mut run: Vec<usize> = Vec::new();
    for i in 0..=window {
        match (i < window).then(|| position_of(i)).flatten() {
            Some(p) => run.push(p),
            None => {
                if run.len() as u32 > limits.max_consecutive_days {
                    violations.push(SequenceViolation {
                        code: ConflictCode::MaxConsecutiveDays,
                        involved: run.clone(),
                        message: format!(
                            "{} Arbeitstage am Stück ab {} (höchstens {}).",
                            run.len(),
                            fmt(context.date_at(work[run[0]].index)),
                            limits.max_consecutive_days
                        ),
                    });
                }
                run.clear();
            }
        }
    }

    // Dienste je ISO-Woche.
    let mut weeks: BTreeMap<(i32, u32), Vec<usize>> = BTreeMap::new();
    for (p, item) in work.iter().enumerate() {
        weeks
            .entry(iso_week(context.date_at(item.index)))
            .or_default()
            .push(p);
    }
    for ((year, week), items) in weeks {
        if items.len() as u32 > limits.max_shifts_per_iso_week {
            violations.push(SequenceViolation {
                code: ConflictCode::MaxWeeklyShifts,
                message: format!(
                    "{} Dienste in KW {week}/{year} (höchstens {}).",
                    items.len(),
                    limits.max_shifts_per_iso_week
                ),
                involved: items,
            });
        }
    }

    violations
}

/// Einstufung eines Verstoßes:
/// - beteiligt ein Entwurfsdienst → `Some(true)` (Fehler)
/// - nur fixierte Einträge, die den Monat berühren → `Some(false)` (Warnung)
/// - sonst → `None` (außerhalb des Monats, nicht relevant)
pub fn involves_draft(
    violation: &SequenceViolation,
    work: &[TimedWork],
    context: &MonthContext,
) -> Option<bool> {
    let has_draft = violation.involved.iter().any(|&p| work[p].draft);
    let touches_month = violation
        .involved
        .iter()
        .any(|&p| context.contains(context.date_at(work[p].index)));
    if has_draft {
        Some(true)
    } else if touches_month {
        Some(false)
    } else {
        None
    }
}

/// Bezugseintrag für die Meldung: erster Entwurfsdienst, sonst der letzte.
pub fn anchor<'a>(violation: &SequenceViolation, work: &'a [TimedWork]) -> &'a TimedWork {
    violation
        .involved
        .iter()
        .map(|&p| &work[p])
        .find(|item| item.draft)
        .unwrap_or_else(|| &work[*violation.involved.last().expect("mindestens ein Eintrag")])
}
