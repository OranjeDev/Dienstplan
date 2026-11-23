//! Automatischer Dienstplan-Generator.
//!
//! Aufbau (siehe `docs/generator-spezifikation.md`):
//! - [`model`]       Datentypen, Schichtdefinitionen, Profile
//! - [`calendar`]    Monats- und Ladefenster, Werktage, ISO-Wochen, Minutenachse
//! - [`targets`]     Monatssoll, Gutschrift, Restsoll, Obergrenze
//! - [`rules`]       harte Regeln für die Generierung (inkrementell)
//! - [`scoring`]     Bewertungsfunktion (weiche Ziele)
//! - [`feasibility`] Machbarkeitsprüfung vor der Generierung
//! - [`generator`]   Konstruktion + lokale Suche
//! - [`validate`]    unabhängige Validierung (eigene Regelprüfung)
//! - [`repository`]  SQLite: Planungsdaten, Fingerprint, Entwürfe, Übernahme
//! - [`commands`]    Tauri-Kommandos
//!
//! Die Planungsmodule (`model` bis `validate`) enthalten keine Tauri- oder
//! SQLite-Abhängigkeiten und sind vollständig per `cargo test` prüfbar.

pub mod calendar;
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
mod tests;

/// Version der Planungslogik; wird in Entwürfen gespeichert.
pub const GENERATOR_VERSION: &str = "1.0.0";
