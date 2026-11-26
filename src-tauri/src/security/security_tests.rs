//! Tests der Ausweis-Anmeldung, Sitzung und Berechtigungen.
//! Nur erfundene Daten und temporäre Verzeichnisse – nie die echte Datenbank.

use super::access::*;
use super::auth::*;
use super::card::CardId;
use super::crypto::{self, KdfParams};
use super::keystore::Keystore;
use super::recovery_key::RecoveryKey;
use super::test_mode::{self, TEST_ADMIN_ID};
use super::users;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use rusqlite::{params, Connection};
use std::time::{SystemTime, UNIX_EPOCH};

const CARD: &str = "04A1B2C3D4";

fn database(name: &str) -> Connection {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-card-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut connection = Connection::open(dir.join("test.db")).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    create_schema(&connection).unwrap();
    run_migrations(&mut connection, &dir.join("backups")).unwrap();
    connection
}

fn key_path(c: &Connection) -> std::path::PathBuf {
    std::path::Path::new(c.path().unwrap()).with_extension("cardkey")
}

fn test_login(
    state: &AuthState,
    c: &Connection,
    card: &str,
    clock: &Clock,
) -> Result<SessionView, String> {
    state.card_login(c, &key_path(c), card, Some(test_mode::for_tests()), clock)
}

fn event_text(c: &Connection) -> String {
    c.query_row(
        "SELECT COALESCE(group_concat(kind || COALESCE(actor_username, '') || detail, '|'), '') FROM security_events",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

// ---------------------------------------------------------------------------
// Ausweis-Anmeldung
// ---------------------------------------------------------------------------
#[test]
fn in_test_mode_any_valid_card_logs_in_as_admin() {
    let c = database("testmode");
    for card in [CARD, "0000", "ZZZZ9999", "123456789012345678901234"] {
        let state = AuthState::new();
        let clock = Clock::now();
        let view = test_login(&state, &c, card, &clock).unwrap();
        assert_eq!(view.user_id, TEST_ADMIN_ID);
        assert_eq!(view.role, Role::Objektleiter);
        assert!(view.permissions.plan && view.permissions.release);
        assert!(state.require_at(Capability::Plan, &clock).is_ok());
    }
    // Der Testmodus hinterlässt nichts in der Datenbank.
    assert_eq!(event_text(&c), "");
    let accounts: i64 = c
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .unwrap();
    assert_eq!(accounts, 0);
}

#[test]
fn without_test_mode_every_card_is_rejected_and_never_logged_with_its_number() {
    let c = database("rejected");
    let state = AuthState::new();
    let clock = Clock::now();
    let error = state
        .card_login(&c, &key_path(&c), CARD, None, &clock)
        .unwrap_err();
    assert!(error.contains("nicht freigeschaltet"), "{error}");
    assert!(!error.contains(CARD));
    assert!(
        state.require_at(Capability::Session, &clock).is_err(),
        "keine Sitzung"
    );
    let log = event_text(&c);
    assert!(log.contains("ausweis_abgewiesen"));
    assert!(!log.contains(CARD), "die Kennung wird nicht protokolliert");
}

#[test]
fn empty_incomplete_and_malformed_input_never_logs_in_even_in_test_mode() {
    let c = database("invalid");
    let state = AuthState::new();
    let clock = Clock::now();
    let too_long = "1".repeat(65);
    for input in [
        "",
        "   ",
        "1",
        "123",
        "12 34",
        "12;34",
        "abc\u{0}d",
        "ä1234",
        too_long.as_str(),
    ] {
        assert!(test_login(&state, &c, input, &clock).is_err(), "{input:?}");
        assert!(
            state.require_at(Capability::Session, &clock).is_err(),
            "{input:?}"
        );
    }
}

#[test]
fn card_ids_are_validated_and_never_printed() {
    assert!(CardId::parse("04a1b2c3").is_ok());
    assert_eq!(
        CardId::parse("04a1b2c3\r\n").unwrap().normalized(),
        "04A1B2C3"
    );
    assert!(CardId::parse("").is_err());
    let debug = format!("{:?}", CardId::parse(CARD).unwrap());
    assert!(!debug.contains(CARD), "{debug}");
}

#[test]
fn one_card_presentation_creates_only_one_session_even_in_parallel() {
    let c = database("parallel");
    let state = AuthState::new();
    let clock = Clock::now();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let state = state.clone();
            let path = c.path().unwrap().to_string();
            std::thread::spawn(move || {
                let c = Connection::open(path).unwrap();
                state
                    .card_login(
                        &c,
                        &key_path(&c),
                        CARD,
                        Some(test_mode::for_tests()),
                        &clock,
                    )
                    .is_ok()
            })
        })
        .collect();
    let successes = handles
        .into_iter()
        .filter_map(|h| h.join().ok())
        .filter(|ok| *ok)
        .count();
    assert_eq!(successes, 1);
}

