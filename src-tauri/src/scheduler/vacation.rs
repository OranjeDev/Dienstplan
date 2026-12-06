//! Urlaubsberechnung (Phase 7 / Schritt 3) – reine Funktionen ohne Datenbank.
//!
//! Ein Urlaubstag wird nur abgezogen, wenn der Kalendertag nach dem
//! **vertraglichen Arbeitstage-Muster** des Mitarbeiters ein regulärer Arbeitstag
//! ist und kein gesetzlicher Feiertag. Das vertragliche Muster ist getrennt von
//! der konkreten Dienstplanung: Die tatsächliche Schichtbelegung eines Monats
//! wird nie als Vertragsmodell gedeutet.
//!
//! Jede Entscheidung wird mit einer Begründung ausgegeben. Urlaubsverbrauch
//! (Abzug vom Anspruch) und Stundengutschrift (8 h je gezähltem Tag) sind zwei
//! Berechnungen, die dieselben gezählten Tage verwenden.

use super::holidays::HolidayCalendar;
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

/// Vertragliche Arbeitstage pro Woche als Bitmaske (Bit 0 = Montag … Bit 6 =
/// Sonntag). 0 bedeutet „nicht festgelegt“ – es wird kein Standard angenommen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkWeek(pub u8);

impl WorkWeek {
    pub const UNSET: WorkWeek = WorkWeek(0);
    #[cfg(test)]
    pub const MONDAY_TO_FRIDAY: WorkWeek = WorkWeek(0b001_1111);
    #[cfg(test)]
    pub const MONDAY_TO_SATURDAY: WorkWeek = WorkWeek(0b011_1111);

    pub fn is_set(self) -> bool {
        self.0 & 0b111_1111 != 0
    }

    pub fn works_on(self, weekday: Weekday) -> bool {
        self.0 & (1 << weekday.num_days_from_monday()) != 0
    }

    #[cfg(test)]
    pub fn days_per_week(self) -> u32 {
        (self.0 & 0b111_1111).count_ones()
    }

