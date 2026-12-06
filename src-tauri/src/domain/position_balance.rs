//! Ausgewogene Dienstverteilung im positionsbasierten Modell
//! (Phase 7 / Schritt 1).
//!
//! Gemeinsame Definitionen für den Generator (Bewertung) und den Prüfbericht
//! (Verteilungsübersicht): **dieselben** Vergleichsgruppen, fairen Anteile und
//! Ereignisse. Dadurch zeigt der Bericht genau das, was der Generator
//! optimiert hat.
//!
//! # Fairer Anteil
//!
//! Aus Bedarf, Berechtigungen, Verfügbarkeit, Gutschriften (Urlaub/Krank) und
//! festen Diensten wird einmal eine *Anteilsmatrix* berechnet: Wie viele Dienste
//! einer Position würde jeder Mitarbeiter bekommen, wenn alle Positionen
//! vollständig besetzt wären und alle Mitarbeiter gleich viele Gesamtstunden
//! hätten? Wer nur wenige Positionen darf, bekommt dort entsprechend mehr; wer
//! viele darf, verteilt sich über viele. Das Verfahren ist die iterative
//! proportionale Anpassung (RAS): abwechselnd werden die Positionsspalten auf
//! den Bedarf und die Mitarbeiterzeilen auf ihr Stundenziel skaliert.
//!
//! Aus derselben Matrix folgen die Erwartungswerte der übrigen Bereiche (Nacht,
//! Samstag, Sonntag). Dadurch widersprechen sich die Bereiche nicht systematisch
//! und ein Mitarbeiter mit wenigen Berechtigungen wird nicht benachteiligt.
//!
//! # Vier gleichwertige Fairnessbereiche
//!
//! Jeder Bereich ist die mittlere quadratische Abweichung vom fairen Anteil in
//! Diensten² – unabhängig von Teamgröße und Gruppengröße vergleichbar:
//!
//! | Bereich | Vergleichsgruppe | Abweichung von |
//! |---|---|---|
//! | Stunden | planbar, mindestens eine Berechtigung | Teammittel der Gesamtstunden (inkl. Gutschrift, fixierter Dienste) |
//! | Nacht | planbar, für eine Nachtposition berechtigt und an Tagen mit Nachtbedarf verfügbar | fairer Nachtanteil |
//! | Wochenende | Samstag und Sonntag getrennt, entsprechend | fairer Samstags-/Sonntagsanteil |
//! | Positionen | je Position: planbar und für genau diese Position berechtigt | fairer Positionsanteil |
//!
//! „Verfügbar“ heißt: kein fixierter Frei-/Urlaubs-/Krank-Eintrag und kein
//! Fest-Freiwunsch. Mitarbeiter außerhalb einer Vergleichsgruppe gehen dort
//! nicht ein (keine künstliche Gleichverteilung).

use super::fairness_history::{adjust, carry};
use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Stunden eines Standarddienstes (Umrechnung von Stunden in „Dienste“).
pub const HOURS_PER_DUTY: f64 = 8.0;

/// Kosten, wenn alle Mitarbeiter einer Vergleichsgruppe im Mittel um einen
/// Dienst vom fairen Anteil abweichen (mittlere quadratische Abweichung = 1).
pub const FAIRNESS_UNIT: f64 = 1_000.0;

// ---------------------------------------------------------------------------
// Bewertungsprofil und Gewichte
// ---------------------------------------------------------------------------

/// Bewertungsprofil des Generators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScoringProfile {
    /// Bewertung bis Phase 6 (nur für den Vorher-Nachher-Vergleich erhalten).
    Baseline,
    /// Ausgewogene Bewertung (Phase 7, Standard).
    #[default]
    Balanced,
}

/// Gewichte der vier gleichwertigen Fairnessbereiche und der Ergonomie. Alle
/// Fairnessgewichte sind standardmäßig gleich (1,0): ein Dienst Abweichung
/// zählt in jedem Bereich gleich.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreWeights {
    /// Kosten für eine mittlere Abweichung von einem Dienst (Dienste²).
    #[serde(default = "default_unit")]
    pub unit: f64,
    pub hours: f64,
    pub nights: f64,
    pub weekends: f64,
    pub positions: f64,
    pub ergonomics: f64,
    /// Feiertagsfairness (eigene Kategorie, wie Sonntage gewichtet).
    #[serde(default = "default_holiday_weight")]
    pub holidays: f64,
}

