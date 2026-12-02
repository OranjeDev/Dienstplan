//! Planungseinstellungen des positionsbasierten Modells 2 (Einstellungsseite).
//!
//! Reine Logik ohne SQLite: Standardwerte, Prüfung, Normalisierung, Hash und
//! die Auflösung des Positionsbedarfs je Tagestyp. Gespeichert werden die
//! Einstellungen als ein JSON-Wert in `app_settings` (`settings_repository`).
//! Ist nichts gespeichert, gelten exakt die bisherigen festen Werte:
//!
//! - Dienst-Zielbereich Februar 20–21, übrige Monate 25–26,
//! - harte Stundenobergrenze 184 h je aktivem Mitarbeiter (Generator),
//! - weiche Mindeststunden 173 h je aktivem Mitarbeiter (neue Regel: der
//!   Generator versucht sie zu erreichen, der Prüfbericht weist Fehlstunden aus),
//! - Besetzung je Position = Bedarf aus dem Katalog an jedem Arbeitstag der Schicht.
//!
//! Modell 3 (Übergang) und das gesperrte Modell 1 lesen diese Einstellungen nicht.
//!
//! **Abweichende Besetzung:** je Position optional für normale Wochentage
//! (Mo–Fr), Samstag, Sonntag und gesetzliche Feiertage. Ein leerer Wert
//! bedeutet „Bedarf aus dem Katalog“. Ein Feiertag ohne eigenen Wert nutzt den
//! Wert seines Wochentags (Samstag, Sonntag oder Wochentag). Die Einstellungen
//! ändern nur die **Anzahl** an Tagen, an denen die Schicht laut Katalog
//! arbeitet, und an aktiven Positionen – sie fügen keine Arbeitstage hinzu und
//! umgehen keine Einsatzberechtigungen.

use super::calendar::MonthContext;
use super::catalog::{PlanningCatalog, Position};
use super::free_days::decimal;
use super::targets::{
    DutyTargetRange, DUTY_TARGET_FEBRUARY, DUTY_TARGET_OTHER_MONTHS, POSITION_MONTHLY_TARGET_H,
};
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Bisherige harte Obergrenze: Monatsziel 176 h + 8 h Toleranz.
pub const DEFAULT_MAX_MONTHLY_HOURS: f64 = 184.0;
/// Weiche Mindeststunden je Monat (gearbeitete Stunden + Gutschrift).
pub const DEFAULT_MIN_MONTHLY_HOURS: f64 = 173.0;
/// Zulässiger Bereich der Obergrenze (Eingabeprüfung).
pub const MIN_MAX_MONTHLY_HOURS: f64 = 8.0;
pub const MAX_MAX_MONTHLY_HOURS: f64 = 400.0;
/// Höchster zulässiger Besetzungswert je Position und Tag.
pub const MAX_STAFFING: u32 = 50;

/// Tagestyp für die abweichende Besetzung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayType {
    Weekday,
    Saturday,
    Sunday,
    Holiday,
}

/// Tagestyp eines Kalendertags; ein gesetzlicher Feiertag hat Vorrang.
pub fn day_type(date: NaiveDate, is_holiday: bool) -> DayType {
    if is_holiday {
        return DayType::Holiday;
    }
    match date.weekday() {
        Weekday::Sat => DayType::Saturday,
        Weekday::Sun => DayType::Sunday,
        _ => DayType::Weekday,
    }
}

/// Abweichende Besetzung einer Position; `None` = Bedarf aus dem Katalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PositionStaffing {
    pub position_id: String,
    #[serde(default)]
    pub weekday: Option<u32>,
    #[serde(default)]
    pub saturday: Option<u32>,
    #[serde(default)]
    pub sunday: Option<u32>,
    #[serde(default)]
    pub holiday: Option<u32>,
}

impl PositionStaffing {
    fn is_empty(&self) -> bool {
        self.weekday.is_none()
            && self.saturday.is_none()
            && self.sunday.is_none()
            && self.holiday.is_none()
    }

    /// Wert für einen Kalendertag ohne Feiertagsbezug.
    fn regular(&self, date: NaiveDate) -> Option<u32> {
        match day_type(date, false) {
            DayType::Saturday => self.saturday,
            DayType::Sunday => self.sunday,
            _ => self.weekday,
        }
    }

    /// Eingestellter Wert eines Tages; Feiertag ohne eigenen Wert → Wochentag.
    pub fn value_on(&self, date: NaiveDate, is_holiday: bool) -> Option<u32> {
        if is_holiday {
            self.holiday.or_else(|| self.regular(date))
        } else {
            self.regular(date)
        }
    }
}

