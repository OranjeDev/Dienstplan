//! Unabhängige Validierung positionsbasierter Entwürfe (Planungsmodell 2).
//!
//! Prüft den **vollständigen tatsächlichen Entwurf** gegen den aktuellen
//! Datenbankstand (Katalog, Berechtigungen, Mitarbeiter, fixierte Dienste,
//! Freiwünsche). Es wird nichts aus einer Generierung übernommen: Positionen,
//! Schichtzeiten, Arbeitstage und Berechtigungen werden für jede Zuweisung neu
//! aufgelöst; unbekannte oder manipulierte IDs werden als Fehler erkannt.
//!
//! Gemeinsam mit der Validierung des Übergangsmodells genutzt werden nur:
//! Kalender, zeitliche Regeln (`sequence_rules`) sowie die Bewertung von
//! Freiwünschen (`validate::wish_conflict`). Das Monatsziel ist einheitlich
//! 176 h je aktivem Mitarbeiter (`targets::position_monthly_target`).

use super::bank_holiday_rules::{rule_date, BankHoliday};
use super::calendar::MonthContext;
use super::catalog::{PlanningCatalog, Position, PositionPermission};
use super::fairness_history::FairnessHistory;
use super::free_days::{decimal, DayUse, FreeDays, FREE_STATUS_ABOVE, FREE_STATUS_BELOW};
use super::holidays::Holiday;
use super::model::{
    default_shift_defs, Conflict, ConflictCode, PlanEmployee, PlannerConfig, Severity, ShiftKind,
    Source, Wish,
};
use super::planning_settings::PlanningSettings;
use super::position_balance::HOURS_PER_DUTY;
use super::sequence_rules::{
    absolute_minute, anchor, check_sequence, involves_draft, SequenceLimits, TimedWork,
};
use super::targets::{
    duty_deviation, duty_target_status, position_max_total_h, position_min_total_h,
    position_monthly_target, position_target_status, round2, DutyTargetRange, EmployeeTarget,
    DUTY_STATUS_OVER, DUTY_STATUS_UNDER,
};
use super::validate::{wish_conflict, PlanStatus, Summary, WishOutcome};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// Eingabe
// ---------------------------------------------------------------------------

/// Bestehender Eintrag in `shifts` (fixiert).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PositionEntryKind {
    /// Arbeitsdienst mit historischen Zeiten. `position_id = None` = Altdienst (E9).
    #[serde(rename_all = "camelCase")]
    Work {
        position_id: Option<String>,
        code: String,
        start_min: i64,
        duration_min: i64,
        night_rules: bool,
    },
    Free,
    Vacation,
    /// Tag einer genehmigten Urlaubsspanne ohne Abzug und ohne Gutschrift
    /// (vertraglich frei oder gesetzlicher Feiertag). Blockiert die Planung wie
    /// Urlaub, zählt aber nicht als Abwesenheitstag mit 8 h Gutschrift.
    VacationUncredited,
    Sick,
    Unknown {
        label: String,
    },
}

impl PositionEntryKind {
    /// Abwesenheit mit Stundengutschrift (Urlaub, Krank).
    pub fn is_absence(&self) -> bool {
        matches!(self, PositionEntryKind::Vacation | PositionEntryKind::Sick)
    }

    /// Wertung für die freien Tage je Woche (siehe [`super::free_days`]):
    /// Urlaub (auch ohne Gutschrift), Krank und Unbekanntes zählen weder als
    /// frei noch zum Bezugszeitraum.
    pub fn day_use(&self) -> DayUse {
        match self {
            PositionEntryKind::Work { .. } => DayUse::Work,
            PositionEntryKind::Free => DayUse::Free,
            _ => DayUse::Excluded,
        }
    }

    /// Urlaubstag ohne Gutschrift (nicht gezählter Tag einer genehmigten Spanne).
    pub fn is_uncredited_vacation(&self) -> bool {
        matches!(self, PositionEntryKind::VacationUncredited)
    }

