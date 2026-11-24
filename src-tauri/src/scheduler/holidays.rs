//! Gesetzliche Feiertage (Phase 7 / Schritt 3).
//!
//! Regelbasierte Berechnung ohne externe Bibliothek: bewegliche Feiertage aus
//! dem Ostertermin (Gregorianischer Kalender, Meeus/Jones/Butcher), feste
//! Feiertage und die Landesregeln aller 16 Bundesländer als Tabelle. Die Tabelle
//! gilt für die Jahre ab 2017 (davor galten teils andere Regeln, z. B. kein
//! Reformationstag in Hamburg); sie ist per Test gegen amtliche Termine
//! abgesichert (`holiday_tests`).
//!
//! Gesetzliche Feiertage sind technisch getrennt von betrieblichen Sondertagen
//! (eigene Tabelle, eigene Anzeige, keine Wirkung auf Urlaub und Fairness).
//!
//! Bekannte Grenzen (bewusst nicht abgebildet, stattdessen als betriebliche
//! Sondertage eintragbar): einmalige Feiertage (z. B. Tag der Befreiung am
//! 8. Mai in Berlin 2020 und 2025) und kommunale Regelungen außerhalb der
//! unten angebotenen regionalen Schalter.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

/// Erstes Jahr, für das die Landestabelle verbindlich gilt.
pub const FIRST_SUPPORTED_YEAR: i32 = 2017;
/// Letztes Jahr, für das die Berechnung angeboten wird.
pub const LAST_SUPPORTED_YEAR: i32 = 2100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FederalState {
    BW,
    BY,
    BE,
    BB,
    HB,
    HH,
    HE,
    MV,
    NI,
    NW,
    RP,
    SL,
    SN,
    ST,
    SH,
    TH,
}

impl FederalState {
    pub const ALL: [FederalState; 16] = [
        FederalState::BW,
        FederalState::BY,
        FederalState::BE,
        FederalState::BB,
        FederalState::HB,
        FederalState::HH,
        FederalState::HE,
        FederalState::MV,
        FederalState::NI,
        FederalState::NW,
        FederalState::RP,
        FederalState::SL,
        FederalState::SN,
        FederalState::ST,
        FederalState::SH,
        FederalState::TH,
    ];

    pub fn code(self) -> &'static str {
        match self {
            FederalState::BW => "BW",
            FederalState::BY => "BY",
            FederalState::BE => "BE",
            FederalState::BB => "BB",
            FederalState::HB => "HB",
            FederalState::HH => "HH",
            FederalState::HE => "HE",
            FederalState::MV => "MV",
            FederalState::NI => "NI",
            FederalState::NW => "NW",
            FederalState::RP => "RP",
            FederalState::SL => "SL",
            FederalState::SN => "SN",
            FederalState::ST => "ST",
            FederalState::SH => "SH",
            FederalState::TH => "TH",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            FederalState::BW => "Baden-Württemberg",
            FederalState::BY => "Bayern",
            FederalState::BE => "Berlin",
            FederalState::BB => "Brandenburg",
            FederalState::HB => "Bremen",
            FederalState::HH => "Hamburg",
            FederalState::HE => "Hessen",
            FederalState::MV => "Mecklenburg-Vorpommern",
            FederalState::NI => "Niedersachsen",
            FederalState::NW => "Nordrhein-Westfalen",
            FederalState::RP => "Rheinland-Pfalz",
            FederalState::SL => "Saarland",
            FederalState::SN => "Sachsen",
            FederalState::ST => "Sachsen-Anhalt",
            FederalState::SH => "Schleswig-Holstein",
            FederalState::TH => "Thüringen",
        }
    }

    pub fn from_code(code: &str) -> Option<FederalState> {
        FederalState::ALL
            .into_iter()
            .find(|state| state.code().eq_ignore_ascii_case(code.trim()))
    }
}

/// Regionale Zusätze innerhalb eines Bundeslandes. Standard: alle aus – sie
/// gelten nur in Teilgebieten und müssen bewusst eingeschaltet werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HolidayOptions {
    /// Bayern: Augsburger Hohes Friedensfest (8. August, nur Stadt Augsburg).
    pub augsburg_peace_festival: bool,
    /// Bayern: Mariä Himmelfahrt (15. August, Gemeinden mit überwiegend
    /// katholischer Bevölkerung).
    pub bavaria_assumption: bool,
    /// Sachsen und Thüringen: Fronleichnam in Teilgebieten.
    pub corpus_christi_regional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Holiday {
    pub date: NaiveDate,
    pub name: String,
    /// Stabile Kennung der Regel (z. B. „easter-monday“).
    pub key: String,
    /// Nur in Teilgebieten des Bundeslandes (regionaler Schalter).
    pub regional: bool,
}

