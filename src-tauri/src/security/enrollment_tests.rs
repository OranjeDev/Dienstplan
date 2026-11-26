//! Tests der Erstregistrierung und Kartenverwaltung. Erfundene Daten, temporäre
//! Verzeichnisse, nie die echte Datenbank. DPAPI läuft echt (Windows).

use super::access::Role;
use super::auth::{AuthState, Clock};
use super::card_key::CardKey;
use super::cards;
use super::crypto::KdfParams;
use super::enrollment::*;
use super::keystore::Keystore;
use super::recovery_key::RecoveryKey;
use super::startup::check_database;
use super::test_mode;
use super::users;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use rusqlite::Connection;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PASSWORD: &str = "Altes-Passwort-lang-1";
const CARD_A: &str = "04AA11BB22";
const CARD_B: &str = "04BB33CC44";
const CARD_C: &str = "04CC55DD66";
const LEADER: &str = "leader-1";

struct Env {
    db: PathBuf,
    paths: Paths,
    conn: Connection,
    auth: AuthState,
    flow: EnrollmentState,
    old_recovery: RecoveryKey,
    now: Instant,
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-enroll-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Bestehende Installation aus der Passwort-Zeit: Konto in der Datenbank und
/// Schlüsseldatei mit Passworthülle (schwache KDF-Parameter nur im Test).
fn env(name: &str) -> Env {
    let dir = temp_dir(name);
    let db = dir.join("dienstplan.db");
    let mut conn = Connection::open(&db).unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    create_schema(&conn).unwrap();
    run_migrations(&mut conn, &dir.join("backups")).unwrap();
    users::insert_user(&conn, LEADER, "Anna Beispiel", Role::Objektleiter, false).unwrap();
    let (keystore, _, old_recovery) = Keystore::create(
        LEADER,
        "Anna Beispiel",
        Role::Objektleiter,
        PASSWORD,
        &KdfParams::FAST_FOR_TESTS,
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    let paths = Paths {
        keystore: db.with_extension("keystore"),
        card_key: db.with_extension("cardkey"),
    };
    keystore.save(&paths.keystore).unwrap();
    Env {
        db,
        paths,
        conn,
        auth: AuthState::new(),
        flow: EnrollmentState::default(),
        old_recovery,
        now: Instant::now(),
    }
}

impl Env {
    fn begin(&self, password: &str) -> Result<FlowView, String> {
        self.flow.begin_initial(
            &self.conn,
            &self.paths,
            password,
            None,
            &self.auth,
            self.now,
        )
    }

    fn scan_initial(&mut self, card: &str) -> Result<FlowView, String> {
        self.flow.scan(
            &mut self.conn,
            &self.paths,
            &self.auth,
            card,
            true,
            self.now,
        )
    }

    fn scan_change(&mut self, card: &str) -> Result<FlowView, String> {
        self.flow.scan(
            &mut self.conn,
            &self.paths,
            &self.auth,
            card,
            false,
            self.now,
        )
    }

    fn answers(view: &FlowView) -> Vec<String> {
        let key = view.recovery_key.clone().unwrap();
        let groups: Vec<&str> = key.split('-').collect();
        view.challenge_positions
            .iter()
            .map(|p| groups[p - 1].to_string())
            .collect()
    }

    /// Vollständige Erstregistrierung von CARD_A; liefert den neuen Schlüssel.
    fn register(&mut self) -> String {
        self.begin(PASSWORD).unwrap();
        self.scan_initial(CARD_A).unwrap();
        let view = self.scan_initial(CARD_A).unwrap();
        assert_eq!(view.stage, Stage::ConfirmRecovery);
        let done = self
            .flow
            .confirm_initial(&mut self.conn, &self.paths, &Env::answers(&view), self.now)
            .unwrap();
        assert_eq!(done.stage, Stage::Done);
        view.recovery_key.unwrap()
    }

    fn login(&self, card: &str) -> Result<(), String> {
        self.auth.logout();
        self.auth
            .card_login(&self.conn, &self.paths.card_key, card, None, &Clock::now())
            .map(|_| ())
    }

    fn actor(&self) -> super::access::Actor {
        self.auth.session().unwrap().0
    }

    fn begin_change(&self, action: CardChange) -> Result<FlowView, String> {
        self.flow
            .begin_change(&self.conn, &self.actor(), action, self.now)
    }

    fn active_cards(&self) -> Vec<cards::CardRecord> {
        cards::list(&self.conn, LEADER)
            .unwrap()
            .into_iter()
            .filter(|c| c.active)
            .collect()
    }

    fn dump(&self) -> String {
        self.conn
            .query_row(
                "SELECT COALESCE((SELECT group_concat(kind || detail, '|') FROM security_events), '') || \
                 COALESCE((SELECT group_concat(card_hmac || revoke_reason, '|') FROM card_credentials), '')",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// Meldet mit CARD_A an und lernt CARD_B als Zweitkarte an.
    fn add_second(&mut self) {
        self.login(CARD_A).unwrap();
        self.begin_change(CardChange::Add).unwrap();
        assert_eq!(self.scan_change(CARD_A).unwrap().stage, Stage::FirstScan);
        self.scan_change(CARD_B).unwrap();
        assert_eq!(self.scan_change(CARD_B).unwrap().stage, Stage::Done);
    }
}

// ---------------------------------------------------------------------------
// Erstzugang
// ---------------------------------------------------------------------------
#[test]
fn a_wrong_password_is_rejected_with_a_growing_wait_and_writes_nothing() {
    let e = env("wrong-password");
    let keystore_before = std::fs::read(&e.paths.keystore).unwrap();
    assert_eq!(
        e.begin("falsches-passwort-123").unwrap_err(),
        "Das Passwort ist falsch."
    );
    assert!(e
        .begin(PASSWORD)
        .unwrap_err()
        .contains("Zu viele Fehlversuche"));
    assert_eq!(std::fs::read(&e.paths.keystore).unwrap(), keystore_before);
    assert!(!e.paths.card_key.exists());
    assert!(!cards::leader_card_exists(&e.conn).unwrap());
    // Nach der Wartezeit funktioniert das richtige Passwort.
    let later = e.now + Duration::from_secs(5);
    assert!(e
        .flow
        .begin_initial(&e.conn, &e.paths, PASSWORD, None, &e.auth, later)
        .is_ok());
    assert!(!e.dump().contains("falsches-passwort-123"));
}

#[test]
fn two_different_scans_restart_the_reading_and_register_nothing() {
    let mut e = env("mismatch");
    e.begin(PASSWORD).unwrap();
    assert_eq!(e.scan_initial(CARD_A).unwrap().stage, Stage::SecondScan);
    let view = e.scan_initial(CARD_B).unwrap();
    assert!(view.mismatch);
    assert_eq!(view.stage, Stage::FirstScan);
    // Auch nur eine abweichende Schreibweise gilt nicht als identisch.
    e.scan_initial(CARD_A).unwrap();
    assert!(e.scan_initial(&CARD_A.to_lowercase()).unwrap().mismatch);
    assert!(!cards::leader_card_exists(&e.conn).unwrap());
    assert!(!e.paths.card_key.exists());
}

#[test]
fn successful_registration_stores_only_the_mac_and_replaces_the_recovery_key() {
    let mut e = env("success");
    e.begin(PASSWORD).unwrap();
    e.scan_initial(CARD_A).unwrap();
    let view = e.scan_initial(CARD_A).unwrap();
    let new_key = view.recovery_key.clone().unwrap();
    // Vor der Bestätigung ist nichts gespeichert; falsche Bestätigung ändert nichts.
    assert!(!cards::leader_card_exists(&e.conn).unwrap());
    let wrong = vec!["AAAA".to_string(); 3];
    assert!(e
        .flow
        .confirm_initial(&mut e.conn, &e.paths, &wrong, e.now)
        .is_err());
    assert!(!cards::leader_card_exists(&e.conn).unwrap());
    e.flow
        .confirm_initial(&mut e.conn, &e.paths, &Env::answers(&view), e.now)
        .unwrap();

    let keystore = Keystore::load(&e.paths.keystore).unwrap().unwrap();
    let key = RecoveryKey::parse(&new_key).unwrap();
    assert!(
        keystore.unlock_recovery(&key).is_ok(),
        "neuer Schlüssel gilt"
    );
    assert!(
        keystore.unlock_recovery(&e.old_recovery).is_err(),
        "alter Schlüssel ungültig"
    );
    assert!(
        keystore.unlock("Anna Beispiel", PASSWORD, u64::MAX).is_ok(),
        "Passworthülle unverändert"
    );

    let stored = e.dump();
    for secret in [CARD_A, PASSWORD, new_key.as_str()] {
        assert!(!stored.contains(secret), "Geheimnis gespeichert");
    }
    assert!(stored.contains("karte_erstregistriert"));
    let key_file = std::fs::read_to_string(&e.paths.card_key).unwrap();
    assert!(!key_file.contains(CARD_A));

    // Normale Anmeldung mit der Karte; andere Karten bleiben abgewiesen.
    e.login(CARD_A).unwrap();
    assert_eq!(e.actor().user_id, LEADER);
    e.login(&CARD_A.to_lowercase()).unwrap();
    assert!(e
        .login(CARD_B)
        .unwrap_err()
        .contains("nicht freigeschaltet"));
    assert!(e.auth.session().is_none());
    // Der Erstzugang ist geschlossen.
    e.auth.logout();
    assert!(e.begin(PASSWORD).unwrap_err().contains("geschlossen"));
}

#[test]
fn the_test_mode_never_registers_cards() {
    let e = env("testmode");
    let error = e
        .flow
        .begin_initial(
            &e.conn,
            &e.paths,
            PASSWORD,
            Some(test_mode::for_tests()),
            &e.auth,
            e.now,
        )
        .unwrap_err();
    assert!(error.contains("Testmodus"));
    let error = e
        .flow
        .begin_change(&e.conn, &test_mode::test_admin(), CardChange::Add, e.now)
        .unwrap_err();
    assert!(error.contains("Testmodus"));
    assert!(!e.paths.card_key.exists());
}

#[test]
fn a_cancelled_or_expired_flow_accepts_no_scans() {
    let mut e = env("expiry");
    assert!(
        e.scan_initial(CARD_A).is_err(),
        "ohne Passwortprüfung kein Einlesen"
    );
    e.begin(PASSWORD).unwrap();
    e.flow.cancel();
    assert!(e.scan_initial(CARD_A).is_err());
    e.begin(PASSWORD).unwrap();
    let late = e.now + FLOW_TIMEOUT + Duration::from_secs(1);
    assert!(e
        .flow
        .scan(&mut e.conn, &e.paths, &e.auth, CARD_A, true, late)
        .is_err());
    // Ein Verwaltungsaufruf kann den Erstzugang nicht fortsetzen.
    e.begin(PASSWORD).unwrap();
    assert!(e.scan_change(CARD_A).is_err());
}

// ---------------------------------------------------------------------------
// Kartenverwaltung
// ---------------------------------------------------------------------------
#[test]
fn a_second_card_needs_the_own_card_and_a_third_is_refused() {
    let mut e = env("second");
    e.register();
    e.login(CARD_A).unwrap();
    e.begin_change(CardChange::Add).unwrap();
    assert!(e
        .scan_change(CARD_C)
        .unwrap_err()
        .contains("mit der Sie angemeldet sind"));
    e.scan_change(CARD_A).unwrap();
    // Bereits registrierte Karte: abgewiesen.
    assert!(e
        .scan_change(CARD_A)
        .unwrap_err()
        .contains("bereits registriert"));
    e.scan_change(CARD_B).unwrap();
    assert_eq!(e.scan_change(CARD_B).unwrap().stage, Stage::Done);
    assert_eq!(e.active_cards().len(), 2);
    e.login(CARD_B).unwrap();
    assert!(e
        .begin_change(CardChange::Add)
        .unwrap_err()
        .contains("zwei Karten"));
    let third = cards::insert(&e.conn, LEADER, "direkt", "k", LEADER);
    assert!(
        third.is_err(),
        "auch die Datenbank verhindert die dritte Karte"
    );
}

#[test]
fn a_lost_card_can_be_revoked_stays_revoked_and_the_last_one_is_protected() {
    let mut e = env("revoke");
    e.register();
    e.add_second();
    let second = e.active_cards()[1].id.clone();
    e.login(CARD_A).unwrap();
    e.begin_change(CardChange::Revoke {
        card_record_id: second.clone(),
    })
    .unwrap();
    assert_eq!(e.scan_change(CARD_A).unwrap().stage, Stage::Done);
    assert!(e.login(CARD_B).is_err(), "gesperrte Karte");
    e.login(CARD_A).unwrap();
    // Wiedergefunden: nicht erneut anlernbar.
    e.begin_change(CardChange::Add).unwrap();
    e.scan_change(CARD_A).unwrap();
    assert!(e
        .scan_change(CARD_B)
        .unwrap_err()
        .contains("bereits registriert"));
    e.flow.cancel();
    // Die letzte Karte ist geschützt – im Ablauf und in der Datenbank.
    let last = e.active_cards()[0].id.clone();
    assert!(e
        .begin_change(CardChange::Revoke {
            card_record_id: last.clone()
        })
        .unwrap_err()
        .contains("letzte Karte"));
    assert!(cards::revoke(&e.conn, &last, LEADER, LEADER, "x").is_err());
    assert!(e.conn.execute("DELETE FROM card_credentials", []).is_err());
    assert!(e
        .conn
        .execute(
            "UPDATE card_credentials SET status = 'aktiv' WHERE id = ?1",
            [&second]
        )
        .is_err());
}

#[test]
fn replacing_the_own_card_ends_the_session_and_switches_access() {
    let mut e = env("replace");
    e.register();
    e.login(CARD_A).unwrap();
    let old = e.active_cards()[0].id.clone();
    e.begin_change(CardChange::Replace {
        card_record_id: old,
    })
    .unwrap();
    e.scan_change(CARD_A).unwrap();
    e.scan_change(CARD_C).unwrap();
    assert_eq!(e.scan_change(CARD_C).unwrap().stage, Stage::Done);
    assert!(
        e.auth.session().is_none(),
        "Sitzung der ersetzten Karte beendet"
    );
    assert!(e.login(CARD_A).is_err());
    e.login(CARD_C).unwrap();
    assert_eq!(e.active_cards().len(), 1);
}

#[test]
fn replacing_one_of_two_cards_respects_both_limits() {
    let mut e = env("replace-two");
    e.register();
    e.add_second();
    let second = e.active_cards()[1].id.clone();
    e.login(CARD_A).unwrap();
    e.begin_change(CardChange::Replace {
        card_record_id: second,
    })
    .unwrap();
    e.scan_change(CARD_A).unwrap();
    e.scan_change(CARD_C).unwrap();
    assert_eq!(e.scan_change(CARD_C).unwrap().stage, Stage::Done);
    assert_eq!(e.active_cards().len(), 2);
    assert!(e.login(CARD_B).is_err());
    e.login(CARD_C).unwrap();
}

// ---------------------------------------------------------------------------
// Fehlende und beschädigte Dateien
// ---------------------------------------------------------------------------
#[test]
fn a_missing_or_damaged_keystore_blocks_the_first_access_and_creates_nothing() {
    let e = env("no-keystore");
    std::fs::write(&e.paths.keystore, "{ kaputt").unwrap();
    assert!(e.begin(PASSWORD).unwrap_err().contains("beschädigt"));
    assert_eq!(
        std::fs::read_to_string(&e.paths.keystore).unwrap(),
        "{ kaputt"
    );
    std::fs::remove_file(&e.paths.keystore).unwrap();
    assert!(e.begin(PASSWORD).unwrap_err().contains("fehlt"));
    assert!(!e.paths.keystore.exists(), "nichts neu angelegt");
    assert!(!e.paths.card_key.exists());
}

#[test]
fn a_damaged_or_missing_card_key_never_grants_access_and_is_not_replaced() {
    let mut e = env("bad-cardkey");
    e.register();
    let original = std::fs::read(&e.paths.card_key).unwrap();
    std::fs::write(&e.paths.card_key, "{ kaputt").unwrap();
    assert!(e.login(CARD_A).unwrap_err().contains("beschädigt"));
    assert!(CardKey::load_or_create(&e.paths.card_key).is_err());
    assert_eq!(
        std::fs::read_to_string(&e.paths.card_key).unwrap(),
        "{ kaputt"
    );
    std::fs::remove_file(&e.paths.card_key).unwrap();
    assert!(e
        .login(CARD_A)
        .unwrap_err()
        .contains("nicht freigeschaltet"));
    assert!(
        !e.paths.card_key.exists(),
        "die Anmeldung legt nie einen Schlüssel an"
    );
    // Die registrierte Karte bleibt: kein neuer Erstzugang durch Löschen der Datei.
    assert!(e.begin(PASSWORD).unwrap_err().contains("geschlossen"));
    std::fs::write(&e.paths.card_key, original).unwrap();
    e.login(CARD_A).unwrap();
}

#[test]
fn startup_never_replaces_a_missing_or_damaged_database() {
    let fresh = temp_dir("fresh");
    assert!(
        check_database(&fresh.join("dienstplan.db")).is_ok(),
        "echte Erstinstallation"
    );

    let e = env("startup");
    let db = e.db.clone();
    drop(e.conn);
    assert!(check_database(&db).is_ok());
    std::fs::write(&db, b"das ist keine Datenbank").unwrap();
    assert!(check_database(&db).unwrap_err().contains("beschädigt"));
    std::fs::write(&db, b"").unwrap();
    assert!(check_database(&db).is_err());
    std::fs::remove_file(&db).unwrap();
    assert!(
        check_database(&db).unwrap_err().contains("fehlt"),
        "Schlüsseldatei vorhanden"
    );
    assert!(!db.exists());
}
