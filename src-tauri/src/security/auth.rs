//! Anmeldung, Sitzung, Einrichtung, Kontenverwaltung und Wiederherstellung.
//!
//! **Sitzungen existieren nur hier im Backend** (Entscheidung D2). Das Frontend
//! erhält weder ein Token noch einen Schlüssel, sondern nur Name, Rolle und die
//! daraus folgenden Anzeigeberechtigungen. Jede geschützte Funktion ruft
//! [`AuthState::require`] auf. Die Zeit wird als [`Clock`] übergeben, damit
//! Ablauf und Wartezeiten ohne Wartezeit testbar sind.
//!
//! Nichts hier schreibt Passwörter, Schlüssel oder Hüllen in Fehlertexte oder
//! das Sicherheitsprotokoll.

use super::access::{Actor, Capability, Permissions, Role};
use super::crypto::{self, KdfParams};
use super::keystore::{Dek, Keystore, UnlockError};
use super::recovery_key::{RecoveryKey, DATA_GROUPS};
use super::users::{self, UserRecord};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

pub const MIN_PASSWORD_CHARS: usize = 14;
pub const MAX_PASSWORD_CHARS: usize = 128;
pub const DEFAULT_SESSION_MINUTES: u64 = 15;
const SETTING_SESSION_MINUTES: &str = "session_timeout_minutes";
const PENDING_SETUP_MAX: Duration = Duration::from_secs(30 * 60);

/// Fehlerpräfixe, an denen das Frontend den Zustand erkennt.
pub const ERR_LOGIN_REQUIRED: &str = "[Anmeldung erforderlich]";
pub const ERR_FORBIDDEN: &str = "[Keine Berechtigung]";
pub const ERR_PASSWORD_CHANGE: &str = "[Passwortänderung erforderlich]";

#[derive(Debug, Clone, Copy)]
pub struct Clock {
    pub instant: Instant,
    pub unix: u64,
}

impl Clock {
    pub fn now() -> Clock {
        Clock {
            instant: Instant::now(),
            unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        }
    }

