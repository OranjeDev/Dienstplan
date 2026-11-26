//! **Testmodus der Ausweis-Anmeldung – nur für die lokale Entwicklung.**
//!
//! Im Testmodus meldet **jeder** gültig übertragene Ausweis als
//! „Testmodus-Admin“ an. Das ist ausschließlich für Entwicklungs- und Testzwecke
//! gedacht und in drei Schichten abgesichert; **alle** müssen zutreffen:
//!
//! 1. Es ist ein Debug-Build (`debug_assertions`). In Release-Builds wird der
//!    Code, der den Testmodus einschaltet, gar nicht mitkompiliert.
//! 2. Die Anwendung läuft im Tauri-Entwicklungsmodus (`tauri::is_dev()`); jedes
//!    `tauri build` (auch `--debug`) schaltet das aus.
//! 3. Die Umgebungsvariable `DIENSTPLAN_CARD_TEST_MODE` ist **genau** `1`.
//!    Ohne sie ist der Testmodus aus – auch beim Entwickeln.
//!
//! Der Nachweis „Testmodus aktiv“ ist der Typ [`CardTestMode`]. Außerhalb dieses
//! Moduls kann er nicht erzeugt werden; damit gibt es keinen anderen Weg in den
//! Admin-Zugang.

use super::access::{Actor, Role};

/// Beleg, dass der Testmodus aktiv ist (privates Feld: nur hier erzeugbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardTestMode(());

/// Kennung des Testkontos. Es existiert **kein** Datenbankkonto dazu.
pub const TEST_ADMIN_ID: &str = "testmodus-admin";

pub fn test_admin() -> Actor {
    Actor {
        user_id: TEST_ADMIN_ID.to_string(),
        username: "Testmodus-Admin".to_string(),
        role: Role::Objektleiter,
    }
}

/// Freigaben sind unveränderliche Nachweise. Im Testmodus gibt es keine echte
/// Person, deshalb sind Freigeben und Zurückziehen gesperrt (die Datenbankprüfung
/// würde sie ohnehin abweisen – hier mit verständlicher Meldung).
pub fn refuse_release_in_test_mode(actor: &Actor) -> Result<(), String> {
    if actor.user_id == TEST_ADMIN_ID {
        return Err(
            "Im Testmodus sind Freigabe und Zurückziehen gesperrt: Freigaben brauchen eine nachvollziehbare Person."
                .to_string(),
        );
    }
    Ok(())
}

#[cfg(debug_assertions)]
pub const TEST_MODE_ENV: &str = "DIENSTPLAN_CARD_TEST_MODE";

/// Reine Entscheidung (testbar): nur Entwicklungsmodus **und** Wert genau „1“.
#[cfg(debug_assertions)]
fn decide(development: bool, value: Option<&str>) -> Option<CardTestMode> {
    (development && value == Some("1")).then_some(CardTestMode(()))
}

/// **Zentrale Schutzprüfung** im Backend.
#[cfg(debug_assertions)]
pub fn current() -> Option<CardTestMode> {
    decide(
        tauri::is_dev(),
        std::env::var(TEST_MODE_ENV).ok().as_deref(),
    )
}

/// Release-Builds: Der Testmodus existiert nicht und lässt sich nicht einschalten.
#[cfg(not(debug_assertions))]
pub fn current() -> Option<CardTestMode> {
    None
}

/// Nur für Tests: Testmodus ohne Umgebungsvariable.
#[cfg(test)]
pub fn for_tests() -> CardTestMode {
    CardTestMode(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(debug_assertions)]
    #[test]
    fn only_development_with_the_exact_value_1_enables_the_test_mode() {
        assert!(decide(true, Some("1")).is_some());
        for value in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some(" 1"),
            Some("11"),
        ] {
            assert!(decide(true, value).is_none(), "{value:?}");
        }
        // Produktionsmodus (tauri build): niemals, egal was die Variable sagt.
        assert!(decide(false, Some("1")).is_none());
    }

    /// Wird mit `cargo test --release test_mode` ausgeführt: Im Release-Build
    /// bleibt der Testmodus aus, selbst wenn die Variable gesetzt ist.
    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_cannot_enable_the_test_mode() {
        std::env::set_var("DIENSTPLAN_CARD_TEST_MODE", "1");
        assert!(current().is_none());
    }

    #[test]
    fn release_actions_are_refused_for_the_test_admin_only() {
        assert!(refuse_release_in_test_mode(&test_admin()).is_err());
        let mut real = test_admin();
        real.user_id = "echtes-konto".into();
        assert!(refuse_release_in_test_mode(&real).is_ok());
    }
}