    /// „Mo–Fr“, „Di–So“, „Mo, Mi, Fr“ …
    pub fn label(self) -> String {
        const NAMES: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
        if !self.is_set() {
            return "nicht festgelegt".to_string();
        }
        let days: Vec<usize> = (0..7).filter(|d| self.0 & (1 << d) != 0).collect();
        let contiguous = days.windows(2).all(|pair| pair[1] == pair[0] + 1);
        if contiguous && days.len() > 2 {
            format!("{}–{}", NAMES[days[0]], NAMES[*days.last().unwrap()])
        } else {
            days.iter()
                .map(|&d| NAMES[d])
                .collect::<Vec<_>>()
                .join(", ")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DayReason {
    /// Regulärer Arbeitstag – wird als Urlaubstag gezählt.
    Counted,
    /// Kein vertraglicher Arbeitstag (z. B. Wochenende bei Mo–Fr).
    NotWorkday,
    /// Gesetzlicher Feiertag auf einem regulären Arbeitstag.
    HolidayOnWorkday { name: String },
    /// Gesetzlicher Feiertag auf einem ohnehin arbeitsfreien Tag.
    HolidayOnFreeDay { name: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayDecision {
    pub date: NaiveDate,
    pub counted: bool,
    pub reason: DayReason,
    /// Verständliche Begründung für die Vorschau.
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationCalculation {
    pub days: Vec<DayDecision>,
    /// Gezählte Urlaubstage (Abzug vom Anspruch, 8 h Gutschrift je Tag).
    pub counted: u32,
    pub calendar_days: u32,
}

impl VacationCalculation {
    /// Gezählte Tage eines Kalenderjahres (Urlaub über den Jahreswechsel).
    pub fn counted_in_year(&self, year: i32) -> u32 {
        self.days
            .iter()
            .filter(|d| d.counted && d.date.year() == year)
            .count() as u32
    }
}

const WEEKDAY_NAMES: [&str; 7] = [
    "Montag",
    "Dienstag",
    "Mittwoch",
    "Donnerstag",
    "Freitag",
    "Samstag",
    "Sonntag",
];

/// Längster erlaubter Urlaubseintrag in Kalendertagen (Plausibilitätsgrenze).
pub const MAX_ENTRY_DAYS: i64 = 366;

/// Berechnet die Urlaubstage eines Zeitraums nach Arbeitstage-Muster und
/// Feiertagskalender. Fehler, wenn das Muster nicht festgelegt oder der
/// Zeitraum ungültig ist – es werden keine Annahmen getroffen.
pub fn calculate(
    start: NaiveDate,
    end: NaiveDate,
    work_week: WorkWeek,
    holidays: &HolidayCalendar,
) -> Result<VacationCalculation, String> {
    if end < start {
        return Err("Das Enddatum liegt vor dem Startdatum.".to_string());
    }
    if (end - start).num_days() + 1 > MAX_ENTRY_DAYS {
        return Err(format!(
            "Ein Urlaubseintrag darf höchstens {MAX_ENTRY_DAYS} Kalendertage umfassen."
        ));
    }
    if !work_week.is_set() {
        return Err(
            "Die Arbeitstage des Mitarbeiters sind nicht festgelegt – Urlaubstage können erst nach der Eingabe berechnet werden."
                .to_string(),
        );
    }
    let holiday_list = holidays.between(start, end);
    let mut days = Vec::new();
    let mut date = start;
    while date <= end {
        let weekday = date.weekday();
        let name_of_day = WEEKDAY_NAMES[weekday.num_days_from_monday() as usize];
        let holiday = holiday_list.iter().find(|h| h.date == date);
        let works = work_week.works_on(weekday);
        let (counted, reason, explanation) = match (holiday, works) {
            (Some(h), true) => (
                false,
                DayReason::HolidayOnWorkday { name: h.name.clone() },
                format!("{name_of_day}: gesetzlicher Feiertag ({}) – kein Urlaubstag", h.name),
            ),
            (Some(h), false) => (
                false,
                DayReason::HolidayOnFreeDay { name: h.name.clone() },
                format!(
                    "{name_of_day}: Feiertag ({}) an einem ohnehin arbeitsfreien Tag – kein Urlaubstag",
                    h.name
                ),
            ),
            (None, true) => (
                true,
                DayReason::Counted,
                format!("{name_of_day}: regulärer Arbeitstag – 1 Urlaubstag"),
            ),
            (None, false) => (
                false,
                DayReason::NotWorkday,
                format!("{name_of_day}: kein vertraglicher Arbeitstag – kein Urlaubstag"),
            ),
        };
        days.push(DayDecision {
            date,
            counted,
            reason,
            explanation,
        });
        date += chrono::Duration::days(1);
    }
    Ok(VacationCalculation {
        counted: days.iter().filter(|d| d.counted).count() as u32,
        calendar_days: days.len() as u32,
        days,
    })
}

// ---------------------------------------------------------------------------
// Einträge, Status und Konsistenz
// ---------------------------------------------------------------------------

/// Betrieblicher Sondertag (getrennt von gesetzlichen Feiertagen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialDay {
    pub id: String,
    pub date: NaiveDate,
    pub name: String,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VacationStatus {
    /// Vorgemerkt: noch nicht genehmigt, hat keine Wirkung auf die Planung.
    Planned,
    /// Genehmigt: feste Abwesenheit im Dienstplan.
    Approved,
    Cancelled,
}

impl VacationStatus {
    pub fn as_db(self) -> &'static str {
        match self {
            VacationStatus::Planned => "vorgemerkt",
            VacationStatus::Approved => "genehmigt",
            VacationStatus::Cancelled => "storniert",
        }
    }

    pub fn from_db(value: &str) -> Option<VacationStatus> {
        match value {
            "vorgemerkt" => Some(VacationStatus::Planned),
            "genehmigt" => Some(VacationStatus::Approved),
            "storniert" => Some(VacationStatus::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationEntry {
    pub id: String,
    pub employee_id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub status: VacationStatus,
    pub note: String,
}

impl VacationEntry {
    pub fn is_active(&self) -> bool {
        self.status != VacationStatus::Cancelled
    }

    pub fn overlaps(&self, other: &VacationEntry) -> bool {
        self.start <= other.end && other.start <= self.end
    }
}

/// Überschneidungen aktiver (nicht stornierter) Einträge desselben Mitarbeiters.
/// Jedes Paar wird einmal gemeldet.
pub fn overlapping_pairs(entries: &[VacationEntry]) -> Vec<(String, String)> {
    let active: Vec<&VacationEntry> = entries.iter().filter(|e| e.is_active()).collect();
    let mut pairs = Vec::new();
    for (index, a) in active.iter().enumerate() {
        for b in &active[index + 1..] {
            if a.employee_id == b.employee_id && a.overlaps(b) {
                pairs.push((a.id.clone(), b.id.clone()));
            }
        }
    }
    pairs
}

/// Urlaubskonto eines Mitarbeiters für ein Kalenderjahr.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VacationBalance {
    pub year: i32,
    /// Jahresanspruch; `None`, wenn nicht eingetragen (kein Standardwert).
    pub entitlement: Option<f64>,
    /// Übertrag aus dem Vorjahr; `None`, wenn nicht eingetragen.
    pub carry_over: Option<f64>,
    /// Genehmigte Urlaubstage bis einschließlich „heute“.
    pub taken: u32,
    /// Genehmigte Urlaubstage nach „heute“.
    pub approved_upcoming: u32,
    /// Vorgemerkte (noch nicht genehmigte) Urlaubstage.
    pub planned: u32,
    /// Verbleibend = Anspruch + Übertrag − genommen − genehmigt (vorgemerkter
    /// Urlaub wird nicht abgezogen). `None` ohne Anspruch.
    pub remaining: Option<f64>,
}

/// Urlaubskonto aus berechneten Einträgen (`calculations` je Eintrag).
pub fn balance(
    year: i32,
    entitlement: Option<f64>,
    carry_over: Option<f64>,
    today: NaiveDate,
    entries: &[(VacationEntry, VacationCalculation)],
) -> VacationBalance {
    let (mut taken, mut upcoming, mut planned) = (0u32, 0u32, 0u32);
    for (entry, calculation) in entries {
        match entry.status {
            VacationStatus::Cancelled => {}
            VacationStatus::Planned => planned += calculation.counted_in_year(year),
            VacationStatus::Approved => {
                for day in calculation
                    .days
                    .iter()
                    .filter(|d| d.counted && d.date.year() == year)
                {
                    if day.date <= today {
                        taken += 1;
                    } else {
                        upcoming += 1;
                    }
                }
            }
        }
    }
    let remaining =
        entitlement.map(|value| value + carry_over.unwrap_or(0.0) - taken as f64 - upcoming as f64);
    VacationBalance {
        year,
        entitlement,
        carry_over,
        taken,
        approved_upcoming: upcoming,
        planned,
        remaining,
    }
}