fn default_unit() -> f64 {
    FAIRNESS_UNIT
}

fn default_holiday_weight() -> f64 {
    1.0
}

impl Default for ScoreWeights {
    fn default() -> Self {
        ScoreWeights {
            unit: FAIRNESS_UNIT,
            hours: 1.0,
            nights: 1.0,
            weekends: 1.0,
            positions: 1.0,
            ergonomics: 1.0,
            holidays: 1.0,
        }
    }
}

/// Bewertungskonfiguration des Generators.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scoring {
    pub profile: ScoringProfile,
    pub weights: ScoreWeights,
}

impl Scoring {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn baseline() -> Scoring {
        Scoring {
            profile: ScoringProfile::Baseline,
            weights: ScoreWeights::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Vergleichsgruppen und faire Anteile
// ---------------------------------------------------------------------------

/// Eingabe der Gruppenbildung (alles nach Mitarbeiter-/Positionsindex).
pub struct PoolSpec<'a> {
    pub plannable: &'a [bool],
    /// `permitted[e][p]`
    pub permitted: &'a [Vec<bool>],
    /// `night_position[p]`
    pub night_position: &'a [bool],
    /// Dauer der Position in Stunden.
    pub position_hours: &'a [f64],
    /// `demand[p][Monatstag]`
    pub demand: &'a [Vec<u32>],
    /// Monatstage nach ihren Wochentagsregeln (Bankfeiertag = Sonntag).
    pub dates: &'a [NaiveDate],
    /// `unavailable[e][Monatstag]`: fixierter Frei-/Urlaubs-/Krank-Eintrag
    /// oder Fest-Freiwunsch.
    pub unavailable: &'a [Vec<bool>],
    /// Stunden, die der Mitarbeiter bereits unabhängig von den planbaren
    /// Positionen hat: Gutschrift für Urlaub/Krank und fixierte Dienste ohne
    /// planbare Position (Altdienste).
    pub static_hours: &'a [f64],
    /// `holiday[Monatstag]`: gesetzlicher Feiertag. Eigene Kategorie, auch wenn
    /// der Tag ein Samstag oder Sonntag ist (dann zählt der Dienst in beiden
    /// Kategorien, aber nur als ein Dienst).
    pub holiday: &'a [bool],
    /// Sonntags-/Feiertagsdienste der Vormonate (monatsübergreifende
    /// Fairness); `None` = nur innerhalb des Monats verteilen.
    pub history: Option<&'a PoolHistory>,
}

/// Vormonate je Mitarbeiterindex (siehe [`super::fairness_history`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PoolHistory {
    pub sundays: Vec<f64>,
    pub holidays: Vec<f64>,
    /// Monate des Rückblicks mit mindestens einem Arbeitsdienst.
    pub months: Vec<f64>,
}

/// Vergleichsgruppen und faire Anteile je Fairnessbereich.
#[derive(Debug, Clone, PartialEq)]
pub struct Pools {
    pub employees: usize,
    pub positions: usize,
    /// Stundenverteilung: planbar und mindestens eine Berechtigung auf eine
    /// Position mit Bedarf.
    pub hours: Vec<bool>,
    pub night: Vec<bool>,
    pub saturday: Vec<bool>,
    pub sunday: Vec<bool>,
    /// Feiertagsgruppe (leer, wenn der Monat keinen Feiertag mit Bedarf hat).
    pub holiday: Vec<bool>,
    /// Mitarbeiter je Position (nur Positionen mit Bedarf im Monat).
    pub position_pool: Vec<Vec<usize>>,
    /// Fairer Anteil: Dienste an Position `p` für Mitarbeiter `e` (`[p][e]`).
    pub fair_position: Vec<Vec<f64>>,
    /// Fairer Anteil an Nacht-, Samstags- und Sonntagsdiensten je Mitarbeiter.
    pub fair_nights: Vec<f64>,
    pub fair_saturdays: Vec<f64>,
    pub fair_sundays: Vec<f64>,
    pub fair_holidays: Vec<f64>,
    /// Rückstand (positiv) bzw. Vorsprung (negativ) aus den Vormonaten, um den
    /// `fair_sundays`/`fair_holidays` verschoben wurden; 0 ohne Historie.
    pub carry_sundays: Vec<f64>,
    pub carry_holidays: Vec<f64>,
    /// Teammittel der Gesamtstunden (Bedarf + Gutschriften/Altdienste) der
    /// Stundengruppe – der faire Stundenanteil je Person; 0 ohne Bedarf.
    pub mean_hours: f64,
}

impl Pools {
    pub fn build(spec: &PoolSpec<'_>) -> Pools {
        let employees = spec.plannable.len();
        let positions = spec.night_position.len();
        let days = spec.dates.len();
        let demand_total: Vec<f64> = (0..positions)
            .map(|p| spec.demand[p].iter().map(|&n| n as f64).sum())
            .collect();
        let has_demand: Vec<bool> = demand_total.iter().map(|&d| d > 0.0).collect();
        let weekday = |d: usize| spec.dates[d].weekday();

        // Verfügbare Tage mit Bedarf je Position und Mitarbeiter, getrennt nach
        // Wochentagsgruppe.
        let mut days_all = vec![vec![0.0; employees]; positions];
        let mut days_sat = vec![vec![0.0; employees]; positions];
        let mut days_sun = vec![vec![0.0; employees]; positions];
        let mut days_hol = vec![vec![0.0; employees]; positions];
        let is_holiday = |d: usize| spec.holiday.get(d).copied().unwrap_or(false);
        let mut avail_days = vec![0.0; employees];
        for e in 0..employees {
            for d in 0..days {
                if spec.unavailable[e][d] {
                    continue;
                }
                avail_days[e] += 1.0;
                for p in 0..positions {
                    if spec.demand[p][d] == 0 {
                        continue;
                    }
                    days_all[p][e] += 1.0;
                    match weekday(d) {
                        Weekday::Sat => days_sat[p][e] += 1.0,
                        Weekday::Sun => days_sun[p][e] += 1.0,
                        _ => {}
                    }
                    if is_holiday(d) {
                        days_hol[p][e] += 1.0;
                    }
                }
            }
        }

        let allowed = |e: usize, p: usize| {
            spec.plannable[e] && spec.permitted[e][p] && has_demand[p] && days_all[p][e] > 0.0
        };
        let mut pools = Pools {
            employees,
            positions,
            hours: vec![false; employees],
            night: vec![false; employees],
            saturday: vec![false; employees],
            sunday: vec![false; employees],
            holiday: vec![false; employees],
            position_pool: vec![Vec::new(); positions],
            fair_position: vec![vec![0.0; employees]; positions],
            fair_nights: vec![0.0; employees],
            fair_saturdays: vec![0.0; employees],
            fair_sundays: vec![0.0; employees],
            fair_holidays: vec![0.0; employees],
            carry_sundays: vec![0.0; employees],
            carry_holidays: vec![0.0; employees],
            mean_hours: 0.0,
        };
        for e in 0..employees {
            // Gruppen nach Berechtigung, Bedarf und tatsächlicher Verfügbarkeit.
            pools.hours[e] =
                spec.plannable[e] && (0..positions).any(|p| spec.permitted[e][p] && has_demand[p]);
            pools.night[e] = (0..positions).any(|p| spec.night_position[p] && allowed(e, p));
            pools.saturday[e] = (0..positions).any(|p| allowed(e, p) && days_sat[p][e] > 0.0);
            pools.sunday[e] = (0..positions).any(|p| allowed(e, p) && days_sun[p][e] > 0.0);
            pools.holiday[e] = (0..positions).any(|p| allowed(e, p) && days_hol[p][e] > 0.0);
            for p in 0..positions {
                if spec.plannable[e] && spec.permitted[e][p] && has_demand[p] {
                    pools.position_pool[p].push(e);
                }
            }
        }

        // Anteilsmatrix (RAS): Spalten = Bedarf, Zeilen = gleiche Gesamtstunden.
        let members: Vec<usize> = (0..employees).filter(|&e| pools.hours[e]).collect();
        let demand_sum: f64 = demand_total.iter().sum();
        if !members.is_empty() && demand_sum > 0.0 {
            let duty_hours = (0..positions)
                .map(|p| demand_total[p] * spec.position_hours[p])
                .sum::<f64>()
                / demand_sum;
            let static_sum: f64 = members.iter().map(|&e| spec.static_hours[e]).sum();
            let target_hours = (static_sum + duty_hours * demand_sum) / members.len() as f64;
            pools.mean_hours = target_hours;
            let row_target: Vec<f64> = (0..employees)
                .map(|e| {
                    if pools.hours[e] {
                        ((target_hours - spec.static_hours[e]) / duty_hours)
                            .clamp(0.0, avail_days[e])
                    } else {
                        0.0
                    }
                })
                .collect();
            let mut x = vec![vec![0.0; employees]; positions];
            for p in 0..positions {
                for &e in &pools.position_pool[p] {
                    if allowed(e, p) {
                        x[p][e] = days_all[p][e];
                    }
                }
            }
            for _ in 0..60 {
                scale_columns(&mut x, &demand_total);
                scale_rows(&mut x, &row_target, &members);
            }
            scale_columns(&mut x, &demand_total);

            for p in 0..positions {
                for e in 0..employees {
                    let value = x[p][e];
                    if value <= 0.0 {
                        continue;
                    }
                    pools.fair_position[p][e] = value;
                    if spec.night_position[p] {
                        pools.fair_nights[e] += value;
                    }
                    if days_all[p][e] > 0.0 {
                        pools.fair_saturdays[e] += value * days_sat[p][e] / days_all[p][e];
                        pools.fair_sundays[e] += value * days_sun[p][e] / days_all[p][e];
                        pools.fair_holidays[e] += value * days_hol[p][e] / days_all[p][e];
                    }
                }
            }
        }
        if let Some(history) = spec.history {
            // Obergrenze: Tage der Kategorie, an denen der Mitarbeiter verfügbar
            // ist und eine erlaubte Position Bedarf hat (ein Dienst je Tag).
            let cap = |category: &dyn Fn(usize) -> bool| -> Vec<f64> {
                (0..employees)
                    .map(|e| {
                        (0..days)
                            .filter(|&d| category(d) && !spec.unavailable[e][d])
                            .filter(|&d| {
                                (0..positions).any(|p| allowed(e, p) && spec.demand[p][d] > 0)
                            })
                            .count() as f64
                    })
                    .collect()
            };
            pools.carry_sundays = carry(&history.sundays, &history.months, &pools.sunday);
            pools.fair_sundays = adjust(
                &pools.fair_sundays,
                &pools.carry_sundays,
                &pools.sunday,
                &cap(&|d| weekday(d) == Weekday::Sun),
            );
            pools.carry_holidays = carry(&history.holidays, &history.months, &pools.holiday);
            pools.fair_holidays = adjust(
                &pools.fair_holidays,
                &pools.carry_holidays,
                &pools.holiday,
                &cap(&|d| is_holiday(d)),
            );
        }
        pools
    }
}

fn scale_columns(x: &mut [Vec<f64>], demand: &[f64]) {
    for (p, row) in x.iter_mut().enumerate() {
        let sum: f64 = row.iter().sum();
        if sum > 0.0 {
            let factor = demand[p] / sum;
            row.iter_mut().for_each(|value| *value *= factor);
        }
    }
}

fn scale_rows(x: &mut [Vec<f64>], row_target: &[f64], members: &[usize]) {
    for &e in members {
        let sum: f64 = x.iter().map(|row| row[e]).sum();
        if sum > 0.0 {
            let factor = row_target[e] / sum;
            x.iter_mut().for_each(|row| row[e] *= factor);
        }
    }
}

// ---------------------------------------------------------------------------
// Zähler und Fairnesskosten
// ---------------------------------------------------------------------------

/// Dienste eines Mitarbeiters im Planungsmonat (fixiert + Entwurf).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    /// Gesamtstunden inkl. Gutschrift und fixierter Dienste.
    pub total_h: f64,
    pub nights: u32,
    pub saturdays: u32,
    pub sundays: u32,
    /// Dienste an gesetzlichen Feiertagen (zusätzlich zu Samstag/Sonntag, nie
    /// als zusätzlicher Dienst gezählt).
    pub holidays: u32,
    /// Dienste je Position (nur Dienste mit Positionszuordnung).
    pub positions: Vec<u32>,
}

