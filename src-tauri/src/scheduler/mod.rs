//! Automatischer Dienstplan-Generator.
//!
//! Aufbau (siehe `docs/generator-spezifikation.md`):
//! - [`model`]       Datentypen, Schichtdefinitionen
//! - [`catalog`]     Schichten, Positionen, Berechtigungen (Phase 6, datenbankgestützt)
//! - [`calendar`]    Monats- und Ladefenster, Werktage, ISO-Wochen, Minutenachse
//! - [`targets`]     Monatssoll, Gutschrift, Restsoll, Obergrenze
//! - [`rules`]       harte Regeln für die Generierung (inkrementell)
//! - [`scoring`]     Bewertungsfunktion (weiche Ziele)
//! - [`feasibility`] Machbarkeitsprüfung vor der Generierung
//! - [`generator`]   Konstruktion + lokale Suche
//! - [`validate`]    unabhängige Validierung (eigene Regelprüfung)
//! - [`repository`]  SQLite: Planungsdaten, Fingerprint, Entwürfe, Übernahme
//! - [`catalog_repository`] SQLite: Schichten, Positionen, Einsatzberechtigungen
//! - [`commands`]    Tauri-Kommandos (Generator)
//! - [`catalog_commands`] Tauri-Kommandos (Schicht- und Positionsverwaltung)
//! - [`permission_commands`] Tauri-Kommandos (Einsatzberechtigungen, Matrix)
//! - [`bank_holiday_rules`] Regeln der Bank-/Versicherungsfeiertage (ohne Datenbank)
//! - [`bank_holidays`] / [`bank_holiday_commands`] SQLite und Tauri-Kommandos dazu
//! - [`draft_rules`] / [`release_rules`] / [`vacation_overview`] / [`settings_overview`]
//!   Regeln zu Entwurf, Freigabe, Urlaub und Einstellungsübersicht (ohne Datenbank)
//! - [`release_lock`] / [`employee_repository`] gemeinsame Basis des Datenzugriffs
//! - [`planning_settings`] Planungseinstellungen Modell 2 (Zielbereiche, Obergrenze, Besetzung)
//! - [`settings_repository`] / [`settings_commands`] SQLite und Tauri-Kommandos der Einstellungsseite
//!
//! Die Fachlogik ohne Tauri- und SQLite-Abhängigkeiten liegt in
//! `crate::domain`; hier stehen Datenzugriff und Tauri-Kommandos.

// Reine Fachlogik liegt in `crate::domain`. Die Weiterreichung hält die
// bisherigen Pfade `scheduler::…` gültig.
pub use crate::domain::{
    bank_holiday_rules, calendar, catalog, draft_rules, fairness_history, feasibility, generator,
    holidays, model, planning_settings, position_generator, position_validate, quality,
    release_rules, schedule_view, settings_overview, targets, vacation, vacation_overview,
    validate,
};
#[cfg(test)]
pub use crate::domain::{distribution, free_days, position_balance};

pub mod bank_holiday_commands;
pub mod bank_holidays;
pub mod catalog_commands;
#[allow(dead_code)]
pub mod catalog_repository;
pub mod commands;
pub mod employee_repository;
pub mod permission_commands;
pub mod release;
pub mod release_commands;
pub mod release_lock;
pub mod repository;
pub mod settings_commands;
pub mod settings_repository;
pub mod sickness;
pub mod vacation_commands;
pub mod vacation_repository;

/// Testhilfe: alle vorhandenen Mitarbeiter für alle Positionen freigeben.
#[cfg(test)]
pub(crate) fn grant_all_positions(connection: &rusqlite::Connection) {
    connection
        .execute(
            "INSERT OR REPLACE INTO employee_position_permissions (employee_id, position_id, allowed) \
             SELECT e.id, p.id, 1 FROM employees e CROSS JOIN positions p",
            [],
        )
        .unwrap();
}

