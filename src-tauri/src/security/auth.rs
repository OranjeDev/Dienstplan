//! Anmeldung per Mitarbeiter-Ausweis und Sitzung.
//!
//! **Sitzungen existieren nur hier im Backend.** Das Frontend reicht die
//! gelesene Kartenkennung durch; Identität, Rolle und Berechtigungen bestimmt
//! allein das Backend. Jede geschützte Funktion ruft [`AuthState::require`] auf.
//!
//! Außerhalb des Testmodus (siehe [`super::test_mode`]) meldet nur eine
//! **registrierte, aktive** Karte eines aktiven Kontos an (siehe
//! [`super::enrollment`]).
//! Die früheren Passwort-, Einrichtungs- und Wiederherstellungsabläufe sind
//! entfernt; die Schlüssel-Bausteine (`keystore`, `crypto`, `recovery_key`)
//! bleiben ungenutzt erhalten (siehe `docs/security-architecture.md`).

use super::access::{Actor, Capability, Permissions, Role};
use super::card::CardId;
use super::card_key::CardKey;
use super::cards;
use super::test_mode::{self, CardTestMode};
use super::users;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const DEFAULT_SESSION_MINUTES: u64 = 15;
const SETTING_SESSION_MINUTES: &str = "session_timeout_minutes";

/// Fehlerpräfixe, an denen das Frontend den Zustand erkennt.
pub const ERR_LOGIN_REQUIRED: &str = "[Anmeldung erforderlich]";
pub const ERR_FORBIDDEN: &str = "[Keine Berechtigung]";

#[derive(Debug, Clone, Copy)]
pub struct Clock {
    pub instant: Instant,
}

impl Clock {
    pub fn now() -> Clock {
        Clock {
            instant: Instant::now(),
        }
    }

    #[cfg(test)]
    pub fn plus(&self, seconds: u64) -> Clock {
        Clock {
            instant: self.instant + Duration::from_secs(seconds),
        }
    }
}

struct Session {
    actor: Actor,
    /// Datensatz der verwendeten Karte (`None` im Testmodus).
    card_id: Option<String>,
    last_activity: Instant,
    timeout: Duration,
}

#[derive(Clone, Default)]
pub struct AuthState {
    session: Arc<Mutex<Option<Session>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub user_id: String,
    pub username: String,
    pub role: Role,
    pub role_label: String,
    pub permissions: Permissions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub session: Option<SessionView>,
    /// Nur zur Anzeige des Warnhinweises; entschieden wird im Backend.
    pub test_mode: bool,
    /// Keine Objektleiter-Karte registriert: Erstzugang anbieten.
    pub enrollment_required: bool,
    /// Datenbank fehlt oder ist beschädigt: alles gesperrt.
    pub startup_error: Option<String>,
}

fn view(actor: &Actor) -> SessionView {
    SessionView {
        user_id: actor.user_id.clone(),
        username: actor.username.clone(),
        role: actor.role,
        role_label: actor.role.label().to_string(),
        permissions: Permissions::of(actor.role),
    }
}

/// Inaktivitätszeit aus den Einstellungen (1 bis 240 Minuten), sonst 15 Minuten.
pub fn session_timeout(connection: &Connection) -> Duration {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![SETTING_SESSION_MINUTES],
            |row| row.get(0),
        )
        .optional()
        .unwrap_or(None);
    match value.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(minutes) if (1..=240).contains(&minutes) => Duration::from_secs(minutes * 60),
        _ => Duration::from_secs(DEFAULT_SESSION_MINUTES * 60),
    }
}

