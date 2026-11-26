//! Anmeldung per Mitarbeiter-Ausweis, Sitzung und Berechtigungen.
//!
//! - `access`: Rollen, Berechtigungen, Zuordnung **aller** Commands
//! - `auth`: Sitzung und Ausweis-Anmeldung
//! - `card`: Prüfung der Kartenkennung
//! - `test_mode`: abgesicherter Testmodus (nur Entwicklung)
//! - `users`: Konten und Sicherheitsprotokoll in der Datenbank
//! - `commands`: Tauri-Commands
//!
//! Ruhend seit der Umstellung auf den Ausweis (nicht mehr verwendet, aber nicht
//! stillschweigend entfernt, siehe `docs/security-architecture.md`):
//! `crypto`, `keystore`, `recovery_key`.

pub mod access;
pub mod auth;
pub mod card;
pub mod card_key;
pub mod cards;
pub mod commands;
#[allow(dead_code)]
pub mod crypto;
pub mod dpapi;
pub mod enrollment;
#[allow(dead_code)]
pub mod keystore;
#[allow(dead_code)]
pub mod recovery_key;
pub mod startup;
pub mod test_mode;
#[allow(dead_code)]
pub mod users;

#[cfg(test)]
pub mod test_support;

#[cfg(test)]
mod security_tests;

#[cfg(test)]
mod enrollment_tests;

use access::{Actor, Capability};
use auth::AuthState;
use tauri::State;

/// Erste Anweisung **jedes** geschützten Commands: prüft Sitzung, Ablauf und
/// Berechtigung im Backend und liefert die angemeldete Identität.
pub fn guard(auth: &State<'_, AuthState>, capability: Capability) -> Result<Actor, String> {
    auth.require(capability)
}