/// Ostersonntag nach Meeus/Jones/Butcher (Gregorianischer Kalender).
pub fn easter_sunday(year: i32) -> NaiveDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    NaiveDate::from_ymd_opt(year, month as u32, day as u32).expect("gültiges Osterdatum")
}

/// Mittwoch vor dem 23. November (Buß- und Bettag).
fn repentance_day(year: i32) -> NaiveDate {
    let mut day = NaiveDate::from_ymd_opt(year, 11, 22).expect("22. November");
    while day.weekday() != Weekday::Wed {
        day -= Duration::days(1);
    }
    day
}

fn fixed(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("festes Datum")
}

struct Rule {
    key: &'static str,
    name: &'static str,
    /// Bundesländer, in denen der Feiertag gilt (leer = bundesweit).
    states: &'static [FederalState],
    /// Gültig ab diesem Jahr.
    since: i32,
    date: fn(i32) -> NaiveDate,
}

use FederalState::*;

const RULES: &[Rule] = &[
    // Bundesweit
    Rule {
        key: "new-year",
        name: "Neujahr",
        states: &[],
        since: 0,
        date: |y| fixed(y, 1, 1),
    },
    Rule {
        key: "good-friday",
        name: "Karfreitag",
        states: &[],
        since: 0,
        date: |y| easter_sunday(y) - Duration::days(2),
    },
    Rule {
        key: "easter-monday",
        name: "Ostermontag",
        states: &[],
        since: 0,
        date: |y| easter_sunday(y) + Duration::days(1),
    },
    Rule {
        key: "labour-day",
        name: "Tag der Arbeit",
        states: &[],
        since: 0,
        date: |y| fixed(y, 5, 1),
    },
    Rule {
        key: "ascension",
        name: "Christi Himmelfahrt",
        states: &[],
        since: 0,
        date: |y| easter_sunday(y) + Duration::days(39),
    },
    Rule {
        key: "whit-monday",
        name: "Pfingstmontag",
        states: &[],
        since: 0,
        date: |y| easter_sunday(y) + Duration::days(50),
    },
    Rule {
        key: "german-unity",
        name: "Tag der Deutschen Einheit",
        states: &[],
        since: 0,
        date: |y| fixed(y, 10, 3),
    },
    Rule {
        key: "christmas-1",
        name: "1. Weihnachtstag",
        states: &[],
        since: 0,
        date: |y| fixed(y, 12, 25),
    },
    Rule {
        key: "christmas-2",
        name: "2. Weihnachtstag",
        states: &[],
        since: 0,
        date: |y| fixed(y, 12, 26),
    },
    // Länderspezifisch
    Rule {
        key: "epiphany",
        name: "Heilige Drei Könige",
        states: &[BW, BY, ST],
        since: 0,
        date: |y| fixed(y, 1, 6),
    },
    Rule {
        key: "womens-day",
        name: "Internationaler Frauentag",
        states: &[BE],
        since: 2019,
        date: |y| fixed(y, 3, 8),
    },
    Rule {
        key: "womens-day-mv",
        name: "Internationaler Frauentag",
        states: &[MV],
        since: 2023,
        date: |y| fixed(y, 3, 8),
    },
    Rule {
        key: "easter-sunday",
        name: "Ostersonntag",
        states: &[BB],
        since: 0,
        date: easter_sunday,
    },
    Rule {
        key: "whit-sunday",
        name: "Pfingstsonntag",
        states: &[BB],
        since: 0,
        date: |y| easter_sunday(y) + Duration::days(49),
    },
    Rule {
        key: "corpus-christi",
        name: "Fronleichnam",
        states: &[BW, BY, HE, NW, RP, SL],
        since: 0,
        date: |y| easter_sunday(y) + Duration::days(60),
    },
    Rule {
        key: "assumption",
        name: "Mariä Himmelfahrt",
        states: &[SL],
        since: 0,
        date: |y| fixed(y, 8, 15),
    },
    Rule {
        key: "childrens-day",
        name: "Weltkindertag",
        states: &[TH],
        since: 2019,
        date: |y| fixed(y, 9, 20),
    },
    Rule {
        key: "reformation-day",
        name: "Reformationstag",
        states: &[BB, MV, SN, ST, TH],
        since: 0,
        date: |y| fixed(y, 10, 31),
    },
    Rule {
        key: "reformation-day-north",
        name: "Reformationstag",
        states: &[HB, HH, NI, SH],
        since: 2018,
        date: |y| fixed(y, 10, 31),
    },
    Rule {
        key: "all-saints",
        name: "Allerheiligen",
        states: &[BW, BY, NW, RP, SL],
        since: 0,
        date: |y| fixed(y, 11, 1),
    },
    Rule {
        key: "repentance-day",
        name: "Buß- und Bettag",
        states: &[SN],
        since: 0,
        date: repentance_day,
    },
];