#[test]
fn the_status_reports_the_test_mode_and_no_secret() {
    let c = database("status");
    let state = AuthState::new();
    let clock = Clock::now();
    assert!(!state.status(None, &clock).test_mode);
    assert!(state.status(Some(test_mode::for_tests()), &clock).test_mode);
    test_login(&state, &c, CARD, &clock).unwrap();
    let json = serde_json::to_string(&state.status(None, &clock)).unwrap();
    assert!(!json.contains(CARD));
    assert!(!json.to_lowercase().contains("token"));
}

// ---------------------------------------------------------------------------
// Sitzung und Berechtigungen
// ---------------------------------------------------------------------------
#[test]
fn logout_ends_the_session_and_a_new_card_can_log_in() {
    let c = database("logout");
    let state = AuthState::new();
    let clock = Clock::now();
    test_login(&state, &c, CARD, &clock).unwrap();
    assert!(
        test_login(&state, &c, CARD, &clock).is_err(),
        "bereits angemeldet"
    );
    state.logout();
    assert!(state.require_at(Capability::Session, &clock).is_err());
    assert!(test_login(&state, &c, CARD, &clock).is_ok());
}

#[test]
fn an_idle_session_expires_after_15_minutes() {
    let c = database("expiry");
    let state = AuthState::new();
    let clock = Clock::now();
    test_login(&state, &c, CARD, &clock).unwrap();
    assert!(state
        .require_at(Capability::Plan, &clock.plus(14 * 60))
        .is_ok());
    let last = clock.plus(14 * 60);
    let error = state
        .require_at(Capability::Plan, &last.plus(15 * 60))
        .unwrap_err();
    assert!(
        error.starts_with(ERR_LOGIN_REQUIRED) && error.contains("abgelaufen"),
        "{error}"
    );
    assert!(state.status(None, &last.plus(15 * 60)).session.is_none());
}

#[test]
fn the_session_timeout_comes_from_the_settings_with_safe_bounds() {
    let c = database("timeout");
    c.execute(
        "INSERT INTO app_settings (key, value) VALUES ('session_timeout_minutes', '5')",
        [],
    )
    .unwrap();
    let state = AuthState::new();
    let clock = Clock::now();
    test_login(&state, &c, CARD, &clock).unwrap();
    assert!(state
        .require_at(Capability::Plan, &clock.plus(4 * 60))
        .is_ok());
    assert!(state
        .require_at(Capability::Plan, &clock.plus(9 * 60))
        .is_err());
    c.execute("UPDATE app_settings SET value = '0'", [])
        .unwrap();
    test_login(&state, &c, CARD, &clock).unwrap();
    assert!(state
        .require_at(Capability::Plan, &clock.plus(14 * 60))
        .is_ok());
}

#[test]
fn calls_without_a_session_are_rejected_for_every_capability() {
    let state = AuthState::new();
    let clock = Clock::now();
    for capability in [
        Capability::Session,
        Capability::Plan,
        Capability::Release,
        Capability::ManageUsers,
        Capability::Security,
    ] {
        let error = state.require_at(capability, &clock).unwrap_err();
        assert!(error.starts_with(ERR_LOGIN_REQUIRED), "{error}");
    }
}

#[test]
fn role_capabilities_are_unchanged() {
    for capability in [
        Capability::Session,
        Capability::Plan,
        Capability::Release,
        Capability::ManageUsers,
        Capability::Security,
    ] {
        assert!(Role::Objektleiter.allows(capability));
    }
    assert!(Role::Dienstplanverantwortlicher.allows(Capability::Plan));
    for capability in [
        Capability::Release,
        Capability::ManageUsers,
        Capability::Security,
    ] {
        assert!(!Role::Dienstplanverantwortlicher.allows(capability));
    }
}