fn default_february() -> DutyTargetRange {
    DUTY_TARGET_FEBRUARY
}

fn default_other_months() -> DutyTargetRange {
    DUTY_TARGET_OTHER_MONTHS
}

fn default_max_monthly_hours() -> f64 {
    DEFAULT_MAX_MONTHLY_HOURS
}

fn default_min_monthly_hours() -> f64 {
    DEFAULT_MIN_MONTHLY_HOURS
}

fn default_free_days_per_week() -> FreeDaysRange {
    DEFAULT_FREE_DAYS_PER_WEEK
}

fn default_fairness_history_months() -> u32 {
    DEFAULT_FAIRNESS_HISTORY_MONTHS
}

/// Zielbereich der freien Tage je Mitarbeiter und Woche (Monatsdurchschnitt).
/// Weich: einzelne Wochen dürfen abweichen; Besetzung und harte Regeln gehen vor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreeDaysRange {
    pub min: f64,
    pub max: f64,
}

/// Standard: 1,5 bis 2 freie Tage je Woche.
pub const DEFAULT_FREE_DAYS_PER_WEEK: FreeDaysRange = FreeDaysRange { min: 1.5, max: 2.0 };
/// Standard-Rückblick für die monatsübergreifende Sonntags-/Feiertagsfairness.
pub const DEFAULT_FAIRNESS_HISTORY_MONTHS: u32 = 12;
/// Höchster einstellbarer Rückblick (Monate).
pub const MAX_FAIRNESS_HISTORY_MONTHS: u32 = 36;

/// Planungseinstellungen von Modell 2. Fehlende Felder erhalten beim Lesen die
/// bisherigen Standardwerte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningSettings {
    /// Dienst-Zielbereich im Februar (28 und 29 Tage).
    #[serde(default = "default_february")]
    pub duty_target_february: DutyTargetRange,
    /// Dienst-Zielbereich aller übrigen Monate.
    #[serde(default = "default_other_months")]
    pub duty_target_other_months: DutyTargetRange,
    /// Harte Obergrenze der Monatsstunden je aktivem Mitarbeiter (Generator).
    #[serde(default = "default_max_monthly_hours")]
    pub max_monthly_hours: f64,
    /// Weiche Mindeststunden je aktivem Mitarbeiter (gearbeitet + Gutschrift).
    /// Der Generator versucht sie zu erreichen, ohne Dienste über den Bedarf
    /// hinaus zu planen; Fehlstunden werden fair geteilt und als Hinweis gemeldet.
    #[serde(default = "default_min_monthly_hours")]
    pub min_monthly_hours: f64,
    /// Weicher Zielbereich freier Tage je Woche (Durchschnitt über den Monat;
    /// Urlaub, Krank und unbekannte Einträge zählen weder als frei noch zum
    /// Bezugszeitraum).
    #[serde(default = "default_free_days_per_week")]
    pub free_days_per_week: FreeDaysRange,
    /// Rückblick in Monaten für die faire Verteilung von Sonntags- und
    /// Feiertagsdiensten über Monatsgrenzen; 0 = nur innerhalb des Monats.
    #[serde(default = "default_fairness_history_months")]
    pub fairness_history_months: u32,
    /// Abweichende Besetzung je Position (nur Positionen mit mindestens einem Wert).
    #[serde(default)]
    pub staffing: Vec<PositionStaffing>,
}

impl Default for PlanningSettings {
    fn default() -> Self {
        PlanningSettings {
            duty_target_february: DUTY_TARGET_FEBRUARY,
            duty_target_other_months: DUTY_TARGET_OTHER_MONTHS,
            max_monthly_hours: DEFAULT_MAX_MONTHLY_HOURS,
            min_monthly_hours: DEFAULT_MIN_MONTHLY_HOURS,
            free_days_per_week: DEFAULT_FREE_DAYS_PER_WEEK,
            fairness_history_months: DEFAULT_FAIRNESS_HISTORY_MONTHS,
            staffing: Vec::new(),
        }
    }
}

impl PlanningSettings {
    /// Dienst-Zielbereich des Monats; Februar allein an der Monatsnummer.
    pub fn duty_target(&self, context: &MonthContext) -> DutyTargetRange {
        if context.month == 2 {
            self.duty_target_february
        } else {
            self.duty_target_other_months
        }
    }

