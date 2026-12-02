//! Freie Tage je Woche (Modell 2) – einzige Berechnungsstelle für Generator,
//! Prüfbericht und Monatsansicht.
//!
//! **Zählweise** je Kalendertag des Planungsmonats:
//!
//! | Eintrag | Wertung |
//! |---|---|
//! | Arbeitsdienst (fixiert oder Entwurf) | Arbeitstag |
//! | kein Eintrag, „Frei“, Wunschfrei ohne Dienst | **freier Tag** |
//! | Urlaub (auch ohne Gutschrift), Krank, unbekannter Eintrag | weder frei noch Arbeitstag – der Tag fällt aus dem Bezugszeitraum |
//!
//! Wunschfrei zählt damit nur, wenn an dem Tag tatsächlich kein Dienst steht;
//! Urlaub und Krankheit werden nie als reguläre freie Tage gewertet. Der
//! Zielbereich (freie Tage je Woche) wird auf den Bezugszeitraum umgerechnet:
//! `Bezugstage / 7 × Zielbereich`. Bewertet wird der Monatsdurchschnitt –
//! einzelne Wochen dürfen abweichen.

use super::planning_settings::FreeDaysRange;
use serde::{Deserialize, Serialize};

/// Wertung eines Kalendertags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayUse {
    Work,
    Free,
    /// Urlaub, Krank, unbekannter Eintrag: zählt nicht zum Bezugszeitraum.
    Excluded,
}

pub const FREE_STATUS_BELOW: &str = "zu wenige freie Tage";
pub const FREE_STATUS_WITHIN: &str = "im Zielbereich";
pub const FREE_STATUS_ABOVE: &str = "mehr freie Tage als vorgesehen";
pub const FREE_STATUS_NONE: &str = "kein Bezugszeitraum";

/// Freie Tage eines Mitarbeiters im Monat.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeDays {
    /// Kalendertage ohne Urlaub/Krank/unbekannte Einträge.
    pub reference_days: u32,
    pub free_days: u32,
    pub work_days: u32,
    /// Urlaub, Krank und unbekannte Einträge.
    pub excluded_days: u32,
}

impl FreeDays {
    pub fn count(days: impl IntoIterator<Item = DayUse>) -> FreeDays {
        let mut result = FreeDays::default();
        for day in days {
            match day {
                DayUse::Work => result.work_days += 1,
                DayUse::Free => result.free_days += 1,
                DayUse::Excluded => result.excluded_days += 1,
            }
        }
        result.reference_days = result.work_days + result.free_days;
        result
    }

    /// Durchschnittliche freie Tage je Woche im Bezugszeitraum.
    pub fn per_week(&self) -> f64 {
        if self.reference_days == 0 {
            0.0
        } else {
            self.free_days as f64 * 7.0 / self.reference_days as f64
        }
    }

    /// Zielbereich in Tagen für diesen Bezugszeitraum.
    pub fn bounds(&self, range: FreeDaysRange) -> (f64, f64) {
        let weeks = self.reference_days as f64 / 7.0;
        (range.min * weeks, range.max * weeks)
    }

    /// Fehlende freie Tage unter der unteren Grenze (≥ 0).
    pub fn below(&self, range: FreeDaysRange) -> f64 {
        (self.bounds(range).0 - self.free_days as f64).max(0.0)
    }

    /// Freie Tage über der oberen Grenze (≥ 0).
    pub fn above(&self, range: FreeDaysRange) -> f64 {
        (self.free_days as f64 - self.bounds(range).1).max(0.0)
    }

    pub fn status(&self, range: FreeDaysRange) -> &'static str {
        if self.reference_days == 0 {
            FREE_STATUS_NONE
        } else if self.below(range) > 1e-9 {
            FREE_STATUS_BELOW
        } else if self.above(range) > 1e-9 {
            FREE_STATUS_ABOVE
        } else {
            FREE_STATUS_WITHIN
        }
    }
}

/// „1,5“ – Zahl mit höchstens einer Nachkommastelle und deutschem Komma.
pub fn decimal(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}").replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE: FreeDaysRange = FreeDaysRange { min: 1.5, max: 2.0 };

    fn month(work: u32, free: u32, excluded: u32) -> FreeDays {
        FreeDays::count(
            std::iter::repeat_n(DayUse::Work, work as usize)
                .chain(std::iter::repeat_n(DayUse::Free, free as usize))
                .chain(std::iter::repeat_n(DayUse::Excluded, excluded as usize)),
        )
    }

    #[test]
    fn a_31_day_month_needs_7_to_8_free_days() {
        let (low, high) = month(24, 7, 0).bounds(RANGE);
        assert!((low - 6.643).abs() < 0.01 && (high - 8.857).abs() < 0.01);
        assert_eq!(month(24, 7, 0).status(RANGE), FREE_STATUS_WITHIN);
        assert_eq!(month(25, 6, 0).status(RANGE), FREE_STATUS_BELOW);
        assert_eq!(month(22, 9, 0).status(RANGE), FREE_STATUS_ABOVE);
    }

    #[test]
    fn vacation_and_sickness_are_neither_free_nor_part_of_the_reference() {
        // 10 Tage Urlaub: Bezugszeitraum 21 Tage = 3 Wochen → 4,5–6 freie Tage.
        let days = month(16, 5, 10);
        assert_eq!(days.reference_days, 21);
        assert_eq!(days.free_days, 5);
        assert!((days.per_week() - 5.0 / 3.0).abs() < 1e-9);
        assert_eq!(days.status(RANGE), FREE_STATUS_WITHIN);
        // Ganzer Monat Urlaub: kein Bezugszeitraum, keine Bewertung.
        assert_eq!(month(0, 0, 31).status(RANGE), FREE_STATUS_NONE);
        assert_eq!(month(0, 0, 31).below(RANGE), 0.0);
    }
}
