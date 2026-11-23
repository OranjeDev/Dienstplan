//! Kalender: Planungsmonat, Ladefenster, Werktage, ISO-Wochen, Minutenachse.

use super::model::ShiftDef;
use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// Tage vor dem Monatsbeginn, die für Ruhezeit, Folgetage und ISO-Woche
/// mitgeladen werden.
pub const WINDOW_DAYS_BEFORE: i64 = 7;
/// Tage nach dem Monatsende (Nachtblock-Regel, Ruhezeit, Folgetage, ISO-Woche).
pub const WINDOW_DAYS_AFTER: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthContext {
    pub year: i32,
    pub month: u32,
    pub first: NaiveDate,
    pub last: NaiveDate,
    pub days_in_month: usize,
    pub window_start: NaiveDate,
    pub window_end: NaiveDate,
}

impl MonthContext {
    pub fn new(year: i32, month: u32) -> Result<MonthContext, String> {
        let first = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| format!("Ungültiger Planungsmonat: {month:02}/{year}"))?;
        let next_first = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1)
        }
        .ok_or_else(|| format!("Ungültiger Planungsmonat: {month:02}/{year}"))?;
        let last = next_first - Duration::days(1);
        let days_in_month = (last - first).num_days() as usize + 1;

        Ok(MonthContext {
            year,
            month,
            first,
            last,
            days_in_month,
            window_start: first - Duration::days(WINDOW_DAYS_BEFORE),
            window_end: last + Duration::days(WINDOW_DAYS_AFTER),
        })
    }

    /// Anzahl der Tage im Ladefenster.
    pub fn window_len(&self) -> usize {
        (self.window_end - self.window_start).num_days() as usize + 1
    }

    /// Index eines Datums im Ladefenster.
    pub fn index_of(&self, date: NaiveDate) -> Option<usize> {
        if date < self.window_start || date > self.window_end {
            return None;
        }
        Some((date - self.window_start).num_days() as usize)
    }

    pub fn date_at(&self, index: usize) -> NaiveDate {
        self.window_start + Duration::days(index as i64)
    }

    /// Fensterindex des ersten Monatstags.
    pub fn month_start_index(&self) -> usize {
        WINDOW_DAYS_BEFORE as usize
    }

    /// Fensterindizes der Monatstage.
    pub fn month_indices(&self) -> std::ops::Range<usize> {
        let start = self.month_start_index();
        start..start + self.days_in_month
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        date >= self.first && date <= self.last
    }

    pub fn month_dates(&self) -> Vec<NaiveDate> {
        (0..self.days_in_month)
            .map(|offset| self.first + Duration::days(offset as i64))
            .collect()
    }
}

/// Anzahl der Werktage Montag–Freitag im Monat (ohne Feiertage).
pub fn weekdays_in_month(context: &MonthContext) -> u32 {
    context
        .month_dates()
        .iter()
        .filter(|date| !is_weekend(**date))
        .count() as u32
}

pub fn is_weekend(date: NaiveDate) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

/// ISO-Kalenderwoche als (ISO-Jahr, Woche).
pub fn iso_week(date: NaiveDate) -> (i32, u32) {
    let week = date.iso_week();
    (week.year(), week.week())
}

/// Absolute Minute des Schichtbeginns (Tag des Beginns + Beginnzeit).
pub fn shift_start_minute(date: NaiveDate, def: &ShiftDef) -> i64 {
    date.num_days_from_ce() as i64 * 1440 + def.start_min
}

/// Absolute Minute des Schichtendes (bei Nacht am Folgetag).
pub fn shift_end_minute(date: NaiveDate, def: &ShiftDef) -> i64 {
    shift_start_minute(date, def) + def.duration_min
}