    /// Toleranz über dem Monatsziel, die der Obergrenze entspricht
    /// (Standard: 184 h − 176 h = 8 h).
    pub fn over_target_tolerance_h(&self) -> f64 {
        self.max_monthly_hours - POSITION_MONTHLY_TARGET_H
    }

    pub fn staffing_of(&self, position_id: &str) -> Option<&PositionStaffing> {
        self.staffing
            .iter()
            .find(|staffing| staffing.position_id == position_id)
    }

    /// Bedarf einer Position an einem Kalendertag (einzige Berechnungsstelle
    /// für Generator, Validierung, Verteilung und Monatsansicht von Modell 2).
    /// 0, wenn die Position oder ihre Schicht inaktiv ist oder die Schicht an
    /// diesem Wochentag laut Katalog nicht arbeitet.
    pub fn demand_on(
        &self,
        catalog: &PlanningCatalog,
        position: &Position,
        date: NaiveDate,
        is_holiday: bool,
    ) -> u32 {
        let runs = position.active
            && catalog
                .shift_of(position)
                .is_some_and(|shift| shift.runs_on(date));
        if !runs {
            return 0;
        }
        self.staffing_of(&position.id)
            .and_then(|staffing| staffing.value_on(date, is_holiday))
            .unwrap_or(position.demand)
    }

    /// Einheitliche Form: leere Einträge entfernt, je Position ein Eintrag,
    /// nach Positions-ID sortiert. Grundlage für Speichern und Hash.
    pub fn normalized(&self) -> PlanningSettings {
        let mut staffing: Vec<PositionStaffing> = Vec::new();
        for entry in &self.staffing {
            let id = entry.position_id.trim();
            if id.is_empty() || entry.is_empty() {
                continue;
            }
            let entry = PositionStaffing {
                position_id: id.to_string(),
                ..entry.clone()
            };
            match staffing
                .iter_mut()
                .find(|e| e.position_id == entry.position_id)
            {
                Some(existing) => *existing = entry,
                None => staffing.push(entry),
            }
        }
        staffing.sort_by(|a, b| a.position_id.cmp(&b.position_id));
        PlanningSettings {
            staffing,
            ..self.clone()
        }
    }

    /// Entspricht (nach Normalisierung) den bisherigen festen Werten.
    pub fn is_default(&self) -> bool {
        self.normalized() == PlanningSettings::default()
    }

    /// Eingabeprüfung mit verständlicher Meldung.
    pub fn check(&self) -> Result<(), String> {
        check_range("Februar", self.duty_target_february, 29)?;
        check_range("übrige Monate", self.duty_target_other_months, 31)?;
        if !self.max_monthly_hours.is_finite()
            || self.max_monthly_hours < MIN_MAX_MONTHLY_HOURS
            || self.max_monthly_hours > MAX_MAX_MONTHLY_HOURS
        {
            return Err(format!(
                "Die Stundenobergrenze muss zwischen {MIN_MAX_MONTHLY_HOURS:.0} und {MAX_MAX_MONTHLY_HOURS:.0} Stunden liegen."
            ));
        }
        if !self.min_monthly_hours.is_finite()
            || self.min_monthly_hours < 0.0
            || self.min_monthly_hours > MAX_MAX_MONTHLY_HOURS
        {
            return Err(format!(
                "Die Mindeststunden müssen zwischen 0 und {MAX_MAX_MONTHLY_HOURS:.0} Stunden liegen."
            ));
        }
        if self.min_monthly_hours > self.max_monthly_hours {
            return Err(format!(
                "Die Mindeststunden ({:.0} h) dürfen nicht höher sein als die Stundenobergrenze ({:.0} h).",
                self.min_monthly_hours, self.max_monthly_hours
            ));
        }
        let free = self.free_days_per_week;
        if !free.min.is_finite() || !free.max.is_finite() || free.min < 0.0 || free.max > 7.0 {
            return Err("Freie Tage je Woche: erlaubt sind 0 bis 7.".into());
        }
        if free.min > free.max {
            return Err(
                "Freie Tage je Woche: Die untere Grenze darf nicht über der oberen liegen.".into(),
            );
        }
        if self.fairness_history_months > MAX_FAIRNESS_HISTORY_MONTHS {
            return Err(format!(
                "Rückblick für Sonntage und Feiertage: höchstens {MAX_FAIRNESS_HISTORY_MONTHS} Monate."
            ));
        }
        for entry in &self.staffing {
            for value in [entry.weekday, entry.saturday, entry.sunday, entry.holiday]
                .into_iter()
                .flatten()
            {
                if value > MAX_STAFFING {
                    return Err(format!(
                        "Die Besetzung je Tag darf höchstens {MAX_STAFFING} betragen."
                    ));
                }
            }
        }
        Ok(())
    }

