//! Lokale Benutzerverwaltung und Authentifizierung
//! (Phase 7 / Schritt 6, Implementierungsphase 1).
//!
//! Maßgeblich ist `docs/security-architecture.md`. Dieses Modul enthält keine
//! eigene Kryptografie, sondern setzt etablierte Bibliotheken ein.
//!
//! - `access`: Rollen, Berechtigungen, Zuordnung **aller** Commands
//! - `crypto`: Argon2id, XChaCha20-Poly1305, HKDF, Zufall
//! - `recovery_key`: Wiederherstellungsschlüssel (Darstellung, Prüfung)
//! - `keystore`: Schlüsselhüllen je Konto und für die Wiederherstellung
//! - `users`: Konten und Sicherheitsprotokoll in der Datenbank
//! - `auth`: Sitzung, Anmeldung, Einrichtung, Konten, Wiederherstellung
//! - `commands`: Tauri-Commands

pub mod access;
pub mod auth;
pub mod commands;
pub mod crypto;
pub mod keystore;
pub mod recovery_key;
pub mod users;

#[cfg(test)]
pub mod test_support;

#[cfg(test)]
mod security_tests;

use access::{Actor, Capability};
use auth::AuthState;
use tauri::State;

/// Erste Anweisung **jedes** geschützten Commands: prüft Sitzung, Ablauf und
/// Berechtigung im Backend und liefert die angemeldete Identität.
pub fn guard(auth: &State<'_, AuthState>, capability: Capability) -> Result<Actor, String> {
    auth.require(capability)
}
