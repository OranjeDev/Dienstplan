//! Tests der lokalen Benutzerverwaltung (Phase 7 / Schritt 6, Phase 1).
//! Nur erfundene Daten und temporäre Verzeichnisse – nie die echte Datenbank,
//! nie ein echter Schlüssel. Argon2id läuft hier mit schwachen Testparametern.

use super::access::*;
use super::auth::*;
use super::crypto::{self, KdfParams};
use super::keystore::{Keystore, UnlockError};
use super::recovery_key::RecoveryKey;
use super::users;
use crate::database::create_schema;
use crate::migrations::run_migrations;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PW_LEADER: &str = "Ein-sehr-langes-Passwort-1";
const PW_PLANNER: &str = "Planer-Passwort-lang-2";
const PW_NEW: &str = "Neues-langes-Passwort-3";

fn cfg() -> AuthConfig {
    AuthConfig {
        kdf: KdfParams::FAST_FOR_TESTS,
        default_timeout: Duration::from_secs(15 * 60),
    }
}

struct Env {
    conn: Connection,
    ks: PathBuf,
    dir: PathBuf,
    state: AuthState,
    clock: Clock,
}

fn env(name: &str) -> Env {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dienstplan-sec-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut conn = Connection::open(dir.join("test.db")).unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    create_schema(&conn).unwrap();
    run_migrations(&mut conn, &dir.join("backups")).unwrap();
    Env {
        conn,
        ks: dir.join("test.keystore"),
        dir,
        state: AuthState::new(),
        clock: Clock::now(),
    }
}

/// Richtet den Objektleiter ein und gibt den Wiederherstellungsschlüssel zurück.
fn setup(e: &mut Env) -> String {
    let challenge = e
        .state
        .begin_setup(
            &e.ks,
            &e.conn,
            "Anna Beispiel",
            PW_LEADER,
            PW_LEADER,
            &cfg(),
            &e.clock,
        )
        .unwrap();
    let groups: Vec<&str> = challenge.recovery_key.split('-').collect();
    let answers: Vec<String> = challenge
        .challenge_positions
        .iter()
        .map(|p| groups[p - 1].to_string())
        .collect();
    e.state
        .complete_setup(&e.ks, &mut e.conn, &answers, &cfg(), &e.clock)
        .unwrap();
    challenge.recovery_key
}

fn login(e: &Env, name: &str, pw: &str) -> Result<SessionView, String> {
    e.state.login(&e.ks, &e.conn, name, pw, &cfg(), &e.clock)
}

/// Objektleiter eingerichtet, Dienstplanverantwortlicher angelegt, beide abgemeldet.
fn with_two_accounts(name: &str) -> (Env, String) {
    let mut e = env(name);
    let recovery = setup(&mut e);
    e.state
        .create_user(
            &e.ks,
            &mut e.conn,
            "Berta Planung",
            PW_PLANNER,
            PW_PLANNER,
            &cfg(),
            &e.clock,
        )
        .unwrap();
    e.state.logout(&e.conn).unwrap();
    (e, recovery)
}

fn user_id(e: &Env, name: &str) -> String {
    e.conn
        .query_row(
            "SELECT id FROM users WHERE username = ?1",
            params![name],
            |r| r.get(0),
        )
        .unwrap()
}