/// Gesetzliche Feiertage eines Kalenderjahres für ein Bundesland, nach Datum
/// sortiert. Fällt ein Feiertag auf ein Wochenende, bleibt er enthalten.
pub fn holidays_for_year(state: FederalState, options: &HolidayOptions, year: i32) -> Vec<Holiday> {
    let mut list: Vec<Holiday> = RULES
        .iter()
        .filter(|rule| {
            year >= rule.since && (rule.states.is_empty() || rule.states.contains(&state))
        })
        .map(|rule| Holiday {
            date: (rule.date)(year),
            name: rule.name.to_string(),
            key: rule.key.to_string(),
            regional: false,
        })
        .collect();

    // 2017: einmaliger bundesweiter Reformationstag (500. Jubiläum). Wo er ohnehin
    // gilt, steht er schon in der Liste.
    if year == 2017 && !list.iter().any(|h| h.key.starts_with("reformation-day")) {
        list.push(Holiday {
            date: fixed(2017, 10, 31),
            name: "Reformationstag (500. Jubiläum)".to_string(),
            key: "reformation-day-2017".to_string(),
            regional: false,
        });
    }

    let mut regional = |key: &str, name: &str, date: NaiveDate| {
        list.push(Holiday {
            date,
            name: name.to_string(),
            key: key.to_string(),
            regional: true,
        });
    };
    if state == BY && options.augsburg_peace_festival {
        regional(
            "augsburg-peace-festival",
            "Augsburger Hohes Friedensfest",
            fixed(year, 8, 8),
        );
    }
    if state == BY && options.bavaria_assumption {
        regional(
            "assumption-bavaria",
            "Mariä Himmelfahrt",
            fixed(year, 8, 15),
        );
    }
    if matches!(state, SN | TH) && options.corpus_christi_regional {
        regional(
            "corpus-christi-regional",
            "Fronleichnam",
            easter_sunday(year) + Duration::days(60),
        );
    }
    list.sort_by_key(|holiday| (holiday.date, holiday.key.clone()));
    list
}

/// Feiertagskalender für einen Betrieb: Bundesland und regionale Schalter.
/// Ohne Bundesland gibt es keine Feiertage (es wird nichts geraten).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HolidayCalendar {
    pub state: Option<FederalState>,
    pub options: HolidayOptions,
}

impl HolidayCalendar {
    pub fn new(state: Option<FederalState>, options: HolidayOptions) -> HolidayCalendar {
        HolidayCalendar { state, options }
    }

    /// Feiertage im Zeitraum (einschließlich), nach Datum sortiert.
    pub fn between(&self, from: NaiveDate, to: NaiveDate) -> Vec<Holiday> {
        let Some(state) = self.state else {
            return Vec::new();
        };
        let mut list = Vec::new();
        for year in from.year()..=to.year() {
            if !(FIRST_SUPPORTED_YEAR..=LAST_SUPPORTED_YEAR).contains(&year) {
                continue;
            }
            list.extend(
                holidays_for_year(state, &self.options, year)
                    .into_iter()
                    .filter(|holiday| holiday.date >= from && holiday.date <= to),
            );
        }
        list
    }

    #[cfg(test)]
    pub fn on(&self, date: NaiveDate) -> Option<Holiday> {
        self.between(date, date).into_iter().next()
    }

    #[cfg(test)]
    pub fn is_holiday(&self, date: NaiveDate) -> bool {
        self.on(date).is_some()
    }
}
