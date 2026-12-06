//! Übersicht der Einstellungsseite ohne Datenbank- oder Tauri-Bezug.
//! Laden: [`crate::scheduler::settings_repository`].

use super::catalog::{PlanningCatalog, PositionPermission, Workdays};
use super::model::PlanEmployee;
use super::planning_settings::{PlanningSettings, MAX_STAFFING};
use chrono::Weekday;
use serde::{Deserialize, Serialize};

/// Unter dieser Zahl berechtigter, automatisch planbarer Mitarbeiter je
/// Personenbedarf eines Tages zeigt die Einstellungsseite einen Hinweis.
/// Reine Anzeige – ändert keine Regel und keine Berechtigung.
pub const FEW_ELIGIBLE_PER_SLOT: u32 = 2;

/// An welchen Tagestypen die Schicht einer Position laut Katalog arbeitet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunsOn {
    /// Mindestens ein Tag Mo–Fr.
    pub weekday: bool,
    pub saturday: bool,
    pub sunday: bool,
}

impl RunsOn {
    fn of(workdays: Workdays) -> RunsOn {
        RunsOn {
            weekday: [
                Weekday::Mon,
                Weekday::Tue,
                Weekday::Wed,
                Weekday::Thu,
                Weekday::Fri,
            ]
            .into_iter()
            .any(|day| workdays.contains(day)),
            saturday: workdays.contains(Weekday::Sat),
            sunday: workdays.contains(Weekday::Sun),
        }
    }
}

/// Zeile der Einstellungsseite je Position.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionSettingsRow {
    pub position_id: String,
    pub code: String,
    pub name: String,
    pub shift_name: String,
    pub workdays_label: String,
    pub runs_on: RunsOn,
    /// Planbar = Position und Schicht aktiv.
    pub plannable: bool,
    /// Bedarf aus dem Katalog (Standard für alle Tagestypen).
    pub catalog_demand: u32,
    /// Aktive Mitarbeiter mit Einsatzberechtigung.
    pub eligible_active: u32,
    /// Davon automatisch planbar (nicht ausgeschlossen).
    pub eligible_plannable: u32,
    /// Höchster Tagesbedarf nach Einstellungen (an Arbeitstagen der Schicht).
    pub max_daily_demand: u32,
    /// Verständlicher Hinweis bei wenigen berechtigten Mitarbeitern.
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningSettingsOverview {
    pub settings: PlanningSettings,
    pub defaults: PlanningSettings,
    pub is_default: bool,
    pub hash: String,
    pub positions: Vec<PositionSettingsRow>,
    /// Ist ein Bundesland für gesetzliche Feiertage festgelegt?
    pub holidays_configured: bool,
    pub max_staffing: u32,
}

/// Hinweistext für eine Position (nur Anzeige).
pub fn eligibility_hint(
    eligible_active: u32,
    eligible_plannable: u32,
    demand: u32,
) -> Option<String> {
    if demand == 0 {
        return None;
    }
    if eligible_plannable == 0 {
        return Some(if eligible_active == 0 {
            "Kein aktiver Mitarbeiter ist für diese Position berechtigt. Die Plätze bleiben offen, bis unter „Positionsfreigaben“ Berechtigungen vergeben werden.".into()
        } else {
            "Kein berechtigter Mitarbeiter ist automatisch planbar (ausgeschlossen). Der Generator kann diese Plätze nicht besetzen.".into()
        });
    }
    if eligible_plannable < demand {
        return Some(format!(
            "Nur {eligible_plannable} berechtigte planbare Mitarbeiter bei einem Tagesbedarf von {demand}. Diese Besetzung ist nicht erreichbar; Plätze bleiben offen. Die Einstellung umgeht keine fehlenden Berechtigungen."
        ));
    }
    if eligible_plannable < demand * FEW_ELIGIBLE_PER_SLOT {
        return Some(format!(
            "Nur {eligible_plannable} berechtigte planbare Mitarbeiter bei einem Tagesbedarf von {demand}. Wegen Ruhezeiten, Wochenregeln, Urlaub und Wünschen können Plätze offen bleiben."
        ));
    }
    None
}

/// Baut die Übersicht der Einstellungsseite aus den geladenen Daten.
pub(crate) fn build_overview(
    settings: PlanningSettings,
    catalog: &PlanningCatalog,
    permissions: &[PositionPermission],
    employees: &[PlanEmployee],
    holidays_configured: bool,
) -> PlanningSettingsOverview {
    let positions = catalog
        .ordered_positions()
        .into_iter()
        .map(|position| {
            let shift = catalog.shift_of(position);
            let runs_on = shift.map_or(
                RunsOn {
                    weekday: false,
                    saturday: false,
                    sunday: false,
                },
                |shift| RunsOn::of(shift.workdays),
            );
            let permitted = |employee_id: &str| {
                permissions.iter().any(|permission| {
                    permission.allowed
                        && permission.position_id == position.id
                        && permission.employee_id == employee_id
                })
            };
            let eligible: Vec<_> = employees
                .iter()
                .filter(|employee| employee.active && permitted(&employee.id))
                .collect();
            let eligible_plannable = eligible
                .iter()
                .filter(|employee| employee.is_plannable())
                .count() as u32;
            let staffing = settings.staffing_of(&position.id);
            let value = |own: Option<u32>| own.unwrap_or(position.demand);
            let mut daily = Vec::new();
            if runs_on.weekday {
                daily.push(value(staffing.and_then(|s| s.weekday)));
            }
            if runs_on.saturday {
                daily.push(value(staffing.and_then(|s| s.saturday)));
            }
            if runs_on.sunday {
                daily.push(value(staffing.and_then(|s| s.sunday)));
            }
            if holidays_configured && (runs_on.weekday || runs_on.saturday || runs_on.sunday) {
                if let Some(holiday) = staffing.and_then(|s| s.holiday) {
                    daily.push(holiday);
                }
            }
            let plannable = catalog.is_plannable(position);
            let max_daily_demand = if plannable {
                daily.into_iter().max().unwrap_or(0)
            } else {
                0
            };
            PositionSettingsRow {
                position_id: position.id.clone(),
                code: position.code.clone(),
                name: position.name.clone(),
                shift_name: shift.map(|s| s.name.clone()).unwrap_or_default(),
                workdays_label: shift.map(|s| s.workdays.label()).unwrap_or_default(),
                runs_on,
                plannable,
                catalog_demand: position.demand,
                eligible_active: eligible.len() as u32,
                eligible_plannable,
                max_daily_demand,
                hint: eligibility_hint(eligible.len() as u32, eligible_plannable, max_daily_demand),
            }
        })
        .collect();

    PlanningSettingsOverview {
        is_default: settings.is_default(),
        hash: settings.hash(),
        settings,
        defaults: PlanningSettings::default(),
        positions,
        holidays_configured,
        max_staffing: MAX_STAFFING,
    }
}
