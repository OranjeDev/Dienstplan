//! Schicht- und Positionskatalog (Phase 6, positionsbasierte Planung).
//!
//! Schichten und Positionen werden in SQLite verwaltet; dieses Modul enthält
//! nur die Typen und die fachlichen Berechnungen. Es gibt hier **keine**
//! fest hinterlegten Schichten, Positionen, Mitarbeiter-IDs oder Namen.
//!
//! Verbindliche Entscheidungen (Spezifikation Phase 6):
//! - E1  IK3 ist eine eigene Schicht mit genau einer Position (reine Daten).
//! - E2  Personalbedarf gibt es nur auf Positionsebene; der Schichtbedarf ist
//!   immer die Summe der zugehörigen Positionen.
//! - E3  Arbeitstage werden an der Schicht konfiguriert.
//! - E4  Nachtregeln sind eine Eigenschaft der Schicht (`night_rules`).
//! - E5  Positionsfarbe hat Vorrang, sonst gilt die Schichtfarbe.
//! - E15 Frei, Urlaub und Krank sind feste Abwesenheitsarten, keine Schichten.

use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

pub const MINUTES_PER_DAY: i64 = 24 * 60;

/// Planungsmodell eines Entwurfs (`schedule_drafts.planning_model`).
pub const PLANNING_MODEL_LEGACY: i64 = 1;
pub const PLANNING_MODEL_POSITIONS: i64 = 2;

/// Feste Abwesenheitsarten (E15) – werden nicht als Schichten verwaltet.
pub const ABSENCE_TYPES: [&str; 3] = ["Frei", "Urlaub", "Krank"];

// ---------------------------------------------------------------------------
// Arbeitstage
// ---------------------------------------------------------------------------

/// Arbeitstage als Bitmaske: Bit 0 = Montag … Bit 6 = Sonntag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Workdays(pub u8);

impl Workdays {
    pub const ALL: Workdays = Workdays(0b111_1111);
    pub const MONDAY_TO_FRIDAY: Workdays = Workdays(0b001_1111);

    fn bit(weekday: Weekday) -> u8 {
        1 << weekday.num_days_from_monday()
    }

    pub fn of(days: &[Weekday]) -> Workdays {
        Workdays(days.iter().fold(0, |mask, day| mask | Workdays::bit(*day)))
    }

    pub fn contains(self, weekday: Weekday) -> bool {
        self.0 & Workdays::bit(weekday) != 0
    }

    pub fn applies_to(self, date: NaiveDate) -> bool {
        self.contains(date.weekday())
    }

    pub fn is_empty(self) -> bool {
        self.0 & 0b111_1111 == 0
    }

    /// Kurzform zur Anzeige, z. B. „Mo–So“, „Mo–Fr“, „Mo, Mi, Fr“.
    pub fn label(self) -> String {
        const NAMES: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
        match self.0 & 0b111_1111 {
            0b111_1111 => return "Mo–So".into(),
            0b001_1111 => return "Mo–Fr".into(),
            0 => return "keine".into(),
            _ => {}
        }
        (0..7)
            .filter(|index| self.0 & (1 << index) != 0)
            .map(|index| NAMES[index])
            .collect::<Vec<_>>()
            .join(", ")
    }
}

// ---------------------------------------------------------------------------
// Schichten und Positionen
// ---------------------------------------------------------------------------

/// Schichtdefinition (Tabelle `shift_definitions`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShiftDefinition {
    pub id: String,
    pub name: String,
    /// Farbe als `#rrggbb`.
    pub color: String,
    /// Beginn in Minuten ab Mitternacht (0–1439).
    pub start_min: i64,
    /// Ende in Minuten ab Mitternacht (0–1439); `end <= start` = endet am Folgetag.
    pub end_min: i64,
    pub workdays: Workdays,
    /// Nachtregeln anwenden (max. Nächte am Stück, freie Tage nach Nachtblock).
    pub night_rules: bool,
    pub active: bool,
    pub sort_order: i64,
}

impl ShiftDefinition {
    /// Endet die Schicht am Folgetag?
    pub fn crosses_midnight(&self) -> bool {
        self.end_min <= self.start_min
    }

    /// Dauer in Minuten, auch über Mitternacht.
    pub fn duration_min(&self) -> i64 {
        if self.crosses_midnight() {
            self.end_min + MINUTES_PER_DAY - self.start_min
        } else {
            self.end_min - self.start_min
        }
    }

    pub fn hours(&self) -> f64 {
        self.duration_min() as f64 / 60.0
    }

    /// Schicht findet an diesem Kalendertag (Tag des Beginns) statt.
    pub fn runs_on(&self, date: NaiveDate) -> bool {
        self.active && self.workdays.applies_to(date)
    }

