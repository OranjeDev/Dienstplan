//! Datentypen des Generators.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Schichten
// ---------------------------------------------------------------------------

/// Arbeitsschicht. Serialisiert als deutscher Label-Text, identisch zu
/// `shifts.shift_type` in SQLite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ShiftKind {
    #[serde(rename = "Früh")]
    Early,
    #[serde(rename = "Tag")]
    Day,
    #[serde(rename = "Spät")]
    Late,
    #[serde(rename = "Nacht")]
    Night,
}

impl ShiftKind {
    pub const ALL: [ShiftKind; 4] = [
        ShiftKind::Early,
        ShiftKind::Day,
        ShiftKind::Late,
        ShiftKind::Night,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShiftKind::Early => "Früh",
            ShiftKind::Day => "Tag",
            ShiftKind::Late => "Spät",
            ShiftKind::Night => "Nacht",
        }
    }

    pub fn from_label(label: &str) -> Option<ShiftKind> {
        match label {
            "Früh" => Some(ShiftKind::Early),
            "Tag" => Some(ShiftKind::Day),
            "Spät" => Some(ShiftKind::Late),
            "Nacht" => Some(ShiftKind::Night),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            ShiftKind::Early => 0,
            ShiftKind::Day => 1,
            ShiftKind::Late => 2,
            ShiftKind::Night => 3,
        }
    }
}

/// Definition einer Schicht: Beginn (Minuten ab Mitternacht), Dauer, Bedarf.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShiftDef {
    pub kind: ShiftKind,
    pub start_min: i64,
    pub duration_min: i64,
    pub demand: u32,
    /// Tage mit Bedarf als Bitmaske (Bit 0 = Montag … Bit 6 = Sonntag).
    /// Fehlt der Wert (ältere gespeicherte Konfigurationen), gilt jeder Tag.
    #[serde(default = "every_day")]
    pub workdays: u8,
}

const EVERY_DAY: u8 = 0b111_1111;
const MONDAY_TO_FRIDAY: u8 = 0b001_1111;

fn every_day() -> u8 {
    EVERY_DAY
}

impl ShiftDef {
    pub fn hours(&self) -> f64 {
        self.duration_min as f64 / 60.0
    }

    /// Hat die Schicht an diesem Kalendertag Bedarf?
    pub fn runs_on(&self, date: chrono::NaiveDate) -> bool {
        use chrono::Datelike;
        self.workdays & (1 << date.weekday().num_days_from_monday()) != 0
    }

    /// Bedarf an einem Kalendertag (0 außerhalb der Arbeitstage).
    pub fn demand_on(&self, date: chrono::NaiveDate) -> u32 {
        if self.runs_on(date) {
            self.demand
        } else {
            0
        }
    }
}

/// Verbindliche Personalbesetzung des Schichttypen-Modells (Spezifikation
/// Abschnitt 2). Übergangsbetrieb (Entscheidung T3): Tagdienst nur Mo–Fr.
pub fn default_shift_defs() -> Vec<ShiftDef> {
    vec![
        ShiftDef {
            kind: ShiftKind::Early,
            start_min: 6 * 60,
            duration_min: 8 * 60,
            demand: 3,
            workdays: EVERY_DAY,
        },
        ShiftDef {
            kind: ShiftKind::Day,
            start_min: 8 * 60,
            duration_min: 8 * 60,
            demand: 1,
            workdays: MONDAY_TO_FRIDAY,
        },
        ShiftDef {
            kind: ShiftKind::Late,
            start_min: 14 * 60,
            duration_min: 8 * 60,
            demand: 3,
            workdays: EVERY_DAY,
        },
        ShiftDef {
            kind: ShiftKind::Night,
            start_min: 22 * 60,
            duration_min: 8 * 60,
            demand: 2,
            workdays: EVERY_DAY,
        },
    ]
}

/// Menge erlaubter Schichten (Bitmaske).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ShiftSet(u8);

impl ShiftSet {
    pub fn empty() -> Self {
        ShiftSet(0)
    }

    pub fn of(kinds: &[ShiftKind]) -> Self {
        let mut set = ShiftSet::empty();
        for kind in kinds {
            set.insert(*kind);
        }
        set
    }

    pub fn insert(&mut self, kind: ShiftKind) {
        self.0 |= 1 << kind.index();
    }