    /// Ordnet einen Eintrag aus `shifts` zu. Historische Angaben haben Vorrang,
    /// dann die aktuelle Position, dann die Zeiten der alten Schichttypen.
    pub fn from_row(
        label: &str,
        position_id: Option<String>,
        snapshot_code: Option<String>,
        snapshot_start: Option<i64>,
        snapshot_duration: Option<i64>,
        snapshot_night: Option<bool>,
        catalog: &PlanningCatalog,
    ) -> PositionEntryKind {
        match label {
            "Frei" => return PositionEntryKind::Free,
            "Urlaub" => return PositionEntryKind::Vacation,
            "Krank" => return PositionEntryKind::Sick,
            _ => {}
        }
        let current = position_id
            .as_deref()
            .and_then(|id| catalog.position(id))
            .and_then(|position| catalog.shift_of(position).map(|shift| (position, shift)));
        let legacy = ShiftKind::from_label(label).map(|kind| {
            let def = default_shift_defs()[kind.index()];
            (def.start_min, def.duration_min, kind == ShiftKind::Night)
        });
        let start = snapshot_start
            .or(current.map(|(_, shift)| shift.start_min))
            .or(legacy.map(|l| l.0));
        let duration = snapshot_duration
            .or(current.map(|(_, shift)| shift.duration_min()))
            .or(legacy.map(|l| l.1));
        match (start, duration) {
            (Some(start_min), Some(duration_min)) => PositionEntryKind::Work {
                code: snapshot_code
                    .or(current.map(|(position, _)| position.code.clone()))
                    .unwrap_or_else(|| label.to_string()),
                night_rules: snapshot_night
                    .or(current.map(|(_, shift)| shift.night_rules))
                    .or(legacy.map(|l| l.2))
                    .unwrap_or(false),
                position_id,
                start_min,
                duration_min,
            },
            _ => PositionEntryKind::Unknown {
                label: label.to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionFixedEntry {
    pub employee_id: String,
    pub date: NaiveDate,
    pub kind: PositionEntryKind,
    pub auto_from_wish: bool,
}

/// Entwurfsdienst im positionsbasierten Modell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionAssignment {
    pub employee_id: String,
    pub date: NaiveDate,
    /// Leer = Entwurfsdienst ohne Position (wird als unbekannte Position gewertet).
    pub position_id: String,
    pub source: Source,
}

/// Regelwerte – identisch mit Phase 3 (aus der Standardkonfiguration).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionRules {
    pub min_rest_min: i64,
    pub max_consecutive_days: u32,
    pub max_consecutive_nights: u32,
    pub max_shifts_per_iso_week: u32,
    pub free_days_after_night_block: u32,
    pub over_target_tolerance_h: f64,
    pub absence_credit_h: f64,
}

impl Default for PositionRules {
    fn default() -> Self {
        let config = PlannerConfig::default();
        PositionRules {
            min_rest_min: config.min_rest_min,
            max_consecutive_days: config.max_consecutive_days,
            max_consecutive_nights: config.max_consecutive_nights,
            max_shifts_per_iso_week: config.max_shifts_per_iso_week,
            free_days_after_night_block: config.free_days_after_night_block,
            over_target_tolerance_h: config.over_target_tolerance_h,
            absence_credit_h: config.absence_credit_h,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionPlanningInput {
    pub year: i32,
    pub month: u32,
    pub employees: Vec<PlanEmployee>,
    pub catalog: PlanningCatalog,
    pub permissions: Vec<PositionPermission>,
    /// Fixierte Einträge im gesamten Ladefenster.
    pub fixed: Vec<PositionFixedEntry>,
    pub wishes: Vec<Wish>,
    pub rules: PositionRules,
    /// Gesetzliche Feiertage im Ladefenster (leer, wenn kein Bundesland
    /// festgelegt ist). Grundlage der Feiertagsfairness; Feiertage bleiben
    /// eine eigene Kategorie, unabhängig von Wochentag und Sonntag.
    #[serde(default)]
    pub holidays: Vec<Holiday>,
    /// Bank-/Versicherungsfeiertage im Ladefenster (nie gleichzeitig
    /// gesetzlicher Feiertag); für Besetzung und Fairness wie Sonntage.
    #[serde(default)]
    pub bank_holidays: Vec<BankHoliday>,
    /// Planungseinstellungen (Einstellungsseite). Ohne gespeicherte
    /// Einstellungen die bisherigen Standardwerte.
    #[serde(default)]
    pub settings: PlanningSettings,
    /// Sonntags- und Feiertagsdienste der Vormonate (monatsübergreifende
    /// Fairness). Leer, wenn der Rückblick ausgeschaltet ist oder keine
    /// übernommenen Dienste vorliegen.
    #[serde(default)]
    pub history: FairnessHistory,
}

impl PositionPlanningInput {
    /// Gesetzlicher Feiertag (im Ladefenster)?
    pub fn is_holiday(&self, date: NaiveDate) -> bool {
        self.holidays.iter().any(|holiday| holiday.date == date)
    }

    /// Bedarf einer Position an einem Tag nach Katalog und Einstellungen –
    /// gemeinsame Grundlage von Generator, Validierung und Verteilung.
    pub fn demand_on(&self, position: &Position, date: NaiveDate) -> u32 {
        self.settings.demand_on(
            &self.catalog,
            position,
            self.rule_date(date),
            self.is_holiday(date),
        )
    }

    /// Datum, dessen Wochentagsregeln für `date` gelten (Sonntagsbehandlung).
    pub fn rule_date(&self, date: NaiveDate) -> NaiveDate {
        rule_date(date, self.bank_holidays.iter().any(|day| day.date == date))
    }
}

// ---------------------------------------------------------------------------
// Ergebnis
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionCoverage {
    pub date: NaiveDate,
    pub position_id: String,
    pub code: String,
    pub shift_id: String,
    pub required: u32,
    pub assigned: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionEmployeeStats {
    pub employee_id: String,
    pub name: String,
    pub plannable: bool,
    pub excluded: bool,
    pub exclusion_note: String,
    pub target: EmployeeTarget,
    pub draft_shifts: u32,
    pub draft_hours: f64,
    pub total_hours: f64,
    pub deviation_hours: f64,
    pub target_status: String,
    /// Dienste im Monat (alle Arbeitsdienste: Entwurf und eingetragene Dienste, auch
    /// Altdienste ohne Position – dieselbe Grundlage wie die gearbeiteten Stunden).
    #[serde(default)]
    pub duties: u32,
    /// Dienst-Zielbereich des Monats (Spezifikation 25); `None` für inaktive Personen.
    #[serde(default)]
    pub duty_target: Option<DutyTargetRange>,
    /// Abstand zum Zielbereich in Diensten: unter dem Bereich negativ, darüber positiv, sonst 0.
    #[serde(default)]
    pub duty_deviation: i32,
    /// „unter dem Zielbereich“ / „im Zielbereich“ / „über dem Zielbereich“ / „kein Planungsziel“.
    #[serde(default)]
    pub duty_status: String,
    /// Dienste im Monat je Positionskürzel (fixiert mit Position + Entwurf).
    pub per_position: BTreeMap<String, u32>,
    /// Fixierte Arbeitsdienste ohne Position im Monat.
    pub legacy_entries: u32,
    /// Weiche Mindeststunden (Einstellungen, Standard 173 h); 0 für inaktive.
    #[serde(default)]
    pub min_total_h: f64,
    /// Fehlstunden bis zu den Mindeststunden (Gesamt = gearbeitet + Gutschrift); 0 = erreicht.
    #[serde(default)]
    pub min_shortfall_h: f64,
    /// Ursache der Fehlstunden (`SHORTFALL_*`); leer ohne Fehlstunden.
    #[serde(default)]
    pub min_shortfall_reason: String,
    /// Freie Tage im Monat (siehe [`super::free_days`]).
    #[serde(default)]
    pub free_days: FreeDays,
    /// Durchschnitt freier Tage je Woche im Bezugszeitraum.
    #[serde(default)]
    pub free_days_per_week: f64,
    /// `FREE_STATUS_*`; leer für inaktive Personen.
    #[serde(default)]
    pub free_days_status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionPlanReport {
    pub status: PlanStatus,
    pub year: i32,
    pub month: u32,
    pub summary: Summary,
    pub employees: Vec<PositionEmployeeStats>,
    /// Besetzung je Tag und Position (nur Tage/Positionen mit Bedarf oder Besetzung).
    pub coverage: Vec<PositionCoverage>,
    pub wishes: Vec<WishOutcome>,
    pub conflicts: Vec<Conflict>,
}

// ---------------------------------------------------------------------------
// Validierung
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Slot {
    kind: PositionEntryKind,
    draft: bool,
}

fn fmt(date: NaiveDate) -> String {
    date.format("%d.%m.%Y").to_string()
}

/// Ursache der Fehlstunden unter den Mindeststunden (Modell 2).
pub const SHORTFALL_NO_PERMISSION: &str = "keine Einsatzberechtigung";
pub const SHORTFALL_STRUCTURAL: &str = "Bedarf reicht nicht für alle";
pub const SHORTFALL_AVAILABILITY: &str = "zu wenige verfügbare Tage";
/// Offene Plätze nur auf Positionen ohne Berechtigung der Person.
pub const SHORTFALL_PERMISSIONS: &str = "offener Bedarf ohne Berechtigung";
/// Offene Plätze mit Berechtigung an freien Tagen (noch planbar, sofern
/// Ruhezeit, Dienstfolgen und Obergrenze es zulassen).
pub const SHORTFALL_OPEN_PERMITTED: &str = "offene Plätze mit Berechtigung";
/// Bedarf vollständig besetzt; keine Dienste über den Bedarf hinaus.
pub const SHORTFALL_DISTRIBUTION: &str = "Verteilung";

/// Person unter den Mindeststunden.
struct Shortfall {
    /// Index in `employees`.
    e: usize,
    /// Index in den Mitarbeiterstatistiken.
    stat: usize,
    total: f64,
    shortfall: f64,
    /// Stunden, die mit zusätzlichen Diensten an freien Tagen ohne Eintrag
    /// höchstens erreichbar wären, ohne die Untergrenze freier Tage zu unterschreiten.
    reachable: f64,
    /// Offene Plätze an Tagen ohne Eintrag, für die die Person berechtigt ist.
    open_permitted: u32,
    /// Kürzel der offenen Positionen an Tagen ohne Eintrag ohne Berechtigung.
    open_unpermitted: BTreeSet<String>,
}

/// Weiche Mindeststunden (Modell 2, Abschnitt 26): je aktiver, planbarer Person
/// mit Fehlstunden ein Hinweis (Info) mit Ist, Minimum, Fehlstunden und
/// Ursache; reicht der Positionsbedarf rechnerisch nicht für alle, zusätzlich
/// ein zusammengefasster Hinweis. Nichts davon ändert Planstatus oder Freigabe.
/// `group`: Gutschrift + Altdienststunden je Person der Vergleichsgruppe.
/// Liefert außerdem die Ursache je Statistikindex.
fn assess_min_hours(
    input: &PositionPlanningInput,
    employees: &[&PlanEmployee],
    short: &[Shortfall],
    group: &[f64],
    required_hours: f64,
) -> (Vec<Conflict>, Vec<(usize, &'static str)>) {
    let min_h = input.settings.min_monthly_hours;
    let mut conflicts = Vec::new();
    let mut reasons = Vec::new();
    if min_h <= 0.0 || group.is_empty() {
        return (conflicts, reasons);
    }
    let average = (required_hours + group.iter().sum::<f64>()) / group.len() as f64;
    let structural = average + 1e-9 < min_h;
    if structural {
        conflicts.push(Conflict::new(
            ConflictCode::StructuralHoursGap,
            Severity::Info,
            format!(
                "Der Positionsbedarf ergibt einschließlich Gutschriften Ø {} h je Person ({} Personen); die Mindeststunden von {} h sind rechnerisch nicht für alle erreichbar. Die Fehlstunden werden fair verteilt; es werden keine Dienste über den Bedarf hinaus geplant.",
                hours_label(average),
                group.len(),
                hours_label(min_h)
            ),
        ));
    }
    for item in short {
        let (e, total, shortfall) = (item.e, item.total, item.shortfall);
        let employee = employees[e];
        let permitted = input.catalog.positions.iter().any(|position| {
            input.catalog.is_plannable(position)
                && input.permissions.iter().any(|permission| {
                    permission.allowed
                        && permission.employee_id == employee.id
                        && permission.position_id == position.id
                })
        });
        let (code, reason) = if !permitted {
            (
                SHORTFALL_NO_PERMISSION,
                " Ursache: keine Einsatzberechtigung für eine aktive Position.".to_string(),
            )
        } else if structural {
            (
                SHORTFALL_STRUCTURAL,
                format!(
                    " Ursache: Der Positionsbedarf reicht nicht für alle (Ø {} h); zusätzliche Dienste über den Bedarf werden nicht geplant.",
                    hours_label(average)
                ),
            )
        } else if item.reachable + 1e-9 < min_h {
            (
                SHORTFALL_AVAILABILITY,
                format!(
                    " Ursache: Abwesenheiten, Frei-Einträge und die Untergrenze freier Tage lassen höchstens {} h zu.",
                    hours_label(item.reachable)
                ),
            )
        } else if item.open_permitted > 0 {
            (
                SHORTFALL_OPEN_PERMITTED,
                format!(
                    " Ursache: {} offene Plätze mit Berechtigung an freien Tagen – noch planbar, soweit Ruhezeit, Dienstfolgen und Obergrenze es zulassen.",
                    item.open_permitted
                ),
            )
        } else if !item.open_unpermitted.is_empty() {
            (
                SHORTFALL_PERMISSIONS,
                format!(
                    " Ursache: Offener Bedarf an freien Tagen nur auf Positionen ohne Berechtigung ({}); Einsatzberechtigungen prüfen.",
                    item.open_unpermitted.iter().cloned().collect::<Vec<_>>().join(", ")
                ),
            )
        } else {
            (
                SHORTFALL_DISTRIBUTION,
                " Ursache: Verteilung – der Bedarf an den freien Tagen ist bereits durch andere besetzt; es werden keine Dienste über den Bedarf hinaus geplant.".to_string(),
            )
        };
        reasons.push((item.stat, code));
        conflicts.push(
            Conflict::new(
                ConflictCode::MinHoursShortfall,
                Severity::Info,
                format!(
                    "{}: {} h geplant (einschließlich Gutschrift), Mindeststunden {} h – es fehlen {} h (≈ {} Dienste).{reason}",
                    employee.display_name,
                    hours_label(total),
                    hours_label(min_h),
                    hours_label(shortfall),
                    hours_label(shortfall / 8.0),
                ),
            )
            .employee(&employee.id),
        );
    }
    (conflicts, reasons)
}

/// Freie Tage je Woche (Monatsdurchschnitt): unter dem Bereich eine Warnung je
/// Person; darüber ein Hinweis je Person – reicht der Bedarf strukturell nicht
/// für die Mindeststunden, ein zusammengefasster Hinweis. `entries`:
/// (Index, freie Tage) der aktiven, planbaren Personen.
fn assess_free_days(
    input: &PositionPlanningInput,
    employees: &[&PlanEmployee],
    entries: &[(usize, FreeDays)],
    structural: bool,
) -> Vec<Conflict> {
    let range = input.settings.free_days_per_week;
    let target = format!("{}–{}", decimal(range.min), decimal(range.max));
    let mut conflicts = Vec::new();
    let mut above = Vec::new();
    for &(e, free) in entries {
        let employee = employees[e];
        let (low, high) = free.bounds(range);
        let detail = format!(
            "{} freie Tage in {} Bezugstagen (Ø {} je Woche; Ziel {target}, also {}–{} Tage){}",
            free.free_days,
            free.reference_days,
            decimal(free.per_week()),
            decimal(low),
            decimal(high),
            if free.excluded_days > 0 {
                format!(
                    "; {} Tage Urlaub/Krank zählen weder als frei noch zum Bezugszeitraum",
                    free.excluded_days
                )
            } else {
                String::new()
            }
        );
        match free.status(range) {
            FREE_STATUS_BELOW => conflicts.push(
                Conflict::new(
                    ConflictCode::FreeDaysBelowRange,
                    Severity::Warning,
                    format!(
                        "{}: zu wenige freie Tage – {detail}.",
                        employee.display_name
                    ),
                )
                .employee(&employee.id),
            ),
            FREE_STATUS_ABOVE if !structural => conflicts.push(
                Conflict::new(
                    ConflictCode::FreeDaysAboveRange,
                    Severity::Info,
                    format!(
                        "{}: mehr freie Tage als vorgesehen – {detail}.",
                        employee.display_name
                    ),
                )
                .employee(&employee.id),
            ),
            FREE_STATUS_ABOVE => above.push(employee.display_name.clone()),
            _ => {}
        }
    }
    if !above.is_empty() {
        conflicts.push(Conflict::new(
            ConflictCode::FreeDaysAboveRange,
            Severity::Info,
            format!(
                "{} Personen haben mehr als {} freie Tage je Woche ({}). Ursache: Der Positionsbedarf reicht nicht für die Mindeststunden aller; es werden keine Dienste über den Bedarf hinaus geplant.",
                above.len(),
                decimal(range.max),
                above.join(", ")
            ),
        ));
    }
    conflicts
}

/// Stunden mit höchstens einer Nachkommastelle und deutschem Komma.
fn hours_label(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}").replace('.', ",")
    }
}

/// Bewertung der Dienstzahl gegen den Zielbereich (Modell 2, Spezifikation 25.4).
///
/// Der Zielbereich ist **weich**: unter dem Bereich ein Hinweis (Info), im Bereich
/// keine Meldung, darüber eine Warnung. Beides ändert weder den Planstatus noch
/// die Freigabe. Eine harte Obergrenze gibt es für Modell 2 nicht mehr. Meldungen
/// gibt es nur für planbare, aktive Personen. Bei struktureller Unterdeckung
/// (`structural`) ersetzt ein zusammengefasster Hinweis die Einzelhinweise
/// unter dem Bereich; Warnungen über dem Bereich bleiben einzeln.
fn assess_duty_target(
    employee: &PlanEmployee,
    duties: u32,
    range: DutyTargetRange,
    status: &str,
    structural: bool,
) -> Option<Conflict> {
    if !employee.active || !employee.is_plannable() {
        return None;
    }
    let name = &employee.display_name;
    let deviation = duty_deviation(duties, range);
    let conflict = if status == DUTY_STATUS_UNDER && !structural {
        Conflict::new(
            ConflictCode::DutyTargetUnder,
            Severity::Info,
            format!(
                "{name}: {duties} Dienste, unter dem Zielbereich {}–{} ({deviation:+}). Das ist keine Unterbesetzung einer Position.",
                range.min, range.max
            ),
        )
    } else if status == DUTY_STATUS_OVER {
        Conflict::new(
            ConflictCode::DutyTargetOver,
            Severity::Warning,
            format!(
                "{name}: {duties} Dienste, über dem Zielbereich {}–{} ({deviation:+}).",
                range.min, range.max
            ),
        )
    } else {
        return None;
    };
    Some(conflict.employee(&employee.id))
}

pub fn validate_positions(
    input: &PositionPlanningInput,
    assignments: &[PositionAssignment],
) -> Result<PositionPlanReport, String> {
    let context = MonthContext::new(input.year, input.month)?;
    let catalog = &input.catalog;
    let rules = &input.rules;
    let window = context.window_len();
    let mut conflicts: Vec<Conflict> = Vec::new();

    let mut employees: Vec<&PlanEmployee> = input.employees.iter().collect();
    employees.sort_by(|a, b| a.id.cmp(&b.id));
    let index_of: BTreeMap<&str, usize> = employees
        .iter()
        .enumerate()
        .map(|(index, e)| (e.id.as_str(), index))
        .collect();
    let name = |id: &str| {
        index_of
            .get(id)
            .map(|&e| employees[e].display_name.clone())
            .unwrap_or_else(|| id.to_string())
    };

    // Ausdrücklich erlaubte Kombinationen (fehlend oder „Nein“ = nicht erlaubt).
    let permitted: BTreeSet<(&str, &str)> = input
        .permissions
        .iter()
        .filter(|permission| permission.allowed)
        .map(|permission| {
            (
                permission.employee_id.as_str(),
                permission.position_id.as_str(),
            )
        })
        .collect();

    // Zeitstrahl: fixierte Einträge.
    let mut timeline: Vec<Vec<Option<Slot>>> = vec![vec![None; window]; employees.len()];
    for entry in &input.fixed {
        if let (Some(&e), Some(i)) = (
            index_of.get(entry.employee_id.as_str()),
            context.index_of(entry.date),
        ) {
            timeline[e][i] = Some(Slot {
                kind: entry.kind.clone(),
                draft: false,
            });
        }
    }

    // Entwurfsdienste: jede Zuweisung wird unabhängig neu aufgelöst.
    for assignment in assignments {
        let date = assignment.date;
        let position = (!assignment.position_id.is_empty())
            .then(|| catalog.position(&assignment.position_id))
            .flatten();
        let code = position
            .map(|p| p.code.clone())
            .unwrap_or_else(|| assignment.position_id.clone());
        let error = |code_: ConflictCode, message: String| {
            Conflict::new(code_, Severity::Error, message)
                .employee(&assignment.employee_id)
                .date(date)
        };

        let Some(&e) = index_of.get(assignment.employee_id.as_str()) else {
            conflicts.push(error(
                ConflictCode::UnknownEmployee,
                format!(
                    "Entwurfsdienst für unbekannten Mitarbeiter ({}).",
                    assignment.employee_id
                ),
            ));
            continue;
        };
        let employee = employees[e];
        let who = &employee.display_name;

        if !context.contains(date) {
            conflicts.push(error(
                ConflictCode::OutsidePlanningMonth,
                format!(
                    "{who}: {code} am {} liegt außerhalb des Planungsmonats.",
                    fmt(date)
                ),
            ));
            continue;
        }
        if employee.excluded {
            conflicts.push(error(
                ConflictCode::ExcludedEmployeeAssigned,
                format!("{who} ist von der automatischen Planung ausgeschlossen, hat aber {code} am {}.", fmt(date)),
            ));
        } else if !employee.active {
            conflicts.push(error(
                ConflictCode::NotPlannableAssigned,
                format!("{who} ist inaktiv, hat aber {code} am {}.", fmt(date)),
            ));
        }

        let Some(position) = position else {
            conflicts.push(error(
                ConflictCode::UnknownPosition,
                if assignment.position_id.is_empty() {
                    format!(
                        "{who}: Entwurfsdienst am {} ohne Positionszuordnung.",
                        fmt(date)
                    )
                } else {
                    format!(
                        "{who}: unbekannte Position „{}“ am {}.",
                        assignment.position_id,
                        fmt(date)
                    )
                },
            ));
            continue;
        };
        let Some(shift) = catalog.shift_of(position) else {
            conflicts.push(error(
                ConflictCode::UnknownShiftReference,
                format!(
                    "{who}: Position {code} am {} verweist auf eine unbekannte Schicht.",
                    fmt(date)
                ),
            ));
            continue;
        };
        if !position.active || !shift.active {
            conflicts.push(error(
                ConflictCode::PositionInactive,
                format!(
                    "{who}: Position {code} am {} ist inaktiv{}.",
                    fmt(date),
                    if position.active {
                        " (Schicht inaktiv)"
                    } else {
                        ""
                    }
                ),
            ));
        }
        if !shift.workdays.applies_to(input.rule_date(date)) {
            conflicts.push(error(
                ConflictCode::PositionNotOnWorkday,
                format!(
                    "{who}: {code} am {} – die Schicht „{}“ findet nur {} statt.",
                    fmt(date),
                    shift.name,
                    shift.workdays.label()
                ),
            ));
        }
        if !permitted.contains(&(employee.id.as_str(), position.id.as_str())) {
            conflicts.push(error(
                ConflictCode::PositionNotPermitted,
                format!(
                    "{who} hat keine Einsatzberechtigung für {code} ({}).",
                    fmt(date)
                ),
            ));
        }

        let i = context.index_of(date).expect("Monatstag liegt im Fenster");
        match &timeline[e][i] {
            Some(Slot { draft: false, kind }) => {
                let (code_, what) = if kind.is_absence() || kind.is_uncredited_vacation() {
                    (ConflictCode::AbsenceOverlap, "Urlaub/Krankheit")
                } else {
                    (
                        ConflictCode::FixedEntryConflict,
                        "einem bestehenden Eintrag",
                    )
                };
                conflicts.push(error(
                    code_,
                    format!("{who}: {code} am {} kollidiert mit {what}.", fmt(date)),
                ));
            }
            Some(Slot { draft: true, .. }) => {
                conflicts.push(error(
                    ConflictCode::DoubleAssignment,
                    format!("{who}: mehrere Entwurfsdienste am {}.", fmt(date)),
                ));
            }
            None => {
                timeline[e][i] = Some(Slot {
                    kind: PositionEntryKind::Work {
                        position_id: Some(position.id.clone()),
                        code: code.clone(),
                        start_min: shift.start_min,
                        duration_min: shift.duration_min(),
                        night_rules: shift.night_rules,
                    },
                    draft: true,
                });
            }
        }
    }

    // Zeitliche Regeln (gemeinsames Modul, Zeiten aus Katalog bzw. Historie).
    let limits = SequenceLimits {
        min_rest_min: rules.min_rest_min,
        max_consecutive_days: rules.max_consecutive_days,
        max_consecutive_nights: rules.max_consecutive_nights,
        max_shifts_per_iso_week: rules.max_shifts_per_iso_week,
        free_days_after_night_block: rules.free_days_after_night_block,
    };
    for (e, employee) in employees.iter().enumerate() {
        let work: Vec<TimedWork> = timeline[e]
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let slot = slot.as_ref()?;
                let PositionEntryKind::Work {
                    code,
                    start_min,
                    duration_min,
                    night_rules,
                    ..
                } = &slot.kind
                else {
                    return None;
                };
                let start = absolute_minute(context.date_at(index), *start_min);
                Some(TimedWork {
                    index,
                    start,
                    end: start + duration_min,
                    night: *night_rules,
                    draft: slot.draft,
                    label: code.clone(),
                })
            })
            .collect();
        for violation in check_sequence(&work, &context, &limits) {
            let Some(has_draft) = involves_draft(&violation, &work, &context) else {
                continue;
            };
            let date = context.date_at(anchor(&violation, &work).index);
            let conflict = if has_draft {
                Conflict::new(
                    violation.code,
                    Severity::Error,
                    format!("{}: {}", employee.display_name, violation.message),
                )
            } else {
                Conflict::new(
                    ConflictCode::PreexistingConflict,
                    Severity::Warning,
                    format!(
                        "{}: bestehender Verstoß in fixierten Diensten – {}",
                        employee.display_name, violation.message
                    ),
                )
            };
            conflicts.push(conflict.employee(&employee.id).date(date));
        }
    }

    // Freiwünsche.
    let mut wishes = Vec::new();
    for wish in input
        .wishes
        .iter()
        .filter(|wish| context.contains(wish.date))
    {
        let slot = index_of.get(wish.employee_id.as_str()).and_then(|&e| {
            context
                .index_of(wish.date)
                .and_then(|i| timeline[e][i].clone())
        });
        let worked = slot.and_then(|slot| match slot.kind {
            PositionEntryKind::Work { code, .. } => Some((code, slot.draft)),
            _ => None,
        });
        if let Some((code, draft)) = &worked {
            conflicts.push(wish_conflict(&name(&wish.employee_id), wish, *draft, code));
        }
        wishes.push(WishOutcome {
            wish_id: wish.id.clone(),
            employee_id: wish.employee_id.clone(),
            date: wish.date,
            priority: wish.priority,
            fulfilled: worked.is_none(),
            violated_by: worked.as_ref().map(|(_, draft)| {
                if *draft {
                    "Entwurf".into()
                } else {
                    "fixiert".into()
                }
            }),
            shift: None,
        });
    }

    // Besetzung je Tag und Position; Altdienste ohne Position zählen nicht.
    let mut coverage = Vec::new();
    let (mut required_slots, mut filled, mut fixed_filled, mut open) = (0u32, 0u32, 0u32, 0u32);
    // Stunden des gesamten Positionsbedarfs im Monat (Grundlage des
    // zusammengefassten Mindeststunden-Hinweises).
    let mut required_hours = 0.0f64;
    for i in context.month_indices() {
        let date = context.date_at(i);
        let mut assigned: BTreeMap<&str, (u32, u32)> = BTreeMap::new(); // (gesamt, fixiert)
        for (e, row) in timeline.iter().enumerate() {
            let Some(slot) = &row[i] else { continue };
            let PositionEntryKind::Work {
                position_id, code, ..
            } = &slot.kind
            else {
                continue;
            };
            match position_id {
                Some(id) => {
                    let counter = assigned.entry(id.as_str()).or_default();
                    counter.0 += 1;
                    if !slot.draft {
                        counter.1 += 1;
                    }
                }
                None if !slot.draft => conflicts.push(
                    Conflict::new(
                        ConflictCode::LegacyEntryWithoutPosition,
                        Severity::Warning,
                        format!(
                            "{}: Altdienst „{code}“ am {} ohne Positionszuordnung – zählt nicht zur Positionsbesetzung.",
                            employees[e].display_name,
                            fmt(date)
                        ),
                    )
                    .employee(&employees[e].id)
                    .date(date),
                ),
                None => {}
            }
        }
        for position in catalog.ordered_positions() {
            let required = input.demand_on(position, date);
            let (have, fixed_have) = assigned
                .get(position.id.as_str())
                .copied()
                .unwrap_or((0, 0));
            if required == 0 && have == 0 {
                continue;
            }
            required_slots += required;
            required_hours += required as f64
                * catalog
                    .shift_of(position)
                    .map_or(0.0, |shift| shift.duration_min() as f64 / 60.0);
            filled += have.min(required);
            fixed_filled += fixed_have.min(required);
            coverage.push(PositionCoverage {
                date,
                position_id: position.id.clone(),
                code: position.code.clone(),
                shift_id: position.shift_id.clone(),
                required,
                assigned: have,
            });
            if have < required {
                open += required - have;
                conflicts.push(
                    Conflict::new(
                        ConflictCode::UnfilledPosition,
                        Severity::Warning,
                        format!(
                            "{} {}: {} von {} besetzt.",
                            fmt(date),
                            position.code,
                            have,
                            required
                        ),
                    )
                    .date(date),
                );
            } else if have > required {
                conflicts.push(
                    Conflict::new(
                        ConflictCode::PositionOverstaffed,
                        Severity::Warning,
                        format!(
                            "{} {}: {} eingeteilt bei Bedarf {}.",
                            fmt(date),
                            position.code,
                            have,
                            required
                        ),
                    )
                    .date(date),
                );
            }
        }
    }

    // Stunden je Mitarbeiter (tatsächliche Dauer aus Katalog bzw. Historie).
    let weekdays = super::calendar::weekdays_in_month(&context);
    // Dienst-Zielbereich des Monats (Einstellungen; Standard Februar 20–21,
    // sonst 25–26; Spezifikation 25).
    let duty_range = input.settings.duty_target(&context);
    // Strukturelle Unterdeckung: Der Positionsbedarf des Monats reicht rechnerisch nicht,
    // damit jede aktive, planbare Person die untere Grenze erreicht. Das ist keine
    // Unterbesetzung einer Position und wird einmal zusammengefasst ausgewiesen.
    let target_group = employees
        .iter()
        .filter(|e| e.active && e.is_plannable())
        .count() as u32;
    let structural = target_group > 0 && required_slots < target_group * duty_range.min;
    if structural {
        let average = required_slots as f64 / target_group as f64;
        conflicts.push(Conflict::new(
            ConflictCode::StructuralDutyGap,
            Severity::Info,
            format!(
                "Bedarf {required_slots} Dienste für {target_group} Personen: Ø {average:.1} je Person, Zielbereich {}–{}; rechnerisch fehlen {}–{} Dienste. Strukturelle Unterdeckung des Zielbereichs, keine Unterbesetzung einer Position.",
                duty_range.min,
                duty_range.max,
                target_group * duty_range.min - required_slots,
                (target_group * duty_range.max).saturating_sub(required_slots)
            ),
        ));
    }
    let mut stats = Vec::new();
    // Mindeststunden: Gutschrift + Altdienststunden der aktiven, planbaren
    // Personen und deren Fehlstunden (Index, Gesamtstunden, Fehlstunden).
    let mut min_group: Vec<f64> = Vec::new();
    let mut min_short: Vec<Shortfall> = Vec::new();
    // Freie Tage der aktiven, planbaren Personen.
    let mut free_group: Vec<(usize, FreeDays)> = Vec::new();
    let free_range = input.settings.free_days_per_week;
    for (e, employee) in employees.iter().enumerate() {
        let (
            mut absence_days,
            mut fixed_min,
            mut fixed_shifts,
            mut draft_min,
            mut draft_shifts,
            mut legacy,
        ) = (0u32, 0i64, 0u32, 0i64, 0u32, 0u32);
        let mut per_position: BTreeMap<String, u32> = BTreeMap::new();
        let mut legacy_min = 0i64;
        // Tage ohne jeden Eintrag (Wunschfrei ohne Dienst eingeschlossen).
        let mut open_days = 0u32;
        let free = FreeDays::count(context.month_indices().map(|i| {
            timeline[e][i]
                .as_ref()
                .map_or(DayUse::Free, |slot| slot.kind.day_use())
        }));
        for i in context.month_indices() {
            let Some(slot) = &timeline[e][i] else {
                open_days += 1;
                continue;
            };
            match &slot.kind {
                PositionEntryKind::Vacation | PositionEntryKind::Sick => absence_days += 1,
                PositionEntryKind::Work {
                    position_id,
                    code,
                    duration_min,
                    ..
                } => {
                    if slot.draft {
                        draft_min += duration_min;
                        draft_shifts += 1;
                    } else {
                        fixed_min += duration_min;
                        fixed_shifts += 1;
                    }
                    if position_id.is_some() {
                        *per_position.entry(code.clone()).or_default() += 1;
                    } else {
                        legacy += 1;
                        legacy_min += duration_min;
                    }
                }
                _ => {}
            }
        }
        let has_entries = fixed_shifts + draft_shifts > 0;
        if !employee.active && !has_entries {
            continue;
        }

        let monthly_target_h = position_monthly_target(employee);
        let absence_credit_h = absence_days as f64 * rules.absence_credit_h;
        let fixed_work_h = fixed_min as f64 / 60.0;
        let draft_hours = draft_min as f64 / 60.0;
        let max_total_h = position_max_total_h(employee, &input.settings);
        let already = absence_credit_h + fixed_work_h;
        let total = already + draft_hours;
        let plannable = employee.is_plannable();
        let status = position_target_status(employee.active, total, monthly_target_h);
        let duties = fixed_shifts + draft_shifts;
        let min_total_h = position_min_total_h(employee, &input.settings);
        let min_shortfall_h = round2((min_total_h - total).max(0.0));
        if employee.active && plannable {
            min_group.push(absence_credit_h + legacy_min as f64 / 60.0);
            free_group.push((e, free));
            if min_shortfall_h > 0.0 {
                // Zusätzliche Dienste nur an Tagen ohne Eintrag und nur so viele,
                // dass die Untergrenze freier Tage gehalten wird.
                let spare = (free.free_days as f64 - free.bounds(free_range).0)
                    .floor()
                    .clamp(0.0, open_days as f64);
                // Offene Plätze an Tagen ohne Eintrag: mit bzw. ohne Berechtigung.
                let (mut open_permitted, mut open_unpermitted) = (0u32, BTreeSet::new());
                for item in coverage.iter().filter(|item| item.assigned < item.required) {
                    let empty = context
                        .index_of(item.date)
                        .is_some_and(|i| timeline[e][i].is_none());
                    if !empty {
                        continue;
                    }
                    if permitted.contains(&(employee.id.as_str(), item.position_id.as_str())) {
                        open_permitted += item.required - item.assigned;
                    } else {
                        open_unpermitted.insert(item.code.clone());
                    }
                }
                min_short.push(Shortfall {
                    e,
                    stat: stats.len(),
                    total,
                    shortfall: min_shortfall_h,
                    reachable: (total + spare * HOURS_PER_DUTY).min(max_total_h),
                    open_permitted,
                    open_unpermitted,
                });
            }
        }
        let duty_status = duty_target_status(employee.active, duties, duty_range);
        conflicts.extend(assess_duty_target(
            employee,
            duties,
            duty_range,
            duty_status,
            structural,
        ));
        if employee.active && employee.excluded {
            conflicts.push(
                Conflict::new(
                    ConflictCode::ExcludedInfo,
                    Severity::Info,
                    format!(
                        "{} ist von der automatischen Planung ausgeschlossen.",
                        employee.display_name
                    ),
                )
                .employee(&employee.id),
            );
        }

        stats.push(PositionEmployeeStats {
            employee_id: employee.id.clone(),
            name: employee.display_name.clone(),
            plannable,
            excluded: employee.excluded,
            exclusion_note: employee.exclusion_note.clone(),
            target: EmployeeTarget {
                employee_id: employee.id.clone(),
                weekdays,
                monthly_target_h,
                absence_days,
                absence_credit_h: round2(absence_credit_h),
                fixed_work_h: round2(fixed_work_h),
                fixed_work_shifts: fixed_shifts,
                remaining_target_h: round2((monthly_target_h - already).max(0.0)),
                cap_h: round2((max_total_h - already).max(0.0)),
                max_total_h: round2(max_total_h),
                fixed_over_cap: already > max_total_h + 1e-9,
            },
            draft_shifts,
            draft_hours: round2(draft_hours),
            total_hours: round2(total),
            deviation_hours: round2(total - monthly_target_h),
            target_status: status.to_string(),
            duties,
            duty_target: employee.active.then_some(duty_range),
            duty_deviation: if employee.active {
                duty_deviation(duties, duty_range)
            } else {
                0
            },
            duty_status: duty_status.to_string(),
            per_position,
            legacy_entries: legacy,
            min_total_h: round2(min_total_h),
            min_shortfall_h,
            min_shortfall_reason: String::new(),
            free_days: free,
            free_days_per_week: round2(free.per_week()),
            free_days_status: if employee.active {
                free.status(free_range).to_string()
            } else {
                String::new()
            },
        });
    }

    let (min_conflicts, reasons) =
        assess_min_hours(input, &employees, &min_short, &min_group, required_hours);
    conflicts.extend(min_conflicts);
    for (stat, reason) in reasons {
        stats[stat].min_shortfall_reason = reason.to_string();
    }
    let hours_structural = !min_group.is_empty()
        && (required_hours + min_group.iter().sum::<f64>()) / (min_group.len() as f64) + 1e-9
            < input.settings.min_monthly_hours;
    conflicts.extend(assess_free_days(
        input,
        &employees,
        &free_group,
        hours_structural,
    ));
    for message in
        input
            .settings
            .rule_conflicts(context.month, context.days_in_month as u32, HOURS_PER_DUTY)
    {
        conflicts.push(Conflict::new(
            ConflictCode::PlanningRuleConflict,
            Severity::Info,
            format!("Einstellungen: {message} Besetzung und harte Regeln gehen vor; die übrigen Ziele werden so gut wie möglich erreicht."),
        ));
    }
    let month_has_holiday = input
        .holidays
        .iter()
        .any(|holiday| context.contains(holiday.date));
    for note in input.history.notes(month_has_holiday) {
        conflicts.push(Conflict::new(
            ConflictCode::FairnessHistoryNote,
            Severity::Info,
            note,
        ));
    }

    conflicts.push(Conflict::new(
        ConflictCode::HolidaysNotConsidered,
        Severity::Info,
        "Feiertage wirken nur, wenn in der Urlaubsplanung ein Bundesland festgelegt ist: dann bei der Besetzung je Feiertag und bei der Fairness. Dienst-Zielbereich und Mindeststunden gelten unabhängig von Feiertagen.",
    ));

    let errors = conflicts
        .iter()
        .filter(|c| c.severity == Severity::Error)
        .count() as u32;
    let warnings = conflicts
        .iter()
        .filter(|c| c.severity == Severity::Warning)
        .count() as u32;
    let infos = conflicts
        .iter()
        .filter(|c| c.severity == Severity::Info)
        .count() as u32;
    let status = if errors > 0 {
        PlanStatus::Invalid
    } else if open > 0 {
        PlanStatus::Incomplete
    } else {
        PlanStatus::Complete
    };
    conflicts.sort_by_key(|c| {
        (
            match c.severity {
                Severity::Error => 0,
                Severity::Warning => 1,
                Severity::Info => 2,
            },
            c.date,
            c.code as u32,
        )
    });

    Ok(PositionPlanReport {
        status,
        year: input.year,
        month: input.month,
        summary: Summary {
            active_employees: employees.iter().filter(|e| e.active).count() as u32,
            excluded_employees: employees.iter().filter(|e| e.active && e.excluded).count() as u32,
            plannable_employees: employees.iter().filter(|e| e.is_plannable()).count() as u32,
            required_slots,
            filled_slots: filled,
            fixed_slots: fixed_filled,
            draft_slots: assignments
                .iter()
                .filter(|a| context.contains(a.date))
                .count() as u32,
            open_slots: open,
            errors,
            warnings,
            infos,
        },
        employees: stats,
        coverage,
        wishes,
        conflicts,
    })
}
