//! Monatsübergreifende Fairness für Sonntags- und Feiertagsdienste (Modell 2).
//!
//! Die Verteilung beginnt beim Monatswechsel nicht bei null: Aus den
//! **übernommenen** Diensten der Vormonate (Tabelle `shifts`, Rückblick laut
//! Einstellung) wird je Mitarbeiter ermittelt, wie viele Sonntags- und
//! Feiertagsdienste er bereits geleistet hat – getrennt gezählt. Ein Dienst an
//! einem Feiertag, der auf einen Sonntag fällt, zählt in **beiden** Kategorien.
//! Sonntag heißt wie überall in Modell 2: Kalendersonntag oder wirksamer
//! Bank-/Versicherungsfeiertag. Feiertage stammen aus dem Feiertagskalender des
//! eingestellten Bundeslands – ohne Bundesland gibt es keine Feiertage.
//!
//! **Ausgleich:** Für die Vergleichsgruppe des aktuellen Monats wird die
//! durchschnittliche Zahl je Monat mit Diensten bestimmt (Teamrate). Erwartet
//! hätte jeder `Teamrate × eigene Monate mit Diensten`; die Differenz zum
//! tatsächlich Geleisteten (Rückstand positiv, Vorsprung negativ) verschiebt
//! den fairen Anteil des aktuellen Monats. Die Summe der fairen Anteile bleibt
//! gleich (es entsteht kein zusätzlicher Bedarf), kein Anteil wird negativ oder
//! größer als die Zahl der Tage, an denen der Mitarbeiter verfügbar ist.
//! Neue Mitarbeiter (ohne Monate mit Diensten) haben weder Rückstand noch
//! Vorsprung.

use super::position_balance::PoolHistory;
use chrono::{Datelike, Months, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Geleistete Sonntags- und Feiertagsdienste eines Mitarbeiters im Rückblick.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeHistory {
    pub employee_id: String,
    pub sundays: u32,
    pub holidays: u32,
    /// Monate des Rückblicks mit mindestens einem Arbeitsdienst.
    pub months_worked: u32,
}

/// Historie für die monatsübergreifende Verteilung.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FairnessHistory {
    /// Eingestellter Rückblick in Monaten (0 = ausgeschaltet).
    pub months: u32,
    /// Zeitraum des Rückblicks (einschließlich); `None` bei 0 Monaten.
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// Erster Tag im Rückblick mit einem übernommenen Arbeitsdienst.
    pub first_data: Option<NaiveDate>,
    /// Bundesland festgelegt (sonst gibt es keine Feiertage).
    pub holiday_state: bool,
    pub employees: Vec<EmployeeHistory>,
}

impl FairnessHistory {
    pub fn of(&self, employee_id: &str) -> Option<&EmployeeHistory> {
        self.employees
            .iter()
            .find(|entry| entry.employee_id == employee_id)
    }

    /// Zähler nach Mitarbeiterindex für die Gruppenbildung; `None` ohne Rückblick.
    pub fn pool_history<'a>(
        &self,
        employee_ids: impl Iterator<Item = &'a str>,
    ) -> Option<PoolHistory> {
        self.from?;
        let mut pool = PoolHistory::default();
        for id in employee_ids {
            let entry = self.of(id);
            pool.sundays.push(entry.map_or(0.0, |h| h.sundays as f64));
            pool.holidays.push(entry.map_or(0.0, |h| h.holidays as f64));
            pool.months
                .push(entry.map_or(0.0, |h| h.months_worked as f64));
        }
        Some(pool)
    }

    /// Hinweise, welche Historie oder Einstellung für eine faire Verteilung fehlt.
    pub fn notes(&self, month_has_holiday: bool) -> Vec<String> {
        let mut notes = Vec::new();
        if !self.holiday_state {
            notes.push(
                "Kein Bundesland festgelegt (Urlaubsplanung → Feiertage): Feiertage werden nicht erkannt, Feiertagsdienste weder gezählt noch fair verteilt."
                    .to_string(),
            );
        }
        let (Some(from), Some(to)) = (self.from, self.to) else {
            notes.push(
                "Rückblick ausgeschaltet (Einstellungen): Sonntags- und Feiertagsdienste werden nur innerhalb des Monats verteilt."
                    .to_string(),
            );
            return notes;
        };
        let period = format!("{}–{}", from.format("%m/%Y"), to.format("%m/%Y"));
        match self.first_data {
            None => notes.push(format!(
                "Für den Rückblick {period} liegen keine übernommenen Dienste vor: Die Sonntags- und Feiertagsverteilung beginnt in diesem Monat bei null."
            )),
            Some(first) if first.with_day(1) > Some(from) => notes.push(format!(
                "Übernommene Dienste gibt es erst ab {}; der Rückblick ({} Monate, {period}) ist nur teilweise mit Daten belegt.",
                first.format("%m/%Y"),
                self.months
            )),
            Some(_) => {}
        }
        if self.holiday_state && !month_has_holiday {
            notes.push(
                "In diesem Monat gibt es keinen gesetzlichen Feiertag; ein Feiertagsrückstand wird in einem späteren Monat ausgeglichen."
                    .to_string(),
            );
        }
        notes
    }
}

