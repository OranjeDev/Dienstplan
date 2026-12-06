//! Fachlogik: Planung, Prüfung, Fairness, Urlaubs- und Feiertagsrechnung.
//!
//! Kein SQL, kein Tauri, kein Dateizugriff und keine Verweise auf `scheduler`
//! oder `database`. Der Datenzugriff lädt und speichert, dieser Bereich
//! rechnet mit den übergebenen Daten. `domain_tests` prüft diese Grenze.
//!
//! Aufbau (siehe `docs/generator-spezifikation.md`):
//! - [`model`]       Datentypen, Schichtdefinitionen
//! - [`catalog`]     Schichten, Positionen, Berechtigungen
//! - [`calendar`]    Monats- und Ladefenster, Werktage, ISO-Wochen, Minutenachse
//! - [`targets`]     Monatssoll, Gutschrift, Restsoll, Obergrenze
//! - [`rules`]       harte Regeln für die Generierung (inkrementell)
//! - [`scoring`]     Bewertungsfunktion (weiche Ziele)
//! - [`feasibility`] Machbarkeitsprüfung vor der Generierung
//! - [`generator`]   Konstruktion + lokale Suche
//! - [`checksum_v1`] eingefrorene Prüfsumme v1 (nicht ändern)
//! - [`validate`]    unabhängige Validierung (eigene Regelprüfung)
//! - [`draft_rules`] / [`release_rules`] / [`vacation_overview`] / [`settings_overview`]
//!   Regeln zu Entwurf, Freigabe, Urlaub und Einstellungsübersicht
//!
//! Eine eigene Bibliothek wird daraus erst in Phase 3.

pub mod bank_holiday_rules;
pub mod calendar;
// Phase 6: Teile des Katalogs (Bedarf je Tag, Berechtigungen) werden erst ab
// Schritt 4–6 (Berechtigungen, Validierung, Generator) verwendet.
#[allow(dead_code)]
pub mod catalog;
pub mod checksum_v1;
pub mod distribution;
pub mod draft_rules;
pub mod fairness_history;
pub mod feasibility;
pub mod free_days;
pub mod generator;
pub mod holidays;
pub mod model;
pub mod planning_settings;
pub mod position_balance;
pub mod position_generator;
pub mod position_validate;
pub mod quality;
pub mod release_rules;
pub mod rules;
pub mod schedule_view;
pub mod scoring;
pub mod sequence_rules;
pub mod settings_overview;
pub mod targets;
pub mod vacation;
pub mod vacation_overview;
pub mod validate;
