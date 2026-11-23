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
//!
//! Die Module enthalten keine Tauri- oder SQLite-Abhängigkeiten und sind
//! vollständig per `cargo test` prüfbar.

// Die Tauri-Kommandos binden das Modul erst in Schritt 4 an.
#![allow(dead_code)]

pub mod calendar;
pub mod feasibility;
pub mod generator;
pub mod model;
pub mod rules;
pub mod scoring;
pub mod targets;
pub mod validate;

#[cfg(test)]
mod tests;

/// Version der Planungslogik; wird in Entwürfen gespeichert.
pub const GENERATOR_VERSION: &str = "1.0.0";