#[test]
fn every_registered_command_is_in_the_access_matrix_and_checks_its_capability() {
    let lib = include_str!("../lib.rs");
    let start = lib.find("generate_handler![").expect("Handlerliste");
    let end = lib[start..].find(']').unwrap() + start;
    let registered: Vec<String> = lib[start + "generate_handler![".len()..end]
        .split(',')
        .map(|item| item.trim().rsplit("::").next().unwrap_or("").to_string())
        .filter(|name| !name.is_empty())
        .collect();
    assert_eq!(
        registered.len(),
        64,
        "52 fachliche und 12 Anmelde-/Karten-Commands"
    );
    for name in &registered {
        assert!(
            access_of(name).is_some(),
            "Command {name} fehlt in der Rechtematrix"
        );
    }
    for (name, _) in COMMAND_ACCESS {
        assert!(
            registered.iter().any(|r| r == name),
            "Matrix enthält nicht registrierten Command {name}"
        );
    }
    // Der Passwort-Login ist vollständig entfernt.
    for gone in [
        "auth_login_command",
        "auth_begin_setup_command",
        "auth_recover_command",
        "auth_change_password_command",
        "auth_create_user_command",
        "greet",
    ] {
        assert!(!registered.iter().any(|n| n == gone), "{gone}");
    }

    let sources: [&str; 7] = [
        include_str!("../database.rs"),
        include_str!("../scheduler/commands.rs"),
        include_str!("../scheduler/catalog_commands.rs"),
        include_str!("../scheduler/permission_commands.rs"),
        include_str!("../scheduler/vacation_commands.rs"),
        include_str!("../scheduler/release_commands.rs"),
        include_str!("commands.rs"),
    ];
    for (name, access) in COMMAND_ACCESS {
        let Access::Requires(capability) = access else {
            continue;
        };
        let pattern = format!("fn {name}(");
        let source = sources
            .iter()
            .find(|s| s.contains(&pattern))
            .unwrap_or_else(|| panic!("Quelle für {name}"));
        let rest = &source[source.find(&pattern).unwrap()..];
        let body = &rest[..rest[1..]
            .find("#[tauri::command]")
            .map(|i| i + 1)
            .unwrap_or(rest.len())];
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        let call = compact
            .find("guard(&auth,")
            .unwrap_or_else(|| panic!("{name}: keine Berechtigungsprüfung"));
        let after = &compact[call..];
        let short = format!("guard(&auth,Capability::{})", capability.name());
        let long = format!(
            "guard(&auth,crate::security::access::Capability::{})",
            capability.name()
        );
        assert!(
            after.starts_with(&short) || after.starts_with(&long),
            "{name}: erwartet {capability:?}"
        );
        if let Some(open) = compact.find("open_connection") {
            assert!(call < open, "{name}: Prüfung vor dem Datenbankzugriff");
        }
    }
}

#[test]
fn only_the_central_guard_decides_about_the_test_mode() {
    let commands = include_str!("commands.rs");
    assert_eq!(commands.matches("test_mode::current()").count(), 3);
    assert!(!commands.contains("for_tests"));
    assert!(
        !commands.contains("test_mode: bool"),
        "kein Schalter aus dem Frontend"
    );
    let release = include_str!("../scheduler/release_commands.rs");
    assert_eq!(
        release
            .matches("refuse_release_in_test_mode(&actor)?;")
            .count(),
        3
    );
}

// ---------------------------------------------------------------------------
// Datenbank-Absicherung der Konten (Migration v5, unverändert)
// ---------------------------------------------------------------------------
#[test]
fn account_constraints_and_the_security_log_stay_protected() {
    let c = database("constraints");
    users::insert_user(&c, "a", "Anna", Role::Objektleiter, false).unwrap();
    users::insert_user(&c, "b", "Berta", Role::Dienstplanverantwortlicher, false).unwrap();
    assert!(users::insert_user(&c, "x", "Carla", Role::Objektleiter, false).is_err());
    assert!(c
        .execute("UPDATE users SET active = 0 WHERE id = 'a'", [])
        .is_err());
    assert!(c.execute("DELETE FROM users", []).is_err());
    assert!(c
        .execute("UPDATE users SET role = 'objektleiter' WHERE id = 'b'", [])
        .is_err());
    users::record_event(&c, "test", None, None, "").unwrap();
    assert!(c.execute("DELETE FROM security_events", []).is_err());
    assert!(c
        .execute("UPDATE security_events SET detail = ?1", params!["x"])
        .is_err());
}

// ---------------------------------------------------------------------------
// Ruhende Schlüsselbausteine (nicht mehr vom Login verwendet)
// ---------------------------------------------------------------------------
#[test]
fn the_dormant_key_envelopes_still_work() {
    let params = KdfParams::FAST_FOR_TESTS;
    let (store, dek, recovery) = Keystore::create(
        "u1",
        "Anna",
        Role::Objektleiter,
        "Ein-sehr-langes-Passwort-1",
        &params,
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    let (_, opened) = store
        .unlock("anna", "Ein-sehr-langes-Passwort-1", 0)
        .unwrap();
    assert_eq!(opened.as_ref(), dek.as_ref());
    assert_eq!(
        store.unlock_recovery(&recovery).unwrap().as_ref(),
        dek.as_ref()
    );
    assert!(store
        .unlock_recovery(&RecoveryKey::generate().unwrap())
        .is_err());
    let mut promoted = store.clone();
    promoted.users[0].role = Role::Dienstplanverantwortlicher;
    assert!(promoted
        .unlock("Anna", "Ein-sehr-langes-Passwort-1", 0)
        .is_err());
    let text = recovery.display();
    assert_eq!(RecoveryKey::parse(&text).unwrap().bytes(), recovery.bytes());
    let key = crypto::random_key().unwrap();
    let sealed = crypto::seal(&key, b"aad", b"geheim").unwrap();
    assert!(crypto::open(&key, b"anders", &sealed.nonce, &sealed.ciphertext).is_err());
}