impl AuthState {
    pub fn new() -> AuthState {
        AuthState::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Session>> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn expire(session: &mut Option<Session>, clock: &Clock) -> bool {
        let expired = session
            .as_ref()
            .is_some_and(|s| clock.instant.saturating_duration_since(s.last_activity) >= s.timeout);
        if expired {
            *session = None;
        }
        expired
    }

    /// Prüft Sitzung, Ablauf und Berechtigung und gibt die Identität zurück.
    /// Jede erfolgreiche Prüfung verlängert die Sitzung.
    pub fn require_at(&self, capability: Capability, clock: &Clock) -> Result<Actor, String> {
        let mut guard = self.lock();
        if Self::expire(&mut guard, clock) {
            return Err(format!(
                "{ERR_LOGIN_REQUIRED} Die Sitzung ist wegen Inaktivität abgelaufen. Bitte erneut anmelden."
            ));
        }
        let Some(session) = guard.as_mut() else {
            return Err(format!(
                "{ERR_LOGIN_REQUIRED} Bitte mit dem Ausweis anmelden."
            ));
        };
        if !session.actor.role.allows(capability) {
            return Err(format!(
                "{ERR_FORBIDDEN} Diese Aktion ist für die Rolle „{}“ nicht erlaubt.",
                session.actor.role.label()
            ));
        }
        session.last_activity = clock.instant;
        Ok(session.actor.clone())
    }

    pub fn require(&self, capability: Capability) -> Result<Actor, String> {
        self.require_at(capability, &Clock::now())
    }

    pub fn status(&self, test_mode: Option<CardTestMode>, clock: &Clock) -> AuthStatus {
        let mut guard = self.lock();
        Self::expire(&mut guard, clock);
        AuthStatus {
            session: guard.as_ref().map(|s| view(&s.actor)),
            test_mode: test_mode.is_some(),
            enrollment_required: false,
            startup_error: None,
        }
    }

    /// Anmeldung mit einer vollständig gelesenen Kartenkennung. `test_mode` ist
    /// nur über die zentrale Prüfung [`test_mode::current`] erhältlich.
    /// Prüfen und Anlegen der Sitzung geschehen unter **einer** Sperre, damit
    /// parallele Aufrufe nie zwei Anmeldungen erzeugen.
    pub fn card_login(
        &self,
        connection: &Connection,
        card_key: &Path,
        card: &str,
        test_mode: Option<CardTestMode>,
        clock: &Clock,
    ) -> Result<SessionView, String> {
        let timeout = session_timeout(connection);
        let mut guard = self.lock();
        Self::expire(&mut guard, clock);
        if guard.is_some() {
            return Err("Es ist bereits jemand angemeldet. Bitte zuerst abmelden.".to_string());
        }
        let Ok(parsed) = CardId::parse(card) else {
            return Err(
                "Der Ausweis wurde nicht vollständig erkannt. Bitte erneut vorhalten.".to_string(),
            );
        };
        let (actor, card_id) = if test_mode.is_some() {
            // Der Testmodus schreibt bewusst nichts in die Datenbank.
            (test_mode::test_admin(), None)
        } else {
            // Ohne Kartenschlüssel ist noch nie eine Karte registriert worden; eine
            // beschädigte Schlüsseldatei ist ein Fehler und wird nicht ersetzt.
            let found = match CardKey::load(card_key)? {
                Some(key) => {
                    cards::find_active(connection, &key.mac(parsed.normalized()), key.id())?
                }
                None => None,
            };
            let Some((actor, card_id)) = found else {
                let _ = users::record_event(connection, "ausweis_abgewiesen", None, None, "");
                return Err("Dieser Ausweis ist nicht freigeschaltet.".to_string());
            };
            users::mark_login(connection, &actor.user_id)?;
            users::record_event(
                connection,
                "anmeldung_karte",
                Some(&actor),
                Some(&actor.user_id),
                &card_id,
            )?;
            (actor, Some(card_id))
        };
        let session_view = view(&actor);
        *guard = Some(Session {
            actor,
            card_id,
            last_activity: clock.instant,
            timeout,
        });
        Ok(session_view)
    }

    pub fn logout(&self) {
        *self.lock() = None;
    }

    /// Angemeldete Identität und verwendeter Kartendatensatz.
    pub fn session(&self) -> Option<(Actor, Option<String>)> {
        self.lock()
            .as_ref()
            .map(|s| (s.actor.clone(), s.card_id.clone()))
    }

    /// Beendet die Sitzung, wenn sie mit der (gesperrten) Karte eröffnet wurde.
    pub fn end_session_of_card(&self, card_record_id: &str) {
        let mut guard = self.lock();
        if guard.as_ref().and_then(|s| s.card_id.as_deref()) == Some(card_record_id) {
            *guard = None;
        }
    }
}