// ---------------------------------------------------------------------------
// Anmeldung
// ---------------------------------------------------------------------------
#[test]
fn login_with_correct_credentials_creates_a_backend_session() {
    let (e, _) = with_two_accounts("login-ok");
    assert!(
        e.state.require_at(Capability::Plan, &e.clock).is_err(),
        "vor der Anmeldung keine Sitzung"
    );
    let view = login(&e, "anna beispiel", PW_LEADER).unwrap();
    assert_eq!(view.role, Role::Objektleiter);
    assert!(view.permissions.release && view.permissions.manage_users);
    let actor = e.state.require_at(Capability::Plan, &e.clock).unwrap();
    assert_eq!(actor.username, "Anna Beispiel");
    let last: Option<String> = e
        .conn
        .query_row(
            "SELECT last_login_at FROM users WHERE username = 'Anna Beispiel'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(last.is_some());
}

#[test]
fn wrong_password_unknown_user_and_empty_password_are_rejected_alike() {
    let (e, _) = with_two_accounts("login-bad");
    let wrong = login(&e, "Anna Beispiel", "Falsches-langes-Passwort-9").unwrap_err();
    let unknown = login(&e, "Niemand Unbekannt", PW_LEADER).unwrap_err();
    assert_eq!(wrong, unknown, "keine Auskunft, ob der Name existiert");
    assert!(login(&e, "Anna Beispiel", "").is_err(), "leeres Passwort");
    assert!(
        e.state.require_at(Capability::Session, &e.clock).is_err(),
        "keine Sitzung entstanden"
    );
}

#[test]
fn repeated_failures_cause_a_growing_wait_and_success_resets_it() {
    let (e, _) = with_two_accounts("login-throttle");
    assert!(login(&e, "Anna Beispiel", "Falsches-langes-Passwort-9").is_err());
    let blocked = login(&e, "Anna Beispiel", PW_LEADER).unwrap_err();
    assert!(blocked.contains("Zu viele Fehlversuche"), "{blocked}");
    // Nach Ablauf der Wartezeit klappt die Anmeldung wieder.
    let later = e.clock.plus(5);
    e.state
        .login(&e.ks, &e.conn, "Anna Beispiel", PW_LEADER, &cfg(), &later)
        .unwrap();
    let ks = Keystore::load(&e.ks).unwrap().unwrap();
    assert_eq!(
        ks.slot_by_username("Anna Beispiel")
            .unwrap()
            .failed_attempts,
        0
    );
}

#[test]
fn password_rules_enforce_14_characters() {
    assert!(validate_password("a", "", "").is_err());
    assert!(validate_password("a", "   ", "   ").is_err());
    assert!(
        validate_password("a", "1234567890123", "1234567890123").is_err(),
        "13 Zeichen"
    );
    assert!(validate_password("a", "Ein-gutes-Passwort", "Ein-gutes-Passwort").is_ok());
    assert!(
        validate_password("a", "Ein-gutes-Passwort", "anderes").is_err(),
        "Bestätigung"
    );
    assert!(validate_password("a", &"x".repeat(129), &"x".repeat(129)).is_err());
    assert!(validate_password("a", "aaaaaaaaaaaaaaaa", "aaaaaaaaaaaaaaaa").is_err());
    assert!(validate_password(
        "Anna-Beispiel-Lang",
        "anna-beispiel-lang",
        "anna-beispiel-lang"
    )
    .is_err());
    // Auch bei der Einrichtung.
    let e = env("pw-setup");
    assert!(e
        .state
        .begin_setup(&e.ks, &e.conn, "Anna", "kurz", "kurz", &cfg(), &e.clock)
        .is_err());
}

// ---------------------------------------------------------------------------
// Einrichtung
// ---------------------------------------------------------------------------
#[test]
fn nothing_is_written_before_the_recovery_key_is_confirmed() {
    let e = env("setup-pending");
    let status = e.state.status(&e.ks, &e.conn, &e.clock).unwrap();
    assert!(status.setup_required);
    let challenge = e
        .state
        .begin_setup(
            &e.ks,
            &e.conn,
            "Anna Beispiel",
            PW_LEADER,
            PW_LEADER,
            &cfg(),
            &e.clock,
        )
        .unwrap();
    assert!(!e.ks.exists(), "keine Schlüsseldatei vor der Bestätigung");
    let count: i64 = e
        .conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(challenge.challenge_positions.len(), 3);
    // Falsche Bestätigung wird abgewiesen und schreibt nichts.
    let mut e = e;
    let wrong = ["AAAA".to_string(), "AAAA".to_string(), "AAAA".to_string()];
    assert!(e
        .state
        .complete_setup(&e.ks, &mut e.conn, &wrong, &cfg(), &e.clock)
        .is_err());
    assert!(!e.ks.exists());
}

#[test]
fn setup_is_refused_when_accounts_exist_or_keystore_exists() {
    let mut e = env("setup-twice");
    setup(&mut e);
    assert!(e
        .state
        .begin_setup(&e.ks, &e.conn, "Mallory", PW_NEW, PW_NEW, &cfg(), &e.clock)
        .is_err());
    // Schlüsseldatei gelöscht: keine neue Einrichtung (sonst entstünde ein neuer Objektleiter).
    std::fs::remove_file(&e.ks).unwrap();
    let error = e
        .state
        .begin_setup(&e.ks, &e.conn, "Mallory", PW_NEW, PW_NEW, &cfg(), &e.clock)
        .unwrap_err();
    assert!(error.contains("Schlüsseldatei fehlt"), "{error}");
}

// ---------------------------------------------------------------------------
// Rollen und Berechtigungen
// ---------------------------------------------------------------------------
#[test]
fn leader_has_every_capability() {
    for capability in [
        Capability::Session,
        Capability::Plan,
        Capability::Release,
        Capability::ManageUsers,
        Capability::Security,
    ] {
        assert!(Role::Objektleiter.allows(capability), "{capability:?}");
    }
}

#[test]
fn planner_has_all_regular_capabilities_but_no_release_or_administration() {
    assert!(Role::Dienstplanverantwortlicher.allows(Capability::Plan));
    assert!(Role::Dienstplanverantwortlicher.allows(Capability::Session));
    for capability in [
        Capability::Release,
        Capability::ManageUsers,
        Capability::Security,
    ] {
        assert!(
            !Role::Dienstplanverantwortlicher.allows(capability),
            "{capability:?}"
        );
    }
    let (e, _) = with_two_accounts("planner-caps");
    // Einmalpasswort gilt noch: erst ändern.
    login(&e, "Berta Planung", PW_PLANNER).unwrap();
}

#[test]
fn planner_cannot_release_withdraw_or_manage_users_through_the_backend_guard() {
    let (mut e, _) = with_two_accounts("planner-guard");
    login(&e, "Berta Planung", PW_PLANNER).unwrap();
    e.state
        .change_own_password(
            &e.ks,
            &mut e.conn,
            PW_PLANNER,
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock,
        )
        .unwrap();
    assert!(e.state.require_at(Capability::Plan, &e.clock).is_ok());
    for capability in [
        Capability::Release,
        Capability::ManageUsers,
        Capability::Security,
    ] {
        let error = e.state.require_at(capability, &e.clock).unwrap_err();
        assert!(error.starts_with(ERR_FORBIDDEN), "{error}");
    }
    // Die Verwaltungsfunktionen selbst weisen den Aufruf ebenfalls ab.
    let leader_id = user_id(&e, "Anna Beispiel");
    assert!(e.state.list_users(&e.conn, &e.clock).is_err());
    assert!(e
        .state
        .create_user(
            &e.ks,
            &mut e.conn,
            "Mallory",
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock
        )
        .is_err());
    assert!(e
        .state
        .reset_password(
            &e.ks,
            &mut e.conn,
            &leader_id,
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock
        )
        .is_err());
    assert!(e
        .state
        .deactivate_user(&e.ks, &mut e.conn, &leader_id, &e.clock)
        .is_err());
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
fn every_registered_command_is_in_the_access_matrix_and_checks_its_capability() {
    let lib = include_str!("../lib.rs");
    let start = lib.find("generate_handler![").expect("Handlerliste");
    let end = lib[start..].find(']').unwrap() + start;
    let registered: Vec<String> = lib[start + "generate_handler![".len()..end]
        .split(',')
        .map(|item| item.trim().rsplit("::").next().unwrap_or("").to_string())
        .filter(|name| !name.is_empty())
        .collect();
    assert!(registered.len() >= 60, "{}", registered.len());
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
    assert!(
        !registered.iter().any(|n| n == "greet"),
        "Demo-Command muss entfernt sein"
    );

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
        let from = source.find(&pattern).unwrap();
        let rest = &source[from..];
        let body = &rest[..rest[1..]
            .find("#[tauri::command]")
            .map(|i| i + 1)
            .unwrap_or(rest.len())];
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        let call = compact
            .find("guard(&auth,")
            .unwrap_or_else(|| panic!("{name}: keine Berechtigungsprüfung"));
        let after = &compact[call..];
        let expected_short = format!("guard(&auth,Capability::{})", capability.name());
        let expected_long = format!(
            "guard(&auth,crate::security::access::Capability::{})",
            capability.name()
        );
        assert!(
            after.starts_with(&expected_short) || after.starts_with(&expected_long),
            "{name}: falsche Berechtigung (erwartet {capability:?})"
        );
        // Die Prüfung steht vor dem ersten Datenbankzugriff.
        if let Some(open) = compact.find("open_connection") {
            assert!(
                call < open,
                "{name}: Prüfung muss vor dem Datenbankzugriff stehen"
            );
        }
    }
}

#[test]
fn release_commands_take_no_identity_from_the_caller() {
    let source = include_str!("../scheduler/release_commands.rs");
    assert!(
        !source.contains("approver"),
        "Name darf kein Parameter mehr sein"
    );
    assert!(!source.contains("actor: String"));
    for command in [
        "approve_draft_release_command",
        "approve_plan_release_command",
        "withdraw_release_command",
    ] {
        assert_eq!(
            access_of(command),
            Some(Access::Requires(Capability::Release))
        );
    }
    for command in [
        "check_draft_release_command",
        "check_plan_release_command",
        "get_month_releases_command",
    ] {
        assert_eq!(
            access_of(command),
            Some(Access::Requires(Capability::Plan)),
            "{command}"
        );
    }
}

// ---------------------------------------------------------------------------
// Sitzungen
// ---------------------------------------------------------------------------
#[test]
fn logout_ends_the_session_completely() {
    let (e, _) = with_two_accounts("logout");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    e.state.logout(&e.conn).unwrap();
    assert!(e.state.require_at(Capability::Session, &e.clock).is_err());
    assert!(e
        .state
        .status(&e.ks, &e.conn, &e.clock)
        .unwrap()
        .session
        .is_none());
    // Danach ist eine neue Anmeldung wieder möglich.
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
}

#[test]
fn an_idle_session_expires_after_15_minutes_and_is_rejected() {
    let (e, _) = with_two_accounts("expiry");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    // Aktivität verlängert.
    assert!(e
        .state
        .require_at(Capability::Plan, &e.clock.plus(14 * 60))
        .is_ok());
    // 15 Minuten ohne Aktivität (gerechnet ab der letzten Aktivität).
    let last = e.clock.plus(14 * 60);
    let expired = last.plus(15 * 60);
    let error = e.state.require_at(Capability::Plan, &expired).unwrap_err();
    assert!(
        error.starts_with(ERR_LOGIN_REQUIRED) && error.contains("abgelaufen"),
        "{error}"
    );
    // Die abgelaufene Sitzung bleibt ungültig, auch wenn die Zeit nicht weiterläuft.
    assert!(e.state.require_at(Capability::Plan, &last).is_err());
    assert!(e
        .state
        .status(&e.ks, &e.conn, &expired)
        .unwrap()
        .session
        .is_none());
}

#[test]
fn the_session_timeout_comes_from_the_settings_with_safe_bounds() {
    let (e, _) = with_two_accounts("timeout-setting");
    e.conn
        .execute(
            "INSERT INTO app_settings (key, value) VALUES ('session_timeout_minutes', '5')",
            [],
        )
        .unwrap();
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    assert!(e
        .state
        .require_at(Capability::Plan, &e.clock.plus(4 * 60))
        .is_ok());
    assert!(e
        .state
        .require_at(Capability::Plan, &e.clock.plus(4 * 60).plus(5 * 60))
        .is_err());
    // Unsinnige Werte fallen auf den Standard zurück.
    e.conn
        .execute(
            "UPDATE app_settings SET value = '0' WHERE key = 'session_timeout_minutes'",
            [],
        )
        .unwrap();
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    assert!(e
        .state
        .require_at(Capability::Plan, &e.clock.plus(14 * 60))
        .is_ok());
}

#[test]
fn a_deactivated_account_cannot_get_a_session() {
    let (mut e, _) = with_two_accounts("deactivated");
    let planner = user_id(&e, "Berta Planung");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    e.state
        .deactivate_user(&e.ks, &mut e.conn, &planner, &e.clock)
        .unwrap();
    e.state.logout(&e.conn).unwrap();
    assert!(login(&e, "Berta Planung", PW_PLANNER).is_err());
    // Auch die Hülle ist weg: kryptografisch kein Zugang mehr.
    let ks = Keystore::load(&e.ks).unwrap().unwrap();
    assert!(ks.slot_by_username("Berta Planung").is_none());
    // Selbst wenn jemand die Datenbankzeile wieder auf aktiv setzen wollte: Trigger.
    assert!(e
        .conn
        .execute(
            "UPDATE users SET active = 1 WHERE id = ?1",
            params![planner]
        )
        .is_err());
}

#[test]
fn the_frontend_view_contains_no_token_key_or_secret() {
    let (e, _) = with_two_accounts("view");
    let view = login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    let json = serde_json::to_string(&view).unwrap().to_lowercase();
    for forbidden in ["token", "session", "dek", "key", "secret"] {
        assert!(!json.contains(forbidden), "{forbidden} in {json}");
    }
    let status = serde_json::to_string(&e.state.status(&e.ks, &e.conn, &e.clock).unwrap())
        .unwrap()
        .to_lowercase();
    for forbidden in ["token", "ciphertext", "nonce", "salt"] {
        assert!(!status.contains(forbidden), "{forbidden} in {status}");
    }
}

// ---------------------------------------------------------------------------
// Konten
// ---------------------------------------------------------------------------
#[test]
fn only_one_account_per_role_and_at_most_two_accounts() {
    let (mut e, _) = with_two_accounts("accounts");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    let error = e
        .state
        .create_user(
            &e.ks,
            &mut e.conn,
            "Carla Dritte",
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock,
        )
        .unwrap_err();
    assert!(error.contains("bereits einen aktiven"), "{error}");
    // Auch direkt in der Datenbank nicht umgehbar.
    assert!(users::insert_user(
        &e.conn,
        "x1",
        "Carla Dritte",
        Role::Dienstplanverantwortlicher,
        false
    )
    .is_err());
    assert!(users::insert_user(&e.conn, "x2", "Dora Leiter", Role::Objektleiter, false).is_err());
    let count: i64 = e
        .conn
        .query_row("SELECT COUNT(*) FROM users WHERE active = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 2);
}

#[test]
fn the_leader_cannot_be_deactivated_and_accounts_are_never_deleted() {
    let (mut e, _) = with_two_accounts("leader-safe");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    let leader = user_id(&e, "Anna Beispiel");
    assert!(e
        .state
        .deactivate_user(&e.ks, &mut e.conn, &leader, &e.clock)
        .is_err());
    assert!(e
        .conn
        .execute("UPDATE users SET active = 0 WHERE id = ?1", params![leader])
        .is_err());
    assert!(e.conn.execute("DELETE FROM users", []).is_err());
    assert!(e
        .conn
        .execute(
            "UPDATE users SET role = 'dienstplanverantwortlicher' WHERE id = ?1",
            params![leader]
        )
        .is_err());
    assert!(e
        .conn
        .execute(
            "UPDATE users SET username = 'Mallory' WHERE id = ?1",
            params![leader]
        )
        .is_err());
}

#[test]
fn duplicate_usernames_are_rejected_regardless_of_case() {
    let mut e = env("dupes");
    setup(&mut e);
    let error = e
        .state
        .create_user(
            &e.ks,
            &mut e.conn,
            "ANNA BEISPIEL",
            PW_PLANNER,
            PW_PLANNER,
            &cfg(),
            &e.clock,
        )
        .unwrap_err();
    assert!(error.contains("vergeben"), "{error}");
}

#[test]
fn the_leader_can_replace_a_deactivated_planner_and_history_stays_intact() {
    let (mut e, _) = with_two_accounts("replace");
    let old = user_id(&e, "Berta Planung");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    e.state
        .deactivate_user(&e.ks, &mut e.conn, &old, &e.clock)
        .unwrap();
    let fresh = e
        .state
        .create_user(
            &e.ks,
            &mut e.conn,
            "Clara Neu",
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock,
        )
        .unwrap();
    assert_eq!(fresh.role, Role::Dienstplanverantwortlicher);
    assert!(fresh.must_change_password);
    let all = e.state.list_users(&e.conn, &e.clock).unwrap();
    assert_eq!(
        all.len(),
        3,
        "das alte Konto bleibt als inaktive Zeile erhalten"
    );
    assert!(!all.iter().find(|u| u.id == old).unwrap().active);
}

#[test]
fn changing_ones_own_password_works_and_the_old_one_stops_working() {
    let (mut e, _) = with_two_accounts("change-pw");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    // Falsches bisheriges Passwort, zu kurzes neues, gleiches Passwort.
    assert!(e
        .state
        .change_own_password(
            &e.ks,
            &mut e.conn,
            "falsch-falsch-falsch",
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock
        )
        .is_err());
    assert!(e
        .state
        .change_own_password(
            &e.ks,
            &mut e.conn,
            PW_LEADER,
            "kurz",
            "kurz",
            &cfg(),
            &e.clock
        )
        .is_err());
    assert!(e
        .state
        .change_own_password(
            &e.ks,
            &mut e.conn,
            PW_LEADER,
            PW_LEADER,
            PW_LEADER,
            &cfg(),
            &e.clock
        )
        .is_err());
    e.state
        .change_own_password(
            &e.ks,
            &mut e.conn,
            PW_LEADER,
            PW_NEW,
            PW_NEW,
            &cfg(),
            // Der Fehlversuch davor hat eine kurze Wartezeit ausgelöst.
            &e.clock.plus(10),
        )
        .unwrap();
    e.state.logout(&e.conn).unwrap();
    let later = e.clock.plus(600);
    assert!(
        e.state
            .login(&e.ks, &e.conn, "Anna Beispiel", PW_LEADER, &cfg(), &later)
            .is_err(),
        "altes Passwort tot"
    );
    e.state
        .login(
            &e.ks,
            &e.conn,
            "Anna Beispiel",
            PW_NEW,
            &cfg(),
            &later.plus(600),
        )
        .unwrap();
}

#[test]
fn a_reset_password_must_be_changed_before_anything_else() {
    let (mut e, _) = with_two_accounts("reset");
    let planner = user_id(&e, "Berta Planung");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    e.state
        .reset_password(
            &e.ks,
            &mut e.conn,
            &planner,
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock,
        )
        .unwrap();
    e.state.logout(&e.conn).unwrap();
    let view = e
        .state
        .login(&e.ks, &e.conn, "Berta Planung", PW_NEW, &cfg(), &e.clock)
        .unwrap();
    assert!(view.must_change_password);
    let blocked = e.state.require_at(Capability::Plan, &e.clock).unwrap_err();
    assert!(blocked.starts_with(ERR_PASSWORD_CHANGE), "{blocked}");
    assert!(
        e.state.require_at(Capability::Session, &e.clock).is_ok(),
        "Passwort ändern bleibt möglich"
    );
    let third = "Drittes-langes-Passwort-4";
    e.state
        .change_own_password(&e.ks, &mut e.conn, PW_NEW, third, third, &cfg(), &e.clock)
        .unwrap();
    assert!(e.state.require_at(Capability::Plan, &e.clock).is_ok());
}

#[test]
fn only_the_planner_password_can_be_reset_by_the_leader() {
    let (mut e, _) = with_two_accounts("reset-target");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    let leader = user_id(&e, "Anna Beispiel");
    assert!(e
        .state
        .reset_password(
            &e.ks,
            &mut e.conn,
            &leader,
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock
        )
        .is_err());
    assert!(e
        .state
        .reset_password(
            &e.ks,
            &mut e.conn,
            "gibt-es-nicht",
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock
        )
        .is_err());
}

// ---------------------------------------------------------------------------
// Schlüsselhüllen und Wiederherstellung
// ---------------------------------------------------------------------------
#[test]
fn the_keystore_never_contains_the_password_or_the_recovery_key_in_plain_text() {
    let (e, recovery) = with_two_accounts("plain");
    let text = std::fs::read_to_string(&e.ks).unwrap();
    let compact = recovery.replace('-', "");
    for secret in [PW_LEADER, PW_PLANNER, recovery.as_str(), compact.as_str()] {
        assert!(!text.contains(secret), "Geheimnis im Klartext gefunden");
    }
    // Auch die Datenbank und das Protokoll enthalten keine Passwörter oder Schlüssel.
    let db = std::fs::read(e.dir.join("test.db")).unwrap();
    let db_text = String::from_utf8_lossy(&db);
    for secret in [PW_LEADER, PW_PLANNER, recovery.as_str()] {
        assert!(!db_text.contains(secret));
    }
}

#[test]
fn the_password_check_is_the_decryption_of_the_key_envelope() {
    let params = KdfParams::FAST_FOR_TESTS;
    let (store, dek, _) = Keystore::create(
        "u1",
        "Anna",
        Role::Objektleiter,
        PW_LEADER,
        &params,
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    let (_, opened) = store.unlock("anna", PW_LEADER, 0).unwrap();
    assert_eq!(
        opened.as_ref(),
        dek.as_ref(),
        "richtiges Passwort liefert den Datenbankschlüssel"
    );
    assert_eq!(
        store
            .unlock("anna", "falsches-langes-passwort", 0)
            .unwrap_err(),
        UnlockError::Invalid
    );
}

#[test]
fn tampering_with_role_or_name_in_the_keystore_file_breaks_the_envelope() {
    let params = KdfParams::FAST_FOR_TESTS;
    let (store, _, _) = Keystore::create(
        "u1",
        "Anna",
        Role::Dienstplanverantwortlicher,
        PW_LEADER,
        &params,
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    let mut promoted = store.clone();
    promoted.users[0].role = Role::Objektleiter;
    assert!(
        promoted.unlock("Anna", PW_LEADER, 0).is_err(),
        "Rolle ist an die Hülle gebunden"
    );
    let mut renamed = store.clone();
    renamed.users[0].username = "Mallory".into();
    assert!(renamed.unlock("Mallory", PW_LEADER, 0).is_err());
    assert!(store.unlock("Anna", PW_LEADER, 0).is_ok());
}

#[test]
fn the_keystore_file_is_validated_and_saved_atomically() {
    let e = env("ks-file");
    let params = KdfParams::FAST_FOR_TESTS;
    let (store, _, _) = Keystore::create(
        "u1",
        "Anna",
        Role::Objektleiter,
        PW_LEADER,
        &params,
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    store.save(&e.ks).unwrap();
    assert!(!e.ks.with_extension("keystore.tmp").exists(), "keine Reste");
    assert_eq!(Keystore::load(&e.ks).unwrap().unwrap().users.len(), 1);
    std::fs::write(&e.ks, "{ kaputt").unwrap();
    assert!(Keystore::load(&e.ks).is_err());
    // Unplausible Kostenparameter (Rechenzeit-Angriff über die Datei) werden abgewiesen.
    let mut absurd = store.clone();
    absurd.users[0].kdf.memory_kib = u32::MAX;
    std::fs::write(&e.ks, serde_json::to_string(&absurd).unwrap()).unwrap();
    assert!(Keystore::load(&e.ks).is_err());
}

#[test]
fn recovery_with_the_wrong_key_is_rejected_with_a_growing_delay() {
    let (mut e, _) = with_two_accounts("recover-wrong");
    let other = RecoveryKey::generate().unwrap().display();
    let error = e
        .state
        .recover_with_key(&e.ks, &mut e.conn, &other, PW_NEW, PW_NEW, &cfg(), &e.clock)
        .unwrap_err();
    assert!(error.contains("ungültig"), "{error}");
    let waiting = e
        .state
        .recover_with_key(&e.ks, &mut e.conn, &other, PW_NEW, PW_NEW, &cfg(), &e.clock)
        .unwrap_err();
    assert!(waiting.contains("Zu viele Fehlversuche"), "{waiting}");
    assert!(e
        .state
        .recover_with_key(
            &e.ks,
            &mut e.conn,
            "kein-schluessel",
            PW_NEW,
            PW_NEW,
            &cfg(),
            &e.clock.plus(600)
        )
        .is_err());
    assert!(
        login(&e, "Anna Beispiel", PW_LEADER).is_ok(),
        "Passwort blieb unverändert"
    );
}

#[test]
fn the_right_recovery_key_sets_a_new_leader_password_and_kills_the_old_one() {
    let (mut e, recovery) = with_two_accounts("recover-ok");
    // Tippvarianten (Kleinbuchstaben, Leerzeichen statt Bindestrichen) werden akzeptiert.
    let typed = recovery.to_lowercase().replace('-', " ");
    e.state
        .recover_with_key(&e.ks, &mut e.conn, &typed, PW_NEW, PW_NEW, &cfg(), &e.clock)
        .unwrap();
    let later = e.clock.plus(600);
    assert!(
        e.state
            .login(&e.ks, &e.conn, "Anna Beispiel", PW_LEADER, &cfg(), &later)
            .is_err(),
        "altes Passwort tot"
    );
    assert_eq!(
        e.state
            .login(
                &e.ks,
                &e.conn,
                "Anna Beispiel",
                PW_NEW,
                &cfg(),
                &later.plus(600)
            )
            .unwrap()
            .role,
        Role::Objektleiter
    );
    // Das Passwort des Dienstplanverantwortlichen bleibt unberührt.
    e.state.logout(&e.conn).unwrap();
    assert!(e
        .state
        .login(
            &e.ks,
            &e.conn,
            "Berta Planung",
            PW_PLANNER,
            &cfg(),
            &later.plus(1200)
        )
        .is_ok());
    // Das Ereignis steht im Protokoll, ohne Geheimnisse.
    let events: Vec<String> = e
        .conn
        .prepare("SELECT kind || ' ' || detail FROM security_events")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert!(events.iter().any(|t| t.starts_with("wiederherstellung ")));
    let all = events.join("\n");
    for secret in [PW_LEADER, PW_NEW, PW_PLANNER, recovery.as_str()] {
        assert!(!all.contains(secret));
    }
}

#[test]
fn recovery_key_text_roundtrips_and_detects_typos() {
    let key = RecoveryKey::generate().unwrap();
    let text = key.display();
    assert_eq!(text.split('-').count(), 14);
    assert_eq!(RecoveryKey::parse(&text).unwrap().bytes(), key.bytes());
    assert_eq!(
        RecoveryKey::parse(&text.replace('0', "O").to_lowercase())
            .unwrap()
            .bytes(),
        key.bytes()
    );
    let mut broken: Vec<char> = text.chars().collect();
    broken[0] = if broken[0] == 'A' { 'B' } else { 'A' };
    assert!(RecoveryKey::parse(&broken.into_iter().collect::<String>()).is_err());
    assert!(RecoveryKey::parse("").is_err());
    assert!(!format!("{key:?}").contains(&text));
}

#[test]
fn crypto_seal_and_open_detect_wrong_keys_and_changed_data() {
    let key = crypto::random_key().unwrap();
    let other = crypto::random_key().unwrap();
    let sealed = crypto::seal(&key, b"aad", b"geheim").unwrap();
    assert!(crypto::open(&key, b"aad", &sealed.nonce, &sealed.ciphertext).is_ok());
    assert!(crypto::open(&other, b"aad", &sealed.nonce, &sealed.ciphertext).is_err());
    assert!(crypto::open(&key, b"anders", &sealed.nonce, &sealed.ciphertext).is_err());
    let mut changed = sealed.ciphertext.clone();
    changed[0] ^= 1;
    assert!(crypto::open(&key, b"aad", &sealed.nonce, &changed).is_err());
    assert_ne!(
        crypto::random_key().unwrap().as_ref(),
        crypto::random_key().unwrap().as_ref()
    );
}

// ---------------------------------------------------------------------------
// Protokoll
// ---------------------------------------------------------------------------
#[test]
fn the_security_log_is_append_only_and_never_holds_secrets() {
    let (e, _) = with_two_accounts("log");
    login(&e, "Anna Beispiel", PW_LEADER).unwrap();
    let count: i64 = e
        .conn
        .query_row("SELECT COUNT(*) FROM security_events", [], |r| r.get(0))
        .unwrap();
    assert!(count >= 3, "Einrichtung, Konto, Anmeldung …");
    assert!(e
        .conn
        .execute("UPDATE security_events SET detail = 'x'", [])
        .is_err());
    assert!(e.conn.execute("DELETE FROM security_events", []).is_err());
    let _ = login(&e, "Anna Beispiel", "Falsches-langes-Passwort-9");
    let text: String = e
        .conn
        .prepare("SELECT group_concat(kind || coalesce(actor_username,'') || detail, '|') FROM security_events")
        .unwrap()
        .query_row([], |r| r.get(0))
        .unwrap();
    assert!(!text.contains("Falsches-langes-Passwort-9"));
    assert!(!text.contains(PW_LEADER));
}