/// Zeitraum des Rückblicks: die `months` Kalendermonate vor dem Planungsmonat.
pub fn lookback(year: i32, month: u32, months: u32) -> Option<(NaiveDate, NaiveDate)> {
    if months == 0 {
        return None;
    }
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    let from = first.checked_sub_months(Months::new(months))?;
    Some((from, first.pred_opt()?))
}

/// Zählt Sonntags- und Feiertagsdienste aus Arbeitsdiensten (Mitarbeiter, Datum).
/// `bank_holidays` gelten als Sonntag, `holidays` sind gesetzliche Feiertage.
pub fn count_history(
    work: &[(String, NaiveDate)],
    holidays: &[NaiveDate],
    bank_holidays: &[NaiveDate],
) -> Vec<EmployeeHistory> {
    let holidays: BTreeSet<&NaiveDate> = holidays.iter().collect();
    let bank: BTreeSet<&NaiveDate> = bank_holidays.iter().collect();
    // Je Mitarbeiter: Zähler und Monate mit Arbeitsdienst.
    type Entry = (EmployeeHistory, BTreeSet<(i32, u32)>);
    let mut result: BTreeMap<&str, Entry> = BTreeMap::new();
    for (employee_id, date) in work {
        let (entry, months) = result.entry(employee_id.as_str()).or_insert_with(|| {
            (
                EmployeeHistory {
                    employee_id: employee_id.clone(),
                    ..EmployeeHistory::default()
                },
                BTreeSet::new(),
            )
        });
        months.insert((date.year(), date.month()));
        if date.weekday() == Weekday::Sun || bank.contains(date) {
            entry.sundays += 1;
        }
        if holidays.contains(date) {
            entry.holidays += 1;
        }
    }
    result
        .into_values()
        .map(|(mut entry, months)| {
            entry.months_worked = months.len() as u32;
            entry
        })
        .collect()
}

/// Rückstand (positiv) bzw. Vorsprung (negativ) je Mitarbeiter gegenüber der
/// Teamrate der Vergleichsgruppe; Nichtmitglieder 0.
pub fn carry(done: &[f64], months: &[f64], members: &[bool]) -> Vec<f64> {
    let (sum_done, sum_months) = (0..done.len())
        .filter(|&e| members[e])
        .fold((0.0, 0.0), |(d, m), e| (d + done[e], m + months[e]));
    if sum_months <= 0.0 {
        return vec![0.0; done.len()];
    }
    let rate = sum_done / sum_months;
    (0..done.len())
        .map(|e| {
            if members[e] {
                rate * months[e] - done[e]
            } else {
                0.0
            }
        })
        .collect()
}