/// Rohkosten je Bereich (mittlere quadratische Abweichung in Diensten²).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DimensionCosts {
    pub hours: f64,
    pub nights: f64,
    pub saturdays: f64,
    pub sundays: f64,
    pub positions: f64,
    #[serde(default)]
    pub holidays: f64,
}

impl DimensionCosts {
    /// Wochenende = Mittel aus Samstag und Sonntag (nur vorhandene Gruppen).
    pub fn weekends(&self, pools: &Pools) -> f64 {
        let sat = pools.saturday.iter().any(|&m| m);
        let sun = pools.sunday.iter().any(|&m| m);
        match (sat, sun) {
            (true, true) => (self.saturdays + self.sundays) / 2.0,
            (true, false) => self.saturdays,
            (false, true) => self.sundays,
            (false, false) => 0.0,
        }
    }

    /// Gesamtkosten der Fairness (ohne Ergonomie).
    pub fn weighted(&self, pools: &Pools, weights: &ScoreWeights) -> f64 {
        weights.unit
            * (weights.hours * self.hours
                + weights.nights * self.nights
                + weights.weekends * self.weekends(pools)
                + weights.positions * self.positions
                + weights.holidays * self.holidays)
    }
}

/// Mittlere quadratische Abweichung der Gruppenmitglieder vom fairen Anteil.
fn group_cost(member: &[bool], count: &dyn Fn(usize) -> f64, fair: &[f64]) -> f64 {
    let (mut sum, mut n) = (0.0, 0usize);
    for (e, &is_member) in member.iter().enumerate() {
        if is_member {
            let deviation = count(e) - fair[e];
            sum += deviation * deviation;
            n += 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

/// Rohkosten aller Bereiche für den aktuellen Plan.
pub fn dimension_costs(pools: &Pools, counts: &[Counts]) -> DimensionCosts {
    // Stunden: Abweichung vom Teammittel in Diensten (8 h).
    let hours: Vec<f64> = (0..pools.employees)
        .filter(|&e| pools.hours[e])
        .map(|e| counts[e].total_h)
        .collect();
    let hours_cost = if hours.is_empty() {
        0.0
    } else {
        let mean = hours.iter().sum::<f64>() / hours.len() as f64;
        hours
            .iter()
            .map(|h| ((h - mean) / HOURS_PER_DUTY).powi(2))
            .sum::<f64>()
            / hours.len() as f64
    };

    // Positionen: alle Abweichungen (Mitarbeiter × Position) gehen mit gleichem
    // Gewicht in das Mittel ein.
    let (mut sum, mut members) = (0.0, 0usize);
    for p in 0..pools.positions {
        for &e in &pools.position_pool[p] {
            let deviation = counts[e].positions[p] as f64 - pools.fair_position[p][e];
            sum += deviation * deviation;
            members += 1;
        }
    }
    DimensionCosts {
        hours: hours_cost,
        nights: group_cost(
            &pools.night,
            &|e| counts[e].nights as f64,
            &pools.fair_nights,
        ),
        saturdays: group_cost(
            &pools.saturday,
            &|e| counts[e].saturdays as f64,
            &pools.fair_saturdays,
        ),
        sundays: group_cost(
            &pools.sunday,
            &|e| counts[e].sundays as f64,
            &pools.fair_sundays,
        ),
        positions: if members == 0 {
            0.0
        } else {
            sum / members as f64
        },
        holidays: group_cost(
            &pools.holiday,
            &|e| counts[e].holidays as f64,
            &pools.fair_holidays,
        ),
    }
}

// ---------------------------------------------------------------------------
// Ergonomische Dienstfolgen
// ---------------------------------------------------------------------------

pub const W_SHIFT_CHANGE: f64 = 10.0;
/// Direkter Wechsel zwischen Nacht- und Nicht-Nachtdienst (z. B. Nacht → Früh).
pub const W_NIGHT_DAY_CHANGE: f64 = 40.0;
pub const W_POSITION_CHANGE: f64 = 6.0;
pub const W_BACKWARD_ROTATION: f64 = 30.0;
pub const W_SINGLE_NIGHT: f64 = 120.0;
pub const W_THIRD_NIGHT: f64 = 150.0;
pub const W_ISOLATED_WORK: f64 = 25.0;
pub const W_ISOLATED_FREE: f64 = 15.0;
pub const W_SIXTH_DAY: f64 = 60.0;
pub const W_SPLIT_WEEKEND: f64 = 40.0;

/// Arbeitsdienst eines Tages für die Folgenbewertung. `shift`/`position` sind
/// Indizes in der Liste des Aufrufers (gleiche Indizes = gleiche Schicht).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duty {
    pub shift: Option<usize>,
    pub position: Option<usize>,
    pub start_min: i64,
    pub night: bool,
}

/// Anzahl ungünstiger Ereignisse in der Dienstfolge eines Mitarbeiters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceEvents {
    pub shift_changes: u32,
    pub night_day_changes: u32,
    pub position_changes: u32,
    pub backward_rotations: u32,
    pub single_nights: u32,
    pub third_nights: u32,
    pub isolated_work: u32,
    pub isolated_free: u32,
    pub sixth_days: u32,
    pub split_weekends: u32,
}

impl SequenceEvents {
    pub fn cost(&self) -> f64 {
        self.shift_changes as f64 * W_SHIFT_CHANGE
            + self.night_day_changes as f64 * W_NIGHT_DAY_CHANGE
            + self.position_changes as f64 * W_POSITION_CHANGE
            + self.backward_rotations as f64 * W_BACKWARD_ROTATION
            + self.single_nights as f64 * W_SINGLE_NIGHT
            + self.third_nights as f64 * W_THIRD_NIGHT
            + self.isolated_work as f64 * W_ISOLATED_WORK
            + self.isolated_free as f64 * W_ISOLATED_FREE
            + self.sixth_days as f64 * W_SIXTH_DAY
            + self.split_weekends as f64 * W_SPLIT_WEEKEND
    }

    pub fn add(&mut self, other: &SequenceEvents) {
        self.shift_changes += other.shift_changes;
        self.night_day_changes += other.night_day_changes;
        self.position_changes += other.position_changes;
        self.backward_rotations += other.backward_rotations;
        self.single_nights += other.single_nights;
        self.third_nights += other.third_nights;
        self.isolated_work += other.isolated_work;
        self.isolated_free += other.isolated_free;
        self.sixth_days += other.sixth_days;
        self.split_weekends += other.split_weekends;
    }
}

/// Art eines ergonomisch ungünstigen Ereignisses in der Dienstfolge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SequenceEventKind {
    ShiftChange,
    NightDayChange,
    PositionChange,
    BackwardRotation,
    SingleNight,
    ThirdNight,
    IsolatedWork,
    IsolatedFree,
    SixthDay,
    SplitWeekend,
}

