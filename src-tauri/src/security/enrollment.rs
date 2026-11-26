//! Erstregistrierung der Objektleiter-Karte und Kartenverwaltung.
//!
//! **Erstzugang** (nur solange keine Objektleiter-Karte existiert, nie im
//! Testmodus): einmalige Prüfung des früheren Objektleiter-Passworts gegen die
//! vorhandene Passworthülle, Karte zweimal einlesen, neuen
//! Wiederherstellungsschlüssel anzeigen und bestätigen lassen. Erst die
//! Bestätigung schreibt etwas. Danach ist dieser Weg geschlossen.
//!
//! **Verwaltung** (angemeldeter Objektleiter): Zweitkarte anlernen, Karte
//! ersetzen oder sperren – immer erst nach erneutem Vorhalten der eigenen Karte.
//!
//! Passwort, Kartennummer und Wiederherstellungsschlüssel werden nie
//! protokolliert oder gespeichert.

use super::access::{Actor, Role};
use super::auth::AuthState;
use super::card::CardId;
use super::card_key::CardKey;
use super::cards;
use super::crypto;
use super::keystore::{Dek, Keystore};
use super::recovery_key::{RecoveryKey, DATA_GROUPS};
use super::test_mode::{CardTestMode, TEST_ADMIN_ID};
use super::users;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zeroize::Zeroizing;

