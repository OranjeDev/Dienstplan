//! Regeln der Bank-/Versicherungsfeiertage ohne Datenbank- oder Tauri-Bezug.
//!
//! Für **Besetzung und Fairness** gelten an einem solchen Tag die Regeln eines
//! Sonntags ([`rule_date`]). Das Datum selbst bleibt unverändert; Urlaubszählung
//! und die Wochenendpaarung (Sa/So) richten sich weiter nach dem Kalender.
//! Fällt ein Tag auf einen gesetzlichen Feiertag, hat dieser Vorrang.
//!
//! Laden und Speichern: [`crate::scheduler::bank_holidays`].

use super::holidays::HolidayCalendar;
use super::vacation::SpecialDay;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankHoliday {
    pub date: NaiveDate,
    pub name: String,
}

/// Standard: alles aus – ohne Eintrag ändert sich nichts.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BankHolidaySettings {
    /// 24.12. jedes Jahres.
    pub christmas_eve: bool,
    /// 31.12. jedes Jahres.
    pub new_years_eve: bool,
    /// Betriebliche Sondertage, die zusätzlich in diese Kategorie fallen.
    pub special_day_ids: Vec<String>,
}

/// Datum, dessen **Wochentagsregeln** für `date` gelten: an einem
/// Bank-/Versicherungsfeiertag der Sonntag derselben Woche davor.
pub fn rule_date(date: NaiveDate, is_bank_holiday: bool) -> NaiveDate {
    if is_bank_holiday {
        date - Duration::days(i64::from(date.weekday().num_days_from_sunday()))
    } else {
        date
    }
}

/// Entfernt unbekannte und doppelte Sondertage aus der Auswahl.
pub fn normalize(mut settings: BankHolidaySettings, known: &[SpecialDay]) -> BankHolidaySettings {
    settings
        .special_day_ids
        .retain(|id| known.iter().any(|day| &day.id == id));
    settings.special_day_ids.sort();
    settings.special_day_ids.dedup();
    settings
}

/// Wirksame Bank-/Versicherungsfeiertage im Zeitraum (einschließlich), nach
/// Datum sortiert; gesetzliche Feiertage des Kalenders sind ausgenommen.
pub fn effective_days(
    settings: &BankHolidaySettings,
    special_days: Vec<SpecialDay>,
    calendar: &HolidayCalendar,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<BankHoliday> {
    let mut days = BTreeMap::new();
    for year in from.year()..=to.year() {
        for (active, day, name) in [
            (settings.christmas_eve, 24, "Heiligabend"),
            (settings.new_years_eve, 31, "Silvester"),
        ] {
            if let Some(date) = NaiveDate::from_ymd_opt(year, 12, day).filter(|_| active) {
                days.insert(date, name.to_string());
            }
        }
    }
    for day in special_days {
        if settings.special_day_ids.contains(&day.id) {
            days.insert(day.date, day.name);
        }
    }
    for holiday in calendar.between(from, to) {
        days.remove(&holiday.date);
    }
    days.into_iter()
        .filter(|(date, _)| *date >= from && *date <= to)
        .map(|(date, name)| BankHoliday { date, name })
        .collect()
}
