//! Automatischer Dienstplan-Generator.
//!
//! Aufbau (siehe `docs/generator-spezifikation.md`):
//! - [`model`]       Datentypen, Schichtdefinitionen, Profile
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
//! - [`commands`]    Tauri-Kommandos
//!
//! Die Planungsmodule (`model` bis `validate`) enthalten keine Tauri- oder
//! SQLite-Abhängigkeiten und sind vollständig per `cargo test` prüfbar.

pub mod calendar;
// Phase 6: Katalog und Katalog-Repository werden ab Schritt 3 (Verwaltung,
// Tauri-Kommandos) bzw. Schritt 5/6 (Validierung, Generator) verwendet.
#[allow(dead_code)]
pub mod catalog;
#[allow(dead_code)]
pub mod catalog_repository;
pub mod commands;
pub mod feasibility;
pub mod generator;
pub mod model;
pub mod repository;
pub mod rules;
pub mod scoring;
pub mod targets;
pub mod validate;

#[cfg(test)]
mod repository_tests;
#[cfg(test)]
mod catalog_repository_tests;
#[cfg(test)]
mod tests;

/// Version der Planungslogik; wird in Entwürfen gespeichert.
pub const GENERATOR_VERSION: &str = "1.0.0";

/// Phase 6: Während der Umstellung auf die positionsbasierte Planung ist die
/// automatische Generierung gesperrt, damit keine neuen Entwürfe im alten
/// Planungsmodell entstehen. Wird mit dem positionsbasierten Generator
/// (Schritt 6) aufgehoben.
pub const GENERATION_LOCKED_FOR_MODEL_SWITCH: bool = true;

pub const GENERATION_LOCKED_MESSAGE: &str = "Die automatische Generierung ist vorübergehend gesperrt: \
     Das Planungsmodell wird auf positionsbasierte Planung umgestellt. Bestehende Entwürfe und der \
     Dienstplan bleiben unverändert.";

/// Prüft vor jeder Generierung, ob sie zulässig ist.
pub fn ensure_generation_allowed() -> Result<(), String> {
    if GENERATION_LOCKED_FOR_MODEL_SWITCH {
        Err(GENERATION_LOCKED_MESSAGE.to_string())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod lock_tests {
    #[test]
    fn generation_is_locked_during_model_switch() {
        let result = super::ensure_generation_allowed();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("positionsbasierte Planung"));
    }
}