pub const FLOW_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone)]
pub struct Paths {
    pub keystore: PathBuf,
    pub card_key: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum CardChange {
    Add,
    #[serde(rename_all = "camelCase")]
    Replace {
        card_record_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Revoke {
        card_record_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// Eigene Karte zur Bestätigung vorhalten.
    StepUp,
    FirstScan,
    SecondScan,
    /// Neuen Wiederherstellungsschlüssel aufbewahren und bestätigen.
    ConfirmRecovery,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowView {
    pub stage: Stage,
    /// Die zweite Karte passte nicht zur ersten: von vorn.
    pub mismatch: bool,
    /// Nur einmal, nach dem zweiten Einlesen beim Erstzugang.
    pub recovery_key: Option<String>,
    pub challenge_positions: Vec<usize>,
}

impl FlowView {
    fn stage(stage: Stage) -> FlowView {
        FlowView {
            stage,
            mismatch: false,
            recovery_key: None,
            challenge_positions: Vec::new(),
        }
    }
}

enum Kind {
    Initial {
        leader: Actor,
        keystore: Box<Keystore>,
        dek: Dek,
    },
    Change {
        actor: Actor,
        action: CardChange,
    },
}

enum Step {
    OwnCard,
    First,
    Second(Zeroizing<String>),
    Confirm {
        card: Zeroizing<String>,
        recovery: RecoveryKey,
        challenge: [usize; 3],
    },
}

struct Flow {
    kind: Kind,
    step: Step,
    started: Instant,
}

#[derive(Default)]
struct Inner {
    flow: Option<Flow>,
    password_failures: u32,
    locked_until: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct EnrollmentState {
    inner: Arc<Mutex<Inner>>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn expired() -> String {
    "Der Vorgang ist abgelaufen oder wurde abgebrochen. Bitte neu beginnen.".to_string()
}

/// Kennung exakt wie gelesen (ohne Zeilenende), für den Vergleich beider Lesungen.
fn exact(card: &str) -> Zeroizing<String> {
    Zeroizing::new(card.trim_end_matches(['\r', '\n', '\t']).to_string())
}

fn parse(card: &str) -> Result<CardId, String> {
    CardId::parse(card).map_err(|_| {
        "Der Ausweis wurde nicht vollständig erkannt. Bitte erneut vorhalten.".to_string()
    })
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Speichern fehlgeschlagen: {error}")
}

fn ensure_unused(connection: &Connection, paths: &Paths, card: &CardId) -> Result<(), String> {
    if let Some(key) = CardKey::load(&paths.card_key)? {
        if cards::known(connection, &key.mac(card.normalized()))? {
            return Err(
                "Diese Karte ist bereits registriert (auch gesperrte Karten bleiben gesperrt)."
                    .to_string(),
            );
        }
    }
    Ok(())
}

impl EnrollmentState {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn cancel(&self) {
        self.lock().flow = None;
    }

    /// Schritt 1 des Erstzugangs: früheres Objektleiter-Passwort prüfen.
    pub fn begin_initial(
        &self,
        connection: &Connection,
        paths: &Paths,
        password: &str,
        test_mode: Option<CardTestMode>,
        auth: &AuthState,
        now: Instant,
    ) -> Result<FlowView, String> {
        if test_mode.is_some() {
            return Err("Im Testmodus werden keine Karten registriert.".to_string());
        }
        if auth.session().is_some() {
            return Err("Bitte zuerst abmelden.".to_string());
        }
        if cards::leader_card_exists(connection)? {
            return Err("Es ist bereits eine Objektleiter-Karte registriert. Der Erstzugang ist geschlossen.".to_string());
        }
        let leader = users::active_user_with_role(connection, Role::Objektleiter)?
            .ok_or_else(|| "Es gibt kein bestehendes Objektleiter-Konto.".to_string())?;
        let mut inner = self.lock();
        if let Some(until) = inner.locked_until {
            if until > now {
                return Err(format!(
                    "Zu viele Fehlversuche. Bitte in {} Sekunden erneut versuchen.",
                    (until - now).as_secs() + 1
                ));
            }
        }
        let keystore = Keystore::load(&paths.keystore)?.ok_or_else(|| {
            "Die Schlüsseldatei fehlt. Der Erstzugang ist ohne sie nicht möglich; es wird nichts neu angelegt.".to_string()
        })?;
        // Eine beschädigte Kartenschlüsseldatei soll vor dem Einlesen auffallen.
        CardKey::load(&paths.card_key)?;
        let slot = keystore
            .slot_by_id(&leader.id)
            .filter(|slot| slot.role == Role::Objektleiter)
            .ok_or_else(|| "Die Schlüsseldatei passt nicht zum Objektleiter-Konto.".to_string())?
            .clone();
        let Ok((_, dek)) = keystore.unlock(&slot.username, password, unix_now()) else {
            inner.password_failures = inner.password_failures.saturating_add(1);
            let delay = (1u64 << (inner.password_failures - 1).min(8)).min(300);
            inner.locked_until = Some(now + Duration::from_secs(delay));
            let _ = users::record_event(
                connection,
                "erstzugang_passwort_falsch",
                None,
                Some(&leader.id),
                "",
            );
            return Err("Das Passwort ist falsch.".to_string());
        };
        inner.password_failures = 0;
        inner.locked_until = None;
        let actor = Actor {
            user_id: leader.id,
            username: leader.username,
            role: Role::Objektleiter,
        };
        inner.flow = Some(Flow {
            kind: Kind::Initial {
                leader: actor,
                keystore: Box::new(keystore),
                dek,
            },
            step: Step::First,
            started: now,
        });
        Ok(FlowView::stage(Stage::FirstScan))
    }

    /// Beginnt Anlernen, Ersetzen oder Sperren durch den angemeldeten Objektleiter.
    pub fn begin_change(
        &self,
        connection: &Connection,
        actor: &Actor,
        action: CardChange,
        now: Instant,
    ) -> Result<FlowView, String> {
        if actor.user_id == TEST_ADMIN_ID {
            return Err("Im Testmodus werden keine Karten registriert oder gesperrt.".to_string());
        }
        users::verify_actor_is(connection, actor, Role::Objektleiter)?;
        let own = cards::list(connection, &actor.user_id)?;
        let active = own.iter().filter(|c| c.active).count() as i64;
        let owns_active = |id: &str| own.iter().any(|c| c.active && c.id == id);
        match &action {
            CardChange::Add if active >= cards::MAX_ACTIVE_CARDS => {
                return Err("Es sind bereits zwei Karten aktiv. Bitte eine ersetzen.".to_string())
            }
            CardChange::Replace { card_record_id } if !owns_active(card_record_id) => {
                return Err("Diese Karte ist nicht aktiv.".to_string())
            }
            CardChange::Revoke { card_record_id } => {
                if !owns_active(card_record_id) {
                    return Err("Diese Karte ist nicht aktiv.".to_string());
                }
                if active <= 1 {
                    return Err(
                        "Die letzte Karte kann nicht gesperrt werden. Bitte ersetzen.".to_string(),
                    );
                }
            }
            _ => {}
        }
        self.lock().flow = Some(Flow {
            kind: Kind::Change {
                actor: actor.clone(),
                action,
            },
            step: Step::OwnCard,
            started: now,
        });
        Ok(FlowView::stage(Stage::StepUp))
    }

    fn take(&self, initial: bool, now: Instant) -> Result<Flow, String> {
        let mut inner = self.lock();
        let matches = inner
            .flow
            .as_ref()
            .is_some_and(|flow| matches!(flow.kind, Kind::Initial { .. }) == initial);
        if !matches {
            return Err(expired());
        }
        let flow = inner.flow.take().ok_or_else(expired)?;
        if now.saturating_duration_since(flow.started) > FLOW_TIMEOUT {
            return Err(expired());
        }
        Ok(flow)
    }

    fn put_back(&self, flow: Flow) {
        self.lock().flow = Some(flow);
    }

    /// Eine gelesene Karte im laufenden Vorgang. `initial` trennt den Erstzugang
    /// (ohne Sitzung) von der Verwaltung (mit Sitzung).
    pub fn scan(
        &self,
        connection: &mut Connection,
        paths: &Paths,
        auth: &AuthState,
        card: &str,
        initial: bool,
        now: Instant,
    ) -> Result<FlowView, String> {
        let mut flow = self.take(initial, now)?;
        let parsed = match parse(card) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.put_back(flow);
                return Err(error);
            }
        };
        match std::mem::replace(&mut flow.step, Step::First) {
            Step::OwnCard => {
                let Kind::Change { actor, action } = &flow.kind else {
                    return Err(expired());
                };
                let session_card = auth
                    .session()
                    .filter(|(session, _)| session.user_id == actor.user_id)
                    .and_then(|(_, card_id)| card_id)
                    .ok_or_else(expired)?;
                let key = CardKey::load(&paths.card_key)?
                    .ok_or_else(|| "Die Kartenschlüsseldatei fehlt.".to_string())?;
                let own = cards::find_active(connection, &key.mac(parsed.normalized()), key.id())?;
                if own.map(|(_, id)| id) != Some(session_card) {
                    flow.step = Step::OwnCard;
                    self.put_back(flow);
                    return Err(
                        "Bitte zur Bestätigung die Karte vorhalten, mit der Sie angemeldet sind."
                            .to_string(),
                    );
                }
                if let CardChange::Revoke { card_record_id } = action {
                    let (actor, id) = (actor.clone(), card_record_id.clone());
                    let transaction = connection.transaction().map_err(db_error)?;
                    cards::revoke(
                        &transaction,
                        &id,
                        &actor.user_id,
                        &actor.user_id,
                        "gesperrt",
                    )?;
                    users::record_event(
                        &transaction,
                        "karte_gesperrt",
                        Some(&actor),
                        Some(&actor.user_id),
                        &id,
                    )?;
                    transaction.commit().map_err(db_error)?;
                    auth.end_session_of_card(&id);
                    return Ok(FlowView::stage(Stage::Done));
                }
                self.put_back(flow);
                Ok(FlowView::stage(Stage::FirstScan))
            }
            Step::First => {
                if let Err(error) = ensure_unused(connection, paths, &parsed) {
                    self.put_back(flow);
                    return Err(error);
                }
                flow.step = Step::Second(exact(card));
                self.put_back(flow);
                Ok(FlowView::stage(Stage::SecondScan))
            }
            Step::Second(first) => {
                if *first != *exact(card) {
                    self.put_back(flow);
                    let mut view = FlowView::stage(Stage::FirstScan);
                    view.mismatch = true;
                    return Ok(view);
                }
                if let Kind::Change { actor, action } = &flow.kind {
                    let (actor, action) = (actor.clone(), action.clone());
                    self.commit_change(connection, paths, auth, &actor, &action, &parsed)?;
                    return Ok(FlowView::stage(Stage::Done));
                }
                let recovery = RecoveryKey::generate()?;
                let mut positions: Vec<usize> = Vec::new();
                while positions.len() < 3 {
                    for byte in crypto::random_bytes::<16>()? {
                        let index = usize::from(byte) % DATA_GROUPS;
                        if positions.len() < 3 && !positions.contains(&index) {
                            positions.push(index);
                        }
                    }
                }
                positions.sort_unstable();
                let mut view = FlowView::stage(Stage::ConfirmRecovery);
                view.recovery_key = Some(recovery.display());
                view.challenge_positions = positions.iter().map(|p| p + 1).collect();
                flow.step = Step::Confirm {
                    card: first,
                    recovery,
                    challenge: [positions[0], positions[1], positions[2]],
                };
                self.put_back(flow);
                Ok(view)
            }
            step @ Step::Confirm { .. } => {
                // Während der Schlüsselbestätigung ändern Karten nichts.
                flow.step = step;
                self.put_back(flow);
                Err("Bitte zuerst den Wiederherstellungsschlüssel bestätigen.".to_string())
            }
        }
    }

    fn commit_change(
        &self,
        connection: &mut Connection,
        paths: &Paths,
        auth: &AuthState,
        actor: &Actor,
        action: &CardChange,
        card: &CardId,
    ) -> Result<(), String> {
        let key = CardKey::load(&paths.card_key)?
            .ok_or_else(|| "Die Kartenschlüsseldatei fehlt.".to_string())?;
        let mac = key.mac(card.normalized());
        let transaction = connection.transaction().map_err(db_error)?;
        users::verify_actor_is(&transaction, actor, Role::Objektleiter)?;
        match action {
            CardChange::Add => {
                let id =
                    cards::insert(&transaction, &actor.user_id, &mac, key.id(), &actor.user_id)?;
                users::record_event(
                    &transaction,
                    "karte_angelernt",
                    Some(actor),
                    Some(&actor.user_id),
                    &id,
                )?;
                transaction.commit().map_err(db_error)?;
            }
            CardChange::Replace { card_record_id } => {
                let revoke = |c: &Connection| {
                    cards::revoke(c, card_record_id, &actor.user_id, &actor.user_id, "ersetzt")
                };
                // Reihenfolge so, dass weder die Höchstzahl noch die „letzte Karte“ verletzt wird.
                let id = if cards::active_count(&transaction, &actor.user_id)?
                    < cards::MAX_ACTIVE_CARDS
                {
                    let id = cards::insert(
                        &transaction,
                        &actor.user_id,
                        &mac,
                        key.id(),
                        &actor.user_id,
                    )?;
                    revoke(&transaction)?;
                    id
                } else {
                    revoke(&transaction)?;
                    cards::insert(&transaction, &actor.user_id, &mac, key.id(), &actor.user_id)?
                };
                users::record_event(
                    &transaction,
                    "karte_ersetzt",
                    Some(actor),
                    Some(&actor.user_id),
                    &format!("{card_record_id} -> {id}"),
                )?;
                transaction.commit().map_err(db_error)?;
                auth.end_session_of_card(card_record_id);
            }
            CardChange::Revoke { .. } => return Err(expired()),
        }
        Ok(())
    }

    /// Letzter Schritt des Erstzugangs: Schlüssel bestätigt → jetzt erst speichern.
    pub fn confirm_initial(
        &self,
        connection: &mut Connection,
        paths: &Paths,
        answers: &[String],
        now: Instant,
    ) -> Result<FlowView, String> {
        let flow = self.take(true, now)?;
        let (
            Kind::Initial {
                leader,
                keystore,
                dek,
            },
            Step::Confirm {
                card,
                recovery,
                challenge,
            },
        ) = (&flow.kind, &flow.step)
        else {
            self.put_back(flow);
            return Err("Bitte zuerst die Karte zweimal einlesen.".to_string());
        };
        let confirmed = answers.len() == 3
            && answers.iter().zip(challenge).all(|(answer, index)| {
                let typed: String = answer
                    .chars()
                    .filter(|c| !c.is_whitespace() && *c != '-')
                    .map(|c| match c.to_ascii_uppercase() {
                        'I' | 'L' => '1',
                        'O' => '0',
                        other => other,
                    })
                    .collect();
                recovery.group(*index) == Some(typed)
            });
        if !confirmed {
            self.put_back(flow);
            return Err(
                "Die Bestätigung stimmt nicht mit dem Wiederherstellungsschlüssel überein."
                    .to_string(),
            );
        }
        let card = parse(card)?;
        let key = CardKey::load_or_create(&paths.card_key)?;
        let mut updated = (**keystore).clone();
        updated.set_recovery(dek, recovery)?;
        let transaction = connection.transaction().map_err(db_error)?;
        if cards::leader_card_exists(&transaction)? {
            return Err("Es ist bereits eine Objektleiter-Karte registriert.".to_string());
        }
        users::verify_actor_is(&transaction, leader, Role::Objektleiter)?;
        let id = cards::insert(
            &transaction,
            &leader.user_id,
            &key.mac(card.normalized()),
            key.id(),
            &leader.user_id,
        )?;
        users::record_event(
            &transaction,
            "karte_erstregistriert",
            Some(leader),
            Some(&leader.user_id),
            &id,
        )?;
        users::record_event(
            &transaction,
            "wiederherstellungsschluessel_erneuert",
            Some(leader),
            Some(&leader.user_id),
            "",
        )?;
        // Erst die Schlüsseldatei (atomar), dann der Datenbank-Commit.
        updated.save(&paths.keystore)?;
        transaction.commit().map_err(db_error)?;
        Ok(FlowView::stage(Stage::Done))
    }
}