    /// Fachliche Prüfung einer Schichtdefinition (Eingabe der Verwaltung).
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Die Schicht benötigt einen Namen.".into());
        }
        if !is_valid_color(&self.color) {
            return Err(format!(
                "Ungültige Schichtfarbe „{}“ (erwartet #rrggbb).",
                self.color
            ));
        }
        for (label, value) in [("Beginn", self.start_min), ("Ende", self.end_min)] {
            if !(0..MINUTES_PER_DAY).contains(&value) {
                return Err(format!("{label} muss zwischen 00:00 und 23:59 liegen."));
            }
        }
        if self.start_min == self.end_min {
            return Err("Beginn und Ende dürfen nicht gleich sein.".into());
        }
        if self.workdays.is_empty() {
            return Err("Die Schicht benötigt mindestens einen Arbeitstag.".into());
        }
        Ok(())
    }
}

/// Position (Tabelle `positions`), immer genau einer Schicht zugeordnet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub id: String,
    /// Eindeutiges Kürzel, z. B. „LF“.
    pub code: String,
    pub name: String,
    pub shift_id: String,
    /// Eigene Farbe; `None` = Farbe der Schicht.
    pub color: Option<String>,
    /// Personalbedarf je Arbeitstag der Schicht.
    pub demand: u32,
    pub active: bool,
    pub sort_order: i64,
}

impl Position {
    /// Positionsfarbe hat Vorrang, sonst Schichtfarbe (E5).
    pub fn effective_color<'a>(&'a self, shift: &'a ShiftDefinition) -> &'a str {
        self.color
            .as_deref()
            .filter(|color| !color.is_empty())
            .unwrap_or(&shift.color)
    }

    pub fn check(&self) -> Result<(), String> {
        let code = self.code.trim();
        if code.is_empty() {
            return Err("Die Position benötigt ein Kürzel.".into());
        }
        if code.len() > 12 || code.chars().any(char::is_whitespace) {
            return Err(
                "Das Kürzel darf höchstens 12 Zeichen und keine Leerzeichen enthalten.".into(),
            );
        }
        if self.shift_id.trim().is_empty() {
            return Err("Die Position muss einer Schicht zugeordnet sein.".into());
        }
        if let Some(color) = &self.color {
            if !color.is_empty() && !is_valid_color(color) {
                return Err(format!(
                    "Ungültige Positionsfarbe „{color}“ (erwartet #rrggbb)."
                ));
            }
        }
        Ok(())
    }
}

/// Einsatzberechtigung (Tabelle `employee_position_permissions`).
/// Fehlt ein Eintrag, gilt „Nein“ – neue Positionen sind damit automatisch
/// für alle Mitarbeiter nicht freigegeben (E7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionPermission {
    pub employee_id: String,
    pub position_id: String,
    pub allowed: bool,
}

/// Historische Angaben eines Dienstes (E10): bleiben auch bei späterer
/// Umbenennung, Zeitänderung, Deaktivierung oder Löschung lesbar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionSnapshot {
    pub position_id: Option<String>,
    pub code: String,
    pub start_min: i64,
    pub duration_min: i64,
    pub night_rules: bool,
}

impl PositionSnapshot {
    pub fn of(position: &Position, shift: &ShiftDefinition) -> PositionSnapshot {
        PositionSnapshot {
            position_id: Some(position.id.clone()),
            code: position.code.clone(),
            start_min: shift.start_min,
            duration_min: shift.duration_min(),
            night_rules: shift.night_rules,
        }
    }
}

// ---------------------------------------------------------------------------
// Katalog
// ---------------------------------------------------------------------------

/// Vollständiger Katalog aus Schichten und Positionen.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningCatalog {
    pub shifts: Vec<ShiftDefinition>,
    pub positions: Vec<Position>,
}

impl PlanningCatalog {
    pub fn shift(&self, id: &str) -> Option<&ShiftDefinition> {
        self.shifts.iter().find(|shift| shift.id == id)
    }

    pub fn position(&self, id: &str) -> Option<&Position> {
        self.positions.iter().find(|position| position.id == id)
    }

    pub fn position_by_code(&self, code: &str) -> Option<&Position> {
        self.positions
            .iter()
            .find(|position| position.code.eq_ignore_ascii_case(code))
    }

    pub fn shift_of(&self, position: &Position) -> Option<&ShiftDefinition> {
        self.shift(&position.shift_id)
    }

    /// Planbar = Position aktiv **und** ihre Schicht aktiv.
    pub fn is_plannable(&self, position: &Position) -> bool {
        position.active && self.shift_of(position).is_some_and(|shift| shift.active)
    }