#[cfg(test)]
mod balance_fixtures;
#[cfg(test)]
mod balance_repository_tests;
#[cfg(test)]
mod balance_tests;
#[cfg(test)]
mod bank_holiday_tests;
#[cfg(test)]
mod baseline_tests;
#[cfg(test)]
mod catalog_repository_tests;
#[cfg(test)]
mod checksum_v1_tests;
#[cfg(test)]
mod free_days_fairness_tests;
#[cfg(test)]
mod holiday_vacation_tests;
#[cfg(test)]
mod manual_assignment_tests;
#[cfg(test)]
mod matrix_refresh_tests;
#[cfg(test)]
mod monthly_target_tests;
#[cfg(test)]
mod permission_tests;
#[cfg(test)]
mod position_edit_tests;
#[cfg(test)]
mod position_generator_tests;
#[cfg(test)]
mod position_repository_tests;
#[cfg(test)]
mod position_validate_tests;
#[cfg(test)]
mod quality_tests;
#[cfg(test)]
mod release_tests;
#[cfg(test)]
mod repository_tests;
#[cfg(test)]
mod schedule_view_tests;
#[cfg(test)]
mod separation_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod sickness_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transitional_tests;
#[cfg(test)]
mod vacation_hardening_tests;
#[cfg(test)]
mod vacation_planning_tests;

/// Version der Planungslogik; wird in Entwürfen gespeichert.
pub const GENERATOR_VERSION: &str = "1.0.0";

/// Version des positionsbasierten Generators (Planungsmodell 2).
pub const POSITION_GENERATOR_VERSION: &str = "2.2.0";

/// Phase 6: Die Generierung im **alten** Planungsmodell (Entwürfe mit
/// `planning_model = 1`) ist dauerhaft gesperrt. Für die Zeit bis zur
/// positionsbasierten Planung ist die Generierung im **Übergangsmodell**
/// (Schichttypen Früh/Tag/Spät/Nacht nach Schema v2, `planning_model = 3`)
/// freigegeben (Entscheidungen T1–T5).
pub const TRANSITIONAL_GENERATION_ENABLED: bool = true;

pub const GENERATION_LOCKED_MESSAGE: &str = "Die automatische Generierung ist vorübergehend gesperrt:      Das Planungsmodell wird auf positionsbasierte Planung umgestellt. Bestehende Entwürfe und der      Dienstplan bleiben unverändert.";

/// Prüft vor jeder Generierung, ob sie zulässig ist. Der Generator erzeugt
/// derzeit ausschließlich Entwürfe im Übergangsmodell
/// ([`repository::GENERATED_PLANNING_MODEL`]); das alte Modell 1 kann nicht
/// mehr entstehen, Modell 2 bleibt der positionsbasierten Planung vorbehalten.
pub fn ensure_generation_allowed() -> Result<(), String> {
    if TRANSITIONAL_GENERATION_ENABLED
        && repository::GENERATED_PLANNING_MODEL == repository::PLANNING_MODEL_TRANSITIONAL
    {
        Ok(())
    } else {
        Err(GENERATION_LOCKED_MESSAGE.to_string())
    }
}

#[cfg(test)]
mod lock_tests {
    use super::catalog::{PLANNING_MODEL_LEGACY, PLANNING_MODEL_POSITIONS};
    use super::repository::{
        is_editable_planning_model, GENERATED_PLANNING_MODEL, PLANNING_MODEL_TRANSITIONAL,
    };

    #[test]
    fn transitional_generation_is_allowed_and_only_produces_model_3() {
        assert!(super::ensure_generation_allowed().is_ok());
        assert_eq!(GENERATED_PLANNING_MODEL, PLANNING_MODEL_TRANSITIONAL);
        assert_eq!(PLANNING_MODEL_TRANSITIONAL, 3);
        // Modell 2 bleibt reserviert, Modell 1 bleibt gesperrt.
        assert_ne!(GENERATED_PLANNING_MODEL, PLANNING_MODEL_POSITIONS);
        assert_ne!(GENERATED_PLANNING_MODEL, PLANNING_MODEL_LEGACY);
        assert!(!is_editable_planning_model(PLANNING_MODEL_LEGACY));
        assert!(is_editable_planning_model(PLANNING_MODEL_TRANSITIONAL));
        assert!(is_editable_planning_model(PLANNING_MODEL_POSITIONS));
        assert!(!is_editable_planning_model(0) && !is_editable_planning_model(4));
    }
}