impl SequenceEventKind {
    /// Ergonomische Auffälligkeit (stärker belastend). Alle anderen Ereignisse
    /// sind zulässige, aber weniger günstige Dienstfolgen. Beides sind weiche
    /// Ziele und niemals Regelverletzungen.
    pub fn is_notable(self) -> bool {
        matches!(
            self,
            SequenceEventKind::SingleNight
                | SequenceEventKind::ThirdNight
                | SequenceEventKind::SixthDay
                | SequenceEventKind::NightDayChange
        )
    }
}

/// Ein Ereignis an einem Tag des Ladefensters (bei Übergängen der erste Tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceEvent {
    pub kind: SequenceEventKind,
    /// Fensterindex des Tages.
    pub index: usize,
}

impl SequenceEvents {
    /// Zähler aus einer Ereignisliste.
    pub fn from_list(list: &[SequenceEvent]) -> SequenceEvents {
        let mut events = SequenceEvents::default();
        for event in list {
            let counter = match event.kind {
                SequenceEventKind::ShiftChange => &mut events.shift_changes,
                SequenceEventKind::NightDayChange => &mut events.night_day_changes,
                SequenceEventKind::PositionChange => &mut events.position_changes,
                SequenceEventKind::BackwardRotation => &mut events.backward_rotations,
                SequenceEventKind::SingleNight => &mut events.single_nights,
                SequenceEventKind::ThirdNight => &mut events.third_nights,
                SequenceEventKind::IsolatedWork => &mut events.isolated_work,
                SequenceEventKind::IsolatedFree => &mut events.isolated_free,
                SequenceEventKind::SixthDay => &mut events.sixth_days,
                SequenceEventKind::SplitWeekend => &mut events.split_weekends,
            };
            *counter += 1;
        }
        events
    }
}