    /// Widersprüche zwischen Dienst-Zielbereich, Mindeststunden, Obergrenze und
    /// freien Tagen je Woche für einen Monat mit `days` Tagen (ohne Abwesenheit,
    /// `hours_per_duty` je Dienst). Leer = die Regeln passen zusammen. Die
    /// Regeln bleiben gültig; der Generator gewichtet sie (Besetzung und harte
    /// Regeln vor Mindeststunden und freien Tagen).
    pub fn rule_conflicts(&self, month: u32, days: u32, hours_per_duty: f64) -> Vec<String> {
        let mut result = Vec::new();
        if days == 0 || hours_per_duty <= 0.0 {
            return result;
        }
        let free = self.free_days_per_week;
        let weeks = days as f64 / 7.0;
        // Dienste, die der Zielbereich freier Tage zulässt.
        let most = days as f64 - free.min * weeks;
        let fewest = (days as f64 - free.max * weeks).max(0.0);
        let label = format!(
            "{}–{} freie Tage je Woche (bei {days} Tagen {}–{} Dienste)",
            decimal(free.min),
            decimal(free.max),
            decimal(fewest),
            decimal(most)
        );
        let target = if month == 2 {
            self.duty_target_february
        } else {
            self.duty_target_other_months
        };
        if target.min as f64 > most + 1e-9 {
            result.push(format!(
                "Dienst-Zielbereich {}–{} passt nicht zu {label}: Er ließe nur {}–{} freie Tage je Woche zu.",
                target.min,
                target.max,
                decimal((days as f64 - target.max as f64).max(0.0) / weeks),
                decimal((days as f64 - target.min as f64).max(0.0) / weeks)
            ));
        } else if (target.max as f64) < fewest - 1e-9 {
            result.push(format!(
                "Dienst-Zielbereich {}–{} passt nicht zu {label}: Er ergäbe mehr als {} freie Tage je Woche.",
                target.min,
                target.max,
                decimal(free.max)
            ));
        }
        let needed = (self.min_monthly_hours / hours_per_duty).ceil();
        if self.min_monthly_hours > 0.0 && needed > most + 1e-9 {
            result.push(format!(
                "Mindeststunden {} h brauchen {} Dienste; {label} lassen höchstens {} zu.",
                decimal(self.min_monthly_hours),
                decimal(needed),
                decimal(most.floor())
            ));
        }
        let cap = (self.max_monthly_hours / hours_per_duty).floor();
        if cap < fewest.ceil() - 1e-9 {
            result.push(format!(
                "Stundenobergrenze {} h erlaubt höchstens {} Dienste; {label} verlangen mindestens {}.",
                decimal(self.max_monthly_hours),
                decimal(cap),
                decimal(fewest.ceil())
            ));
        }
        result
    }