    pub fn contains(&self, kind: ShiftKind) -> bool {
        self.0 & (1 << kind.index()) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    pub fn kinds(&self) -> Vec<ShiftKind> {
        ShiftKind::ALL
            .iter()
            .copied()
            .filter(|kind| self.contains(*kind))
            .collect()
    }
}

/// Individuelle Berechtigungen (Spalten `individual_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct IndividualPermissions {
    pub early: bool,
    pub day: bool,
    pub late: bool,
    pub night: bool,
}

/// Abbildung Schichtprofil → erlaubte Schichten (Spezifikation Abschnitt 3).
///
/// Unbekannte Profile erlauben keine Schicht (sichere Voreinstellung); die
/// Machbarkeitsprüfung weist sie aus.
pub fn allowed_shifts(profile: &str, individual: IndividualPermissions) -> ShiftSet {
    use ShiftKind::*;
    match profile {
        "Alle Dienste" => ShiftSet::of(&[Early, Day, Late, Night]),
        "Nur Früh" => ShiftSet::of(&[Early, Day]),
        "Nur Spät" => ShiftSet::of(&[Late]),
        "Nur Nacht" => ShiftSet::of(&[Night]),
        "Früh + Spät" => ShiftSet::of(&[Early, Day, Late]),
        "Früh + Nacht" => ShiftSet::of(&[Early, Day, Night]),
        "Spät + Nacht" => ShiftSet::of(&[Late, Night]),
        "Individuell" => {
            let mut set = ShiftSet::empty();
            if individual.early {
                set.insert(Early);
            }
            if individual.day {
                set.insert(Day);
            }
            if individual.late {
                set.insert(Late);
            }
            if individual.night {
                set.insert(Night);
            }
            set
        }
        _ => ShiftSet::empty(),
    }
}

pub const KNOWN_PROFILES: [&str; 8] = [
    "Alle Dienste",
    "Nur Früh",
    "Nur Spät",
    "Nur Nacht",
    "Früh + Spät",
    "Früh + Nacht",
    "Spät + Nacht",
    "Individuell",
];

// ---------------------------------------------------------------------------
// Bestehende Einträge, Wünsche, Mitarbeiter
// ---------------------------------------------------------------------------

/// Art eines bestehenden Eintrags in `shifts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum EntryKind {
    Work(ShiftKind),
    Free,
    Vacation,
    Sick,
    /// Tag einer genehmigten Urlaubsspanne ohne Urlaubstag (vertraglich frei
    /// oder Feiertag): blockiert die Planung wie Urlaub, gibt aber keine
    /// Stundengutschrift. Wird nie aus `shifts` gelesen, nur überlagert.
    VacationUncredited,
    /// Unbekannter Typ: wird als fixierter Nicht-Arbeitseintrag behandelt.
    Unknown(String),
}

impl EntryKind {
    pub fn from_label(label: &str) -> EntryKind {
        if let Some(kind) = ShiftKind::from_label(label) {
            return EntryKind::Work(kind);
        }
        match label {
            "Frei" => EntryKind::Free,
            "Urlaub" => EntryKind::Vacation,
            "Krank" => EntryKind::Sick,
            other => EntryKind::Unknown(other.to_string()),
        }
    }

    pub fn work(&self) -> Option<ShiftKind> {
        match self {
            EntryKind::Work(kind) => Some(*kind),
            _ => None,
        }
    }

    pub fn is_absence(&self) -> bool {
        matches!(
            self,
            EntryKind::Vacation | EntryKind::Sick | EntryKind::VacationUncredited
        )
    }
}

/// Fixierter Eintrag aus dem produktiven Dienstplan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixedEntry {
    pub employee_id: String,
    pub date: NaiveDate,
    pub kind: EntryKind,
    /// „Frei“-Eintrag, der automatisch aus einem Freiwunsch entstanden ist.
    pub auto_from_wish: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WishPriority {
    Normal,
    Wichtig,
    Fest,
}