/// Ereignisse der Dienstfolge über das Ladefenster, jeweils mit Tag. `duties`,
/// `absent` und `dates` haben die Länge des Fensters; bewertet werden Tage des
/// Monats und der Übergang vom Vortag des Monats (bestehende Dienstfolge aus
/// dem Vormonat). Einzige Quelle für Bewertung und Bericht.
pub fn sequence_event_list(
    duties: &[Option<Duty>],
    absent: &[bool],
    dates: &[NaiveDate],
    month: Range<usize>,
) -> Vec<SequenceEvent> {
    let window = duties.len() as isize;
    let work = |i: isize| i >= 0 && i < window && duties[i as usize].is_some();
    let night = |i: isize| {
        i >= 0 && i < window && duties[i as usize].as_ref().is_some_and(|duty| duty.night)
    };
    let mut list = Vec::new();
    let mut push = |kind: SequenceEventKind, index: usize| list.push(SequenceEvent { kind, index });

    // Übergänge zwischen aufeinanderfolgenden Diensten, einschließlich des
    // Übergangs vom letzten Tag vor dem Monat in den Monat.
    let first = month.start.saturating_sub(1);
    for i in first..month.end {
        let (Some(a), Some(Some(b))) = (duties[i].as_ref(), duties.get(i + 1)) else {
            continue;
        };
        if a.shift != b.shift {
            if a.night != b.night {
                push(SequenceEventKind::NightDayChange, i);
            } else {
                push(SequenceEventKind::ShiftChange, i);
            }
        } else if a.position != b.position {
            push(SequenceEventKind::PositionChange, i);
        }
        if !a.night && !b.night && b.start_min < a.start_min {
            push(SequenceEventKind::BackwardRotation, i);
        }
    }

    for i in month {
        let ii = i as isize;
        if duties[i].is_some() {
            let is_night = night(ii);
            if is_night && !night(ii - 1) && !night(ii + 1) {
                push(SequenceEventKind::SingleNight, i);
            }
            if is_night && night(ii - 1) && night(ii - 2) {
                push(SequenceEventKind::ThirdNight, i);
            }
            if !work(ii - 1) && !work(ii + 1) {
                push(SequenceEventKind::IsolatedWork, i);
            }
            let mut run = 1;
            while run < 7 && work(ii - run as isize) {
                run += 1;
            }
            if run == 6 {
                push(SequenceEventKind::SixthDay, i);
            }
        } else if !absent[i] && work(ii - 1) && work(ii + 1) {
            push(SequenceEventKind::IsolatedFree, i);
        }
        if dates[i].weekday() == Weekday::Sat && work(ii) != work(ii + 1) {
            push(SequenceEventKind::SplitWeekend, i);
        }
    }
    list
}

/// Zähler der Ereignisse (für die Bewertung im Generator).
pub fn sequence_events(
    duties: &[Option<Duty>],
    absent: &[bool],
    dates: &[NaiveDate],
    month: Range<usize>,
) -> SequenceEvents {
    SequenceEvents::from_list(&sequence_event_list(duties, absent, dates, month))
}