    /// Positionen in Anzeigereihenfolge (Schicht, dann Position).
    pub fn ordered_positions(&self) -> Vec<&Position> {
        let mut positions: Vec<&Position> = self.positions.iter().collect();
        positions.sort_by_key(|position| {
            let shift_order = self
                .shift_of(position)
                .map_or(i64::MAX, |shift| shift.sort_order);
            (
                shift_order,
                position.sort_order,
                position.code.to_lowercase(),
            )
        });
        positions
    }

    pub fn positions_of_shift(&self, shift_id: &str) -> Vec<&Position> {
        self.ordered_positions()
            .into_iter()
            .filter(|position| position.shift_id == shift_id)
            .collect()
    }

    /// Bedarf einer Position an einem Kalendertag (0 außerhalb der Arbeitstage
    /// oder wenn Position bzw. Schicht inaktiv ist).
    pub fn demand_on(&self, position: &Position, date: NaiveDate) -> u32 {
        match self.shift_of(position) {
            Some(shift) if position.active && shift.runs_on(date) => position.demand,
            _ => 0,
        }
    }

    /// Tagesbedarf = Summe aller Positionsbedarfe (keine Doppelzählung, E2).
    pub fn daily_demand(&self, date: NaiveDate) -> u32 {
        self.positions
            .iter()
            .map(|position| self.demand_on(position, date))
            .sum()
    }

    /// Bedarf einer Schicht je Arbeitstag = Summe ihrer aktiven Positionen (E2).
    pub fn shift_demand(&self, shift_id: &str) -> u32 {
        self.positions
            .iter()
            .filter(|position| position.shift_id == shift_id && position.active)
            .map(|position| position.demand)
            .sum()
    }

    /// Strukturprüfung des gesamten Katalogs.
    pub fn check(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for shift in &self.shifts {
            if let Err(message) = shift.check() {
                problems.push(format!("Schicht „{}“: {message}", shift.name));
            }
        }
        for (index, position) in self.positions.iter().enumerate() {
            if let Err(message) = position.check() {
                problems.push(format!("Position „{}“: {message}", position.code));
            }
            if self.shift(&position.shift_id).is_none() {
                problems.push(format!(
                    "Position „{}“ verweist auf eine unbekannte Schicht.",
                    position.code
                ));
            }
            if self.positions[..index]
                .iter()
                .any(|other| other.code.trim().eq_ignore_ascii_case(position.code.trim()))
            {
                problems.push(format!(
                    "Das Kürzel „{}“ ist mehrfach vergeben.",
                    position.code
                ));
            }
        }
        problems
    }
}