/// Verschiebt die fairen Anteile um den Rückstand: `clamp(fair + carry + λ, 0, cap)`
/// mit λ so, dass die Summe über die Gruppe unverändert bleibt.
pub fn adjust(fair: &[f64], carry: &[f64], members: &[bool], cap: &[f64]) -> Vec<f64> {
    let list: Vec<usize> = (0..fair.len()).filter(|&e| members[e]).collect();
    if list.is_empty() || carry.iter().all(|c| c.abs() < 1e-12) {
        return fair.to_vec();
    }
    let target: f64 = list.iter().map(|&e| fair[e]).sum();
    let value = |e: usize, lambda: f64| (fair[e] + carry[e] + lambda).clamp(0.0, cap[e].max(0.0));
    let total = |lambda: f64| list.iter().map(|&e| value(e, lambda)).sum::<f64>();
    let span = list
        .iter()
        .map(|&e| fair[e].abs() + carry[e].abs() + cap[e].abs())
        .sum::<f64>()
        + 1.0;
    let (mut low, mut high) = (-span, span);
    for _ in 0..100 {
        let mid = (low + high) / 2.0;
        if total(mid) < target {
            low = mid;
        } else {
            high = mid;
        }
    }
    let lambda = (low + high) / 2.0;
    let mut result = fair.to_vec();
    for &e in &list {
        result[e] = value(e, lambda);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn lookback_covers_whole_previous_months() {
        assert_eq!(
            lookback(2027, 1, 12),
            Some((d(2026, 1, 1), d(2026, 12, 31)))
        );
        assert_eq!(lookback(2027, 3, 1), Some((d(2027, 2, 1), d(2027, 2, 28))));
        assert_eq!(lookback(2027, 3, 0), None);
    }

    #[test]
    fn sundays_and_holidays_are_counted_separately_and_a_holiday_on_sunday_counts_twice() {
        // 2026-12-27 Sonntag, 2026-12-25 Freitag (Feiertag), 2026-04-05 Ostersonntag.
        let work = vec![
            ("a".to_string(), d(2026, 12, 27)),
            ("a".to_string(), d(2026, 12, 25)),
            ("a".to_string(), d(2026, 4, 5)),
            ("b".to_string(), d(2026, 12, 24)), // Bankfeiertag → Sonntag
            ("b".to_string(), d(2026, 12, 23)),
        ];
        let history = count_history(&work, &[d(2026, 12, 25), d(2026, 4, 5)], &[d(2026, 12, 24)]);
        assert_eq!(
            history,
            vec![
                EmployeeHistory {
                    employee_id: "a".into(),
                    sundays: 2,
                    holidays: 2,
                    months_worked: 2
                },
                EmployeeHistory {
                    employee_id: "b".into(),
                    sundays: 1,
                    holidays: 0,
                    months_worked: 1
                },
            ]
        );
    }

    #[test]
    fn carry_compares_with_the_team_rate_per_month_worked() {
        // a: 6 in 3 Monaten, b: 0 in 3 Monaten, c: neu (0 Monate), d: kein Mitglied.
        let carry = carry(
            &[6.0, 0.0, 0.0, 9.0],
            &[3.0, 3.0, 0.0, 3.0],
            &[true, true, true, false],
        );
        assert_eq!(carry, vec![-3.0, 3.0, 0.0, 0.0]);
    }

    #[test]
    fn adjusted_shares_keep_the_total_and_respect_the_limits() {
        let fair = vec![2.0, 2.0, 2.0];
        let adjusted = adjust(&fair, &[-3.0, 3.0, 0.0], &[true; 3], &[4.0, 4.0, 4.0]);
        assert!((adjusted.iter().sum::<f64>() - 6.0).abs() < 1e-6);
        assert!(adjusted[0] < 1e-6, "Vorsprung → kein weiterer Sonntag");
        assert!(adjusted[1] <= 4.0 + 1e-9 && adjusted[1] > adjusted[2]);
        // Ohne Rückstand bleibt alles unverändert.
        assert_eq!(adjust(&fair, &[0.0; 3], &[true; 3], &[4.0; 3]), fair);
    }

    #[test]
    fn notes_name_missing_history_and_settings() {
        let none = FairnessHistory {
            months: 12,
            from: Some(d(2026, 1, 1)),
            to: Some(d(2026, 12, 31)),
            ..FairnessHistory::default()
        };
        let notes = none.notes(true).join(" ");
        assert!(notes.contains("Kein Bundesland"));
        assert!(notes.contains("keine übernommenen Dienste"));
        let partial = FairnessHistory {
            first_data: Some(d(2026, 12, 3)),
            holiday_state: true,
            ..none.clone()
        };
        assert!(partial.notes(true).join(" ").contains("erst ab 12/2026"));
        let off = FairnessHistory {
            holiday_state: true,
            ..FairnessHistory::default()
        };
        assert!(off.notes(true).join(" ").contains("ausgeschaltet"));
    }
}