    #[cfg(test)]
    pub fn plus(&self, seconds: u64) -> Clock {
        Clock {
            instant: self.instant + Duration::from_secs(seconds),
            unix: self.unix + seconds,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AuthConfig {
    pub kdf: KdfParams,
    pub default_timeout: Duration,
}

impl AuthConfig {
    pub fn production() -> AuthConfig {
        AuthConfig {
            kdf: KdfParams::PRODUCTION,
            default_timeout: Duration::from_secs(DEFAULT_SESSION_MINUTES * 60),
        }
    }
}

struct SessionData {
    #[allow(dead_code)]
    id: String,
    actor: Actor,
    must_change_password: bool,
    /// Für die spätere Datenbankverschlüsselung und das Anlegen weiterer Hüllen.
    dek: Dek,
    last_activity: Instant,
    timeout: Duration,
}

struct PendingSetup {
    user_id: String,
    username: String,
    keystore: Keystore,
    dek: Dek,
    recovery_key: RecoveryKey,
    challenge: [usize; 3],
    created: Instant,
}

#[derive(Default)]
struct Inner {
    session: Option<SessionData>,
    pending: Option<PendingSetup>,
    recovery_failures: u32,
    recovery_locked_until_unix: u64,
}

#[derive(Clone)]
pub struct AuthState {
    inner: Arc<Mutex<Inner>>,
}

impl Default for AuthState {
    fn default() -> Self {
        AuthState::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub user_id: String,
    pub username: String,
    pub role: Role,
    pub role_label: String,
    pub permissions: Permissions,
    pub must_change_password: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountHint {
    pub username: String,
    pub role: Role,
    pub role_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub setup_required: bool,
    pub session: Option<SessionView>,
    pub accounts: Vec<AccountHint>,
    pub min_password_length: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupChallenge {
    /// Wird **nur hier** und nur einmal ausgegeben.
    pub recovery_key: String,
    /// 1-basierte Positionen der Gruppen, die zur Bestätigung abgefragt werden.
    pub challenge_positions: Vec<usize>,
}

fn session_view(actor: &Actor, must_change_password: bool) -> SessionView {
    SessionView {
        user_id: actor.user_id.clone(),
        username: actor.username.clone(),
        role: actor.role,
        role_label: actor.role.label().to_string(),
        permissions: Permissions::of(actor.role),
        must_change_password,
    }
}

fn db_now(connection: &Connection) -> Result<String, String> {
    connection
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |row| {
            row.get(0)
        })
        .map_err(|error| format!("Zeit konnte nicht gelesen werden: {error}"))
}

fn timeout_from_settings(connection: &Connection, default: Duration) -> Duration {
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
        _ => default,
    }
}

const COMMON_PASSWORDS: &[&str] = &[
    "passwort123456",
    "passwortpasswort",
    "dienstplan12345",
    "dienstplandienstplan",
    "12345678901234",
    "qwertzuiopasdf",
    "qwertyuiopasdf",
    "password123456",
    "passwordpassword",
];

/// Passwortregeln (Sicherheitsarchitektur 4.4, Entscheidung O3): mindestens
/// 14 Zeichen, höchstens 128, nicht leer, nicht nur Leerzeichen, nicht gleich
/// dem Benutzernamen, nicht ein einziges wiederholtes Zeichen, nicht in einer
/// kleinen Liste häufiger Passwörter, Bestätigung muss übereinstimmen.
pub fn validate_password(username: &str, password: &str, confirm: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Bitte ein Passwort eingeben.".to_string());
    }
    if password.trim().is_empty() {
        return Err("Das Passwort darf nicht nur aus Leerzeichen bestehen.".to_string());
    }
    let length = password.chars().count();
    if length < MIN_PASSWORD_CHARS {
        return Err(format!(
            "Das Passwort muss mindestens {MIN_PASSWORD_CHARS} Zeichen lang sein."
        ));
    }
    if length > MAX_PASSWORD_CHARS {
        return Err(format!(
            "Das Passwort darf höchstens {MAX_PASSWORD_CHARS} Zeichen lang sein."
        ));
    }
    if password.to_lowercase() == username.trim().to_lowercase() {
        return Err("Das Passwort darf nicht dem Benutzernamen entsprechen.".to_string());
    }
    let first = password.chars().next();
    if password.chars().all(|c| Some(c) == first) {
        return Err("Das Passwort ist zu einfach.".to_string());
    }
    if COMMON_PASSWORDS.contains(&password.to_lowercase().as_str()) {
        return Err("Dieses Passwort ist zu bekannt. Bitte ein anderes wählen.".to_string());
    }
    if password != confirm {
        return Err("Die Passwortbestätigung stimmt nicht überein.".to_string());
    }
    Ok(())
}

fn generic_login_error() -> String {
    "Benutzername oder Passwort falsch.".to_string()
}

fn normalize_group(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            other => other,
        })
        .collect()
}

fn new_user_id() -> Result<String, String> {
    Ok(crypto::to_hex(&crypto::random_bytes::<16>()?))
}

// Die Funktionen bündeln bewusst Pfad, Verbindung, Eingaben, Konfiguration und Uhr,
// damit sie ohne globalen Zustand testbar bleiben.
#[allow(clippy::too_many_arguments)]
impl AuthState {
    pub fn new() -> AuthState {
        AuthState {
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // Eine vergiftete Sperre wird übernommen: Sitzungsdaten bleiben konsistent,
        // weil jede Änderung atomar unter der Sperre geschieht.
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Prüft Sitzung, Ablauf und Berechtigung und gibt die Identität zurück.
    /// Jede erfolgreiche Prüfung verlängert die Sitzung.
    pub fn require_at(&self, capability: Capability, clock: &Clock) -> Result<Actor, String> {
        self.authorize(capability, clock).map(|(actor, _)| actor)
    }

    pub fn require(&self, capability: Capability) -> Result<Actor, String> {
        self.require_at(capability, &Clock::now())
    }

    fn authorize(&self, capability: Capability, clock: &Clock) -> Result<(Actor, Dek), String> {
        let mut inner = self.lock();
        let expired = match &inner.session {
            None => return Err(format!("{ERR_LOGIN_REQUIRED} Bitte anmelden.")),
            Some(session) => {
                clock
                    .instant
                    .saturating_duration_since(session.last_activity)
                    >= session.timeout
            }
        };
        if expired {
            inner.session = None;
            return Err(format!(
                "{ERR_LOGIN_REQUIRED} Die Sitzung ist wegen Inaktivität abgelaufen. Bitte erneut anmelden."
            ));
        }
        let session = inner
            .session
            .as_mut()
            .expect("Sitzung wurde soeben geprüft");
        if session.must_change_password && capability != Capability::Session {
            return Err(format!(
                "{ERR_PASSWORD_CHANGE} Bitte zuerst das Passwort ändern."
            ));
        }
        if !session.actor.role.allows(capability) {
            return Err(format!(
                "{ERR_FORBIDDEN} Diese Aktion ist für die Rolle „{}“ nicht erlaubt.",
                session.actor.role.label()
            ));
        }
        session.last_activity = clock.instant;
        Ok((session.actor.clone(), Zeroizing::new(*session.dek)))
    }

    fn expire_if_needed(&self, clock: &Clock) {
        let mut inner = self.lock();
        let expired = inner.session.as_ref().is_some_and(|session| {
            clock
                .instant
                .saturating_duration_since(session.last_activity)
                >= session.timeout
        });
        if expired {
            inner.session = None;
        }
    }

    fn start_session(
        &self,
        actor: Actor,
        must_change_password: bool,
        dek: Dek,
        timeout: Duration,
        clock: &Clock,
    ) -> Result<SessionView, String> {
        let view = session_view(&actor, must_change_password);
        let id = crypto::to_hex(&crypto::random_bytes::<32>()?);
        let mut inner = self.lock();
        inner.session = Some(SessionData {
            id,
            actor,
            must_change_password,
            dek,
            last_activity: clock.instant,
            timeout,
        });
        Ok(view)
    }

    // -- Status ------------------------------------------------------------

    pub fn status(
        &self,
        keystore_path: &Path,
        connection: &Connection,
        clock: &Clock,
    ) -> Result<AuthStatus, String> {
        self.expire_if_needed(clock);
        let keystore = Keystore::load(keystore_path)?;
        let accounts = keystore
            .as_ref()
            .map(|store| {
                store
                    .users
                    .iter()
                    .map(|slot| AccountHint {
                        username: slot.username.clone(),
                        role: slot.role,
                        role_label: slot.role.label().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let session = {
            let inner = self.lock();
            inner
                .session
                .as_ref()
                .map(|session| session_view(&session.actor, session.must_change_password))
        };
        // Ohne Keystore ist die Einrichtung nötig – aber nur, wenn es noch keine
        // Konten gibt (siehe `begin_setup`).
        let _ = connection;
        Ok(AuthStatus {
            setup_required: keystore.is_none(),
            session,
            accounts,
            min_password_length: MIN_PASSWORD_CHARS,
        })
    }

    // -- Einrichtung -------------------------------------------------------

    /// Schritt 1: prüft Eingaben, erzeugt Schlüssel und Wiederherstellungsschlüssel
    /// **im Arbeitsspeicher**. Auf der Platte entsteht nichts.
    pub fn begin_setup(
        &self,
        keystore_path: &Path,
        connection: &Connection,
        username: &str,
        password: &str,
        confirm: &str,
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<SetupChallenge, String> {
        if Keystore::load(keystore_path)?.is_some() {
            return Err("Die Einrichtung wurde bereits abgeschlossen.".to_string());
        }
        let existing: i64 = connection
            .query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))
            .map_err(|error| format!("Benutzer konnten nicht geprüft werden: {error}"))?;
        if existing > 0 {
            // Verhindert, dass das Löschen der Schlüsseldatei zu einer neuen
            // Einrichtung (und damit zu einem neuen Objektleiter) führt.
            return Err(
                "Es existieren bereits Benutzerkonten, aber die Schlüsseldatei fehlt. Eine neue Einrichtung ist aus Sicherheitsgründen nicht möglich."
                    .to_string(),
            );
        }
        let username = users::clean_username(username)?;
        validate_password(&username, password, confirm)?;
        let user_id = new_user_id()?;
        let created = db_now(connection)?;
        let (keystore, dek, recovery_key) = Keystore::create(
            &user_id,
            &username,
            Role::Objektleiter,
            password,
            &config.kdf,
            &created,
        )?;
        let mut positions: Vec<usize> = Vec::new();
        let random = crypto::random_bytes::<32>()?;
        for byte in random {
            let index = usize::from(byte) % DATA_GROUPS;
            if !positions.contains(&index) {
                positions.push(index);
            }
            if positions.len() == 3 {
                break;
            }
        }
        if positions.len() < 3 {
            return Err("Der Zufallsgenerator lieferte keine Bestätigungsabfrage.".to_string());
        }
        positions.sort_unstable();
        let challenge = [positions[0], positions[1], positions[2]];
        let display = recovery_key.display();
        let mut inner = self.lock();
        inner.pending = Some(PendingSetup {
            user_id,
            username,
            keystore,
            dek,
            recovery_key,
            challenge,
            created: clock.instant,
        });
        Ok(SetupChallenge {
            recovery_key: display,
            challenge_positions: challenge.iter().map(|i| i + 1).collect(),
        })
    }

    /// Schritt 2: prüft die Bestätigung des Wiederherstellungsschlüssels und
    /// legt erst dann Schlüsseldatei und Objektleiter-Konto an.
    pub fn complete_setup(
        &self,
        keystore_path: &Path,
        connection: &mut Connection,
        answers: &[String],
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<SessionView, String> {
        let pending = {
            let mut inner = self.lock();
            let Some(pending) = inner.pending.take() else {
                return Err("Es läuft keine Einrichtung. Bitte von vorn beginnen.".to_string());
            };
            if clock.instant.saturating_duration_since(pending.created) > PENDING_SETUP_MAX {
                return Err("Die Einrichtung ist abgelaufen. Bitte von vorn beginnen.".to_string());
            }
            pending
        };
        let wrong = || {
            "Die Bestätigung stimmt nicht mit dem Wiederherstellungsschlüssel überein.".to_string()
        };
        if answers.len() != 3 {
            self.restore_pending(pending);
            return Err(wrong());
        }
        for (answer, index) in answers.iter().zip(pending.challenge) {
            let expected = pending.recovery_key.group(index).unwrap_or_default();
            if normalize_group(answer) != expected {
                self.restore_pending(pending);
                return Err(wrong());
            }
        }
        if Keystore::load(keystore_path)?.is_some() {
            return Err("Die Einrichtung wurde bereits abgeschlossen.".to_string());
        }
        let actor = Actor {
            user_id: pending.user_id.clone(),
            username: pending.username.clone(),
            role: Role::Objektleiter,
        };
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Einrichtung konnte nicht gestartet werden: {error}"))?;
        users::insert_user(
            &transaction,
            &actor.user_id,
            &actor.username,
            Role::Objektleiter,
            false,
        )?;
        users::record_event(
            &transaction,
            "einrichtung",
            Some(&actor),
            Some(&actor.user_id),
            "Objektleiter angelegt",
        )?;
        pending.keystore.save(keystore_path)?;
        if let Err(error) = transaction.commit() {
            let _ = std::fs::remove_file(keystore_path);
            return Err(format!(
                "Einrichtung konnte nicht abgeschlossen werden: {error}"
            ));
        }
        let timeout = timeout_from_settings(connection, config.default_timeout);
        self.start_session(actor, false, Zeroizing::new(*pending.dek), timeout, clock)
    }

    fn restore_pending(&self, pending: PendingSetup) {
        self.lock().pending = Some(pending);
    }

    // -- Anmeldung ---------------------------------------------------------

    pub fn login(
        &self,
        keystore_path: &Path,
        connection: &Connection,
        username: &str,
        password: &str,
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<SessionView, String> {
        self.expire_if_needed(clock);
        if self.lock().session.is_some() {
            return Err(
                "Es ist bereits ein Benutzer angemeldet. Bitte zuerst abmelden.".to_string(),
            );
        }
        if password.is_empty() {
            return Err("Bitte ein Passwort eingeben.".to_string());
        }
        let Some(mut keystore) = Keystore::load(keystore_path)? else {
            return Err("Die Einrichtung ist noch nicht abgeschlossen.".to_string());
        };
        match keystore.unlock(username, password, clock.unix) {
            Err(UnlockError::Locked { retry_after_secs }) => Err(format!(
                "Zu viele Fehlversuche. Bitte in {retry_after_secs} Sekunden erneut versuchen."
            )),
            Err(UnlockError::Invalid) => {
                if let Some(slot) = keystore.slot_by_username(username).cloned() {
                    keystore.register_failure(&slot.user_id, clock.unix);
                    let _ = keystore.save(keystore_path);
                    // Der eingegebene Name wird nicht protokolliert (er könnte aus Versehen
                    // ein Passwort sein); nur das bekannte Konto.
                    let _ = users::record_event(
                        connection,
                        "anmeldung_fehlgeschlagen",
                        None,
                        Some(&slot.user_id),
                        "",
                    );
                } else {
                    let _ = users::record_event(
                        connection,
                        "anmeldung_fehlgeschlagen",
                        None,
                        None,
                        "unbekanntes Konto",
                    );
                }
                Err(generic_login_error())
            }
            Ok((slot, dek)) => {
                let record = users::get_user(connection, &slot.user_id)?;
                let Some(record) = record.filter(|r| r.active && r.role == slot.role) else {
                    // Konto in der Datenbank deaktiviert oder nicht vorhanden: keine Sitzung.
                    return Err(generic_login_error());
                };
                keystore.reset_failures(&slot.user_id);
                let _ = keystore.save(keystore_path);
                users::mark_login(connection, &record.id)?;
                let actor = Actor {
                    user_id: record.id.clone(),
                    username: record.username.clone(),
                    role: record.role,
                };
                users::record_event(connection, "anmeldung", Some(&actor), Some(&record.id), "")?;
                let timeout = timeout_from_settings(connection, config.default_timeout);
                self.start_session(actor, record.must_change_password, dek, timeout, clock)
            }
        }
    }

    pub fn logout(&self, connection: &Connection) -> Result<(), String> {
        let actor = self
            .lock()
            .session
            .take()
            .map(|session| session.actor.clone());
        if let Some(actor) = actor {
            let _ = users::record_event(
                connection,
                "abmeldung",
                Some(&actor),
                Some(&actor.user_id),
                "",
            );
        }
        Ok(())
    }

    // -- Eigenes Passwort ----------------------------------------------------

    pub fn change_own_password(
        &self,
        keystore_path: &Path,
        connection: &mut Connection,
        old_password: &str,
        new_password: &str,
        confirm: &str,
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<(), String> {
        let (actor, dek) = self.authorize(Capability::Session, clock)?;
        let mut keystore = Keystore::load(keystore_path)?
            .ok_or_else(|| "Die Schlüsseldatei fehlt.".to_string())?;
        match keystore.unlock(&actor.username, old_password, clock.unix) {
            Ok((slot, _)) if slot.user_id == actor.user_id => {}
            Err(UnlockError::Locked { retry_after_secs }) => {
                return Err(format!(
                    "Zu viele Fehlversuche. Bitte in {retry_after_secs} Sekunden erneut versuchen."
                ))
            }
            _ => {
                keystore.register_failure(&actor.user_id, clock.unix);
                let _ = keystore.save(keystore_path);
                return Err("Das bisherige Passwort ist falsch.".to_string());
            }
        }
        validate_password(&actor.username, new_password, confirm)?;
        if new_password == old_password {
            return Err("Das neue Passwort muss sich vom bisherigen unterscheiden.".to_string());
        }
        keystore.set_password(&actor.user_id, new_password, &dek, &config.kdf)?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Passwortänderung konnte nicht gestartet werden: {error}"))?;
        users::mark_password_changed(&transaction, &actor.user_id, false)?;
        users::record_event(
            &transaction,
            "passwort_geaendert",
            Some(&actor),
            Some(&actor.user_id),
            "eigenes Passwort",
        )?;
        keystore.save(keystore_path)?;
        transaction.commit().map_err(|error| {
            format!("Passwortänderung konnte nicht abgeschlossen werden: {error}")
        })?;
        if let Some(session) = self.lock().session.as_mut() {
            session.must_change_password = false;
        }
        Ok(())
    }

    // -- Kontenverwaltung (nur Objektleiter) ---------------------------------

    pub fn list_users(
        &self,
        connection: &Connection,
        clock: &Clock,
    ) -> Result<Vec<UserRecord>, String> {
        self.require_at(Capability::ManageUsers, clock)?;
        users::list_users(connection)
    }

    /// Legt den Dienstplanverantwortlichen an (die Rolle steht fest und kommt
    /// **nicht** aus dem Aufruf). Das Passwort ist ein Einmalpasswort: Bei der
    /// ersten Anmeldung muss es geändert werden.
    pub fn create_user(
        &self,
        keystore_path: &Path,
        connection: &mut Connection,
        username: &str,
        password: &str,
        confirm: &str,
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<UserRecord, String> {
        let (actor, dek) = self.authorize(Capability::ManageUsers, clock)?;
        let username = users::clean_username(username)?;
        validate_password(&username, password, confirm)?;
        if users::active_user_with_role(connection, Role::Dienstplanverantwortlicher)?.is_some() {
            return Err(
                "Es gibt bereits einen aktiven Dienstplanverantwortlichen. Bitte zuerst dieses Konto deaktivieren."
                    .to_string(),
            );
        }
        let mut keystore = Keystore::load(keystore_path)?
            .ok_or_else(|| "Die Schlüsseldatei fehlt.".to_string())?;
        let user_id = new_user_id()?;
        keystore.add_user(
            &user_id,
            &username,
            Role::Dienstplanverantwortlicher,
            password,
            &dek,
            &config.kdf,
        )?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Konto konnte nicht angelegt werden: {error}"))?;
        users::insert_user(
            &transaction,
            &user_id,
            &username,
            Role::Dienstplanverantwortlicher,
            true,
        )?;
        users::record_event(
            &transaction,
            "konto_angelegt",
            Some(&actor),
            Some(&user_id),
            "Dienstplanverantwortlicher",
        )?;
        keystore.save(keystore_path)?;
        transaction
            .commit()
            .map_err(|error| format!("Konto konnte nicht angelegt werden: {error}"))?;
        users::get_user(connection, &user_id)?
            .ok_or_else(|| "Das Konto wurde nicht gefunden.".to_string())
    }

    pub fn deactivate_user(
        &self,
        keystore_path: &Path,
        connection: &mut Connection,
        user_id: &str,
        clock: &Clock,
    ) -> Result<(), String> {
        let (actor, _) = self.authorize(Capability::ManageUsers, clock)?;
        let target = users::get_user(connection, user_id)?
            .ok_or_else(|| "Das Konto wurde nicht gefunden.".to_string())?;
        if target.role == Role::Objektleiter {
            return Err("Der Objektleiter kann nicht deaktiviert werden.".to_string());
        }
        if !target.active {
            return Err("Das Konto ist bereits deaktiviert.".to_string());
        }
        let mut keystore = Keystore::load(keystore_path)?
            .ok_or_else(|| "Die Schlüsseldatei fehlt.".to_string())?;
        keystore.remove_user(user_id);
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Konto konnte nicht deaktiviert werden: {error}"))?;
        users::deactivate_user(&transaction, user_id)?;
        users::record_event(
            &transaction,
            "konto_deaktiviert",
            Some(&actor),
            Some(user_id),
            "",
        )?;
        keystore.save(keystore_path)?;
        transaction
            .commit()
            .map_err(|error| format!("Konto konnte nicht deaktiviert werden: {error}"))
    }

    /// Setzt das Passwort des Dienstplanverantwortlichen zurück (Einmalpasswort,
    /// Änderung bei der nächsten Anmeldung erzwungen). Das eigene Passwort des
    /// Objektleiters wird über [`Self::change_own_password`] bzw. den
    /// Wiederherstellungsschlüssel geändert.
    pub fn reset_password(
        &self,
        keystore_path: &Path,
        connection: &mut Connection,
        user_id: &str,
        new_password: &str,
        confirm: &str,
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<(), String> {
        let (actor, dek) = self.authorize(Capability::ManageUsers, clock)?;
        let target = users::get_user(connection, user_id)?
            .ok_or_else(|| "Das Konto wurde nicht gefunden.".to_string())?;
        if target.role != Role::Dienstplanverantwortlicher {
            return Err(
                "Nur das Passwort des Dienstplanverantwortlichen kann zurückgesetzt werden."
                    .to_string(),
            );
        }
        if !target.active {
            return Err("Das Konto ist deaktiviert.".to_string());
        }
        validate_password(&target.username, new_password, confirm)?;
        let mut keystore = Keystore::load(keystore_path)?
            .ok_or_else(|| "Die Schlüsseldatei fehlt.".to_string())?;
        keystore.set_password(user_id, new_password, &dek, &config.kdf)?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Passwort konnte nicht zurückgesetzt werden: {error}"))?;
        users::mark_password_changed(&transaction, user_id, true)?;
        users::record_event(
            &transaction,
            "passwort_zurueckgesetzt",
            Some(&actor),
            Some(user_id),
            "Einmalpasswort",
        )?;
        keystore.save(keystore_path)?;
        transaction
            .commit()
            .map_err(|error| format!("Passwort konnte nicht zurückgesetzt werden: {error}"))
    }

    // -- Wiederherstellung (Objektleiter-Passwort vergessen) -------------------

    pub fn recover_with_key(
        &self,
        keystore_path: &Path,
        connection: &mut Connection,
        recovery_text: &str,
        new_password: &str,
        confirm: &str,
        config: &AuthConfig,
        clock: &Clock,
    ) -> Result<(), String> {
        {
            let inner = self.lock();
            if inner.recovery_locked_until_unix > clock.unix {
                return Err(format!(
                    "Zu viele Fehlversuche. Bitte in {} Sekunden erneut versuchen.",
                    inner.recovery_locked_until_unix - clock.unix
                ));
            }
        }
        let Some(mut keystore) = Keystore::load(keystore_path)? else {
            return Err("Die Einrichtung ist noch nicht abgeschlossen.".to_string());
        };
        let key = RecoveryKey::parse(recovery_text);
        let dek = key
            .as_ref()
            .ok()
            .and_then(|key| keystore.unlock_recovery(key).ok());
        let Some(dek) = dek else {
            let mut inner = self.lock();
            inner.recovery_failures = inner.recovery_failures.saturating_add(1);
            let exponent = (inner.recovery_failures - 1).min(8);
            inner.recovery_locked_until_unix = clock.unix + (1u64 << exponent).min(300);
            drop(inner);
            let _ = users::record_event(
                connection,
                "wiederherstellung_fehlgeschlagen",
                None,
                None,
                "",
            );
            return Err("Der Wiederherstellungsschlüssel ist ungültig oder passt nicht zu dieser Installation.".to_string());
        };
        let leader = keystore
            .users
            .iter()
            .find(|slot| slot.role == Role::Objektleiter)
            .cloned()
            .ok_or_else(|| "Es ist kein Objektleiter-Konto vorhanden.".to_string())?;
        validate_password(&leader.username, new_password, confirm)?;
        keystore.set_password(&leader.user_id, new_password, &dek, &config.kdf)?;
        let transaction = connection
            .transaction()
            .map_err(|error| format!("Wiederherstellung konnte nicht gestartet werden: {error}"))?;
        users::mark_password_changed(&transaction, &leader.user_id, false)?;
        users::record_event(
            &transaction,
            "wiederherstellung",
            None,
            Some(&leader.user_id),
            "Objektleiter-Passwort per Wiederherstellungsschlüssel neu gesetzt",
        )?;
        keystore.save(keystore_path)?;
        transaction.commit().map_err(|error| {
            format!("Wiederherstellung konnte nicht abgeschlossen werden: {error}")
        })?;
        let mut inner = self.lock();
        inner.recovery_failures = 0;
        inner.recovery_locked_until_unix = 0;
        // Eine laufende Sitzung wird beendet; der Objektleiter meldet sich neu an.
        inner.session = None;
        Ok(())
    }
}