/// Farbe im Format `#rrggbb`.
pub fn is_valid_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// „06:00“ aus Minuten ab Mitternacht.
pub fn format_time(minutes: i64) -> String {
    let minutes = minutes.rem_euclid(MINUTES_PER_DAY);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn shift(id: &str, start: &str, end: &str, workdays: Workdays, night: bool) -> ShiftDefinition {
        let minutes = |value: &str| {
            let (h, m) = value.split_once(':').unwrap();
            h.parse::<i64>().unwrap() * 60 + m.parse::<i64>().unwrap()
        };
        ShiftDefinition {
            id: id.into(),
            name: format!("Schicht {id}"),
            color: "#aabbcc".into(),
            start_min: minutes(start),
            end_min: minutes(end),
            workdays,
            night_rules: night,
            active: true,
            sort_order: 0,
        }
    }

    fn position(id: &str, code: &str, shift_id: &str, demand: u32) -> Position {
        Position {
            id: id.into(),
            code: code.into(),
            name: code.into(),
            shift_id: shift_id.into(),
            color: None,
            demand,
            active: true,
            sort_order: 0,
        }
    }

    /// Testkatalog (erfundene IDs; Aufbau wie Spezifikation Phase 6).
    fn catalog() -> PlanningCatalog {
        PlanningCatalog {
            shifts: vec![
                shift("s1", "06:00", "14:00", Workdays::ALL, false),
                shift("s2", "22:00", "06:00", Workdays::ALL, true),
                shift("s3", "08:00", "16:00", Workdays::MONDAY_TO_FRIDAY, false),
            ],
            positions: vec![
                position("p1", "A1", "s1", 1),
                position("p2", "A2", "s1", 1),
                position("p3", "N1", "s2", 1),
                position("p4", "N2", "s2", 1),
                position("p5", "W1", "s3", 1),
            ],
        }
    }

    #[test]
    fn durations_including_midnight() {
        let day = shift("x", "06:00", "14:00", Workdays::ALL, false);
        let night = shift("y", "22:00", "06:00", Workdays::ALL, true);
        let long = shift("z", "19:00", "07:00", Workdays::ALL, true);
        assert!(!day.crosses_midnight());
        assert_eq!(day.duration_min(), 480);
        assert!(night.crosses_midnight());
        assert_eq!(night.duration_min(), 480);
        assert_eq!(night.hours(), 8.0);
        assert_eq!(long.duration_min(), 720, "unterschiedliche Schichtlängen");
    }

    #[test]
    fn workdays_mask() {
        assert!(Workdays::ALL.contains(Weekday::Sun));
        assert!(Workdays::MONDAY_TO_FRIDAY.contains(Weekday::Fri));
        assert!(!Workdays::MONDAY_TO_FRIDAY.contains(Weekday::Sat));
        assert!(!Workdays::MONDAY_TO_FRIDAY.contains(Weekday::Sun));
        assert_eq!(
            Workdays::of(&[Weekday::Mon, Weekday::Wed]).label(),
            "Mo, Mi"
        );
        assert_eq!(Workdays::MONDAY_TO_FRIDAY.label(), "Mo–Fr");
        assert_eq!(Workdays::ALL.label(), "Mo–So");
    }

    #[test]
    fn weekday_only_shift_has_no_weekend_demand() {
        let catalog = catalog();
        let weekday_position = catalog.position_by_code("W1").unwrap();
        // 2026-12-04 Fr, 05 Sa, 06 So, 07 Mo
        assert_eq!(catalog.demand_on(weekday_position, d(2026, 12, 4)), 1);
        assert_eq!(catalog.demand_on(weekday_position, d(2026, 12, 5)), 0);
        assert_eq!(catalog.demand_on(weekday_position, d(2026, 12, 6)), 0);
        assert_eq!(catalog.daily_demand(d(2026, 12, 4)), 5);
        assert_eq!(catalog.daily_demand(d(2026, 12, 5)), 4);
    }

    #[test]
    fn shift_demand_is_sum_of_active_positions_only() {
        let mut catalog = catalog();
        assert_eq!(catalog.shift_demand("s1"), 2);
        catalog.positions[1].active = false;
        assert_eq!(catalog.shift_demand("s1"), 1);
        assert_eq!(catalog.daily_demand(d(2026, 12, 4)), 4);
        catalog.positions[0].demand = 2;
        assert_eq!(catalog.shift_demand("s1"), 2);
    }

    #[test]
    fn inactive_shift_or_position_has_no_demand() {
        let mut catalog = catalog();
        catalog.shifts[1].active = false;
        let night = catalog.position_by_code("N1").unwrap().clone();
        assert_eq!(catalog.demand_on(&night, d(2026, 12, 4)), 0);
        assert!(!catalog.is_plannable(&night));
    }

    #[test]
    fn position_color_overrides_shift_color() {
        let catalog = catalog();
        let mut position = catalog.positions[0].clone();
        let shift = catalog.shift_of(&position).unwrap();
        assert_eq!(position.effective_color(shift), "#aabbcc");
        position.color = Some("#112233".into());
        assert_eq!(position.effective_color(shift), "#112233");
        position.color = Some(String::new());
        assert_eq!(position.effective_color(shift), "#aabbcc");
    }

    #[test]
    fn definition_checks() {
        let mut bad = shift("x", "06:00", "06:00", Workdays::ALL, false);
        assert!(bad.check().is_err(), "Beginn = Ende");
        bad.end_min = 14 * 60;
        bad.workdays = Workdays(0);
        assert!(bad.check().is_err(), "keine Arbeitstage");
        bad.workdays = Workdays::ALL;
        bad.color = "gelb".into();
        assert!(bad.check().is_err(), "Farbe");
        bad.color = "#F2C65F".into();
        assert!(bad.check().is_ok());

        let mut catalog = catalog();
        assert!(catalog.check().is_empty());
        catalog.positions.push(position("p9", "a1", "s1", 1));
        catalog.positions.push(position("p10", "X", "unbekannt", 1));
        let problems = catalog.check();
        assert!(problems.iter().any(|p| p.contains("mehrfach")));
        assert!(problems.iter().any(|p| p.contains("unbekannte Schicht")));
    }

    #[test]
    fn ordering_and_snapshot() {
        let catalog = catalog();
        let codes: Vec<&str> = catalog
            .ordered_positions()
            .iter()
            .map(|p| p.code.as_str())
            .collect();
        assert_eq!(codes, vec!["A1", "A2", "N1", "N2", "W1"]);
        let night = catalog.position_by_code("N2").unwrap();
        let snapshot = PositionSnapshot::of(night, catalog.shift_of(night).unwrap());
        assert_eq!(snapshot.code, "N2");
        assert_eq!(snapshot.start_min, 22 * 60);
        assert_eq!(snapshot.duration_min, 480);
        assert!(snapshot.night_rules);
        assert_eq!(format_time(snapshot.start_min), "22:00");
    }
}