    /// SHA-256 der normalisierten Einstellungen (hexadezimal).
    pub fn hash(&self) -> String {
        let json = serde_json::to_string(&self.normalized()).unwrap_or_default();
        Sha256::digest(json.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

fn check_range(label: &str, range: DutyTargetRange, days: u32) -> Result<(), String> {
    if range.min > range.max {
        return Err(format!(
            "Zielbereich {label}: Die untere Grenze darf nicht über der oberen liegen."
        ));
    }
    if range.max > days {
        return Err(format!(
            "Zielbereich {label}: höchstens {days} Dienste (Tage des Monats)."
        ));
    }
    Ok(())
}

/// Schnappschuss der Einstellungen in einem Modell-2-Entwurf (gespeichert in
/// `schedule_drafts.config_json` unter `planningSettings`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    pub hash: String,
    /// `true`, wenn die Einstellungen den bisherigen Standardwerten entsprechen.
    pub is_default: bool,
    pub settings: PlanningSettings,
}

impl SettingsSnapshot {
    pub fn of(settings: &PlanningSettings) -> SettingsSnapshot {
        SettingsSnapshot {
            hash: settings.hash(),
            is_default: settings.is_default(),
            settings: settings.normalized(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::catalog::{ShiftDefinition, Workdays};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn catalog(workdays: Workdays) -> PlanningCatalog {
        PlanningCatalog {
            shifts: vec![ShiftDefinition {
                id: "s".into(),
                name: "Früh".into(),
                color: "#112233".into(),
                start_min: 360,
                end_min: 840,
                workdays,
                night_rules: false,
                active: true,
                sort_order: 0,
            }],
            positions: vec![Position {
                id: "p".into(),
                code: "P".into(),
                name: String::new(),
                shift_id: "s".into(),
                color: None,
                demand: 1,
                active: true,
                sort_order: 0,
            }],
        }
    }

    fn all_days() -> Workdays {
        Workdays(0b111_1111)
    }

    fn staffing(
        weekday: Option<u32>,
        saturday: Option<u32>,
        sunday: Option<u32>,
        holiday: Option<u32>,
    ) -> PlanningSettings {
        PlanningSettings {
            staffing: vec![PositionStaffing {
                position_id: "p".into(),
                weekday,
                saturday,
                sunday,
                holiday,
            }],
            ..PlanningSettings::default()
        }
    }

    #[test]
    fn defaults_equal_the_previous_fixed_values() {
        let settings = PlanningSettings::default();
        assert_eq!(
            settings.duty_target_february,
            DutyTargetRange { min: 20, max: 21 }
        );
        assert_eq!(
            settings.duty_target_other_months,
            DutyTargetRange { min: 25, max: 26 }
        );
        assert_eq!(settings.max_monthly_hours, 184.0);
        assert_eq!(settings.min_monthly_hours, 173.0);
        assert_eq!(settings.over_target_tolerance_h(), 8.0);
        assert!(settings.staffing.is_empty());
        assert!(settings.is_default());
        assert!(settings.check().is_ok());
    }

    #[test]
    fn missing_fields_in_stored_json_fall_back_to_defaults() {
        let parsed: PlanningSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, PlanningSettings::default());
        let parsed: PlanningSettings = serde_json::from_str(r#"{"maxMonthlyHours": 190}"#).unwrap();
        assert_eq!(parsed.max_monthly_hours, 190.0);
        assert_eq!(parsed.min_monthly_hours, 173.0, "fehlendes Feld → 173 h");
        assert_eq!(parsed.duty_target_february, DUTY_TARGET_FEBRUARY);
    }

    #[test]
    fn duty_target_uses_february_only_for_month_two() {
        let settings = PlanningSettings {
            duty_target_february: DutyTargetRange { min: 18, max: 19 },
            duty_target_other_months: DutyTargetRange { min: 22, max: 24 },
            ..PlanningSettings::default()
        };
        for year in [2027, 2028] {
            assert_eq!(
                settings.duty_target(&MonthContext::new(year, 2).unwrap()),
                DutyTargetRange { min: 18, max: 19 }
            );
        }
        for month in [1, 3, 4, 12] {
            assert_eq!(
                settings.duty_target(&MonthContext::new(2027, month).unwrap()),
                DutyTargetRange { min: 22, max: 24 }
            );
        }
    }

    #[test]
    fn default_demand_equals_the_catalog_on_every_day() {
        let settings = PlanningSettings::default();
        let catalog = catalog(Workdays::of(&[
            Weekday::Mon,
            Weekday::Tue,
            Weekday::Wed,
            Weekday::Thu,
            Weekday::Fri,
        ]));
        let position = &catalog.positions[0];
        for day in 1..=31 {
            let date = d(2026, 12, day);
            for holiday in [false, true] {
                assert_eq!(
                    settings.demand_on(&catalog, position, date, holiday),
                    catalog.demand_on(position, date),
                    "{date} holiday={holiday}"
                );
            }
        }
    }

    #[test]
    fn staffing_differs_by_weekday_saturday_sunday_and_holiday() {
        let catalog = catalog(all_days());
        let position = &catalog.positions[0];
        let settings = staffing(Some(2), Some(3), Some(4), Some(5));
        // 2026-12-04 Freitag, 05 Samstag, 06 Sonntag.
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 4), false),
            2
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 5), false),
            3
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 6), false),
            4
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 25), true),
            5
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 26), true),
            5
        );
    }

    #[test]
    fn empty_values_fall_back_and_holiday_uses_its_weekday_value() {
        let catalog = catalog(all_days());
        let position = &catalog.positions[0];
        let settings = staffing(None, Some(0), Some(3), None);
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 4), false),
            1,
            "Katalog"
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 5), false),
            0
        );
        // Feiertag ohne eigenen Wert: Freitag → Katalog, Samstag → 0, Sonntag → 3.
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 25), true),
            1
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 26), true),
            0
        );
        assert_eq!(
            settings.demand_on(&catalog, position, d(2026, 12, 27), true),
            3
        );
    }

    #[test]
    fn settings_never_add_workdays_or_activate_positions() {
        let mut catalog = catalog(Workdays::of(&[Weekday::Mon, Weekday::Tue]));
        let settings = staffing(Some(2), Some(3), Some(4), Some(5));
        let position = catalog.positions[0].clone();
        // Samstag/Sonntag arbeitet die Schicht nicht → 0 trotz Einstellung.
        assert_eq!(
            settings.demand_on(&catalog, &position, d(2026, 12, 5), false),
            0
        );
        assert_eq!(
            settings.demand_on(&catalog, &position, d(2026, 12, 6), false),
            0
        );
        assert_eq!(
            settings.demand_on(&catalog, &position, d(2026, 12, 26), true),
            0
        );
        assert_eq!(
            settings.demand_on(&catalog, &position, d(2026, 12, 7), false),
            2
        );
        catalog.positions[0].active = false;
        let inactive = catalog.positions[0].clone();
        assert_eq!(
            settings.demand_on(&catalog, &inactive, d(2026, 12, 7), false),
            0
        );
    }

    #[test]
    fn normalization_drops_empty_entries_and_makes_the_hash_stable() {
        let mut settings = staffing(None, None, None, None);
        assert!(settings.is_default(), "leerer Eintrag = Standard");
        assert_eq!(settings.hash(), PlanningSettings::default().hash());
        settings.staffing.push(PositionStaffing {
            position_id: "b".into(),
            sunday: Some(2),
            ..PositionStaffing::default()
        });
        settings.staffing.push(PositionStaffing {
            position_id: "a".into(),
            weekday: Some(1),
            ..PositionStaffing::default()
        });
        let mut reordered = settings.clone();
        reordered.staffing.reverse();
        assert_eq!(settings.hash(), reordered.hash());
        assert_ne!(settings.hash(), PlanningSettings::default().hash());
        assert_eq!(
            settings
                .normalized()
                .staffing
                .iter()
                .map(|s| s.position_id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    #[test]
    fn any_value_change_changes_the_hash() {
        let base = PlanningSettings::default().hash();
        let variants = [
            PlanningSettings {
                max_monthly_hours: 185.0,
                ..PlanningSettings::default()
            },
            PlanningSettings {
                min_monthly_hours: 170.0,
                ..PlanningSettings::default()
            },
            PlanningSettings {
                duty_target_february: DutyTargetRange { min: 20, max: 22 },
                ..PlanningSettings::default()
            },
            PlanningSettings {
                duty_target_other_months: DutyTargetRange { min: 24, max: 26 },
                ..PlanningSettings::default()
            },
        ];
        for changed in variants {
            assert_ne!(changed.hash(), base);
        }
    }

    #[test]
    fn invalid_input_is_rejected_with_a_message() {
        let february = |min, max| PlanningSettings {
            duty_target_february: DutyTargetRange { min, max },
            ..PlanningSettings::default()
        };
        assert!(february(22, 21)
            .check()
            .unwrap_err()
            .contains("untere Grenze"));
        assert!(february(20, 30).check().unwrap_err().contains("29"));
        let other = PlanningSettings {
            duty_target_other_months: DutyTargetRange { min: 25, max: 32 },
            ..PlanningSettings::default()
        };
        assert!(other.check().is_err());
        for hours in [0.0, 7.0, 401.0, f64::NAN, f64::INFINITY] {
            let settings = PlanningSettings {
                max_monthly_hours: hours,
                ..PlanningSettings::default()
            };
            assert!(settings.check().is_err(), "{hours}");
        }
        let hours = |min_monthly_hours, max_monthly_hours| PlanningSettings {
            min_monthly_hours,
            max_monthly_hours,
            ..PlanningSettings::default()
        };
        assert!(hours(185.0, 184.0)
            .check()
            .unwrap_err()
            .contains("nicht höher sein als die Stundenobergrenze"));
        assert!(hours(184.0, 184.0).check().is_ok(), "gleich ist erlaubt");
        assert!(
            hours(0.0, 184.0).check().is_ok(),
            "0 = keine Mindestvorgabe"
        );
        assert!(
            hours(173.0, 160.0).check().is_err(),
            "Obergrenze unter Standard-Minimum"
        );
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(hours(bad, 184.0).check().is_err(), "{bad}");
        }
        assert!(staffing(Some(51), None, None, None).check().is_err());
        assert!(staffing(Some(50), Some(0), None, None).check().is_ok());
    }
}