impl WishPriority {
    pub fn from_label(label: &str) -> WishPriority {
        match label {
            "Fest" => WishPriority::Fest,
            "Wichtig" => WishPriority::Wichtig,
            _ => WishPriority::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wish {
    pub id: String,
    pub employee_id: String,
    pub date: NaiveDate,
    pub priority: WishPriority,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanEmployee {
    pub id: String,
    pub display_name: String,
    pub active: bool,
    pub weekly_hours: f64,
    pub contract_type: String,
    pub shift_profile: String,
    pub allowed: ShiftSet,
    pub excluded: bool,
    pub exclusion_note: String,
}

impl PlanEmployee {
    /// Darf der Generator diesen Mitarbeiter einplanen?
    /// Zentrale Stelle für Ausschluss, Inaktivität und 0 Wochenstunden.
    pub fn is_plannable(&self) -> bool {
        self.active && !self.excluded && self.weekly_hours > 0.0
    }
}

// ---------------------------------------------------------------------------
// Konfiguration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Weights {
    pub unfilled_slot: f64,
    pub fairness: f64,
    pub over_target_per_hour: f64,
    pub under_target_per_hour: f64,
    pub shift_mix: f64,
    pub night_share: f64,
    pub weekend_balance: f64,
    pub split_weekend: f64,
    pub wish_important: f64,
    pub wish_normal: f64,
    pub backward_rotation: f64,
    pub shift_change: f64,
    pub single_night: f64,
    pub third_night: f64,
    pub isolated_work_day: f64,
    pub isolated_free_day: f64,
    pub sixth_day: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Weights {
            unfilled_slot: 100_000.0,
            fairness: 1_000.0,
            over_target_per_hour: 40.0,
            under_target_per_hour: 2.0,
            shift_mix: 30.0,
            night_share: 60.0,
            weekend_balance: 50.0,
            split_weekend: 40.0,
            wish_important: 5_000.0,
            wish_normal: 800.0,
            backward_rotation: 30.0,
            shift_change: 10.0,
            single_night: 120.0,
            third_night: 150.0,
            isolated_work_day: 25.0,
            isolated_free_day: 15.0,
            sixth_day: 60.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerConfig {
    pub shifts: Vec<ShiftDef>,
    /// Gesetzliche Mindestruhezeit in Minuten (§ 5 ArbZG).
    pub min_rest_min: i64,
    pub max_consecutive_days: u32,
    pub max_consecutive_nights: u32,
    pub max_shifts_per_iso_week: u32,
    /// Freie Kalendertage nach dem letzten Nachtdienst eines Blocks.
    pub free_days_after_night_block: u32,
    /// Harte Obergrenze über dem Monatssoll.
    pub over_target_tolerance_h: f64,
    /// Anrechnung je Urlaubs-/Krankheitstag.
    pub absence_credit_h: f64,
    /// Orientierungswert (nur Anzeige).
    pub orientation_target_h: f64,
    pub weights: Weights,
    pub max_iterations: u32,
    /// Sicherheitslimit; im Normalfall endet die Suche über `max_iterations`.
    pub time_budget_ms: u64,
    pub seed: u64,
}

impl Default for PlannerConfig {
    fn default() -> Self {
        PlannerConfig {
            shifts: default_shift_defs(),
            min_rest_min: 11 * 60,
            max_consecutive_days: 6,
            max_consecutive_nights: 3,
            max_shifts_per_iso_week: 6,
            free_days_after_night_block: 2,
            over_target_tolerance_h: 8.0,
            absence_credit_h: 8.0,
            orientation_target_h: 176.0,
            weights: Weights::default(),
            max_iterations: 30_000,
            time_budget_ms: 10_000,
            seed: 1,
        }
    }
}

impl PlannerConfig {
    pub fn shift_def(&self, kind: ShiftKind) -> ShiftDef {
        self.shifts
            .iter()
            .copied()
            .find(|def| def.kind == kind)
            .unwrap_or_else(|| default_shift_defs()[kind.index()])
    }

    pub fn demand(&self, kind: ShiftKind) -> u32 {
        self.shift_def(kind).demand
    }

    /// Bedarf einer Schicht an einem bestimmten Kalendertag.
    pub fn demand_on(&self, kind: ShiftKind, date: chrono::NaiveDate) -> u32 {
        self.shift_def(kind).demand_on(date)
    }

    /// Tagesbedarf an einem bestimmten Kalendertag.
    pub fn daily_demand_on(&self, date: chrono::NaiveDate) -> u32 {
        ShiftKind::ALL
            .iter()
            .map(|kind| self.demand_on(*kind, date))
            .sum()
    }
}

// ---------------------------------------------------------------------------
// Ein- und Ausgabe
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningInput {
    pub year: i32,
    pub month: u32,
    pub employees: Vec<PlanEmployee>,
    /// Fixierte Einträge im gesamten Ladefenster (Vormonat/Folgemonat inklusive).
    pub fixed: Vec<FixedEntry>,
    pub wishes: Vec<Wish>,
    pub config: PlannerConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    #[serde(rename = "generiert")]
    Generated,
    #[serde(rename = "manuell")]
    Manual,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Generated => "generiert",
            Source::Manual => "manuell",
        }
    }

    pub fn from_label(label: &str) -> Source {
        if label == "manuell" {
            Source::Manual
        } else {
            Source::Generated
        }
    }
}

/// Dienst eines Entwurfs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub employee_id: String,
    pub date: NaiveDate,
    pub shift: ShiftKind,
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConflictCode {
    // Fehler (Entwurf ungültig)
    ExcludedEmployeeAssigned,
    NotPlannableAssigned,
    UnknownEmployee,
    ProfileViolation,
    /// Entwurfsdienst an einem Tag ohne Bedarf dieser Schicht (z. B. Tag am Wochenende).
    ShiftNotOnWorkday,
    AbsenceOverlap,
    FixedEntryConflict,
    FestWishViolated,
    RestTimeViolation,
    NightBlockRestViolation,
    MaxConsecutiveDays,
    MaxConsecutiveNights,
    MaxWeeklyShifts,
    DoubleAssignment,
    CapExceeded,
    OutsidePlanningMonth,
    // Fehler – positionsbasierte Planung (Modell 2)
    /// Keine ausdrückliche Einsatzberechtigung für die Position.
    PositionNotPermitted,
    /// Position oder ihre Schicht ist inaktiv.
    PositionInactive,
    /// Position an einem Tag außerhalb der Arbeitstage ihrer Schicht.
    PositionNotOnWorkday,
    /// Positions-ID existiert nicht (auch: Entwurfsdienst ohne Position).
    UnknownPosition,
    /// Position verweist auf eine nicht vorhandene Schicht.
    UnknownShiftReference,
    // Warnungen
    UnfilledSlot,
    /// Position unter ihrem Bedarf besetzt (Modell 2).
    UnfilledPosition,
    /// Position über ihrem Bedarf besetzt (Modell 2).
    PositionOverstaffed,
    /// Produktiver Arbeitsdienst ohne Positionszuordnung (Altdienst, E9).
    LegacyEntryWithoutPosition,
    UnfillableSlot,
    DayCapacityShortage,
    NightPoolShortage,
    StructuralTargetGap,
    TargetUnder,
    TargetOver,
    /// Modell 2: Dienstzahl unter dem Zielbereich (Hinweis, nie eine Sperre).
    DutyTargetUnder,
    /// Modell 2: Dienstzahl über dem Zielbereich (Warnung, nie eine Sperre).
    DutyTargetOver,
    /// Modell 2: Der Positionsbedarf reicht rechnerisch nicht für die untere
    /// Grenze des Zielbereichs (zusammengefasster Hinweis, keine Unterbesetzung).
    StructuralDutyGap,
    WishImportantViolated,
    PreexistingConflict,
    OverstaffedFixed,
    Overstaffed,
    NoEligibleEmployees,
    UnknownProfile,
    UnknownEntryType,
    // Hinweise
    WishNormalViolated,
    ContractVsOrientation,
    HolidaysNotConsidered,
    ExcludedInfo,
    UnfavorableSequence,
    NightImbalance,
    WeekendImbalance,
    /// Modell 2: Gesamtstunden unter den weichen Mindeststunden (Hinweis je Person).
    MinHoursShortfall,
    /// Modell 2: Der Positionsbedarf reicht rechnerisch nicht für die
    /// Mindeststunden aller Personen (zusammengefasster Hinweis).
    StructuralHoursGap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub code: ConflictCode,
    pub severity: Severity,
    pub employee_id: Option<String>,
    pub date: Option<NaiveDate>,
    pub shift: Option<ShiftKind>,
    pub message: String,
}

impl Conflict {
    pub fn new(code: ConflictCode, severity: Severity, message: impl Into<String>) -> Self {
        Conflict {
            code,
            severity,
            employee_id: None,
            date: None,
            shift: None,
            message: message.into(),
        }
    }

    pub fn employee(mut self, employee_id: &str) -> Self {
        self.employee_id = Some(employee_id.to_string());
        self
    }

    pub fn date(mut self, date: NaiveDate) -> Self {
        self.date = Some(date);
        self
    }

    pub fn shift(mut self, shift: ShiftKind) -> Self {
        self.shift = Some(shift);
        self
    }
}

/// Fortschrittsmeldung während der Generierung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: String,
    pub percent: u8,
    pub message: String,
}
